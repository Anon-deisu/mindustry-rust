// Source: core/src/mindustry/io/SaveVersion.java (readDataPatches/writeDataPatches)
// Source: core/src/mindustry/io/versions/Save11.java
// Source: core/src/mindustry/io/versions/Save12.java
use super::{
    data::{Reads, Writes},
    type_io::array_length,
};
use crate::modding::{
    data::{Asset, DataAsset, DataAssetType, ImageAsset, PatchAsset},
    data_asset_cache::DataAssetCache,
};
use std::io::{self, Read, Write};

/// Decodes the versioned assets region; applying content patches is a separate step.
pub fn read_data_patches<R: Read>(
    input: &mut Reads<R>,
    version: i32,
    cache: &mut DataAssetCache,
    mut random_uuid: impl FnMut() -> String,
) -> io::Result<Vec<Asset>> {
    let mut assets = Vec::new();
    if version < 11 {
        return Ok(assets);
    }
    if version <= 12 {
        let count = if version == 11 {
            input.read_u8()? as i32
        } else {
            input.read_i32()?;
            input.read_i32()?
        };
        for _ in 0..count {
            let length = array_length(input.read_i32()?)?;
            let bytes = input.read_bytes(length)?;
            assets.push(Asset::Patch(PatchAsset::new(
                String::from_utf8_lossy(&bytes).into_owned(),
                &mut random_uuid,
            )));
        }
        if version == 12 {
            let count = input.read_i32()?;
            for _ in 0..count {
                let name = input.read_utf()?;
                input.read_i16()?;
                input.read_i16()?;
                let length = array_length(input.read_i32()?)?;
                let bytes = input.read_bytes(length)?;
                // Save12 only installs images whose paths pass DataAsset.validPath.
                if DataAsset::valid_path(&name) {
                    assets.push(Asset::Image(ImageAsset::new(&name, cache.add(&bytes)?)));
                }
            }
        }
        return Ok(assets);
    }
    input.read_i32()?; // DataPatcher patch format version: upstream currently ignores it.
    let count = input.read_i32()?;
    for _ in 0..count {
        let ordinal = input.read_i8()?;
        let kind = DataAssetType::ALL
            .get(ordinal as usize)
            .copied()
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!(
                        "Invalid asset type ID: {ordinal}. The save may be from a newer version."
                    ),
                )
            })?;
        let path = input.read_utf()?;
        let embedded = input.read_bool()?;
        let mut asset = kind.create();
        asset.base_mut().set_path(&path);
        if embedded {
            asset.read(input, cache)?;
        } else {
            let mut hash = [0; 32];
            input.read_exact(&mut hash)?;
            asset.base_mut().set_hash(hash);
        }
        // SaveVersion.readDataPatches reads every asset body, then skips assets
        // with unsafe paths instead of exposing them to DataManager.
        if DataAsset::valid_path(&path) {
            assets.push(asset);
        }
    }
    Ok(assets)
}

pub fn write_data_patches<W: Write>(
    output: &mut Writes<W>,
    assets: &[Asset],
    force_embed: bool,
    cache: &DataAssetCache,
) -> io::Result<()> {
    output.write_i32(crate::modding::data_patcher::PATCH_FORMAT_VERSION)?;
    output.write_i32(assets.len() as i32)?;
    for asset in assets {
        let base = asset.base();
        let embed = force_embed || base.is_always_embedded() || base.byte_hash.is_none();
        output.write_u8(base.asset_type as u8)?;
        output.write_utf(&base.path)?;
        output.write_bool(embed)?;
        if embed {
            asset.write(output, cache)?;
        } else {
            output.write_all(&base.byte_hash.unwrap())?;
        }
    }
    Ok(())
}
