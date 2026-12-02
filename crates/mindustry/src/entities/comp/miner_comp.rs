// Source: core/src/mindustry/entities/comp/MinerComp.java
// Source: core/src/mindustry/input/InputHandler.java (item transfer timing)
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    ContentId, EntityId, TeamId,
    core::World,
    entities::unit_world::UnitWorld,
    game::Rules,
    type_::{Item, UnitType},
    world::{Tile, blocks::payloads::Payload, meta::BlockFlag},
};
use std::{collections::BTreeMap, sync::Arc};

pub const MINE_TRANSFER_RANGE: f32 = 220.0;
pub const ITEM_TRANSFER_LIFETIME: f32 = 12.0;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MiningTransferTarget {
    Unit(EntityId),
    Building(EntityId),
}
#[derive(Clone, Debug)]
pub enum MiningEvent {
    Transfer {
        item: ContentId,
        amount: i32,
        x: f32,
        y: f32,
        target: MiningTransferTarget,
        execute_at: f32,
    },
    Produced {
        team: TeamId,
        item: ContentId,
        amount: i32,
    },
    SoundLoop {
        unit: EntityId,
        sound: String,
        x: f32,
        y: f32,
        volume: f32,
    },
}
#[derive(Clone, Debug)]
pub enum MiningTask {
    AddItem {
        unit: EntityId,
        item: ContentId,
    },
    TransferEffect {
        item: ContentId,
        amount: i32,
        x: f32,
        y: f32,
        target: MiningTransferTarget,
    },
}
#[derive(Default)]
pub struct MiningRuntime {
    pub events: Vec<MiningEvent>,
    unit_aliases: BTreeMap<EntityId, EntityId>,
}

