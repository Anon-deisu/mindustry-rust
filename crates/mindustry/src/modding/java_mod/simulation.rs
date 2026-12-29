// Source: core/src/mindustry/game/{Team,EventType}.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
use super::JavaModProvider;
use crate::{
    arc::graphics::Color,
    core::{World, simulation_events::SimulationEventContext},
    entities::Unit,
    game::{Team, event_type::*},
    io::type_io::Object,
    type_::UnitType,
    world::{Block, Building, Tile},
};
use mindustry_jvm_host::{
    BlockRef, BuildingRef, ConfigValue, HostAction, PendingEvent, SimulationEvent, TeamRef,
    TileRef, UnitRef,
};
use std::{any::Any, io};

pub(super) fn team_ref(team: &Team) -> TeamRef {
    let channels = |color: Color| [color.r, color.g, color.b, color.a];
    let [a, b, c] = team.palette.map(channels);
    TeamRef {
        id: team.id.into(),
        name: team.name.clone(),
        emoji: team.emoji().clone(),
        colors: [channels(team.color), a, b, c],
        ignore_unit_cap: team.ignore_unit_cap,
        has_palette: team.has_palette,
    }
}

pub(crate) fn unit_ref(unit: &Unit, definition: &UnitType) -> UnitRef {
    UnitRef {
        identity: unit.object_id,
        id: unit.id,
        class_id: match unit.generated_class {
            Some(id) => Ok(id),
            None => crate::io::entity_save::unit_class(definition).map_err(|e| e.to_string()),
        },
        type_id: unit.type_id,
        type_name: definition.name.clone(),
        type_health: definition.health,
        type_speed: definition.speed,
        flying: definition.flying,
        team: unit.team.into(),
        x: unit.x,
        y: unit.y,
        rotation: unit.rotation,
        elevation: unit.elevation,
        hit_size: unit.hit_size,
        health: unit.health_comp.health,
        max_health: unit.health_comp.max_health,
        armor: unit.shield_comp.armor,
        shield: unit.shield_comp.shield,
        ammo: unit.ammo,
        dead: unit.health_comp.dead,
        added: unit.added,
        spawned_by_core: unit.spawned_by_core,
        shooting: unit.is_shooting,
    }
}

fn block_ref(block: &Block) -> BlockRef {
    BlockRef {
        id: block.id,
        name: block.name.clone(),
        size: block.size,
        health: block.health,
        offset: block.offset,
    }
}

pub(crate) fn tile_ref(world: &World, tile: &Tile) -> TileRef {
    let block = world.resolve_block(&tile.block);
    TileRef {
        identity: tile.object_id(),
        x: tile.x,
        y: tile.y,
        index: tile.array(world.width()) as i32,
        data: tile.data,
        floor_data: tile.floor_data,
        overlay_data: tile.overlay_data,
        extra_data: tile.extra_data,
        floor_id: tile.floor.id(),
        overlay_id: tile.overlay.id(),
        world_x: tile.worldx(),
        world_y: tile.worldy(),
        draw_x: tile.drawx(block),
        draw_y: tile.drawy(block),
        block: block_ref(block),
        build_identity: tile.build.as_ref().map(|build| build.object_id()),
    }
}

pub(crate) fn building_ref(world: &World, build: &Building) -> BuildingRef {
    BuildingRef {
        identity: build.object_id,
        id: build.id,
        team: build.team.into(),
        rotation: build.rotation,
        pos: build.pos(),
        x: build.x,
        y: build.y,
        health: build.health,
        max_health: build.max_health,
        efficiency: build.efficiency,
        dead: build.dead,
        enabled: build.enabled,
        added: build.added,
        block: block_ref(world.resolve_block(&build.block)),
        tile: build
            .tile_ref_opt()
            .map(|tile| tile_ref(world, world.resolve_tile(tile))),
    }
}

fn event_unit(
    context: &SimulationEventContext<'_>,
    reference: &crate::entities::UnitRef,
) -> UnitRef {
    let unit = context.unit(reference);
    unit_ref(unit, context.units.unit_type(unit.type_id))
}

