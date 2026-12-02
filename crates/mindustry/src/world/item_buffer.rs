// Source: core/src/mindustry/world/ItemBuffer.java

use crate::ContentId;
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct ItemBuffer {
    buffer: Vec<i64>,
    index: i32,
}

impl ItemBuffer {
    pub fn remap_items(&mut self, mut map: impl FnMut(ContentId) -> Option<ContentId>) {
        for index in 0..self.index {
            let value = &mut self.buffer[index as usize];
            let item = ((*value as u64 >> 16) & 0xffff) as i16;
            let mapped = map(item).unwrap_or(-1);
            *value = (*value & !(0xffff_i64 << 16)) | ((mapped as u16 as i64) << 16);
        }
    }
    pub fn new(capacity: usize) -> Self {
        Self {
            buffer: vec![0; capacity],
            index: 0,
        }
    }
    pub fn accepts(&self) -> bool {
        self.index < self.buffer.len() as i32
    }
    pub fn accept(&mut self, item: ContentId, time: f32) {
        self.accept_data(item, -1, time);
    }
    pub fn accept_data(&mut self, item: ContentId, data: i16, time: f32) {
        self.buffer[self.index as usize] = pack_time_item(data, item, time);
        self.index += 1;
    }
    pub fn poll(&self, speed: f32, now: f32) -> Option<ContentId> {
        if self.index > 0 {
            let value = self.buffer[0];
            let time = f32::from_bits((value as u64 >> 32) as u32);
            if now >= time + speed || now < time {
                return Some((value >> 16) as i16);
            }
        }
        None
    }
    pub fn remove(&mut self) {
        self.buffer.copy_within(1..self.index as usize, 0);
        self.index -= 1;
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&[self.index as u8, self.buffer.len() as u8])?;
        for value in &self.buffer {
            output.write_all(&value.to_be_bytes())?;
        }
        Ok(())
    }
    pub fn read(&mut self, input: &mut impl Read) -> io::Result<()> {
        let mut header = [0; 2];
        input.read_exact(&mut header)?;
        self.index = header[0] as i8 as i32;
        let length = header[1] as i8 as i32;
        for index in 0..length {
            let mut bytes = [0; 8];
            input.read_exact(&mut bytes)?;
            let value = i64::from_be_bytes(bytes);
            if (index as usize) < self.buffer.len() {
                self.buffer[index as usize] = value;
            }
        }
        self.index = self.index.min(length - 1);
        Ok(())
    }
}

pub fn pack_time_item(data: i16, item: ContentId, time: f32) -> i64 {
    let bits = if time.is_nan() {
        0x7fc00000
    } else {
        time.to_bits()
    };
    data as u16 as i64 | (item as u16 as i64) << 16 | (bits as i64) << 32
}
