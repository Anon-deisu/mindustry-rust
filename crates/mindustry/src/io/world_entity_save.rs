// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/io/TypeIO.java (readTile/writeTile)
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: annotations/src/main/resources/revisions/FireComp/1.json
// Source: annotations/src/main/resources/revisions/PuddleComp/1.json
// Source: annotations/src/main/resources/revisions/WeatherStateComp/2.json
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
// Source: annotations/src/main/resources/revisions/LaunchPayloadComp/0.json
use super::data::{Reads, Writes};
use crate::{
    ContentId, EntityId,
    core::World,
    ctype::ContentType,
    entities::{
        Fires, Puddles, WeatherWorld,
        all_group::AllEntity,
        comp::{fire_comp::Fire, puddle_comp::Puddle, weather_comp::WeatherState},
        entity_group,
        entity_pool::EntityHandle,
    },
    world::blocks::campaign::LaunchPayload,
};
use std::io::{self, Read, Write};

pub const FIRE_CLASS: u8 = 10;
pub const PUDDLE_CLASS: u8 = 13;
pub const WEATHER_CLASS: u8 = 14;
pub const LAUNCH_PAYLOAD_CLASS: u8 = 15;

/// A decoded original entity before SaveVersion's duplicate-ID pass installs
/// it. These are the runtime objects themselves, not a second entity model.
pub enum DecodedWorldEntity {
    Fire(Fire),
    Puddle(Puddle),
    Weather(WeatherState),
    LaunchPayload(LaunchPayload),
}

impl DecodedWorldEntity {
    /// Fire/Puddle.afterRead registers the object before duplicate IDs are reassigned.
    pub fn tile_registration(
        &self,
    ) -> Option<(
        u8,
        crate::TilePosition,
        crate::entities::entity_pool::EntityHandle,
    )> {
        match self {
            Self::Fire(entity) => entity
                .tile
                .as_ref()
                .map(|tile| (FIRE_CLASS, tile.pos(), entity.identity.clone())),
            Self::Puddle(entity) => entity
                .tile
                .as_ref()
                .map(|tile| (PUDDLE_CLASS, tile.pos(), entity.identity.clone())),
            Self::Weather(_) | Self::LaunchPayload(_) => None,
        }
    }
    pub fn id(&self) -> EntityId {
        match self {
            Self::Fire(entity) => entity.id,
            Self::Puddle(entity) => entity.id,
            Self::Weather(entity) => entity.id,
            Self::LaunchPayload(entity) => entity.id,
        }
    }

    pub fn set_id(&mut self, id: EntityId) {
        match self {
            Self::Fire(entity) => entity.set_id(id),
            Self::Puddle(entity) => entity.set_id(id),
            Self::Weather(entity) => entity.set_id(id),
            Self::LaunchPayload(entity) => entity.set_id(id),
        }
    }

    pub fn install(self, world: &mut World, weather: &mut WeatherWorld) {
        match self {
            Self::Fire(entity) => Fires::add(world, entity),
            Self::Puddle(entity) => Puddles::add(world, entity),
            Self::Weather(entity) => weather.add(world, entity),
            Self::LaunchPayload(entity) => world.add_launch_payload(entity),
        }
    }
}

/// SaveVersion writes Groups.all in its own insertion/swap-removal order,
/// followed by Groups.unit; the caller appends units separately.
pub fn world_entities(world: &World) -> Vec<(u8, EntityHandle)> {
    world
        .all_entities
        .copy()
        .into_iter()
        .filter_map(|entity| match entity {
            AllEntity::Fire(reference) => Some((FIRE_CLASS, reference)),
            AllEntity::Puddle(reference) => Some((PUDDLE_CLASS, reference)),
            AllEntity::Weather(reference) => Some((WEATHER_CLASS, reference)),
            AllEntity::LaunchPayload(reference) => Some((LAUNCH_PAYLOAD_CLASS, reference)),
            // These definitions explicitly set serialize=false.
            AllEntity::Decal(_) | AllEntity::LaunchCore(_) | AllEntity::WorldLabel(_) => None,
        })
        .collect()
}

