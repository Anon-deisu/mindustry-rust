// Source: core/src/mindustry/entities/{GroupDefs,EntityGroup}.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: Arc/arc-core/src/arc/struct/Seq.java
mod entities;
use super::{EventObject, GameHost, HostError, HostHandle, HostReference, HostValue, number_arg};
use crate::{
    arc::math::geom::Rect,
    entities::{
        all_group::AllEntity, draw_group::DrawEntity, entity_group, sync_group::SyncEntity,
    },
};

pub(super) fn group(name: &str) -> Result<HostValue, HostError> {
    match name {
        "unit" | "player" | "build" | "bullet" | "effect" | "weather" | "sync" | "draw" | "all"
        | "powerGraph" => Ok(GameHost::handle(
            "mindustry.entities.EntityGroup",
            format!("group:{name}"),
        )),
        _ => Err(HostError::new(format!("Unknown Groups field '{name}'"))),
    }
}

pub(super) fn static_method(name: &str, args: &[HostValue]) -> Result<HostValue, HostError> {
    match (name, args) {
        ("nextId", []) => Ok(HostValue::Number(entity_group::next_id().into())),
        ("checkNextId", [HostValue::Number(id)]) => {
            entity_group::check_next_id(*id as i32);
            Ok(HostValue::Undefined)
        }
        _ => Err(HostError::new(format!(
            "No matching EntityGroup method '{name}'"
        ))),
    }
}

fn sync(entity: SyncEntity) -> HostValue {
    match entity {
        SyncEntity::Unit(reference) => GameHost::unit_value(&reference),
        SyncEntity::Player(reference) => GameHost::player_value(&reference),
        SyncEntity::Fire(reference) => draw(DrawEntity::Fire(reference)),
        SyncEntity::Puddle(reference) => draw(DrawEntity::Puddle(reference)),
        SyncEntity::Weather(reference) => draw(DrawEntity::Weather(reference)),
        SyncEntity::WorldLabel(reference) => draw(DrawEntity::WorldLabel(reference)),
    }
}

fn all(entity: AllEntity) -> HostValue {
    draw(match entity {
        AllEntity::Fire(reference) => DrawEntity::Fire(reference),
        AllEntity::Puddle(reference) => DrawEntity::Puddle(reference),
        AllEntity::Weather(reference) => DrawEntity::Weather(reference),
        AllEntity::WorldLabel(reference) => DrawEntity::WorldLabel(reference),
        AllEntity::Decal(reference) => DrawEntity::Decal(reference),
        AllEntity::LaunchCore(reference) => DrawEntity::LaunchCore(reference),
        AllEntity::LaunchPayload(reference) => DrawEntity::LaunchPayload(reference),
    })
}

fn draw(entity: DrawEntity) -> HostValue {
    let (kind, key) = match &entity {
        DrawEntity::Player(reference) => return GameHost::player_value(reference),
        DrawEntity::Unit(reference) => return GameHost::unit_value(reference),
        DrawEntity::Bullet(reference) => return EventObject::bullet(reference),
        DrawEntity::Effect(reference) => ("EffectState", reference.allocation_id()),
        DrawEntity::Fire(reference) => ("Fire", reference.allocation_id()),
        DrawEntity::Puddle(reference) => ("Puddle", reference.allocation_id()),
        DrawEntity::Weather(reference) => ("WeatherState", reference.allocation_id()),
        DrawEntity::WorldLabel(reference) => ("WorldLabel", reference.allocation_id()),
        DrawEntity::Decal(reference) => ("Decal", reference.allocation_id()),
        DrawEntity::LaunchCore(reference) => ("LaunchCore", reference.as_ptr() as usize),
        DrawEntity::LaunchPayload(reference) => ("LaunchPayload", reference.allocation_id()),
    };
    HostHandle::new(
        format!("mindustry.gen.{kind}"),
        format!("entity:{kind}:{key}"),
    )
    .retaining(HostReference::Entity(entity))
}

// EntityGroup.each shares the group's update cursor. Begin/Next retain no
// borrow across a JS callback, and swap-removing a member adjusts that cursor.
// Seq.get and Iterator use independent indices rather than moving it.
enum Read {
    Size,
    Begin,
    Next,
    Current,
    RawSlot(i32),
    Items,
    Index(i32),
    First,
    Last,
    Array,
}

