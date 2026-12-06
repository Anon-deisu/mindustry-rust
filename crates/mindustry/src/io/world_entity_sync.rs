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
    world_entity_save::{FIRE_CLASS, PUDDLE_CLASS, WEATHER_CLASS},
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

/// Resolve an ID-keyed Fire/Puddle/Weather store by its actual Groups.sync
/// reference, not merely an entity with the same ID. WorldLabels are instead
/// keyed directly by allocation handle and use their handle-only entry points.
/// The returned ID is the canonical store key; an entity's current network ID
/// can differ after Entityc.id(int), which does not rename group lookup keys.
pub fn resolve_world_sync_entity(
    reference: &SyncEntity,
    world: &World,
    weather: &WeatherWorld,
) -> io::Result<(u8, EntityId)> {
    let found = match reference {
        SyncEntity::Fire(identity) => world
            .fires
            .by_id
            .iter()
            .find(|(_, entity)| entity.identity.ptr_eq(identity))
            .map(|(&key, _)| (FIRE_CLASS, key)),
        SyncEntity::Puddle(identity) => world
            .puddles
            .by_id
            .iter()
            .find(|(_, entity)| entity.identity.ptr_eq(identity))
            .map(|(&key, _)| (PUDDLE_CLASS, key)),
        SyncEntity::Weather(identity) => Some((WEATHER_CLASS, world.weather_entities.resolve(identity).id)),
        SyncEntity::WorldLabel(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "WorldLabel sync uses its allocation handle, not an ID-keyed store",
            ));
        }
        SyncEntity::Unit(_) | SyncEntity::Player(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Unit and Player sync references use their own generated codecs",
            ));
        }
    };
    found.ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            "Groups.sync reference has no matching canonical world entity",
        )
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
    let reference = world.sync_entities.get_by_id(id);
    if let Some(SyncEntity::Weather(reference)) = &reference {
        return read_weather_sync(Some(reference.clone()), id, world, weather, input, now_millis, already_removed);
    }
    if reference.is_none() && class == WEATHER_CLASS {
        return read_weather_sync(None, id, world, weather, input, now_millis, already_removed);
    }
    if matches!(&reference, Some(SyncEntity::WorldLabel(_)))
        || (reference.is_none() && class == WORLD_LABEL_CLASS)
    {
        return read_world_label_sync(id, world, input, now_millis, already_removed);
    }
    let created = reference.is_none();
    let (class, key) = if let Some(reference) = reference {
        resolve_world_sync_entity(&reference, world, weather)?
    } else {
        // EntityMapping registers fresh constructors, not pooled create().
        // NetClient sets the ID without EntityGroup.checkNextId.
        match class {
            FIRE_CLASS => {
                let mut entity = Fire::new(&mut world.rng);
                entity.set_id(id);
                world.fires.by_id.insert(id, entity);
            }
            PUDDLE_CLASS => {
                let mut entity = Puddle::new(
                    entity_group::next_id(),
                    -1,
                    None,
                    0.0,
                    0.0,
                    0.0,
                    world.time,
                    &mut world.rng,
                );
                entity.set_id(id);
                world.puddles.by_id.insert(id, entity);
            }
            _ => return Err(unsupported_class(class)),
        }
        (class, id)
    };
    if let Err(error) =
        read_world_entity_sync_fields(class, key, world, weather, registry, input, now_millis)
    {
        if created {
            discard_unadded_entity(class, key, world, weather);
        }
        return Err(error);
    }
    if created {
        snap_world_entity_sync(class, key, world, weather, now_millis)?;
    }
    let added = created && !already_removed;
    if added {
        match class {
            FIRE_CLASS => Fires::add_existing(world, key),
            PUDDLE_CLASS => Puddles::add_existing(world, key),
            _ => unreachable!(),
        }
    } else if created {
        // afterSync can retain an unadded Fire/Puddle through its tile. Such
        // objects stay canonical but never enter Groups.sync. Weather has no
        // afterSync registration, so the unused fresh object is released.
        let retained = match class {
            FIRE_CLASS => world.fires.by_id[&key].tile.is_some(),
            PUDDLE_CLASS => world.puddles.by_id[&key].liquid.is_some(),
            _ => unreachable!(),
        };
        if !retained {
            discard_unadded_entity(class, key, world, weather);
        }
    }
    Ok(WorldSyncRead { created, added })
}

