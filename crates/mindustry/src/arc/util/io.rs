// Source: Arc/arc-core/src/arc/util/io/CRC.java (SevenZip CRC)
//! Incremental CRC32 helper used by Arc's binary data paths.

const fn make_crc_table() -> [u32; 256] {
    let mut table = [0; 256];
    let mut index = 0;
    while index < table.len() {
        let mut value = index as u32;
        let mut bit = 0;
        while bit < 8 {
            value = if value & 1 != 0 {
                (value >> 1) ^ 0xedb8_8320
            } else {
                value >> 1
            };
            bit += 1;
        }
        table[index] = value;
        index += 1;
    }
    table
}

/// The same lookup table exposed by Arc `CRC.table`.
pub const CRC_TABLE: [u32; 256] = make_crc_table();

/// Incremental reflected CRC32 with the initial and final complements used by
/// Arc/SevenZip `CRC`.
#[derive(Clone, Copy, Debug)]
pub struct Crc {
    value: u32,
}

impl Default for Crc {
    fn default() -> Self {
        Self::new()
    }
}

impl Crc {
    pub const fn new() -> Self {
        Self { value: u32::MAX }
    }

    pub fn init(&mut self) {
        self.value = u32::MAX;
    }

    pub fn update(&mut self, data: &[u8], offset: usize, size: usize) {
        self.update_bytes(&data[offset..offset + size]);
    }

    pub fn update_bytes(&mut self, data: &[u8]) {
        for &byte in data {
            let index = ((self.value ^ u32::from(byte)) & 0xff) as usize;
            self.value = CRC_TABLE[index] ^ (self.value >> 8);
        }
    }

    pub fn update_byte(&mut self, byte: i32) {
        let index = ((self.value ^ byte as u32) & 0xff) as usize;
        self.value = CRC_TABLE[index] ^ (self.value >> 8);
    }

    pub const fn get_digest(self) -> i32 {
        (!self.value) as i32
    }

    pub const fn digest(self) -> u32 {
        !self.value
    }
}
