// Source: core/src/mindustry/net/Streamable.java
use super::{
    packet::{PRIORITY_HIGH, Packet},
    packets::StreamBegin,
};
use std::{
    collections::VecDeque,
    io::{self, Cursor, Read},
    sync::{Arc, Condvar, Mutex},
};

pub struct Streamable {
    pub type_id: i8,
    pub stream: Cursor<Vec<u8>>,
    pub incremental: bool,
}
impl Packet for Streamable {
    fn priority(&self) -> i32 {
        PRIORITY_HIGH
    }
    fn allow(&self, server: bool) -> bool {
        !server
    }
}

pub struct StreamBuilder {
    pub id: i32,
    pub type_id: i8,
    pub total: i32,
    pub received: i32,
    pub incremental: bool,
    stream: Vec<u8>,
    writer: Option<IncrementalWriter>,
    reader: Option<IncrementalStream>,
}
impl StreamBuilder {
    pub fn new(begin: StreamBegin, incremental: bool) -> Self {
        let (writer, reader) = if incremental {
            let (writer, reader) = incremental_stream();
            (Some(writer), Some(reader))
        } else {
            (None, None)
        };
        Self {
            id: begin.id,
            type_id: begin.type_id,
            total: begin.total,
            received: 0,
            incremental,
            stream: Vec::new(),
            writer,
            reader,
        }
    }
    pub fn progress(&self) -> f32 {
        self.received as f32 / self.total as f32
    }
    pub fn add(&mut self, bytes: &[u8]) {
        self.received = self.received.wrapping_add(bytes.len() as i32);
        if let Some(writer) = &self.writer {
            writer.add(bytes);
        } else {
            self.stream.extend_from_slice(bytes);
        }
    }
    pub fn build(&self) -> Streamable {
        Streamable {
            type_id: self.type_id,
            stream: Cursor::new(self.stream.clone()),
            incremental: self.incremental,
        }
    }
    pub fn is_done(&self) -> bool {
        self.received >= self.total
    }
    pub fn take_incremental_stream(&mut self) -> Option<IncrementalStream> {
        self.reader.take()
    }
    pub fn finish(&self) {
        if let Some(writer) = &self.writer {
            writer.finish();
        }
    }
    pub fn close(&self) {
        if let Some(writer) = &self.writer {
            writer.close();
        }
    }
}

#[derive(Default)]
struct QueueState {
    queue: VecDeque<Vec<u8>>,
    closed: bool,
    finished: bool,
}
#[derive(Default)]
struct SharedQueue {
    state: Mutex<QueueState>,
    ready: Condvar,
}

#[derive(Clone)]
pub struct IncrementalWriter {
    shared: Arc<SharedQueue>,
}
pub struct IncrementalStream {
    shared: Arc<SharedQueue>,
    current: Vec<u8>,
    offset: usize,
}

pub fn incremental_stream() -> (IncrementalWriter, IncrementalStream) {
    let shared = Arc::new(SharedQueue::default());
    (
        IncrementalWriter {
            shared: shared.clone(),
        },
        IncrementalStream {
            shared,
            current: Vec::new(),
            offset: 0,
        },
    )
}
impl IncrementalWriter {
    pub fn add(&self, bytes: &[u8]) {
        let mut state = self.shared.state.lock().unwrap();
        if state.closed || state.finished || bytes.is_empty() {
            return;
        }
        state.queue.push_back(bytes.to_vec());
        self.shared.ready.notify_one();
    }
    pub fn finish(&self) {
        self.shared.state.lock().unwrap().finished = true;
        self.shared.ready.notify_all();
    }
    pub fn close(&self) {
        let mut state = self.shared.state.lock().unwrap();
        state.closed = true;
        state.queue.clear();
        self.shared.ready.notify_all();
    }
}
impl IncrementalStream {
    pub fn close(&self) {
        IncrementalWriter {
            shared: self.shared.clone(),
        }
        .close();
    }
    pub fn finish(&self) {
        IncrementalWriter {
            shared: self.shared.clone(),
        }
        .finish();
    }
}
impl Read for IncrementalStream {
    fn read(&mut self, output: &mut [u8]) -> io::Result<usize> {
        if output.is_empty() {
            return Ok(0);
        }
        let mut state = self.shared.state.lock().unwrap();
        if state.closed {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "stream closed"));
        }
        if self.offset >= self.current.len() {
            loop {
                if state.closed {
                    return Err(io::Error::new(io::ErrorKind::BrokenPipe, "stream closed"));
                }
                if let Some(bytes) = state.queue.pop_front() {
                    self.current = bytes;
                    self.offset = 0;
                    break;
                }
                if state.finished {
                    return Ok(0);
                }
                state = self.shared.ready.wait(state).unwrap();
            }
        }
        let count = output.len().min(self.current.len() - self.offset);
        output[..count].copy_from_slice(&self.current[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
    }
}
