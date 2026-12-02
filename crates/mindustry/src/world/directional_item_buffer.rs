// Source: core/src/mindustry/world/DirectionalItemBuffer.java

use crate::ContentId;
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct DirectionalItemBuffer {
    pub buffers: [Vec<i64>; 4],
    pub indexes: [i32; 5],
}

impl DirectionalItemBuffer {
    pub fn remap_items(&mut self, mut map: impl FnMut(ContentId) -> Option<ContentId>) {
        for direction in 0..4 {
            for index in 0..self.indexes[direction] {
                let value = &mut self.buffers[direction][index as usize];
                *value =
                    pack_buffer_item(map(buffer_item(*value)).unwrap_or(-1), buffer_time(*value));
            }
        }
    }
    pub fn new(capacity: usize) -> Self {
        Self {
            buffers: std::array::from_fn(|_| vec![0; capacity]),
            indexes: [0; 5],
        }
    }

    pub fn accepts(&self, direction: usize) -> bool {
        self.indexes[direction] < self.buffers[direction].len() as i32
    }

    pub fn accept(&mut self, direction: usize, item: ContentId, time: f32) {
        if !self.accepts(direction) {
            return;
        }
        self.buffers[direction][self.indexes[direction] as usize] = pack_buffer_item(item, time);
        self.indexes[direction] += 1;
    }

    pub fn poll(&self, direction: usize, speed: f32, now: f32) -> Option<ContentId> {
        if self.indexes[direction] > 0 {
            let value = self.buffers[direction][0];
            let time = buffer_time(value);
            if now >= time + speed || now < time {
                return Some(buffer_item(value));
            }
        }
        None
    }

    pub fn remove(&mut self, direction: usize) {
        self.buffers[direction].copy_within(1..self.indexes[direction] as usize, 0);
        self.indexes[direction] -= 1;
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        for direction in 0..4 {
            output.write_all(&[
                self.indexes[direction] as u8,
                self.buffers[direction].len() as u8,
            ])?;
            for value in &self.buffers[direction] {
                output.write_all(&value.to_be_bytes())?;
            }
        }
        Ok(())
    }

    pub fn read(&mut self, input: &mut impl Read, legacy: bool) -> io::Result<()> {
        for direction in 0..4 {
            let mut header = [0; 2];
            input.read_exact(&mut header)?;
            self.indexes[direction] = header[0] as i8 as i32;
            let length = header[1] as i8;
            for index in 0..length {
                let mut bytes = [0; 8];
                input.read_exact(&mut bytes)?;
                let mut value = i64::from_be_bytes(bytes);
                if legacy {
                    value = pack_buffer_item(
                        value as i8 as i16,
                        f32::from_bits((value as u64 >> 8) as u32),
                    );
                }
                if (index as usize) < self.buffers[direction].len() {
                    self.buffers[direction][index as usize] = value;
                }
            }
        }
        Ok(())
    }
}

/// Exact packed layout emitted by annotations/impl/StructProcess.java.
pub fn pack_buffer_item(item: ContentId, time: f32) -> i64 {
    let bits = if time.is_nan() {
        0x7fc00000
    } else {
        time.to_bits()
    };
    (item as u16 as i64) | ((bits as i32 as i64) << 16)
}
pub fn buffer_item(value: i64) -> ContentId {
    value as i16
}
pub fn buffer_time(value: i64) -> f32 {
    f32::from_bits((value as u64 >> 16) as u32)
}
