//! User-requested developer feature: OS statistics for this game process only.
//! Sampling uses a worker and a monotonic clock, independently of game updates.
//! Windows process I/O includes cached and device I/O, not just physical disks.

use std::{
    io,
    sync::{Arc, Mutex, mpsc},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug)]
pub struct ProcessSample {
    pub process_id: u32,
    pub sampled_at: Instant,
    /// CPU time divided by elapsed time and all active logical processors.
    /// 100% means this process used the entire machine's logical CPU capacity.
    pub cpu_percent_total_capacity: Option<f64>,
    pub logical_processors: u32,
    pub working_set_bytes: u64,
    /// Private committed memory; this is not the resident working set.
    pub private_bytes: u64,
    pub thread_count: u32,
    /// OS process transfer counters, including cached and device I/O.
    pub read_bytes_per_second: Option<f64>,
    pub write_bytes_per_second: Option<f64>,
}

#[derive(Clone, Debug)]
pub enum MetricsStatus {
    Disabled,
    Sampling,
    Ready(ProcessSample),
    Failed(String),
}

struct Worker {
    stop: mpsc::Sender<()>,
    thread: JoinHandle<()>,
}

pub struct ProcessMetrics {
    status: Arc<Mutex<MetricsStatus>>,
    worker: Option<Worker>,
}

impl Default for ProcessMetrics {
    fn default() -> Self {
        Self {
            status: Arc::new(Mutex::new(MetricsStatus::Disabled)),
            worker: None,
        }
    }
}

impl ProcessMetrics {
    pub fn is_enabled(&self) -> bool {
        self.worker.is_some()
    }

    /// Enabling starts a fresh counter baseline. Disabling wakes and joins the
    /// sampler; no sampling thread is left running while the option is off.
    pub fn set_enabled(&mut self, enabled: bool) -> io::Result<()> {
        if enabled == self.is_enabled() {
            return Ok(());
        }
        if !enabled {
            return self.stop();
        }

        *self.status.lock().expect("process metrics status mutex") = MetricsStatus::Sampling;
        let (stop, receiver) = mpsc::channel();
        let status = Arc::clone(&self.status);
        let thread = thread::Builder::new()
            .name("process-metrics".into())
            .spawn(move || sample_loop(receiver, status));
        match thread {
            Ok(thread) => {
                self.worker = Some(Worker { stop, thread });
                Ok(())
            }
            Err(error) => {
                *self.status.lock().expect("process metrics status mutex") =
                    MetricsStatus::Failed(error.to_string());
                Err(error)
            }
        }
    }

    /// Only copies the last completed sample; no OS queries run on the UI thread.
    pub fn status(&self) -> MetricsStatus {
        self.status
            .lock()
            .expect("process metrics status mutex")
            .clone()
    }

    fn stop(&mut self) -> io::Result<()> {
        if let Some(worker) = self.worker.take() {
            // A disconnected channel means the worker already exited on a
            // reported OS error. Joining still releases the thread resources.
            let _ = worker.stop.send(());
            if worker.thread.join().is_err() {
                let error = io::Error::other("process metrics worker panicked");
                *self.status.lock().expect("process metrics status mutex") =
                    MetricsStatus::Failed(error.to_string());
                return Err(error);
            }
        }
        *self.status.lock().expect("process metrics status mutex") = MetricsStatus::Disabled;
        Ok(())
    }
}

impl Drop for ProcessMetrics {
    fn drop(&mut self) {
        if let Err(error) = self.stop() {
            eprintln!("[ProcessMetrics] {error}");
        }
    }
}

struct Counters {
    sampled_at: Instant,
    process_id: u32,
    logical_processors: u32,
    cpu_100ns: u64,
    working_set_bytes: u64,
    private_bytes: u64,
    thread_count: u32,
    read_bytes: u64,
    write_bytes: u64,
}

impl Counters {
    fn sample(&self, previous: Option<&Self>) -> ProcessSample {
        let rates = previous.map(|previous| {
            let seconds = self
                .sampled_at
                .duration_since(previous.sampled_at)
                .as_secs_f64();
            (
                (self.cpu_100ns - previous.cpu_100ns) as f64 * 1.0e-7
                    / seconds
                    / f64::from(self.logical_processors)
                    * 100.0,
                (self.read_bytes - previous.read_bytes) as f64 / seconds,
                (self.write_bytes - previous.write_bytes) as f64 / seconds,
            )
        });
        ProcessSample {
            process_id: self.process_id,
            sampled_at: self.sampled_at,
            cpu_percent_total_capacity: rates.map(|rates| rates.0),
            logical_processors: self.logical_processors,
            working_set_bytes: self.working_set_bytes,
            private_bytes: self.private_bytes,
            thread_count: self.thread_count,
            read_bytes_per_second: rates.map(|rates| rates.1),
            write_bytes_per_second: rates.map(|rates| rates.2),
        }
    }
}

