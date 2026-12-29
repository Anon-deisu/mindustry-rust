// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: annotations/src/main/resources/revisions/FireComp/1.json
// Source: annotations/src/main/resources/revisions/PuddleComp/1.json
// Source: annotations/src/main/resources/revisions/WeatherStateComp/2.json
// Source: annotations/src/main/resources/revisions/WorldLabelComp/1.json
// Source: annotations/src/main/resources/classids.properties
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/entities/comp/FireComp.java
// Source: core/src/mindustry/entities/comp/PuddleComp.java
// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/type/Weather.java
// Source: core/src/mindustry/io/TypeIO.java
// Source: core/src/mindustry/core/NetClient.java
//! Generated Fire/Puddle/WeatherState/WorldLabel network fields and interpolation.
//! Every operation borrows the canonical entity; no save revision is present.

use super::{
    data::{Reads, Writes},
    type_io,
    world_entity_save::{self, FIRE_CLASS, PUDDLE_CLASS, WEATHER_CLASS},
};
use crate::{
    ContentId, EntityId,
    arc::math::Mathf,
    content::ContentRegistry,
    core::World,
    ctype::ContentType,
    entities::{
        Fires, Puddles, WeatherWorld,
        comp::{
            fire_comp::Fire, puddle_comp::Puddle, weather_comp::WeatherState,
            world_label_comp::WorldLabel,
        },
        entity_group,
        entity_pool::EntityHandle,
        sync_group::SyncEntity,
        world_labels::WorldLabels,
    },
};
use std::io::{self, Read, Write};

/// EntityProcess sorts these SyncFields by name: x, then y.
pub const WORLD_ENTITY_MANUAL_SYNC_FLOATS: usize = 2;
pub const WORLD_LABEL_CLASS: u8 = 35;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorldSyncRead {
    pub created: bool,
    /// The caller records the ID in NetClient's used-entity set only when true.
    pub added: bool,
}

/// NetServer writes the class of the group member, not the object currently
/// occupying the lookup slot for that member's network ID.
pub fn world_sync_class(reference: &SyncEntity) -> io::Result<u8> {
    match reference {
        SyncEntity::Fire(_) => Ok(FIRE_CLASS),
        SyncEntity::Puddle(_) => Ok(PUDDLE_CLASS),
        SyncEntity::Weather(_) => Ok(WEATHER_CLASS),
        SyncEntity::WorldLabel(_) => Ok(WORLD_LABEL_CLASS),
        SyncEntity::Unit(_) | SyncEntity::Player(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unit and Player sync references use their own generated codecs",
        )),
    }
}

fn current_reference(
    class: u8,
    id: EntityId,
    world: &World,
    weather: &WeatherWorld,
) -> io::Result<SyncEntity> {
    Ok(match class {
        FIRE_CLASS => SyncEntity::Fire(world.fires.by_id[&id].identity.clone()),
        PUDDLE_CLASS => SyncEntity::Puddle(world.puddles.by_id[&id].identity.clone()),
        WEATHER_CLASS => SyncEntity::Weather(weather.states[&id].identity.clone()),
        _ => return Err(unsupported_class(class)),
    })
}

