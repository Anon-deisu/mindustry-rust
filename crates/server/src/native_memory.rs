// Source: server/src/mindustry/server/ServerControl.java (status, gc)
//! Native resident memory for a server without a JVM. Sample immediately
//! before and after collection, not from the desktop frame counter.
use std::io;

#[cfg(windows)]
pub fn megabytes() -> io::Result<i64> {
    use std::{ffi::c_void, mem::size_of};

    #[derive(Default)]
    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        faults: u32,
        peak_working_set: usize,
        working_set: usize,
        peak_paged_pool: usize,
        paged_pool: usize,
        peak_nonpaged_pool: usize,
        nonpaged_pool: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut c_void;
        fn K32GetProcessMemoryInfo(
            process: *mut c_void,
            counters: *mut ProcessMemoryCounters,
            size: u32,
        ) -> i32;
    }
    let size = size_of::<ProcessMemoryCounters>() as u32;
    let mut memory = ProcessMemoryCounters {
        cb: size,
        ..Default::default()
    };
    // GetCurrentProcess is a borrowed pseudo-handle; the output buffer has
    // the native PROCESS_MEMORY_COUNTERS layout and size on both bitnesses.
    if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut memory, size) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok((memory.working_set / (1024 * 1024)) as i64)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn megabytes() -> io::Result<i64> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let kb = status
        .lines()
        .find_map(|line| line.strip_prefix("VmRSS:"))
        .and_then(|line| line.split_ascii_whitespace().next())
        .ok_or_else(|| io::Error::other("VmRSS missing from /proc/self/status"))?
        .parse::<i64>()
        .map_err(io::Error::other)?;
    Ok(kb / 1024)
}

#[cfg(all(unix, not(any(target_os = "linux", target_os = "android"))))]
pub fn megabytes() -> io::Result<i64> {
    let output = std::process::Command::new("ps")
        .args(["-o", "rss=", "-p", &std::process::id().to_string()])
        .output()?;
    let kb = std::str::from_utf8(&output.stdout)
        .map_err(io::Error::other)?
        .trim()
        .parse::<i64>()
        .map_err(io::Error::other)?;
    Ok(kb / 1024)
}
