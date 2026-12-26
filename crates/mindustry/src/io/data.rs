//! Java DataInput/DataOutput wire primitives used by Mindustry save files and packets.
// Source: Arc/arc-core/src/arc/util/io/Reads.java
// Source: Arc/arc-core/src/arc/util/io/Writes.java
use std::io::{self, Read, Write};

pub struct Reads<R> {
    inner: R,
    position: u64,
    peeked: Option<u8>,
}

impl<R: Read> Reads<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            position: 0,
            peeked: None,
        }
    }
    pub fn position(&self) -> u64 {
        self.position
    }
    /// A one-byte lookahead for Arc readers that inspect available input.
    /// Logical position advances only when the next Read consumes this byte.
    pub fn has_remaining(&mut self) -> io::Result<bool> {
        if self.peeked.is_some() {
            return Ok(true);
        }
        let mut byte = [0];
        match self.inner.read(&mut byte)? {
            0 => Ok(false),
            _ => {
                self.peeked = Some(byte[0]);
                Ok(true)
            }
        }
    }
    pub fn into_inner(self) -> R {
        self.inner
    }
    pub fn get_ref(&self) -> &R {
        &self.inner
    }
    pub fn read_exact(&mut self, bytes: &mut [u8]) -> io::Result<()> {
        Read::read_exact(self, bytes)
    }
    fn array<const N: usize>(&mut self) -> io::Result<[u8; N]> {
        let mut bytes = [0; N];
        self.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    pub fn read_u8(&mut self) -> io::Result<u8> {
        Ok(self.array::<1>()?[0])
    }
    pub fn read_i8(&mut self) -> io::Result<i8> {
        Ok(self.read_u8()? as i8)
    }
    pub fn read_bool(&mut self) -> io::Result<bool> {
        Ok(self.read_u8()? != 0)
    }
    pub fn read_i16(&mut self) -> io::Result<i16> {
        Ok(i16::from_be_bytes(self.array()?))
    }
    pub fn read_u16(&mut self) -> io::Result<u16> {
        Ok(u16::from_be_bytes(self.array()?))
    }
    pub fn read_i32(&mut self) -> io::Result<i32> {
        Ok(i32::from_be_bytes(self.array()?))
    }
    pub fn read_i64(&mut self) -> io::Result<i64> {
        Ok(i64::from_be_bytes(self.array()?))
    }
    pub fn read_f32(&mut self) -> io::Result<f32> {
        Ok(f32::from_bits(self.read_i32()? as u32))
    }
    pub fn read_f64(&mut self) -> io::Result<f64> {
        Ok(f64::from_bits(self.read_i64()? as u64))
    }
    pub fn read_bytes(&mut self, length: usize) -> io::Result<Vec<u8>> {
        let mut bytes = vec![0; length];
        self.read_exact(&mut bytes)?;
        Ok(bytes)
    }
    pub fn skip_bytes(&mut self, length: usize) -> io::Result<usize> {
        let mut buffer = [0; 4096];
        let mut skipped = 0;
        while skipped < length {
            let count = (length - skipped).min(buffer.len());
            let read = self.read(&mut buffer[..count])?;
            if read == 0 {
                break;
            }
            skipped += read;
        }
        Ok(skipped)
    }
    /// Reads Java UTF-16 code units exactly, including unpaired surrogates.
    pub fn read_utf16(&mut self) -> io::Result<Vec<u16>> {
        let length = self.read_u16()? as usize;
        decode_modified_utf8(&self.read_bytes(length)?)
    }
    pub fn read_utf(&mut self) -> io::Result<String> {
        String::from_utf16(&self.read_utf16()?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
    /// Arc Reads.str(maxLen) limits modified-UTF8 bytes, before decoding.
    pub fn read_utf_limited(&mut self, max_length: usize) -> io::Result<String> {
        String::from_utf16(&self.read_utf16_limited(max_length)?)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }
    pub fn read_utf16_limited(&mut self, max_length: usize) -> io::Result<Vec<u16>> {
        let length = self.read_u16()? as usize;
        if max_length > 0 && length > max_length {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("String too long: {max_length}"),
            ));
        }
        decode_modified_utf8(&self.read_bytes(length)?)
    }
}