/// Writes only the generated entity revision and fields. The enclosing chunk,
/// class byte and entity ID belong to SaveVersion's caller.
pub fn write_entity<W: Write>(
    output: &mut Writes<W>,
    class: u8,
    reference: &EntityHandle,
    world: &World,
    weather: &WeatherWorld,
) -> io::Result<()> {
    match class {
        FIRE_CLASS => {
            output.write_i16(1)?;
            write_fire_fields(output, world.fires.resolve(reference))
        }
        PUDDLE_CLASS => {
            output.write_i16(1)?;
            write_puddle_fields(output, world.puddles.resolve(reference))
        }
        WEATHER_CLASS => {
            output.write_i16(2)?;
            write_weather_fields(output, weather.resolve(reference))
        }
        LAUNCH_PAYLOAD_CLASS => {
            let entity = world.launch_payload_ref(reference);
            output.write_i16(0)?;
            output.write_f32(entity.lifetime)?;
            output.write_i32(entity.stacks.len() as i32)?;
            for stack in &entity.stacks {
                super::type_io::write_items(output, stack)?;
            }
            output.write_u8(entity.team)?;
            output.write_f32(entity.time)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        _ => Err(unsupported_class(class)),
    }
}

// These three current EntityIO layouts have the same fields for write and
// writeSync. Only the save path above prefixes the revision.
pub(super) fn write_fire_fields<W: Write>(output: &mut Writes<W>, entity: &Fire) -> io::Result<()> {
    output.write_f32(entity.lifetime)?;
    super::type_io::write_tile(output, entity.tile.as_ref())?;
    output.write_f32(entity.time)?;
    output.write_f32(entity.x)?;
    output.write_f32(entity.y)
}

pub(super) fn write_puddle_fields<W: Write>(
    output: &mut Writes<W>,
    entity: &Puddle,
) -> io::Result<()> {
    output.write_f32(entity.amount)?;
    output.write_i16(entity.liquid)?;
    super::type_io::write_tile(output, entity.tile.as_ref())?;
    output.write_f32(entity.x)?;
    output.write_f32(entity.y)
}

pub(super) fn write_weather_fields<W: Write>(
    output: &mut Writes<W>,
    entity: &WeatherState,
) -> io::Result<()> {
    output.write_f32(entity.effect_timer)?;
    output.write_f32(entity.intensity)?;
    output.write_f32(entity.life)?;
    output.write_f32(entity.opacity)?;
    output.write_i16(entity.weather)?;
    output.write_f32(entity.wind_vector.x)?;
    output.write_f32(entity.wind_vector.y)?;
    output.write_f32(entity.x)?;
    output.write_f32(entity.y)
}

pub fn read_entity<R: Read>(
    input: &mut Reads<R>,
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    mapper: &mut impl FnMut(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<DecodedWorldEntity> {
    read_entity_with_id(input, class, Some(id), world, weather, mapper)
}
pub fn read_entity_with_id<R: Read>(
    input: &mut Reads<R>,
    class: u8,
    id: Option<EntityId>,
    world: &mut World,
    weather: &mut WeatherWorld,
    mapper: &mut impl FnMut(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<DecodedWorldEntity> {
    match class {
        FIRE_CLASS => {
            // EntityMapping registers Class::new, unlike gameplay's pooled create.
            let mut entity = Fire::new(&mut world.rng);
            if let Some(id) = id {
                entity_group::check_next_id(id);
                entity.set_id(id);
            }
            let revision = input.read_i16()?;
            match revision {
                0 => {
                    // Removed or now-transient fields are read without assignment
                    // by EntityIO.presentFields, not copied into current transients.
                    input.read_f32()?; // baseFlammability
                    input.read_i16()?; // block
                    entity.lifetime = input.read_f32()?;
                    input.read_f32()?; // puddleFlammability
                }
                1 => entity.lifetime = input.read_f32()?,
                _ => return Err(unknown_revision(class, revision)),
            }
            entity.tile = super::type_io::read_tile(input, &world.tiles)?;
            entity.time = input.read_f32()?;
            entity.x = input.read_f32()?;
            entity.y = input.read_f32()?;
            Ok(DecodedWorldEntity::Fire(entity))
        }
        PUDDLE_CLASS => {
            let mut entity = Puddle::new(
                entity_group::next_id(),
                None,
                -1,
                0.0,
                0.0,
                0.0,
                world.time,
                &mut world.rng,
            );
            if let Some(id) = id {
                entity_group::check_next_id(id);
                entity.set_id(id);
            }
            let revision = input.read_i16()?;
            match revision {
                0 | 1 => {
                    entity.amount = input.read_f32()?;
                    if revision == 0 {
                        input.read_i32()?; // removed generation
                    }
                }
                _ => return Err(unknown_revision(class, revision)),
            }
            entity.liquid = read_content(input, ContentType::Liquid, mapper)?;
            entity.tile = super::type_io::read_tile(input, &world.tiles)?;
            entity.x = input.read_f32()?;
            entity.y = input.read_f32()?;
            Ok(DecodedWorldEntity::Puddle(entity))
        }
        WEATHER_CLASS => {
            let mut entity = WeatherState::new(&mut world.rng);
            if let Some(id) = id {
                entity_group::check_next_id(id);
                entity.set_id(id);
            }
            let revision = input.read_i16()?;
            match revision {
                0 => {}
                1 | 2 => entity.effect_timer = input.read_f32()?,
                _ => return Err(unknown_revision(class, revision)),
            }
            entity.intensity = input.read_f32()?;
            entity.life = input.read_f32()?;
            entity.opacity = input.read_f32()?;
            entity.weather = read_content(input, ContentType::Weather, mapper)?;
            if revision >= 2 {
                entity.wind_vector.set(input.read_f32()?, input.read_f32()?);
            }
            entity.x = input.read_f32()?;
            entity.y = input.read_f32()?;
            Ok(DecodedWorldEntity::Weather(entity))
        }
        LAUNCH_PAYLOAD_CLASS => {
            let fresh_id = entity_group::next_id();
            let id = match id {
                Some(id) => {
                    entity_group::check_next_id(id);
                    id
                }
                None => fresh_id,
            };
            let revision = input.read_i16()?;
            if revision != 0 {
                return Err(unknown_revision(class, revision));
            }
            let lifetime = input.read_f32()?;
            let mut stacks = Vec::new();
            for _ in 0..input.read_i32()? {
                // Seq uses TypeIO.readItems(read), whose ItemStack constructor
                // replaces a null item with copper (unlike the stack mutator).
                let saved_item = input.read_i16()?;
                let item =
                    mapper(ContentType::Item, saved_item).unwrap_or(crate::content::Items::COPPER);
                stacks.push(crate::type_::ItemStack::new(item, input.read_i32()?));
            }
            Ok(DecodedWorldEntity::LaunchPayload(LaunchPayload {
                id,
                identity: EntityHandle::new(id),
                added: false,
                lifetime,
                stacks,
                team: input.read_u8()?,
                time: input.read_f32()?,
                x: input.read_f32()?,
                y: input.read_f32()?,
                smoke_interval: crate::arc::util::Interval::new(1),
            }))
        }
        _ => Err(unsupported_class(class)),
    }
}

fn read_content<R: Read>(
    input: &mut Reads<R>,
    kind: ContentType,
    mapper: &mut impl FnMut(ContentType, ContentId) -> Option<ContentId>,
) -> io::Result<ContentId> {
    let saved = input.read_i16()?;
    // -1 represents TypeIO's null reference. ContentLoader's temporary-mapper
    // lookup, including its original missing-content rule, belongs to mapper.
    Ok(match mapper(kind, saved) {
        Some(id) => id,
        None => -1,
    })
}

fn unknown_revision(class: u8, revision: i16) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("Unknown entity revision {revision} for class {class}"),
    )
}

fn unsupported_class(class: u8) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!("Unsupported non-unit entity class {class}"),
    )
}