fn discard_unadded_entity(class: u8, key: EntityId, world: &mut World, weather: &mut WeatherWorld) {
    // These fresh objects were never added, removed, or returned to a pool.
    match class {
        FIRE_CLASS => {
            world.fires.by_id.remove(&key);
        }
        PUDDLE_CLASS => {
            world.puddles.by_id.remove(&key);
        }
        _ => unreachable!(),
    }
}

/// Snapshot enumeration passes the strong Groups.sync reference so another
/// allocation with the same network ID cannot replace the selected object.
pub fn write_world_entity_sync_ref(
    reference: &SyncEntity,
    world: &World,
    weather: &WeatherWorld,
    output: &mut dyn Write,
) -> io::Result<()> {
    if let SyncEntity::WorldLabel(reference) = reference {
        return write_world_label_sync(reference, world, output);
    }
    if let SyncEntity::Weather(reference) = reference {
        return write_weather_sync(reference, world, output);
    }
    let (class, key) = resolve_world_sync_entity(reference, world, weather)?;
    write_world_entity_sync(class, key, world, weather, output)
}

/// WeatherState's canonical body is keyed by its original allocation, not its
/// mutable network ID. The enclosing NetClient ID lookup happens once here.
pub fn read_weather_sync(
    reference: Option<EntityHandle>,
    id: EntityId,
    world: &mut World,
    weather: &WeatherWorld,
    input: &mut dyn Read,
    now_millis: i64,
    already_removed: bool,
) -> io::Result<WorldSyncRead> {
    let (reference, created) = match reference {
        Some(reference) => (reference, false),
        None => {
            let mut state = WeatherState::new(&mut world.rng);
            state.set_id(id);
            (world.weather_entities.insert(state), true)
        }
    };
    if let Err(error) = read_weather_sync_fields(&reference, world, weather, input, now_millis) {
        if created { world.weather_entities.discard_unadded(&reference); }
        return Err(error);
    }
    if created {
        let state = world.weather_entities.resolve_mut(&reference);
        let position = weather_position(state);
        *position.update_spacing = 16;
        *position.last_updated = now_millis;
        *position.x_last = *position.x_target;
        *position.x = *position.x_target;
        *position.y_last = *position.y_target;
        *position.y = *position.y_target;
    }
    let added = created && !already_removed;
    if added {
        crate::entities::weather_entities::WeatherEntities::add_existing(world, &reference);
    } else if created {
        world.weather_entities.discard_unadded(&reference);
    }
    Ok(WorldSyncRead { created, added })
}

pub fn read_weather_sync_fields(
    reference: &EntityHandle,
    world: &mut World,
    weather: &WeatherWorld,
    input: &mut dyn Read,
    now_millis: i64,
) -> io::Result<()> {
    let mut input = Reads::new(input);
    let state = world.weather_entities.resolve_mut(reference);
    weather_position(state).begin_sync(now_millis);
    state.effect_timer = input.read_f32()?;
    state.intensity = input.read_f32()?;
    state.life = input.read_f32()?;
    state.opacity = input.read_f32()?;
    state.weather = weather.current_reference(input.read_i16()?);
    state.wind_vector.set(input.read_f32()?, input.read_f32()?);
    state.x_last = state.x;
    state.x_target = input.read_f32()?;
    state.y_last = state.y;
    state.y_target = input.read_f32()?;
    Ok(())
}

pub fn write_weather_sync(reference: &EntityHandle, world: &World, output: &mut dyn Write) -> io::Result<()> {
    let state = world.weather_entities.resolve(reference);
    let mut output = Writes::new(output);
    output.write_f32(state.effect_timer)?;
    output.write_f32(state.intensity)?;
    output.write_f32(state.life)?;
    output.write_f32(state.opacity)?;
    output.write_i16(state.weather.as_ref().map_or(-1, |weather| weather.id()))?;
    output.write_f32(state.wind_vector.x)?;
    output.write_f32(state.wind_vector.y)?;
    output.write_f32(state.x)?;
    output.write_f32(state.y)
}