/// NetClient.readSyncEntity after the outer ID and class byte have been read.
/// Existing sync references select their own class, ignoring the incoming class.
pub fn read_world_entity_sync(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    now_millis: i64,
    already_removed: bool,
) -> io::Result<WorldSyncRead> {
    if let Some(reference) = world.sync_entities.get_by_id(id) {
        read_world_entity_sync_ref(&reference, world, weather, registry, input, now_millis)?;
        return Ok(WorldSyncRead {
            created: false,
            added: false,
        });
    }
    if class == WORLD_LABEL_CLASS {
        return read_world_label_sync(id, world, input, now_millis, already_removed);
    }

    // EntityMapping constructs a fresh object even for an already removed ID.
    // afterSync may still register it on a tile, but it must not enter Groups.
    let mut input = Reads::new(input);
    match class {
        FIRE_CLASS => {
            let mut entity = Fire::new(&mut world.rng);
            entity.set_id(id);
            read_fire(&mut entity, &world.tiles, &mut input, now_millis)?;
            if !already_removed || entity.tile.is_some() {
                let reference = entity.identity.clone();
                world.fires.store_unadded(entity);
                Fires::register_ref(world, &reference);
                fire_position(world.fires.resolve_mut(&reference)).snap_sync(now_millis);
                if !already_removed {
                    Fires::add_existing(world, id);
                }
            }
        }
        PUDDLE_CLASS => {
            let mut entity = Puddle::new(
                entity_group::next_id(),
                -1,
                -1,
                0.0,
                0.0,
                0.0,
                world.time,
                &mut world.rng,
            );
            entity.set_id(id);
            read_puddle(&mut entity, &world.tiles, registry, &mut input, now_millis)?;
            if !already_removed || entity.liquid >= 0 {
                let reference = Puddles::store_unadded(world, entity);
                Puddle::after_sync_ref(world, &reference);
                puddle_position(world.puddles.resolve_mut(&reference)).snap_sync(now_millis);
                if !already_removed {
                    Puddles::add_existing_ref(world, &reference);
                }
            }
        }
        WEATHER_CLASS => {
            let mut entity = WeatherState::new(&mut world.rng);
            entity.set_id(id);
            read_weather(&mut entity, registry, &mut input, now_millis)?;
            weather_position(&mut entity).snap_sync(now_millis);
            if !already_removed {
                weather.add(world, entity);
            }
        }
        _ => return Err(unsupported_class(class)),
    }
    Ok(WorldSyncRead {
        created: true,
        added: !already_removed,
    })
}

/// Snapshot enumeration passes the strong Groups.sync reference so another
/// allocation with the same network ID cannot replace the selected object.
pub fn write_world_entity_sync_ref(
    reference: &SyncEntity,
    world: &World,
    weather: &WeatherWorld,
    output: &mut dyn Write,
) -> io::Result<()> {
    let mut out = Writes::new(output);
    match reference {
        SyncEntity::Fire(handle) => {
            world_entity_save::write_fire_fields(&mut out, world.fires.resolve(handle))
        }
        SyncEntity::Puddle(handle) => {
            world_entity_save::write_puddle_fields(&mut out, world.puddles.resolve(handle))
        }
        SyncEntity::Weather(handle) => {
            world_entity_save::write_weather_fields(&mut out, weather.resolve(handle))
        }
        SyncEntity::WorldLabel(handle) => write_world_label_sync(handle, world, &mut out),
        SyncEntity::Unit(_) | SyncEntity::Player(_) => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Unit and Player sync references use their own generated codecs",
        )),
    }
}

/// WorldLabel.writeSync is generated even though serialize() returns false.
/// UI labels may share a network ID, so the selected allocation is mandatory.
pub fn write_world_label_sync(
    reference: &EntityHandle,
    world: &World,
    output: &mut dyn Write,
) -> io::Result<()> {
    let label = world.world_labels.resolve(reference);
    let mut output = Writes::new(output);
    output.write_i8(label.flags)?;
    output.write_f32(label.font_size)?;
    output.write_i32(label.parent.as_ref().map_or(-1, |parent| parent.id()))?;
    type_io::write_string(&mut output, label.text.as_deref())?;
    output.write_f32(label.x)?;
    output.write_f32(label.y)?;
    output.write_f32(label.z)
}

/// WorldLabel.readSync has no revision, no @NoSync fields, and no component
/// afterSync body. Its Posc parent is resolved immediately through Groups.sync.
pub fn read_world_label_sync_fields(
    reference: &EntityHandle,
    world: &mut World,
    input: &mut dyn Read,
    now_millis: i64,
) -> io::Result<()> {
    let mut input = Reads::new(input);
    let label = world.world_labels.resolve_mut(reference);
    label_position(label).begin_sync(now_millis);
    label.flags = input.read_i8()?;
    label.font_size = input.read_f32()?;
    let parent = world.sync_entities.get_by_id(input.read_i32()?);
    let label = world.world_labels.resolve_mut(reference);
    label.parent = parent.map(Into::into);
    label.text = type_io::read_string(&mut input)?;
    label.x_last = label.x;
    label.x_target = input.read_f32()?;
    label.y_last = label.y;
    label.y_target = input.read_f32()?;
    label.z = input.read_f32()?;
    Ok(())
}