impl GameHost<'_> {
    fn group_read(&self, group: &str, op: Read) -> Result<HostValue, HostError> {
        let logic = &self.logic;
        let world = &logic.world;
        macro_rules! read {
            ($members:expr, $index:ident, $value:expr) => {{
                let entries = &$members;
                let to_value = $value;
                match op {
                    Read::Size => HostValue::Number(entries.size() as f64),
                    Read::Begin => {
                        entries.begin_update();
                        HostValue::Undefined
                    }
                    Read::Next => entries.next_update().map_or(HostValue::Null, to_value),
                    Read::Current | Read::RawSlot(_) => {
                        let cursor = entries.group_cursor();
                        let i = match op {
                            Read::RawSlot(i) => i,
                            _ => cursor.index,
                        };
                        if i < 0 || i as usize >= cursor.capacity {
                            return Err(HostError::new(format!(
                                "Index {i} out of bounds for length {}", cursor.capacity
                            )));
                        }
                        if (i as usize) < entries.size() {
                            to_value(entries.$index(i as usize))
                        } else {
                            HostValue::Null
                        }
                    }
                    Read::Index(i) => {
                        if i < 0 || i as usize >= entries.size() {
                            return Err(HostError::new(format!(
                                "index can't be >= size: {i} >= {}",
                                entries.size()
                            )));
                        }
                        to_value(entries.$index(i as usize))
                    }
                    Read::First | Read::Last => {
                        if entries.is_empty() {
                            return Err(HostError::new("Array is empty."));
                        }
                        let index = if matches!(op, Read::First) {
                            0
                        } else {
                            entries.size() - 1
                        };
                        to_value(entries.$index(index))
                    }
                    Read::Array | Read::Items => {
                        let mut values: Vec<_> = (0..entries.size())
                            .map(|i| to_value(entries.$index(i)))
                            .collect();
                        if matches!(op, Read::Items) {
                            values.resize(entries.group_cursor().capacity, HostValue::Null);
                        }
                        HostValue::Array(values)
                    }
                }
            }};
        }
        Ok(match group {
            "unit" => read!(logic.units.unit_group, index, |unit| Self::unit_value(
                &unit
            )),
            "player" => read!(logic.players.player_group, handle_at, |player| {
                Self::player_value(&player)
            }),
            "bullet" => read!(
                logic.combat.group,
                index,
                |bullet: crate::entities::combat_world::BulletGroupRef| EventObject::bullet(
                    &bullet.0
                )
            ),
            "effect" => read!(
                logic.effects.group,
                index,
                |effect: crate::entities::effect::EffectGroupRef| draw(DrawEntity::Effect(
                    effect.0
                ))
            ),
            "build" => read!(world.building_group, index, |id| Self::building_value(
                &world.buildings[&id].reference
            )),
            "weather" => read!(
                logic.weather.group,
                index,
                |weather: crate::entities::weather_world::WeatherGroupRef| {
                    draw(DrawEntity::Weather(weather.0))
                }
            ),
            "all" => read!(world.all_entities, index, all),
            "sync" => read!(world.sync_entities, index, sync),
            "draw" => read!(world.draw_entities, index, draw),
            "powerGraph" => read!(world.logistics.power_graph_group, index, |graph_id| {
                Self::handle(
                    "mindustry.gen.PowerGraphUpdater",
                    format!("updater:{graph_id}"),
                )
            }),
            key if key.starts_with("graph:") => {
                let (_, key) = key.split_once(':').unwrap();
                let (id, field) = key.split_once(':').unwrap();
                let graph = world.power_graph(id.parse().unwrap());
                let entries = match field {
                    "producers" => &graph.producers,
                    "consumers" => &graph.consumers,
                    "batteries" => &graph.batteries,
                    "all" => &graph.all,
                    _ => unreachable!(),
                };
                match op {
                    Read::Size => HostValue::Number(entries.len() as f64),
                    Read::Index(i) => {
                        Self::building_value(entries.get(i as usize).ok_or_else(|| {
                            HostError::new(format!(
                                "index can't be >= size: {i} >= {}",
                                entries.len()
                            ))
                        })?)
                    }
                    Read::First | Read::Last => {
                        let item = if matches!(op, Read::First) {
                            entries.first()
                        } else {
                            entries.last()
                        };
                        Self::building_value(item.ok_or_else(|| HostError::new("Array is empty."))?)
                    }
                    Read::Array => {
                        HostValue::Array(entries.iter().map(Self::building_value).collect())
                    }
                    Read::Begin | Read::Next | Read::Current | Read::RawSlot(_) | Read::Items => {
                        unreachable!()
                    }
                }
            }
            _ => unreachable!(),
        })
    }

    // Source: core/src/mindustry/entities/comp/PowerGraphUpdaterComp.java
    // Source: core/src/mindustry/world/blocks/power/PowerGraph.java
    pub(super) fn graph_member(&self, key: &str, name: &str) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number};
        let (kind, id) = key.split_once(':').unwrap();
        let graph = self.logic.world.power_graph(id.parse().unwrap());
        Ok(match (kind, name) {
            ("updater", "id") => Number(graph.updater_id().into()),
            ("updater", "isAdded") => Bool(graph.updater_active),
            ("updater", "graph") => Self::handle(
                "mindustry.world.blocks.power.PowerGraph",
                format!("graph:{id}"),
            ),
            ("graph", "producers" | "consumers" | "batteries" | "all") => {
                Self::handle("arc.struct.Seq", format!("group-seq:graph:{id}:{name}"))
            }
            ("graph", "getID") => Number(graph.id().into()),
            ("graph", "getLastScaledPowerIn") => Number(graph.last_scaled_power_in().into()),
            ("graph", "getLastScaledPowerOut") => Number(graph.last_scaled_power_out().into()),
            ("graph", "getLastCapacity") => Number(graph.last_capacity().into()),
            ("graph", "getPowerBalance") => Number(graph.power_balance().into()),
            ("graph", "hasPowerBalanceSamples") => Bool(graph.has_power_balance_samples()),
            ("graph", "getLastPowerNeeded") => Number(graph.last_power_needed().into()),
            ("graph", "getLastPowerProduced") => Number(graph.last_power_produced().into()),
            ("graph", "getLastPowerStored") => Number(graph.last_power_stored().into()),
            ("graph", "getSatisfaction") => Number(graph.satisfaction().into()),
            _ => {
                return Err(HostError::new(format!(
                    "Unknown power graph member '{name}'"
                )));
            }
        })
    }

    pub(super) fn group_seq_field(&self, group: &str, field: &str) -> Result<HostValue, HostError> {
        match field {
            "size" => self.group_read(group, Read::Size),
            "ordered" => Ok(HostValue::Bool(false)),
            "items" if group.starts_with("graph:") => self.group_read(group, Read::Array),
            "items" => self.group_read(group, Read::Items),
            _ => Err(HostError::new(format!("Unknown Seq field '{field}'"))),
        }
    }
    pub(super) fn group_method(
        &self,
        group: &str,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let logic = &self.logic;
        match (name, args) {
            ("size", []) => self.group_read(group, Read::Size),
            ("isEmpty" | "any", []) => {
                let empty = matches!(self.group_read(group, Read::Size)?, HostValue::Number(0.0));
                Ok(HostValue::Bool(if name == "any" { !empty } else { empty }))
            }
            ("__begin", []) => self.group_read(group, Read::Begin),
            ("__next", []) => self.group_read(group, Read::Next),
            ("__current", []) => self.group_read(group, Read::Current),
            ("__slot", [HostValue::Number(i)]) => self.group_read(group, Read::RawSlot(*i as i32)),
            ("first", []) => self.group_read(group, Read::First),
            ("peek", []) => self.group_read(group, Read::Last),
            ("index" | "get", [HostValue::Number(i)]) => {
                self.group_read(group, Read::Index(*i as i32))
            }
            ("toArray", []) => self.group_read(group, Read::Array),
            ("rawSeq", []) => Ok(Self::handle("arc.struct.Seq", format!("group-seq:{group}"))),
            ("useTree", []) => Ok(HostValue::Bool(matches!(group, "unit" | "bullet"))),
            ("mappingEnabled", []) => {
                Ok(HostValue::Bool(matches!(group, "unit" | "player" | "sync")))
            }
            ("getByID", [HostValue::Number(id)]) => {
                let id = *id as i32;
                Ok(match group {
                    "unit" => logic
                        .units
                        .unit_group
                        .get_by_id(id)
                        .as_ref()
                        .map_or(HostValue::Null, Self::unit_value),
                    "player" => logic
                        .players
                        .player_group
                        .get_by_id(id)
                        .as_ref()
                        .map_or(HostValue::Null, Self::player_value),
                    "sync" => logic
                        .world
                        .sync_entities
                        .get_by_id(id)
                        .map_or(HostValue::Null, sync),
                    _ => {
                        return Err(HostError::new(format!(
                            "Mapping is not enabled for group {id}!"
                        )));
                    }
                })
            }
            ("__intersect", [_, _, _, _]) => {
                let rect = Rect::new(
                    number_arg(args, 0)? as f32,
                    number_arg(args, 1)? as f32,
                    number_arg(args, 2)? as f32,
                    number_arg(args, 3)? as f32,
                );
                if matches!(self.group_read(group, Read::Size)?, HostValue::Number(0.0)) {
                    return Ok(HostValue::Array(Vec::new()));
                }
                Ok(HostValue::Array(match group {
                    "unit" => logic
                        .units
                        .units_in_rect(&logic.world, None, rect)
                        .iter()
                        .map(Self::unit_value)
                        .collect(),
                    "bullet" => logic
                        .combat
                        .intersect_bullet_refs(rect)
                        .iter()
                        .map(EventObject::bullet)
                        .collect(),
                    _ => {
                        return Err(HostError::new(
                            "This group does not support quadtrees! Enable quadtrees when creating it.",
                        ));
                    }
                }))
            }
            _ => Err(HostError::new(format!(
                "No matching EntityGroup method '{name}'"
            ))),
        }
    }
}
