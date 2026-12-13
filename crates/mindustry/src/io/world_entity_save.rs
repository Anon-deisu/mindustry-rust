// Source: core/src/mindustry/io/SaveVersion.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: annotations/src/main/resources/revisions/{FireComp,PuddleComp,WeatherStateComp}
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
// Source: annotations/src/main/resources/revisions/LaunchPayloadComp/0.json
// Source: annotations/src/main/resources/revisions/WorldLabelComp/{0,1}.json
use super::{data::{Reads, Writes}, world_entity_sync::WORLD_LABEL_CLASS};
use crate::{
    ContentId, EntityId,
    core::World,
    ctype::ContentType,
    entities::{
        Decals, Fires, Puddles, WeatherWorld, WorldLabels,
        all_group::AllEntity,
        comp::{
            decal_comp::Decal, fire_comp::Fire, launch_core_comp::LaunchCore,
            puddle_comp::Puddle, weather_comp::WeatherState, world_label_comp::WorldLabel,
        },
        entity_group,
        entity_pool::EntityHandle,
        launch_cores::LaunchCores,
    },
    world::blocks::campaign::LaunchPayload,
};
use std::io::{self, Read, Write};

pub(super) const DECAL_CLASS: u8 = 8;
pub const FIRE_CLASS: u8 = 10;
pub(super) const LAUNCH_CORE_CLASS: u8 = 11;
pub const PUDDLE_CLASS: u8 = 13;
pub const WEATHER_CLASS: u8 = 14;
pub const LAUNCH_PAYLOAD_CLASS: u8 = 15;
pub const POS_TEAM_CLASS: u8 = 28;

/// SaveVersion's pending add retains Fire/Puddle handles: afterRead has already
/// registered their original bodies in the canonical owner and tile index.
/// Other classes stay by value until add; no second entity store is created.
pub enum DecodedWorldEntity {
    Decal(Decal),
    Fire(EntityHandle),
    LaunchCore(LaunchCore),
    Puddle(EntityHandle),
    Weather(WeatherState),
    LaunchPayload(LaunchPayload),
    WorldLabel(WorldLabel),
    /// PosTeam has EntityComp's empty read/write body and joins Groups.all.
    PosTeam(EntityHandle),
}

impl DecodedWorldEntity {
    pub fn id(&self) -> EntityId {
        match self {
            Self::Decal(entity) => entity.id,
            Self::Fire(reference) | Self::Puddle(reference) => reference.id(),
            Self::LaunchCore(entity) => entity.id,
            Self::Weather(entity) => entity.id,
            Self::LaunchPayload(entity) => entity.id,
            Self::WorldLabel(entity) => entity.id,
            Self::PosTeam(reference) => reference.id(),
        }
    }

    pub fn set_id(&mut self, id: EntityId, world: &mut World) {
        match self {
            Self::Decal(entity) => {
                entity.id = id;
                entity.identity.set_id(id);
            }
            Self::Fire(reference) => world.fires.resolve_mut(reference).set_id(id),
            Self::LaunchCore(entity) => entity.set_id(id),
            Self::Puddle(reference) => world.puddles.resolve_mut(reference).set_id(id),
            Self::Weather(entity) => entity.set_id(id),
            Self::LaunchPayload(entity) => entity.set_id(id),
            Self::PosTeam(reference) => reference.set_id(id),
            Self::WorldLabel(entity) => entity.set_id(id),
        }
    }

