// Source: core/src/mindustry/game/Schematics.java
use super::{Schematic, Stile};
use crate::{
    ContentId, EntityId, TilePosition,
    entities::UnitRef,
    arc::math::geom::Point2,
    content::{ContentRegistry, TechNodeRef},
    ctype::{ContentKey, ContentRef, ContentType},
    io::{
        data::{Reads, Writes},
        json_reader,
        save_file_reader::{MOD_CONTENT_NAME_MAP, map_fallback},
        type_io::{self, BoundWireObject, Object},
    },
    type_::TeamEntryStore,
    world::{BlockStore, BuildingRef},
};
use base64::{Engine, alphabet, engine::general_purpose::{GeneralPurpose, NO_PAD, STANDARD}};
use flate2::{Compression, read::ZlibDecoder, write::ZlibEncoder};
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
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
        team_entries: &TeamEntryStore,
        tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    ) -> io::Result<Schematic> {
        // Arc Base64Coder checks the complete quartet length before stripping '='.
        const DECODER: GeneralPurpose =
            GeneralPurpose::new(&alphabet::STANDARD, NO_PAD.with_decode_allow_trailing_bits(true));
        let text = text.trim_matches(|c| c <= ' ');
        if text.len() % 4 != 0 {
            return Err(invalid("Length of Base64 encoded input string is not a multiple of 4."));
        }
        let bytes = DECODER.decode(text.trim_end_matches('=')).map_err(invalid)?;
        Self::read(bytes.as_slice(), registry, block_store, kind, building, unit, team_entries, tech_node)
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
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
        team_entries: &TeamEntryStore,
        tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    ) -> io::Result<Schematic> {
        let mut schematic = Self::read(std::fs::File::open(path)?, registry, block_store, kind, building, unit, team_entries, tech_node)?;
        let file = crate::arc::files::Fi::new(path);
        schematic
            .tags
            .borrow_mut()
            .entry("name".into())
            .or_insert_with(|| file.name_without_extension());
        schematic.file = Some(file);
        Ok(schematic)
    }
    pub fn read(
        mut input: impl Read,
        registry: &ContentRegistry,
        block_store: &BlockStore,
        kind: impl Fn(&ContentRef) -> SchematicBlockKind,
        building: &impl Fn(TilePosition) -> Option<BuildingRef>,
        unit: &impl Fn(EntityId) -> Option<UnitRef>,
        team_entries: &TeamEntryStore,
        tech_node: &dyn Fn(ContentKey) -> io::Result<Option<TechNodeRef>>,
    ) -> io::Result<Schematic> {
        let mut header = [0; 4];
        input.read_exact(&mut header)?;
        if header != Self::HEADER {
            return Err(invalid("Not a schematic file (missing header)."));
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
        let mut tags = HashMap::new();
        for _ in 0..input.read_u8()? {
            tags.insert(input.read_utf()?, input.read_utf()?);
        }
        let mut content_map = HashMap::new();
        if let Some(text) = tags.get("contentMap") {
            let map: HashMap<String, HashMap<String, i32>> =
                serde_json::from_value(json_reader::parse(text).map_err(invalid)?)
                    .map_err(invalid)?;
            for (kind, names) in map {
                let kind = kind.parse::<u8>().map_err(invalid)?;
                let kind = ContentType::from_ordinal(kind)
                    .ok_or_else(|| invalid("Unknown schematic content type"))?;
                for (name, id) in names {
                    // ContentLoader.getByName applies only modContentNameMap here.
                    let name = if kind == ContentType::Block {
                        MOD_CONTENT_NAME_MAP.iter()
                            .find(|(old, _)| *old == name.as_str())
                            .map_or(name.as_str(), |(_, new)| *new)
                    } else {
                        name.as_str()
                    };
                    content_map.insert((kind, id), registry.id(kind, name));
                }
            }
        }
        let lookup = |kind: ContentType, id: ContentId| {
            content_map.get(&(kind, i32::from(id))).copied().flatten()
        };
        let mapper = tags
            .contains_key("contentMap")
            .then_some(&lookup as type_io::ContentMapper<'_>);
        // Upstream ignores malformed label metadata without discarding the schematic.
        let labels = tags
            .get("labels")
            .and_then(|text| json_reader::read_string_array(&text.replace("io.anuke.", "")).ok())
            .unwrap_or_default();
        let mut blocks = Vec::new();
        for _ in 0..input.read_u8()? {
            let name = input.read_utf()?;
            let block = registry
                .id(ContentType::Block, map_fallback(&name))
                .unwrap_or(0);
            let block = block_store.current_ref(block);
            blocks.push(if kind(&block) == SchematicBlockKind::Legacy {
                block_store.current_ref(0)
            } else {
                block
            });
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
            let config = if version[0] == 0 {
                map_config(kind(&block), input.read_i32()?, position, registry)
            } else {
                type_io::read_object_bound_mapped(&mut input, mapper, tech_node)?
            };
            let mut config = config.resolve_blocks(block_store, Some);
            type_io::resolve_object_content(&mut config, registry, block_store)?;
            type_io::bind_team_entries(&mut config, team_entries)?;
            let rotation = input.read_i8()?;
            if block != block_store.current_ref(0) {
                tiles.push(Stile::new(
                    block,
                    (position >> 16) as i16 as i32,
                    position as i16 as i32,
                    type_io::resolve_object_entities(config, building, unit),
                    rotation,
                ));
            }
        }
        let mut schematic = Schematic::new(tiles, tags, width, height);
        schematic.labels = labels.into();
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
        schematic.tags.insert(
            "labels".into(),
            serde_json::to_string(&schematic.labels).map_err(invalid)?,
        );
        let mut content_map: HashMap<String, HashMap<String, ContentId>> = HashMap::new();
        for tile in schematic.tiles.borrow().iter() {
            let tile = tile.borrow();
            let content = match &tile.config {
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
                Object::Item(reference) => Some((ContentType::Item, reference.id(), reference.declared_name())),
                Object::Liquid(reference) => Some((ContentType::Liquid, reference.id(), reference.declared_name())),
                Object::UnitType(reference) => Some((ContentType::Unit, reference.id(), reference.declared_name())),
                Object::UnitCommand(id) => Some((
                    ContentType::UnitCommand,
                    *id as ContentId,
                    registry
                        .name(ContentType::UnitCommand, *id as ContentId)
                        .ok_or_else(|| invalid("Unknown schematic config content"))?,
                )),
                Object::Status(reference) => Some((ContentType::Status, reference.id(), reference.declared_name())),
                Object::TeamEntry(reference) => Some((
                    ContentType::Team, reference.id(), reference.declared_name(),
                )),
                Object::Weather(reference) => Some((
                    ContentType::Weather,
                    reference.id(),
                    reference.declared_name(),
                )),
                _ => None,
            };
            if let Some((kind, id, name)) = content {
                content_map
                    .entry((kind as u8).to_string())
                    .or_default()
                    .insert(name.into(), id);
            }
        }
        schematic.tags.insert(
            "contentMap".into(),
            serde_json::to_string(&content_map).map_err(invalid)?,
        );
        output.write_u8(schematic.tags.len() as u8)?;
        for (key, value) in schematic.tags.borrow().iter() {
            output.write_utf(key)?;
            output.write_utf(value)?;
        }
        let mut blocks = Vec::new();
        for tile in schematic.tiles.borrow().iter() {
            let tile = tile.borrow();
            if !blocks.contains(&tile.block) {
                blocks.push(tile.block.clone());
            }
        }
        output.write_u8(blocks.len() as u8)?;
        for block in &blocks {
            output.write_utf(&block_store.resolve(block).name)?;
        }
        output.write_i32(schematic.tiles.len() as i32)?;
        for tile in schematic.tiles.borrow().iter() {
            let tile = tile.borrow();
            output.write_u8(
                blocks
                    .iter()
                    .position(|block| *block == tile.block)
                    .unwrap() as u8,
            )?;
            output.write_i32((i32::from(tile.x) << 16) | (i32::from(tile.y) & 0xffff))?;
            type_io::write_object(&mut output, &tile.config, position)?;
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
) -> BoundWireObject {
    match kind {
        SchematicBlockKind::ItemConfig | SchematicBlockKind::LiquidConfig => {
            let content_type = if kind == SchematicBlockKind::ItemConfig {
                ContentType::Item
            } else {
                ContentType::Liquid
            };
            if (value as usize) < registry.count(content_type) {
                BoundWireObject::Content(content_type, value as ContentId)
            } else {
                BoundWireObject::Null
            }
        }
        SchematicBlockKind::LinkConfig => {
            let mut point = Point2::unpack(value);
            point.x -= (position >> 16) as i16 as i32;
            point.y -= position as i16 as i32;
            BoundWireObject::Point2(point.into())
        }
        SchematicBlockKind::Light => BoundWireObject::Integer(value),
        _ => BoundWireObject::Null,
    }
}