/// NetClient's WorldLabel branch, retaining the actual mapped allocation when
/// multiple labels have the same ID. Fresh labels are not pooled.
pub fn read_world_label_sync(
    id: EntityId,
    world: &mut World,
    input: &mut dyn Read,
    now_millis: i64,
    already_removed: bool,
) -> io::Result<WorldSyncRead> {
    let (reference, created) = match world.sync_entities.get_by_id(id) {
        Some(SyncEntity::WorldLabel(reference)) => (reference, false),
        Some(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "The mapped sync entity is not a WorldLabel",
            ));
        }
        None => {
            let mut label = WorldLabel::new();
            label.set_id(id);
            (world.world_labels.insert(label), true)
        }
    };
    if let Err(error) = read_world_label_sync_fields(&reference, world, input, now_millis) {
        if created {
            world.world_labels.discard_unadded(&reference);
        }
        return Err(error);
    }
    if created {
        world
            .world_labels
            .resolve_mut(&reference)
            .snap_sync(now_millis);
    }
    let added = created && !already_removed;
    if added {
        WorldLabels::add_existing(world, &reference);
    } else if created {
        world.world_labels.discard_unadded(&reference);
    }
    Ok(WorldSyncRead { created, added })
}

pub fn write_world_label_sync_manual(
    reference: &EntityHandle,
    world: &World,
    buffer: &mut [f32; WORLD_ENTITY_MANUAL_SYNC_FLOATS],
) {
    let label = world.world_labels.resolve(reference);
    *buffer = [label.x, label.y];
}

pub fn read_world_label_sync_manual(
    reference: &EntityHandle,
    world: &mut World,
    buffer: &[f32; WORLD_ENTITY_MANUAL_SYNC_FLOATS],
    now_millis: i64,
) {
    let label = world.world_labels.resolve_mut(reference);
    label_position(label).begin_sync(now_millis);
    label.x_last = label.x;
    label.x_target = buffer[0];
    label.y_last = label.y;
    label.y_target = buffer[1];
}

/// All three classes implement Syncc. Their only @SyncFields are PosComp.x/y;
/// EntityComp.isLocal is always false for these non-Player, non-Unit classes.
pub fn write_world_entity_sync(
    class: u8,
    id: EntityId,
    world: &World,
    weather: &WeatherWorld,
    output: &mut dyn Write,
) -> io::Result<()> {
    let reference = current_reference(class, id, world, weather)?;
    write_world_entity_sync_ref(&reference, world, weather, output)
}

/// Reads into an existing canonical object, including an object not yet added.
/// No field in these three components is @NoSync. Only x/y read into targets.
pub fn read_world_entity_sync_fields(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    now_millis: i64,
) -> io::Result<()> {
    let reference = current_reference(class, id, world, weather)?;
    read_world_entity_sync_ref(&reference, world, weather, registry, input, now_millis)
}

fn read_world_entity_sync_ref(
    reference: &SyncEntity,
    world: &mut World,
    weather: &mut WeatherWorld,
    registry: &ContentRegistry,
    input: &mut dyn Read,
    now_millis: i64,
) -> io::Result<()> {
    let mut input = Reads::new(input);
    match reference {
        SyncEntity::Fire(handle) => {
            read_fire(
                world.fires.resolve_mut(handle),
                &world.tiles,
                &mut input,
                now_millis,
            )?;
            Fires::register_ref(world, handle);
        }
        SyncEntity::Puddle(handle) => {
            read_puddle(
                world.puddles.resolve_mut(handle),
                &world.tiles,
                registry,
                &mut input,
                now_millis,
            )?;
            Puddle::after_sync_ref(world, handle);
        }
        SyncEntity::Weather(handle) => {
            read_weather(weather.resolve_mut(handle), registry, &mut input, now_millis)?;
        }
        SyncEntity::WorldLabel(handle) => {
            read_world_label_sync_fields(handle, world, &mut input, now_millis)?;
        }
        SyncEntity::Unit(_) | SyncEntity::Player(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unit and Player sync references use their own generated codecs",
            ));
        }
    }
    Ok(())
}

