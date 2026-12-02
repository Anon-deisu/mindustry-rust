// Source: core/src/mindustry/world/modules/BlockModule.java
use std::io::{self, Read, Write};

/// Compartmentalized building state, using Java DataInput/DataOutput byte order.
pub trait BlockModule {
    fn write<W: Write>(&self, output: &mut W) -> io::Result<()>;
    fn read<R: Read>(&mut self, input: &mut R, legacy: bool) -> io::Result<()>;
}

pub(crate) fn read_i16<R: Read>(input: &mut R) -> io::Result<i16> {
    let mut bytes = [0; 2];
    input.read_exact(&mut bytes)?;
    Ok(i16::from_be_bytes(bytes))
}
pub(crate) fn read_i32<R: Read>(input: &mut R) -> io::Result<i32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(i32::from_be_bytes(bytes))
}
pub(crate) fn read_f32<R: Read>(input: &mut R) -> io::Result<f32> {
    Ok(f32::from_bits(read_i32(input)? as u32))
}
pub(crate) fn read_count<R: Read>(input: &mut R, legacy: bool) -> io::Result<i32> {
    if legacy {
        let mut byte = [0];
        input.read_exact(&mut byte)?;
        Ok(byte[0] as i32)
    } else {
        Ok(read_i16(input)? as i32)
    }
}
