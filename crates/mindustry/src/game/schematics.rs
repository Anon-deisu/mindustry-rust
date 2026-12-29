// Source: core/src/mindustry/game/Schematics.java
use super::{Schematic, Stile};
use crate::{
    ContentId, EntityId, TilePosition,
    arc::{
        math::geom::Point2,
        structs::{IntMap, ObjectMap},
    },
    content::ContentRegistry,
    ctype::{ContentKey, ContentType},
    entities::UnitRef,
    io::{
        data::{Reads, Writes},
        json_io, json_reader, json_value,
        save_file_reader::map_fallback,
        type_io::{self, Object, WireObject},
    },
    world::{BlockStore, BuildingRef},
};
use base64::{
    Engine, alphabet,
    engine::general_purpose::{GeneralPurpose, NO_PAD, STANDARD},
};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{self, Read, Write},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SchematicBlockKind {
    Other,
    Legacy,
    ItemConfig,
    LiquidConfig,
    LinkConfig,
    Light,
}
impl SchematicBlockKind {
    /// Fixed-source block class hierarchy used by Schematics.mapConfig.
    pub fn for_block(block: &crate::world::Block) -> Self {
        match block.subclass.as_deref() {
            Some("LegacyBlock" | "LegacyCommandCenter" | "LegacyMechPad" | "LegacyUnitFactory") => {
                Self::Legacy
            }
            Some("Sorter" | "Unloader" | "ItemSource") => Self::ItemConfig,
            Some("LiquidSource") => Self::LiquidConfig,
            Some("MassDriver" | "ItemBridge" | "BufferedItemBridge" | "LiquidBridge") => {
                Self::LinkConfig
            }
            Some("LightBlock") => Self::Light,
            _ => Self::Other,
        }
    }
}