fn read_fire(
    entity: &mut Fire,
    tiles: &crate::world::Tiles,
    input: &mut Reads<impl Read>,
    now_millis: i64,
) -> io::Result<()> {
    fire_position(entity).begin_sync(now_millis);
    entity.lifetime = input.read_f32()?;
    entity.tile = tiles.getp(input.read_i32()?).map(|tile| tile.pos());
    entity.time = input.read_f32()?;
    fire_position(entity).read_targets(input)
}

fn read_puddle(
    entity: &mut Puddle,
    tiles: &crate::world::Tiles,
    registry: &ContentRegistry,
    input: &mut Reads<impl Read>,
    now_millis: i64,
) -> io::Result<()> {
    puddle_position(entity).begin_sync(now_millis);
    entity.amount = input.read_f32()?;
    entity.liquid = read_content(input, registry, ContentType::Liquid)?;
    entity.tile = tiles.getp(input.read_i32()?).map_or(-1, |tile| tile.pos());
    puddle_position(entity).read_targets(input)?;
    if entity.liquid >= 0 && entity.tile == -1 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Puddle.afterSync cannot register a null tile",
        ));
    }
    Ok(())
}

fn read_weather(
    entity: &mut WeatherState,
    registry: &ContentRegistry,
    input: &mut Reads<impl Read>,
    now_millis: i64,
) -> io::Result<()> {
    weather_position(entity).begin_sync(now_millis);
    entity.effect_timer = input.read_f32()?;
    entity.intensity = input.read_f32()?;
    entity.life = input.read_f32()?;
    entity.opacity = input.read_f32()?;
    entity.weather = read_content(input, registry, ContentType::Weather)?;
    entity.wind_vector.set(input.read_f32()?, input.read_f32()?);
    weather_position(entity).read_targets(input)
}

pub fn write_world_entity_sync_manual(
    class: u8,
    id: EntityId,
    world: &World,
    weather: &WeatherWorld,
    buffer: &mut [f32; WORLD_ENTITY_MANUAL_SYNC_FLOATS],
) -> io::Result<()> {
    *buffer = match class {
        FIRE_CLASS => {
            let entity = &world.fires.by_id[&id];
            [entity.x, entity.y]
        }
        PUDDLE_CLASS => {
            let entity = &world.puddles.by_id[&id];
            [entity.x, entity.y]
        }
        WEATHER_CLASS => {
            let entity = &weather.states[&id];
            [entity.x, entity.y]
        }
        _ => return Err(unsupported_class(class)),
    };
    Ok(())
}

/// Manual synchronization has neither SyncLocal filtering nor afterSync.
pub fn read_world_entity_sync_manual(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    buffer: &[f32; WORLD_ENTITY_MANUAL_SYNC_FLOATS],
    now_millis: i64,
) -> io::Result<()> {
    let mut position = position_sync(class, id, world, weather)?;
    position.begin_sync(now_millis);
    *position.x_last = *position.x;
    *position.x_target = buffer[0];
    *position.y_last = *position.y;
    *position.y_target = buffer[1];
    Ok(())
}

pub fn snap_world_entity_sync(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    now_millis: i64,
) -> io::Result<()> {
    position_sync(class, id, world, weather)?.snap_sync(now_millis);
    Ok(())
}

pub fn snap_world_entity_interpolation(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    now_millis: i64,
) -> io::Result<()> {
    let position = position_sync(class, id, world, weather)?;
    *position.update_spacing = 16;
    *position.last_updated = now_millis;
    *position.x_last = *position.x;
    *position.x_target = *position.x;
    *position.y_last = *position.y;
    *position.y_target = *position.y;
    Ok(())
}

/// EntityIO's unclamped linear interpolation, including extrapolation to 2x.
pub fn interpolate_world_entity(
    class: u8,
    id: EntityId,
    world: &mut World,
    weather: &mut WeatherWorld,
    now_millis: i64,
) -> io::Result<()> {
    let position = position_sync(class, id, world, weather)?;
    interpolate_position(position, now_millis);
    Ok(())
}