fn config(context: &SimulationEventContext<'_>, value: &Object) -> io::Result<ConfigValue> {
    use ConfigValue as Value;
    Ok(match value {
        Object::Null => Value::Null,
        Object::Integer(n) => Value::Integer(*n),
        Object::Long(n) => Value::Long(*n),
        Object::Float(n) => Value::Float(*n),
        Object::Double(n) => Value::Double(*n),
        Object::Boolean(b) => Value::Boolean(*b),
        Object::Character(ch) => Value::Character(*ch),
        Object::String(text) => Value::Text(text.encode_utf16().collect()),
        Object::StringUtf16(data) => Value::Text(data.clone()),
        Object::Content(kind, id) => Value::Content(*kind as i32, *id),
        Object::UnitCommand(id) => {
            Value::Content(crate::ctype::ContentType::UnitCommand as i32, *id as i16)
        }
        Object::Block(reference) => Value::Block(block_ref(context.world.resolve_block(reference))),
        Object::Building(reference) => Value::Building(Box::new(building_ref(
            context.world,
            context.building(reference),
        ))),
        Object::Unit(reference) => Value::Unit(Box::new(event_unit(context, reference))),
        Object::Team(team) => Value::Team((*team).into()),
        Object::Bytes(bytes) => Value::Bytes(bytes.clone()),
        Object::Ints(values) => Value::Integers(values.clone()),
        Object::Booleans(values) => Value::Booleans(values.iter().map(|v| u8::from(*v)).collect()),
        Object::Point2(point) => Value::Point(point.x, point.y),
        Object::Point2Array(values) => Value::Array(
            "arc.math.geom.Point2",
            values
                .iter()
                .map(|point| Value::Point(point.x, point.y))
                .collect(),
        ),
        Object::Vec2(vector) => Value::Vector(vector.x, vector.y),
        Object::Vec2Array(values) => Value::Array(
            "arc.math.geom.Vec2",
            values
                .iter()
                .map(|vector| Value::Vector(vector.x, vector.y))
                .collect(),
        ),
        Object::Objects(values) => Value::Array(
            "java.lang.Object",
            values
                .iter()
                .map(|item| config(context, item))
                .collect::<io::Result<_>>()?,
        ),
        Object::BuildingBox(_) | Object::UnitBox(_) => {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Unresolved TypeIO box in BlockBuildEndEvent",
            ));
        }
        Object::BlockTechNode(_)
        | Object::TechNode(_, _)
        | Object::LAccess(_)
        | Object::IntSeq(_) => {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("Java build configuration {value:?}"),
            ));
        }
    })
}

impl JavaModProvider {
    pub(crate) fn prepare_simulation(
        &self,
        context: &SimulationEventContext<'_>,
        event: &dyn Any,
    ) -> io::Result<Option<PendingEvent>> {
        let host = &self.0.host;
        if event.is::<WaveEvent>() {
            return host.prepare_simulation("WaveEvent", || Ok(SimulationEvent::Marker));
        }
        if event.is::<WorldLoadBeginEvent>() {
            return host.prepare_simulation("WorldLoadBeginEvent", || Ok(SimulationEvent::Marker));
        }
        if event.is::<WorldLoadEndEvent>() {
            return host.prepare_simulation("WorldLoadEndEvent", || Ok(SimulationEvent::Marker));
        }
        if let Some(event) = event.downcast_ref::<GameOverEvent>() {
            return host.prepare_simulation("GameOverEvent", || {
                Ok(SimulationEvent::GameOver(event.winner.into()))
            });
        }
        if let Some(event) = event.downcast_ref::<UnitCreateEvent>() {
            return host.prepare_simulation("UnitCreateEvent", || {
                Ok(SimulationEvent::Create {
                    unit: event_unit(context, &event.unit),
                    spawner: event
                        .spawner
                        .as_ref()
                        .map(|build| building_ref(context.world, context.building(build))),
                    owner: event
                        .spawner_unit
                        .as_ref()
                        .map(|unit| event_unit(context, unit)),
                })
            });
        }
        if let Some(event) = event.downcast_ref::<BlockBuildEndEvent>() {
            return host.prepare_simulation("BlockBuildEndEvent", || {
                let tile = context.world.resolve_tile(&event.tile);
                Ok(SimulationEvent::Built {
                    tile: tile_ref(context.world, tile),
                    building: tile
                        .build
                        .as_ref()
                        .map(|build| building_ref(context.world, context.building(build))),
                    unit: event.unit.as_ref().map(|unit| event_unit(context, unit)),
                    team: event.team.into(),
                    breaking: event.breaking,
                    config: config(context, &event.config)?,
                })
            });
        }
        macro_rules! unit_event {
            ($($kind:ident),+) => { $(
                if let Some(event) = event.downcast_ref::<$kind>() {
                    return host.prepare_simulation(stringify!($kind), || {
                        Ok(SimulationEvent::Unit(event_unit(context, &event.unit)))
                    });
                }
            )+ };
        }
        unit_event!(
            UnitDestroyEvent,
            UnitSpawnEvent,
            UnitDrownEvent,
            UnitUnloadEvent
        );
        Ok(None)
    }

    pub(crate) fn fire_simulation(
        &self,
        event: &PendingEvent,
        before_native: bool,
    ) -> Result<Vec<HostAction>, String> {
        let actions = self
            .0
            .host
            .fire_simulation(event, before_native)
            .map_err(|e| e.to_string())?;
        self.remember(&actions);
        Ok(actions)
    }
}