impl Unit {
    pub fn can_mine(&self, item: Option<&Item>, definition: &UnitType) -> bool {
        item.is_some_and(|item| definition.mine_tier >= item.hardness)
    }
    pub fn can_mine_any(&self, definition: &UnitType, rules: &Rules) -> bool {
        definition.mine_speed * rules.unit_mine_speed(self.team) > 0.0 && definition.mine_tier >= 0
    }
    pub fn offload_immediately(&self) -> bool {
        self.is_player()
    }
    pub fn mining(
        &self,
        definition: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
    ) -> bool {
        self.mine_tile.is_some() && !self.actively_building(definition, world, rules, editor)
    }
    pub fn get_mine_result(
        &self,
        tile: Option<&Tile>,
        definition: &UnitType,
        world: &World,
    ) -> Option<ContentId> {
        let tile = tile?;
        let result = if definition.mine_floor && tile.block == crate::content::Blocks::AIR {
            world
                .block(tile.overlay)
                .item_drop
                .or(world.block(tile.floor).item_drop)
        } else if definition.mine_walls {
            let block = world.block(tile.block);
            if !block.solid {
                None
            } else if block.item_drop.is_some() {
                block.item_drop
            } else if world.floors[&tile.overlay].wall_ore && !block.synthetic() {
                world.block(tile.overlay).item_drop
            } else {
                None
            }
        } else {
            None
        };
        result.filter(|id| self.can_mine(Some(&world.items[*id as usize]), definition))
    }
    pub fn valid_mine(
        &self,
        tile: Option<&Tile>,
        check_distance: bool,
        definition: &UnitType,
        world: &World,
    ) -> bool {
        tile.is_some_and(|tile| {
            (!check_distance || self.within(tile.worldx(), tile.worldy(), definition.mine_range))
                && self
                    .get_mine_result(Some(tile), definition, world)
                    .is_some()
        })
    }
}
impl MiningRuntime {
    /// Payload unloading changes the network ID, not the object captured by Time.run.
    pub fn remap_unit(&mut self, old: EntityId, new: EntityId) {
        self.unit_aliases.insert(old, new);
        for event in &mut self.events {
            if let MiningEvent::Transfer {
                target: MiningTransferTarget::Unit(id),
                ..
            } = event
            {
                if *id == old {
                    *id = new;
                }
            }
        }
    }
    fn resolve_unit(&self, mut id: EntityId) -> EntityId {
        while let Some(&next) = self.unit_aliases.get(&id) {
            id = next;
        }
        id
    }
    pub fn transfer_to_building(
        &mut self,
        unit: &mut Unit,
        world: &mut World,
        item: ContentId,
        amount: i32,
        x: f32,
        y: f32,
        building: EntityId,
    ) {
        let build = &world.buildings[&building];
        if build.items.is_none() {
            return;
        }
        let position = build.tile;
        if unit.stack.item == item {
            unit.stack.amount = (unit.stack.amount - amount).max(0);
        }
        for index in 0..(amount / 3).clamp(1, 8) {
            world.timers.run(
                index as f32 * 3.0,
                crate::entities::simulation_timers::SimulationTask::Mining(
                    MiningTask::TransferEffect {
                        item,
                        amount,
                        x,
                        y,
                        target: MiningTransferTarget::Building(building),
                    },
                ),
            );
        }
        if amount > 0 {
            world.handle_stack(position, item, amount, Some(unit.team));
        }
    }
    pub fn transfer_to_unit(
        &mut self,
        unit: &Unit,
        world: &World,
        item: ContentId,
        x: f32,
        y: f32,
    ) {
        self.events.push(MiningEvent::Transfer {
            item,
            amount: 1,
            x,
            y,
            target: MiningTransferTarget::Unit(unit.id),
            execute_at: world.time,
        });
        world.timers.run(
            ITEM_TRANSFER_LIFETIME,
            crate::entities::simulation_timers::SimulationTask::Mining(MiningTask::AddItem {
                unit: unit.id,
                item,
            }),
        );
    }
    pub fn update_unit(
        &mut self,
        unit: &mut Unit,
        world: &mut World,
        definition: &UnitType,
        rules: &Rules,
        network_client: bool,
        headless: bool,
        editor: bool,
        delta: f32,
    ) {
        let Some(position) = unit.mine_tile else {
            return;
        };
        let core = world
            .buildings
            .values()
            .filter(|building| {
                building.team == unit.team
                    && world.block(building.block).flags.contains(&BlockFlag::Core)
            })
            .min_by(|a, b| {
                crate::arc::math::Mathf::dst2(unit.x, unit.y, a.x, a.y)
                    .total_cmp(&crate::arc::math::Mathf::dst2(unit.x, unit.y, b.x, b.y))
            })
            .map(|core| (core.id, core.tile, core.x, core.y));
        let item = unit.get_mine_result(world.tile_at(position), definition, world);
        if let (Some((id, core_position, cx, cy)), Some(item)) = (core, item) {
            if !unit.accepts_item(item, definition)
                && unit.within(cx, cy, MINE_TRANSFER_RANGE)
                && !unit.offload_immediately()
            {
                let accepted = world.accept_stack(
                    core_position,
                    unit.stack.item,
                    unit.stack.amount,
                    Some(unit.team),
                );
                if accepted > 0 {
                    let tile = world.tile_at(position).unwrap();
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                    self.transfer_to_building(unit, world, unit.stack.item, accepted, x, y, id);
                    unit.clear_item();
                }
            }
        }
        if (!network_client || unit.local)
            && !unit.valid_mine(world.tile_at(position), true, definition, world)
        {
            unit.mine_tile = None;
            unit.mine_timer = 0.0;
        } else if unit.mining(definition, world, rules, editor) {
            if let Some(item) = item {
                let rate = delta * definition.mine_speed * rules.unit_mine_speed(unit.team);
                unit.mine_timer += rate;
                let tile = world.tile_at(position).unwrap();
                let (x, y) = (tile.worldx(), tile.worldy());
                if world.rng.chance((0.035 * rate) as f64) {
                    unit.events.push(UnitEvent::Effect {
                        unit: unit.id,
                        name: "unitMine".into(),
                        x: x + world.rng.range(2.0),
                        y: y + world.rng.range(2.0),
                        rotation: 0.0,
                        color: world.items[item as usize].color,
                        parentize: false,
                    });
                }
                if unit.mine_timer
                    >= 50.0
                        + if definition.mine_hardness_scaling {
                            world.items[item as usize].hardness as f32 * 15.0
                        } else {
                            15.0
                        }
                {
                    unit.mine_timer = 0.0;
                    if rules.sector.is_some() && unit.team == rules.default_team {
                        self.events.push(MiningEvent::Produced {
                            team: unit.team,
                            item,
                            amount: 1,
                        });
                    }
                    let direct = core.filter(|(_, core_position, cx, cy)| {
                        unit.within(*cx, *cy, MINE_TRANSFER_RANGE)
                            && world.accept_stack(*core_position, item, 1, Some(unit.team)) == 1
                            && unit.offload_immediately()
                    });
                    if let Some((id, _, _, _)) = direct {
                        if unit.stack.item == item && !network_client {
                            unit.add_item(item, 1, definition);
                        }
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        self.transfer_to_building(unit, world, item, 1, x, y, id);
                    } else if unit.accepts_item(item, definition) {
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        self.transfer_to_unit(unit, world, item, x, y);
                    } else {
                        unit.mine_tile = None;
                        unit.mine_timer = 0.0;
                    }
                }
                if !headless {
                    self.events.push(MiningEvent::SoundLoop {
                        unit: unit.id,
                        sound: definition.mine_sound.clone(),
                        x: unit.x,
                        y: unit.y,
                        volume: definition.mine_sound_volume,
                    });
                }
            }
        }
    }
}
fn deliver_unit(
    unit: &mut Unit,
    target: EntityId,
    item: ContentId,
    definitions: &BTreeMap<ContentId, Arc<UnitType>>,
) -> bool {
    if unit.id == target {
        unit.add_item(item, 1, &definitions[&unit.type_id]);
        true
    } else {
        unit.payloads
            .iter_mut()
            .any(|payload| deliver_payload(payload, target, item, definitions))
    }
}
fn deliver_payload(
    payload: &mut Payload,
    target: EntityId,
    item: ContentId,
    definitions: &BTreeMap<ContentId, Arc<UnitType>>,
) -> bool {
    match payload {
        Payload::Unit(payload) => deliver_unit(&mut payload.unit, target, item, definitions),
        Payload::Build(payload) => payload
            .payloads
            .as_mut()
            .and_then(|state| state.payload_mut())
            .is_some_and(|payload| deliver_payload(payload, target, item, definitions)),
    }
}

/// Invoked by the single simulation-wide Time.update queue in insertion order.
pub fn run_task(world: &mut World, units: &mut UnitWorld, task: MiningTask) {
    match task {
        MiningTask::AddItem { unit, item } => {
            let id = units.mining.resolve_unit(unit);
            let mut delivered = false;
            for unit in units.units.values_mut() {
                if deliver_unit(unit, id, item, &units.unit_types) {
                    delivered = true;
                    break;
                }
            }
            if !delivered {
                for state in world.payloads.states.values_mut() {
                    if state.payload_mut().is_some_and(|payload| {
                        deliver_payload(payload, id, item, &units.unit_types)
                    }) {
                        break;
                    }
                }
            }
            // A destroyed target's captured object no longer has an observable inventory.
        }
        MiningTask::TransferEffect {
            item,
            amount,
            x,
            y,
            target,
        } => units.mining.events.push(MiningEvent::Transfer {
            item,
            amount,
            x,
            y,
            target,
            execute_at: world.time,
        }),
    }
}