/// SyncComp.update runs between FireComp.update and priority-100 TimedComp.update.
pub fn interpolate_fire(entity: &mut Fire, now_millis: i64) {
    interpolate_position(fire_position(entity), now_millis);
}

/// SyncComp.update runs after PuddleComp.update.
pub fn interpolate_puddle(entity: &mut Puddle, now_millis: i64) {
    interpolate_position(puddle_position(entity), now_millis);
}

/// SyncComp.update runs before WeatherStateComp.update.
pub fn interpolate_weather(entity: &mut WeatherState, now_millis: i64) {
    interpolate_position(weather_position(entity), now_millis);
}

fn interpolate_position(position: PositionSync<'_>, now_millis: i64) {
    if *position.last_updated != 0 && *position.update_spacing != 0 {
        let elapsed = now_millis.wrapping_sub(*position.last_updated) as f32;
        let alpha = Mathf::min(elapsed / *position.update_spacing as f32, 2.0);
        *position.x = Mathf::lerp(*position.x_last, *position.x_target, alpha);
        *position.y = Mathf::lerp(*position.y_last, *position.y_target, alpha);
    } else if *position.last_updated != 0 {
        *position.x = *position.x_target;
        *position.y = *position.y_target;
    }
}

/// Borrowed fields only: their lifetime and reset remain owned by the entity.
struct PositionSync<'a> {
    last_updated: &'a mut i64,
    update_spacing: &'a mut i64,
    x: &'a mut f32,
    y: &'a mut f32,
    x_last: &'a mut f32,
    x_target: &'a mut f32,
    y_last: &'a mut f32,
    y_target: &'a mut f32,
}

impl PositionSync<'_> {
    fn begin_sync(&mut self, now_millis: i64) {
        if *self.last_updated != 0 {
            *self.update_spacing = now_millis.wrapping_sub(*self.last_updated);
        }
        *self.last_updated = now_millis;
    }
    fn read_targets(self, input: &mut Reads<impl Read>) -> io::Result<()> {
        *self.x_last = *self.x;
        *self.x_target = input.read_f32()?;
        *self.y_last = *self.y;
        *self.y_target = input.read_f32()?;
        Ok(())
    }
    fn snap_sync(self, now_millis: i64) {
        *self.update_spacing = 16;
        *self.last_updated = now_millis;
        *self.x_last = *self.x_target;
        *self.x = *self.x_target;
        *self.y_last = *self.y_target;
        *self.y = *self.y_target;
    }
}

macro_rules! position_fields {
    ($function:ident, $entity:ty) => {
        fn $function(entity: &mut $entity) -> PositionSync<'_> {
            PositionSync {
                last_updated: &mut entity.last_updated,
                update_spacing: &mut entity.update_spacing,
                x: &mut entity.x,
                y: &mut entity.y,
                x_last: &mut entity.x_last,
                x_target: &mut entity.x_target,
                y_last: &mut entity.y_last,
                y_target: &mut entity.y_target,
            }
        }
    };
}

position_fields!(fire_position, Fire);
position_fields!(puddle_position, Puddle);
position_fields!(weather_position, WeatherState);
position_fields!(label_position, WorldLabel);

fn position_sync<'a>(
    class: u8,
    id: EntityId,
    world: &'a mut World,
    weather: &'a mut WeatherWorld,
) -> io::Result<PositionSync<'a>> {
    Ok(match class {
        FIRE_CLASS => fire_position(world.fires.by_id.get_mut(&id).unwrap()),
        PUDDLE_CLASS => puddle_position(world.puddles.by_id.get_mut(&id).unwrap()),
        WEATHER_CLASS => weather_position(weather.states.get_mut(&id).unwrap()),
        _ => return Err(unsupported_class(class)),
    })
}

fn read_content<R: Read>(
    input: &mut Reads<R>,
    registry: &ContentRegistry,
    kind: ContentType,
) -> io::Result<ContentId> {
    let id = input.read_i16()?;
    // ContentLoader.getByID without SaveVersion's temporary mapper.
    Ok(if id >= 0 && (id as usize) < registry.count(kind) {
        id
    } else {
        -1
    })
}

fn unsupported_class(class: u8) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("Not a Fire/Puddle/WeatherState sync class: {class}"),
    )
}
