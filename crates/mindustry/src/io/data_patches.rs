// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/versions/Save11.java
// Source: core/src/mindustry/io/versions/Save12.java
use super::data::{Reads, Writes};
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
            let length = input.read_i32()?;
            let bytes = DataAsset::read_bytes(input, length)?;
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
                let length = input.read_i32()?;
                let bytes = DataAsset::read_bytes(input, length)?;
                if DataAsset::valid_path(&name) {
                    assets.push(Asset::Image(ImageAsset::new(&name, cache.add(&bytes)?)));
                }
            }
        }
        return Ok(assets);
    }
    input.read_i32()?; // DataPatcher patch format version: upstream currently ignores it.
    read_assets(input, cache)
}

/// SaveVersion.readDataPatches reads the v13 format version before looking
/// up the headless planet hint, then consumes this asset list.
pub(super) fn read_assets<R: Read>(
    input: &mut Reads<R>,
    cache: &mut DataAssetCache,
) -> io::Result<Vec<Asset>> {
    let count = super::type_io::array_length(input.read_i32()?)?;
    let mut assets = Vec::new();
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
            if !asset.base().is_cached(cache) {
                crate::arc::util::log::warn!("Asset {}: cache file not found.", asset.base().path);
            }
        }
        if DataAsset::valid_path(&path) {
            assets.push(asset);
        } else {
            crate::arc::util::log::warn!("Skipping asset with an invalid path: {path}");
        }
    }
    Ok(assets)
}

#[cfg(test)]
mod tests {
    use super::read_data_patches;
    use crate::{
        io::data::{Reads, Writes},
        modding::{data::Asset, data_asset_cache::DataAssetCache},
    };
    use std::{
        fs,
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static NEXT_CACHE: AtomicUsize = AtomicUsize::new(0);

    fn cache_directory() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "mindustry-save-data-assets-{}-{}",
            std::process::id(),
            NEXT_CACHE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn save12_skips_images_with_invalid_paths() {
        let directory = cache_directory();
        let mut cache = DataAssetCache::new(&directory);
        let mut bytes = Writes::new(Vec::new());
        bytes.write_i32(0).unwrap(); // ignored patch format version
        bytes.write_i32(0).unwrap(); // patches
        bytes.write_i32(1).unwrap(); // images
        bytes.write_utf("../outside.png").unwrap();
        bytes.write_i16(1).unwrap();
        bytes.write_i16(1).unwrap();
        bytes.write_i32(2).unwrap();
        bytes.write_all(&[1, 2]).unwrap();

        let assets = read_data_patches(
            &mut Reads::new(bytes.into_inner().as_slice()),
            12,
            &mut cache,
            || "unused".into(),
        )
        .unwrap();
        assert!(assets.is_empty());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn save13_consumes_invalid_entries_before_loading_the_next_asset() {
        let directory = cache_directory();
        let mut cache = DataAssetCache::new(&directory);
        let mut bytes = Writes::new(Vec::new());
        bytes.write_i32(0).unwrap(); // ignored patch format version
        bytes.write_i32(2).unwrap(); // assets
        for path in ["../outside.properties", "locale/inside.properties"] {
            bytes.write_u8(2).unwrap(); // bundle
            bytes.write_utf(path).unwrap();
            bytes.write_bool(false).unwrap();
            bytes.write_all(&[7; 32]).unwrap();
        }

        let assets = read_data_patches(
            &mut Reads::new(bytes.into_inner().as_slice()),
            13,
            &mut cache,
            || "unused".into(),
        )
        .unwrap();
        assert!(matches!(
            assets.as_slice(),
            [Asset::Bundle(bundle)] if bundle.base.path == "locale/inside.properties"
        ));
        fs::remove_dir_all(directory).unwrap();
    }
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
