// Source: core/src/mindustry/logic/LExecutor.java, UnitLocateI
use super::{LLocate, LogicAccess, LogicObject, VarRef};
use crate::{
    ai::{
        WaveSpawner,
        types::{
            ControllerState,
            logic_ai::{ExecutionCache, LocateCache},
        },
    },
    arc::math::Mathf,
    core::World,
    entities::{UnitWorld, unit_ref::UnitRef, units::unit_controller::UnitControllerKind},
    game::GameState,
    world::meta::BlockFlag,
};

#[derive(Clone, Debug)]
pub struct UnitLocateInstruction {
    pub identity: u64,
    pub locate: LLocate,
    pub flag: BlockFlag,
    pub enemy: VarRef,
    pub ore: VarRef,
    pub outputs: [VarRef; 4],
}
impl UnitLocateInstruction {
    pub fn new(
        locate: LLocate,
        flag: BlockFlag,
        enemy: VarRef,
        ore: VarRef,
        outputs: [VarRef; 4],
    ) -> Self {
        Self {
            identity: super::radar::next_instruction_identity(),
            locate,
            flag,
            enemy,
            ore,
            outputs,
        }
    }
    pub fn run(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        state: &GameState,
        spawner: &WaveSpawner,
        bound: Option<&UnitRef>,
        access: LogicAccess,
    ) {
        if !access.privileged && !state.rules.logic_unit_control {
            return;
        }
        let Some(reference) = bound else {
            self.outputs[2].borrow_mut().setbool(false);
            return;
        };
        let unit = units.resolve_ref(world, reference, None);
        if !unit.is_valid()
            || !(unit.team == access.team || access.privileged)
            || !units.is_logic_controllable_ref(world, reference, None)
        {
            self.outputs[2].borrow_mut().setbool(false);
            return;
        }
        let (x, y, team, range) = (
            unit.x,
            unit.y,
            unit.team,
            units.resolve_unit_type(unit.type_ref()).max_range,
        );
        let old_logic = matches!(&unit.controller, UnitControllerKind::Logic(_));
        units.logic_mut_ref(world, reference, access.processor);
        if !old_logic {
            let unit = units.resolve_ref_mut(world, reference, None);
            unit.mine_tile = None;
            unit.clear_building();
        }
        let ControllerState::Logic(ai) = units.controller_ref_mut(world, reference, None).unwrap() else {
            unreachable!()
        };
        ai.control_timer = crate::ai::types::logic_ai::LOGIC_CONTROL_TIMEOUT;
        let ExecutionCache::Locate(cache) = ai
            .execution_cache
            .entry(self.identity)
            .or_insert_with(|| ExecutionCache::Locate(LocateCache::default()))
        else {
            unreachable!("instruction identity has one cache type")
        };
        let mut cache = cache.clone();
        if ai.check_target_timer(self.identity) {
            let mut building_result = false;
            let result = match self.locate {
                LLocate::Ore => match self.ore.borrow().obj() {
                    Some(LogicObject::Content { kind: 0, id }) => {
                        world.block_indexer.find_closest_ore(world, x, y, *id)
                            .map(|position| world.tile_at(position).unwrap().object_ref())
                    }
                    _ => None,
                },
                LLocate::Building => {
                    building_result = true;
                    let candidates = if self.enemy.borrow().bool() {
                        world.block_indexer.enemy_flagged(team, self.flag, state)
                    } else {
                        world.block_indexer.flagged(team, self.flag).to_vec()
                    };
                    let mut closest = None;
                    let mut distance = 0.0;
                    for candidate in candidates {
                        let building = &world.buildings[&candidate];
                        let value = Mathf::dst2(x, y, building.x, building.y);
                        if closest.is_none() || value < distance {
                            closest = Some(building.tile_ref().clone());
                            distance = value;
                        }
                    }
                    closest
                }
                LLocate::Spawn => {
                    let mut closest = None;
                    let mut distance = 0.0;
                    for reference in spawner.get_spawns() {
                        let tile = world.resolve_tile(reference);
                        let value = Mathf::dst2(x, y, tile.worldx(), tile.worldy());
                        if closest.is_none() || value < distance {
                            closest = Some(tile.object_ref());
                            distance = value;
                        }
                    }
                    closest
                }
                LLocate::Damaged => {
                    building_result = true;
                    world
                        .block_indexer
                        .find_damaged(world, team, x, y)
                        .map(|id| world.buildings[&id].tile_ref().clone())
                }
            };
            let tile = result.as_ref().map(|reference| world.resolve_tile(reference));
            let building = tile.and_then(|tile| tile.build_id().map(|id| &world.buildings[&id]));
            if let Some(tile) = tile.filter(|_| !building_result || building.is_some()) {
                let (x, y) = if building_result {
                    let building = building.unwrap();
                    (building.x, building.y)
                } else {
                    (tile.worldx(), tile.worldy())
                };
                cache.found = true;
                cache.x = World::conv(x);
                cache.y = World::conv(y);
                self.outputs[0].borrow_mut().setnum(cache.x as f64);
                self.outputs[1].borrow_mut().setnum(cache.y as f64);
                self.outputs[2].borrow_mut().setnum(1.0);
            } else {
                cache.found = false;
                self.outputs[2].borrow_mut().setnum(0.0);
            }
            if let Some(building) = building.filter(|building| {
                units.resolve_ref(world, reference, None).within(
                    building.x,
                    building.y,
                    range.max(220.0),
                ) || building.team == access.team
            }) {
                cache.building = Some(building.object_ref());
                self.outputs[3]
                    .borrow_mut()
                    .setobj(Some(LogicObject::Building(building.object_ref())));
            } else {
                // The source clears this output but intentionally leaves cache.build unchanged.
                self.outputs[3].borrow_mut().setobj(None);
            }
            let ControllerState::Logic(ai) = units.controller_ref_mut(world, reference, None).unwrap() else {
                unreachable!()
            };
            ai.execution_cache
                .insert(self.identity, ExecutionCache::Locate(cache));
        } else {
            self.outputs[3]
                .borrow_mut()
                .setobj(cache.building.map(LogicObject::Building));
            self.outputs[2].borrow_mut().setbool(cache.found);
            self.outputs[0].borrow_mut().setnum(cache.x as f64);
            self.outputs[1].borrow_mut().setnum(cache.y as f64);
        }
    }
}