fn sample_loop(receiver: mpsc::Receiver<()>, status: Arc<Mutex<MetricsStatus>>) {
    let mut previous = None;
    loop {
        match platform::counters() {
            Ok(current) => {
                let sample = current.sample(previous.as_ref());
                *status.lock().expect("process metrics status mutex") =
                    MetricsStatus::Ready(sample);
                previous = Some(current);
            }
            Err(error) => {
                *status.lock().expect("process metrics status mutex") =
                    MetricsStatus::Failed(error.to_string());
                return;
            }
        }
        match receiver.recv_timeout(SAMPLE_INTERVAL) {
            Ok(()) | Err(mpsc::RecvTimeoutError::Disconnected) => return,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    }
}

#[cfg(windows)]
mod platform {
    use super::Counters;
    use std::{ffi::c_void, io, mem::size_of, time::Instant};

    type Handle = *mut c_void;
    const TH32CS_SNAPTHREAD: u32 = 0x0000_0004;
    const ERROR_NO_MORE_FILES: i32 = 18;
    const ALL_PROCESSOR_GROUPS: u16 = 0xffff;

    #[repr(C)]
    #[derive(Default)]
    struct FileTime {
        low: u32,
        high: u32,
    }
    impl FileTime {
        fn value(&self) -> u64 {
            (u64::from(self.high) << 32) | u64::from(self.low)
        }
    }

    #[repr(C)]
    #[derive(Default)]
    struct ProcessMemoryCountersEx {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
        private_usage: usize,
    }

    #[repr(C)]
    #[derive(Default)]
    struct IoCounters {
        read_operation_count: u64,
        write_operation_count: u64,
        other_operation_count: u64,
        read_transfer_count: u64,
        write_transfer_count: u64,
        other_transfer_count: u64,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ThreadEntry32 {
        size: u32,
        usage: u32,
        thread_id: u32,
        owner_process_id: u32,
        base_priority: i32,
        delta_priority: i32,
        flags: u32,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> Handle;
        fn GetCurrentProcessId() -> u32;
        fn GetProcessTimes(
            process: Handle,
            creation: *mut FileTime,
            exit: *mut FileTime,
            kernel: *mut FileTime,
            user: *mut FileTime,
        ) -> i32;
        fn GetProcessIoCounters(process: Handle, counters: *mut IoCounters) -> i32;
        fn GetActiveProcessorCount(group_number: u16) -> u32;
        fn CreateToolhelp32Snapshot(flags: u32, process_id: u32) -> Handle;
        fn Thread32First(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn Thread32Next(snapshot: Handle, entry: *mut ThreadEntry32) -> i32;
        fn CloseHandle(handle: Handle) -> i32;
    }

    #[link(name = "psapi")]
    unsafe extern "system" {
        fn GetProcessMemoryInfo(
            process: Handle,
            counters: *mut ProcessMemoryCountersEx,
            cb: u32,
        ) -> i32;
    }

    fn os_error(operation: &str) -> io::Error {
        let error = io::Error::last_os_error();
        io::Error::new(error.kind(), format!("{operation}: {error}"))
    }

    struct Snapshot(Handle);
    impl Drop for Snapshot {
        fn drop(&mut self) {
            // This owner was created from a successful Toolhelp snapshot.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn thread_count(process_id: u32) -> io::Result<u32> {
        let handle = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0) };
        if handle == -1_isize as Handle {
            return Err(os_error("CreateToolhelp32Snapshot"));
        }
        let snapshot = Snapshot(handle);
        let mut entry = ThreadEntry32 {
            size: size_of::<ThreadEntry32>() as u32,
            ..Default::default()
        };
        if unsafe { Thread32First(snapshot.0, &mut entry) } == 0 {
            return Err(os_error("Thread32First"));
        }
        let mut count = 0;
        loop {
            if entry.owner_process_id == process_id {
                count += 1;
            }
            entry.size = size_of::<ThreadEntry32>() as u32;
            if unsafe { Thread32Next(snapshot.0, &mut entry) } == 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() == Some(ERROR_NO_MORE_FILES) {
                    return Ok(count);
                }
                return Err(io::Error::new(
                    error.kind(),
                    format!("Thread32Next: {error}"),
                ));
            }
        }
    }

    pub(super) fn counters() -> io::Result<Counters> {
        // GetCurrentProcess returns a pseudo-handle: it is not owned or closed.
        let process = unsafe { GetCurrentProcess() };
        let process_id = unsafe { GetCurrentProcessId() };
        let mut creation = FileTime::default();
        let mut exit = FileTime::default();
        let mut kernel = FileTime::default();
        let mut user = FileTime::default();
        if unsafe { GetProcessTimes(process, &mut creation, &mut exit, &mut kernel, &mut user) }
            == 0
        {
            return Err(os_error("GetProcessTimes"));
        }
        let sampled_at = Instant::now();
        let mut memory = ProcessMemoryCountersEx {
            cb: size_of::<ProcessMemoryCountersEx>() as u32,
            ..Default::default()
        };
        if unsafe {
            GetProcessMemoryInfo(
                process,
                &mut memory,
                size_of::<ProcessMemoryCountersEx>() as u32,
            )
        } == 0
        {
            return Err(os_error("GetProcessMemoryInfo"));
        }
        let mut io = IoCounters::default();
        if unsafe { GetProcessIoCounters(process, &mut io) } == 0 {
            return Err(os_error("GetProcessIoCounters"));
        }
        let logical_processors = unsafe { GetActiveProcessorCount(ALL_PROCESSOR_GROUPS) };
        if logical_processors == 0 {
            return Err(os_error("GetActiveProcessorCount"));
        }
        Ok(Counters {
            sampled_at,
            process_id,
            logical_processors,
            cpu_100ns: kernel.value() + user.value(),
            working_set_bytes: memory.working_set_size as u64,
            private_bytes: memory.private_usage as u64,
            thread_count: thread_count(process_id)?,
            read_bytes: io.read_transfer_count,
            write_bytes: io.write_transfer_count,
        })
    }
}

#[cfg(not(windows))]
mod platform {
    use super::Counters;
    use std::io;

    pub(super) fn counters() -> io::Result<Counters> {
        Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "process metrics OS backend is currently implemented for Windows",
        ))
    }
}
