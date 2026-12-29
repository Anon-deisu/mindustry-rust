// Source: core/src/mindustry/net/NetworkIO.java
use super::host::{DEFAULT_PORT, Host};
use crate::{
    game::Gamemode,
    io::{
        data::{Reads, Writes},
        type_io::array_length,
    },
};
use std::{
    fs,
    io::{self, Read, Write},
    path::PathBuf,
};

pub fn write_required_assets<W: Write>(
    output: &mut Writes<W>,
    hashes: &[[u8; 32]],
) -> io::Result<()> {
    output.write_i32(hashes.len() as i32)?;
    for hash in hashes {
        output.write_all(hash)?;
    }
    Ok(())
}
pub fn read_required_assets<R: Read>(input: &mut Reads<R>) -> io::Result<Vec<[u8; 32]>> {
    let amount = input.read_i32()?;
    let mut hashes = Vec::new();
    for _ in 0..amount {
        let mut hash = [0; 32];
        input.read_exact(&mut hash)?;
        hashes.push(hash);
    }
    Ok(hashes)
}
pub fn write_assets<W: Write>(output: &mut Writes<W>, files: &[PathBuf]) -> io::Result<()> {
    output.write_i32(files.len() as i32)?;
    for file in files {
        let bytes = fs::read(file)?;
        output.write_i32(bytes.len() as i32)?;
        output.write_all(&bytes)?;
    }
    Ok(())
}
pub fn load_assets<R: Read>(
    input: &mut Reads<R>,
    mut add: impl FnMut(Vec<u8>) -> io::Result<()>,
) -> io::Result<()> {
    let amount = input.read_i32()?;
    for _ in 0..amount {
        let length = array_length(input.read_i32()?)?;
        add(input.read_bytes(length)?)?;
    }
    Ok(())
}
pub fn pack_texture<W: Write>(
    output: &mut Writes<W>,
    name: &str,
    png_data: &[u8],
) -> io::Result<()> {
    output.write_utf(name)?;
    output.write_i32(png_data.len() as i32)?;
    output.write_all(png_data)
}

/// Server-discovery datagram, excluding ArcNet's discovery transport prefix.
pub fn write_server_data(host: &Host) -> io::Result<Vec<u8>> {
    let mut output = Writes::new(Vec::with_capacity(500));
    write_string(&mut output, &host.name, 100)?;
    write_string(&mut output, &host.map_name, 64)?;
    output.write_i32(host.players)?;
    output.write_i32(host.wave)?;
    output.write_i32(host.version)?;
    write_string(&mut output, &host.version_type, 32)?;
    output.write_u8(host.mode as u8)?;
    output.write_i32(host.player_limit)?;
    write_string(&mut output, &host.description, 100)?;
    write_string(&mut output, host.mode_name.as_deref().unwrap_or(""), 50)?;
    output.write_i16(host.port as i16)?;
    Ok(output.into_inner())
}
pub fn read_server_data<R: Read>(
    input: &mut Reads<R>,
    ping: i32,
    address: String,
) -> io::Result<Host> {
    let name = read_string(input)?;
    let map_name = read_string(input)?;
    let players = input.read_i32()?;
    let wave = input.read_i32()?;
    let version = input.read_i32()?;
    let version_type = read_string(input)?;
    let mode_id = input.read_i8()?;
    let mode = if mode_id >= Gamemode::ALL.len() as i8 {
        Gamemode::Survival
    } else {
        *Gamemode::ALL.get(mode_id as usize).ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidData, "negative gamemode ordinal")
        })?
    };
    let player_limit = input.read_i32()?;
    let description = read_string(input)?;
    let mode_name = read_string(input)?;
    let port = input.read_i16()? as i32;
    Ok(Host {
        name,
        address,
        map_name,
        description,
        wave,
        players,
        player_limit,
        version,
        version_type,
        mode,
        mode_name: if mode_name.is_empty() {
            None
        } else {
            Some(mode_name)
        },
        ping,
        port: if port != 0 { port } else { DEFAULT_PORT },
    })
}
fn write_string<W: Write>(output: &mut Writes<W>, value: &str, max: usize) -> io::Result<()> {
    // The upstream protocol truncates UTF-8 bytes, including inside a code point.
    let bytes = &value.as_bytes()[..value.len().min(max)];
    output.write_u8(bytes.len() as u8)?;
    output.write_all(bytes)
}
fn read_string<R: Read>(input: &mut Reads<R>) -> io::Result<String> {
    let length = input.read_u8()? as usize;
    Ok(String::from_utf8_lossy(&input.read_bytes(length)?).into_owned())
}