/// Explicit ID-taking public codecs perform the original Groups.sync lookup.
/// Reference-taking snapshot dispatch above never takes this numeric route.
fn weather_sync_reference(world: &World, id: EntityId) -> EntityHandle {
    world.sync_entities.get_by_id(id).and_then(|entity| match entity {
        SyncEntity::Weather(reference) => Some(reference),
        _ => None,
    }).unwrap()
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
    if class == WEATHER_CLASS {
        return write_weather_sync(&weather_sync_reference(world, id), world, output);
    }
    let mut output = Writes::new(output);
    match class {
        FIRE_CLASS => {
            let entity = &world.fires.by_id[&id];
            output.write_f32(entity.lifetime)?;
            output.write_i32(entity.tile.unwrap_or(-1))?;
            output.write_f32(entity.time)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        PUDDLE_CLASS => {
            let entity = &world.puddles.by_id[&id];
            output.write_f32(entity.amount)?;
            output.write_i16(entity.liquid.as_ref().map_or(-1, |liquid| liquid.id()))?;
            output.write_i32(entity.tile)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        _ => Err(unsupported_class(class)),
    }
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
    if class == WEATHER_CLASS {
        let reference = weather_sync_reference(world, id);
        return read_weather_sync_fields(&reference, world, weather, input, now_millis);
    }
    position_sync(class, id, world, weather)?.begin_sync(now_millis);
    let mut input = Reads::new(input);
    match class {
        FIRE_CLASS => {
            world.fires.by_id.get_mut(&id).unwrap().lifetime = input.read_f32()?;
            let tile = input.read_i32()?;
            let tile = world.tile_at(tile).map(|tile| tile.pos());
            let entity = world.fires.by_id.get_mut(&id).unwrap();
            entity.tile = tile;
            entity.time = input.read_f32()?;
        }
        PUDDLE_CLASS => {
            let entity = world.puddles.by_id.get_mut(&id).unwrap();
            entity.amount = input.read_f32()?;
            let liquid = read_content(&mut input, registry, ContentType::Liquid)?;
            entity.liquid = (liquid >= 0).then(|| registry.liquid_reference(liquid));
            let tile = input.read_i32()?;
            let tile = world.tile_at(tile).map_or(-1, |tile| tile.pos());
            world.puddles.by_id.get_mut(&id).unwrap().tile = tile;
        }
        _ => return Err(unsupported_class(class)),
    }
    let position = position_sync(class, id, world, weather)?;
    *position.x_last = *position.x;
    *position.x_target = input.read_f32()?;
    *position.y_last = *position.y;
    *position.y_target = input.read_f32()?;
    after_world_entity_sync(class, id, world)
}

/// Generated readSync calls this even before the first generated add().
pub fn after_world_entity_sync(class: u8, id: EntityId, world: &mut World) -> io::Result<()> {
    match class {
        FIRE_CLASS => Fires::register(world, id),
        PUDDLE_CLASS => {
            let entity = &world.puddles.by_id[&id];
            if entity.liquid.is_some() && world.tile_at(entity.tile).is_none() {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Puddle.afterSync cannot register a null tile",
                ));
            }
            Puddle::after_sync(world, id);
        }
        WEATHER_CLASS => {}
        _ => return Err(unsupported_class(class)),
    }
    Ok(())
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
            let reference = weather_sync_reference(world, id);
            let entity = world.weather_entities.resolve(&reference);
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
    let position = position_sync(class, id, world, weather)?;
    *position.update_spacing = 16;
    *position.last_updated = now_millis;
    *position.x_last = *position.x_target;
    *position.x = *position.x_target;
    *position.y_last = *position.y_target;
    *position.y = *position.y_target;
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
        WEATHER_CLASS => {
            let reference = weather_sync_reference(world, id);
            weather_position(world.weather_entities.resolve_mut(&reference))
        }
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