    pub fn install(self, world: &mut World, weather: &mut WeatherWorld) {
        match self {
            Self::Decal(entity) => Decals::add(world, entity),
            Self::Fire(reference) => Fires::add_retained(world, &reference),
            Self::LaunchCore(entity) => {
                LaunchCores::add(world, entity);
            }
            Self::Puddle(reference) => Puddles::add_retained(world, &reference),
            Self::Weather(entity) => weather.add(world, entity),
            Self::LaunchPayload(entity) => world.add_launch_payload(entity),
            Self::WorldLabel(entity) => {
                WorldLabels::add(world, entity);
            }
            Self::PosTeam(reference) => {
                world.all_entities.add(AllEntity::PosTeam(reference));
            }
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
            AllEntity::PosTeam(reference) => Some((POS_TEAM_CLASS, reference)),
            // These definitions explicitly set serialize=false.
            AllEntity::Decal(_) | AllEntity::WorldLabel(_) | AllEntity::LaunchCore(_) => None,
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
            let entity = world.fires.resolve(reference);
            output.write_i16(1)?;
            output.write_f32(entity.lifetime)?;
            // TypeIO.writeTile(null) writes Point2.pack(-1, -1), i.e. -1.
            output.write_i32(entity.tile.unwrap_or(-1))?;
            output.write_f32(entity.time)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        PUDDLE_CLASS => {
            let entity = world.puddles.resolve(reference);
            output.write_i16(1)?;
            output.write_f32(entity.amount)?;
            output.write_i16(entity.liquid.as_ref().map_or(-1, |liquid| liquid.id()))?;
            output.write_i32(entity.tile)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        WEATHER_CLASS => {
            let entity = world.weather_entities.resolve(reference);
            output.write_i16(2)?;
            output.write_f32(entity.effect_timer)?;
            output.write_f32(entity.intensity)?;
            output.write_f32(entity.life)?;
            output.write_f32(entity.opacity)?;
            output.write_i16(entity.weather.as_ref().map_or(-1, |weather| weather.id()))?;
            output.write_f32(entity.wind_vector.x)?;
            output.write_f32(entity.wind_vector.y)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        LAUNCH_PAYLOAD_CLASS => {
            let entity = world.launch_payload_ref(reference);
            output.write_i16(0)?;
            output.write_f32(entity.lifetime)?;
            output.write_i32(entity.stacks.len() as i32)?;
            for stack in &entity.stacks {
                super::type_io::write_items(output, &stack, |item| world.items.resolve(item).id())?;
            }
            output.write_u8(entity.team)?;
            output.write_f32(entity.time)?;
            output.write_f32(entity.x)?;
            output.write_f32(entity.y)
        }
        POS_TEAM_CLASS => Ok(()),
        _ => Err(unsupported_class(class)),
    }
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
        POS_TEAM_CLASS => {
            // PosTeamDef has genio=false. EntityComp.read is empty; EntityComp
            // still contributes the allocation ID and Groups.all membership.
            let mut reference = EntityHandle::new(entity_group::next_id());
            if let Some(id) = id {
                entity_group::check_next_id(id);
                reference.set_id(id);
            }
            Ok(DecodedWorldEntity::PosTeam(reference))
        }
        // EntityProcess only generates revisioned IO for Syncc or serializing
        // definitions. These two providers inherit the empty EntityComp.read.
        DECAL_CLASS | LAUNCH_CORE_CLASS => {
            let mut entity = if class == DECAL_CLASS {
                DecodedWorldEntity::Decal(Decal::new())
            } else {
                DecodedWorldEntity::LaunchCore(LaunchCore::create())
            };
            if let Some(id) = id {
                entity_group::check_next_id(id);
                entity.set_id(id, world);
            }
            Ok(entity)
        }
        WORLD_LABEL_CLASS => {
            let mut label = WorldLabel::new();
            if let Some(id) = id {
                entity_group::check_next_id(id);
                label.set_id(id);
            }
            let revision = input.read_i16()?;
            if !matches!(revision, 0 | 1) {
                return Err(unknown_revision(class, revision));
            }
            label.flags = input.read_i8()?;
            label.font_size = input.read_f32()?;
            if revision == 1 {
                label.parent = world.sync_entities.get_by_id(input.read_i32()?).map(Into::into);
            }
            label.text = super::type_io::read_string(input)?;
            label.x = input.read_f32()?;
            label.y = input.read_f32()?;
            label.z = input.read_f32()?;
            Ok(DecodedWorldEntity::WorldLabel(label))
        }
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
            let tile = input.read_i32()?;
            entity.tile = world.tile_at(tile).map(|tile| tile.pos());
            entity.time = input.read_f32()?;
            entity.x = input.read_f32()?;
            entity.y = input.read_f32()?;
            // EntityComp.read invokes afterRead before SaveVersion checks duplicate IDs.
            let reference = world.fires.retain_unadded(entity);
            Fires::register_ref(world, &reference);
            Ok(DecodedWorldEntity::Fire(reference))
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
            let liquid = read_content(input, ContentType::Liquid, mapper)?;
            entity.liquid = (liquid >= 0).then(|| world.liquids.current_ref(liquid));
            entity.tile = input.read_i32()?;
            entity.x = input.read_f32()?;
            entity.y = input.read_f32()?;
            let reference = world.puddles.retain_unadded(entity);
            Puddles::register_ref(world, &reference);
            Ok(DecodedWorldEntity::Puddle(reference))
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
            entity.weather = weather.current_reference(read_content(input, ContentType::Weather, mapper)?);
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
                let item = mapper(ContentType::Item, saved_item).map(|id| world.items.current_ref(id));
                stacks.push(crate::type_::ItemStackRef::new(item, input.read_i32()?,
                    &world.processors.registry.item_builtin_reference(crate::content::Items::COPPER)));
            }
            Ok(DecodedWorldEntity::LaunchPayload(LaunchPayload {
                id,
                identity: EntityHandle::new(id),
                added: false,
                lifetime,
                stacks: crate::type_::ItemStackSeqRef::from_stacks(stacks),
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
