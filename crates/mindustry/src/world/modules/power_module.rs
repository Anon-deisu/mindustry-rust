// Source: core/src/mindustry/world/modules/PowerModule.java
use super::{
    BlockModule,
    block_module::{read_f32, read_i16, read_i32},
};
use crate::TilePosition;
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct PowerModule {
    pub status: f32,
    pub init: bool,
    pub graph: i32,
    pub links: Vec<TilePosition>,
}
impl PowerModule {
    pub fn new(graph: i32) -> Self {
        Self {
            status: 0.0,
            init: false,
            graph,
            links: Vec::new(),
        }
    }
}
impl BlockModule for PowerModule {
    fn write<W: Write>(&self, output: &mut W) -> io::Result<()> {
        output.write_all(&(self.links.len() as i16).to_be_bytes())?;
        for link in &self.links {
            output.write_all(&link.to_be_bytes())?;
        }
        output.write_all(&self.status.to_be_bytes())
    }
    fn read<R: Read>(&mut self, input: &mut R, _legacy: bool) -> io::Result<()> {
        self.links.clear();
        for _ in 0..read_i16(input)? {
            self.links.push(read_i32(input)?);
        }
        self.status = read_f32(input)?;
        // Preserve upstream's handling of old/corrupt non-finite stored power.
        if !self.status.is_finite() {
            self.status = 0.0;
        }
        Ok(())
    }
}