pub struct Schematics;
impl Schematics {
    pub const HEADER: [u8; 4] = *b"msch";
    pub const VERSION: u8 = 1;
    pub fn is_schematic(path: &Path) -> bool {
        let Ok(mut file) = std::fs::File::open(path) else {
            return false;
        };
        let mut header = [0; 4];
        file.read_exact(&mut header).is_ok() && header == Self::HEADER
    }
    pub fn read_base64(
        text: &str,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        tech_node_exists: &impl Fn(ContentKey) -> io::Result<bool>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
    ) -> io::Result<Schematic> {
        // Java String.trim and Arc Base64Coder.decode, not decodeLines.
        let text = text.trim_matches(|ch| ch <= ' ');
        if text.encode_utf16().count() % 4 != 0 {
            return Err(invalid(
                "Length of Base64 encoded input string is not a multiple of 4.",
            ));
        }
        const DECODER: GeneralPurpose = GeneralPurpose::new(
            &alphabet::STANDARD,
            NO_PAD.with_decode_allow_trailing_bits(true),
        );
        let bytes = DECODER
            .decode(text.trim_end_matches('='))
            .map_err(|_| invalid("Illegal character in Base64 encoded data."))?;
        Self::read(
            bytes.as_slice(),
            registry,
            block_store,
            tech_node_exists,
            building,
            unit,
        )
    }
    pub fn write_base64(
        schematic: &mut Schematic,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<String> {
        let mut bytes = Vec::new();
        Self::write(schematic, &mut bytes, registry, block_store, position)?;
        Ok(STANDARD.encode(bytes))
    }
    pub fn read_file(
        path: &Path,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        tech_node_exists: &impl Fn(ContentKey) -> io::Result<bool>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
    ) -> io::Result<Schematic> {
        let mut schematic = Self::read(
            std::fs::File::open(path)?,
            registry,
            block_store,
            tech_node_exists,
            building,
            unit,
        )?;
        schematic
            .tags
            .entry("name".into())
            .or_insert_with(|| path.file_stem().unwrap().to_string_lossy().into_owned());
        schematic.file = Some(path.to_owned());
        Ok(schematic)
    }
    pub fn read(
        mut input: impl Read,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        tech_node_exists: &impl Fn(ContentKey) -> io::Result<bool>,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
    ) -> io::Result<Schematic> {
        for expected in Self::HEADER {
            let mut byte = [0];
            if input.read(&mut byte)? == 0 || byte[0] != expected {
                return Err(invalid("Not a schematic file (missing header)."));
            }
        }
        let mut version = [0];
        input.read_exact(&mut version)?;
        if version[0] > Self::VERSION {
            return Err(invalid(format!(
                "Unknown version: {} (are you trying to load a schematic from a newer version of the game?)",
                version[0]
            )));
        }
        let mut input = Reads::new(ZlibDecoder::new(input));
        let width = i32::from(input.read_i16()?);
        let height = i32::from(input.read_i16()?);
        if width > 128 || height > 128 {
            return Err(invalid(
                "Invalid schematic: Too large (max possible size is 128x128)",
            ));
        }
        let mut tags = ObjectMap::new();
        for _ in 0..input.read_u8()? {
            tags.insert(input.read_utf()?, input.read_utf()?);
        }
        let mut content_map = HashMap::new();
        let mapping = tags.get(&"contentMap".into());
        if let Some(text) = mapping {
            let map = json_reader::parse(text).map_err(invalid)?;
            for (kind, names) in map
                .as_object()
                .ok_or_else(|| invalid("Expected a content map"))?
            {
                let kind = kind.parse::<u8>().map_err(invalid)?;
                let kind = ContentType::from_ordinal(kind)
                    .ok_or_else(|| invalid("Unknown schematic content type"))?;
                // Json.readValue(ObjectIntMap.class) uses JsonValue.asInt, then
                // Schematics visits the map's backing slots, not JSON key order.
                let mut ids = ObjectMap::new();
                for (name, value) in names
                    .as_object()
                    .ok_or_else(|| invalid("Expected content IDs"))?
                {
                    ids.put(
                        name.as_str(),
                        json_value::as_int(value, name).map_err(invalid)?,
                    );
                }
                for (name, id) in &ids {
                    content_map.insert((kind, *id.unwrap()), registry.id(kind, name));
                }
            }
        }
        let map_content = |kind: ContentType, id: ContentId| {
            if mapping.is_some() {
                content_map.get(&(kind, i32::from(id))).copied().flatten()
            } else {
                registry.name(kind, id).map(|_| id)
            }
        };
        // Upstream ignores malformed label metadata without discarding the schematic.
        let labels = tags
            .get(&"labels".into())
            .and_then(|text| json_io::read_strings::<Vec<String>>(text).ok())
            .unwrap_or_default();
        let mut blocks = Vec::new();
        for _ in 0..input.read_u8()? {
            let name = input.read_utf()?;
            let block = registry
                .id(ContentType::Block, map_fallback(&name))
                .unwrap_or(0);
            let block = block_store.current_ref(block);
            blocks.push(
                if SchematicBlockKind::for_block(block_store.resolve(&block))
                    == SchematicBlockKind::Legacy
                {
                    block_store.current_ref(0)
                } else {
                    block
                },
            );
        }
        let total = input.read_i32()?;
        if total > 128 * 128 {
            return Err(invalid("Invalid schematic: Too many blocks."));
        }
        let mut tiles = Vec::with_capacity(usize::try_from(total).map_err(invalid)?);
        for _ in 0..total {
            let index = input.read_i8()?;
            let block = blocks
                .get(index as usize)
                .ok_or_else(|| invalid("Unknown schematic block dictionary entry"))?
                .clone();
            let position = input.read_i32()?;
            let wire = if version[0] == 0 {
                map_config(
                    SchematicBlockKind::for_block(block_store.resolve(&block)),
                    input.read_i32()?,
                    position,
                    registry,
                )
            } else {
                // Only contentType uses contentMap. Tech nodes and old unit commands
                // look up the live content ordinal, including inside Object[].
                type_io::read_object_mapped(&mut input, &map_content)?
            };
            wire.validate_block_tech_nodes(block_store)?;
            let mut config = wire.resolve_blocks(block_store, Some);
            type_io::resolve_object_content(&mut config, registry, block_store, tech_node_exists)?;
            let config = type_io::resolve_object_entities(config, building, unit);
            let rotation = input.read_i8()?;
            if block != block_store.current_ref(0) {
                tiles.push(Stile::new(
                    block,
                    (position >> 16) as i16 as i32,
                    position as i16 as i32,
                    config,
                    rotation,
                ));
            }
        }
        let schematic = Schematic::new(tiles, tags, width, height);
        *schematic.labels_mut() = labels;
        Ok(schematic)
    }
    pub fn write_file(
        schematic: &mut Schematic,
        path: &Path,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        Self::write(
            schematic,
            std::fs::File::create(path)?,
            registry,
            block_store,
            position,
        )
    }
    pub fn write(
        schematic: &mut Schematic,
        mut output: impl Write,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        position: &impl Fn(&BuildingRef) -> TilePosition,
    ) -> io::Result<()> {
        output.write_all(&Self::HEADER)?;
        output.write_all(&[Self::VERSION])?;
        let mut output = Writes::new(ZlibEncoder::new(output, Compression::default()));
        output.write_i16(schematic.width as i16)?;
        output.write_i16(schematic.height as i16)?;
        let labels = serde_json::to_value(&*schematic.labels()).map_err(invalid)?;
        schematic
            .tags
            .insert("labels".into(), json_io::write_value(&labels));
        let mut content_map: IntMap<ObjectMap<String, ContentId>> = IntMap::new();
        for tile in &schematic.tiles {
            let content = match tile.config_value() {
                Object::Content(kind, id) => Some((
                    *kind,
                    *id,
                    registry
                        .name(*kind, *id)
                        .ok_or_else(|| invalid("Unknown schematic config content"))?,
                )),
                Object::Block(reference) => Some((
                    ContentType::Block,
                    reference.id(),
                    block_store.resolve(reference).name.as_str(),
                )),
                Object::UnitCommand(id) => Some((
                    ContentType::UnitCommand,
                    *id as ContentId,
                    registry
                        .name(ContentType::UnitCommand, *id as ContentId)
                        .ok_or_else(|| invalid("Unknown schematic config content"))?,
                )),
                _ => None,
            };
            if let Some((kind, id, name)) = content {
                let ordinal = kind as i32;
                if !content_map.contains_key(&ordinal) {
                    content_map.insert(ordinal, ObjectMap::new());
                }
                content_map[&ordinal].put(name.into(), id);
            }
        }
        let names = Value::Object(
            content_map
                .iter()
                .map(|(kind, ids)| {
                    let values = ids
                        .iter()
                        .map(|(key, value)| (key.clone(), Value::from(*value.unwrap())))
                        .collect();
                    (kind.to_string(), Value::Object(values))
                })
                .collect(),
        );
        schematic
            .tags
            .insert("contentMap".into(), json_io::write_value(&names));
        output.write_u8(schematic.tags.len() as u8)?;
        for (key, value) in &schematic.tags {
            output.write_utf(key)?;
            output.write_utf(value.unwrap())?;
        }
        let mut blocks = Vec::new();
        for tile in &schematic.tiles {
            if !blocks.contains(&tile.block) {
                blocks.push(tile.block.clone());
            }
        }
        output.write_u8(blocks.len() as u8)?;
        for block in &blocks {
            output.write_utf(&block_store.resolve(block).name)?;
        }
        output.write_i32(schematic.tiles.len() as i32)?;
        for tile in &schematic.tiles {
            output.write_u8(
                blocks
                    .iter()
                    .position(|block| *block == tile.block)
                    .unwrap() as u8,
            )?;
            output.write_i32((i32::from(tile.x) << 16) | (i32::from(tile.y) & 0xffff))?;
            type_io::write_object(&mut output, tile.config_value(), position)?;
            output.write_i8(tile.rotation)?;
        }
        output.into_inner().finish()?;
        Ok(())
    }
}

fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
fn map_config(
    kind: SchematicBlockKind,
    value: i32,
    position: i32,
    registry: &ContentRegistry,
) -> WireObject {
    match kind {
        SchematicBlockKind::ItemConfig | SchematicBlockKind::LiquidConfig => {
            let content_type = if kind == SchematicBlockKind::ItemConfig {
                ContentType::Item
            } else {
                ContentType::Liquid
            };
            if (value as usize) < registry.count(content_type) {
                WireObject::Content(content_type, value as ContentId)
            } else {
                WireObject::Null
            }
        }
        SchematicBlockKind::LinkConfig => {
            let mut point = Point2::unpack(value);
            point.x -= (position >> 16) as i16 as i32;
            point.y -= position as i16 as i32;
            WireObject::Point2(point)
        }
        SchematicBlockKind::Light => WireObject::Integer(value),
        _ => WireObject::Null,
    }
}