impl<R: Read> Read for Reads<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        if bytes.is_empty() {
            return Ok(0);
        }
        if let Some(byte) = self.peeked.take() {
            bytes[0] = byte;
            self.position += 1;
            return Ok(1);
        }
        let read = self.inner.read(bytes)?;
        self.position += read as u64;
        Ok(read)
    }
}

pub struct Writes<W> {
    inner: W,
}

impl<W: Write> Writes<W> {
    pub fn new(inner: W) -> Self {
        Self { inner }
    }
    pub fn into_inner(self) -> W {
        self.inner
    }
    pub fn get_ref(&self) -> &W {
        &self.inner
    }
    pub fn write_all(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.inner.write_all(bytes)
    }
    pub fn write_u8(&mut self, value: u8) -> io::Result<()> {
        self.write_all(&[value])
    }
    pub fn write_i8(&mut self, value: i8) -> io::Result<()> {
        self.write_u8(value as u8)
    }
    pub fn write_bool(&mut self, value: bool) -> io::Result<()> {
        self.write_u8(value as u8)
    }
    pub fn write_i16(&mut self, value: i16) -> io::Result<()> {
        self.write_all(&value.to_be_bytes())
    }
    pub fn write_u16(&mut self, value: u16) -> io::Result<()> {
        self.write_all(&value.to_be_bytes())
    }
    pub fn write_i32(&mut self, value: i32) -> io::Result<()> {
        self.write_all(&value.to_be_bytes())
    }
    pub fn write_i64(&mut self, value: i64) -> io::Result<()> {
        self.write_all(&value.to_be_bytes())
    }
    pub fn write_f32(&mut self, value: f32) -> io::Result<()> {
        self.write_i32(if value.is_nan() {
            0x7fc00000
        } else {
            value.to_bits() as i32
        })
    }
    pub fn write_f64(&mut self, value: f64) -> io::Result<()> {
        self.write_i64(if value.is_nan() {
            0x7ff8000000000000
        } else {
            value.to_bits() as i64
        })
    }
    pub fn write_utf16(&mut self, units: &[u16]) -> io::Result<()> {
        let bytes = encode_modified_utf8(units);
        let length = u16::try_from(bytes.len()).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "encoded Java UTF string exceeds 65535 bytes",
            )
        })?;
        self.write_u16(length)?;
        self.write_all(&bytes)
    }
    pub fn write_utf(&mut self, value: &str) -> io::Result<()> {
        self.write_utf16(&value.encode_utf16().collect::<Vec<_>>())
    }
}

impl<W: Write> Write for Writes<W> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.inner.write(bytes)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

pub fn encode_modified_utf8(units: &[u16]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(units.len());
    for &unit in units {
        if (1..=0x7f).contains(&unit) {
            bytes.push(unit as u8);
        } else if unit <= 0x7ff {
            bytes.extend_from_slice(&[(0xc0 | (unit >> 6)) as u8, (0x80 | (unit & 0x3f)) as u8]);
        } else {
            bytes.extend_from_slice(&[
                (0xe0 | (unit >> 12)) as u8,
                (0x80 | ((unit >> 6) & 0x3f)) as u8,
                (0x80 | (unit & 0x3f)) as u8,
            ]);
        }
    }
    bytes
}

pub fn decode_modified_utf8(bytes: &[u8]) -> io::Result<Vec<u16>> {
    let malformed = || io::Error::new(io::ErrorKind::InvalidData, "malformed Java modified UTF-8");
    let mut units = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let first = bytes[index];
        match first >> 4 {
            0..=7 => {
                units.push(first as u16);
                index += 1;
            }
            12 | 13 => {
                if index + 1 >= bytes.len() || bytes[index + 1] & 0xc0 != 0x80 {
                    return Err(malformed());
                }
                units.push(((first as u16 & 0x1f) << 6) | (bytes[index + 1] as u16 & 0x3f));
                index += 2;
            }
            14 => {
                if index + 2 >= bytes.len()
                    || bytes[index + 1] & 0xc0 != 0x80
                    || bytes[index + 2] & 0xc0 != 0x80
                {
                    return Err(malformed());
                }
                units.push(
                    ((first as u16 & 0xf) << 12)
                        | ((bytes[index + 1] as u16 & 0x3f) << 6)
                        | (bytes[index + 2] as u16 & 0x3f),
                );
                index += 3;
            }
            _ => return Err(malformed()),
        }
    }
    Ok(units)
}
