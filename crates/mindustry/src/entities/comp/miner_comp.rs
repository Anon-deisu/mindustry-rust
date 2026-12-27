// Source: core/src/mindustry/entities/comp/MinerComp.java
// Source: core/src/mindustry/input/InputHandler.java (item transfer timing)
use super::unit_comp::Unit;
use crate::{
    ContentId, EntityId, TeamId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, unit_ref::UnitRef, unit_world::UnitWorld},
    game::Rules,
    type_::{Item, UnitType},
    world::{BuildingRef, Tile},
};

pub const MINE_TRANSFER_RANGE: f32 = 220.0;

/// Read-only CoreBuild.acceptStack used by mining AI. This path needs Rules and
/// canonical owners, not a mutable combat frame merely to inspect capacity.
pub(crate) fn core_accept_stack(
    world: &World,
    units: &UnitWorld,
    rules: &Rules,
    core: &crate::world::Building,
    item: ContentId,
    amount: i32,
    source_team: TeamId,
    detached: Option<&Unit>,
) -> i32 {
    use crate::world::{blocks::distribution::runtime::LogisticsState, building_ref::find_in_unit};
    let reference = core.object_ref();
    let state = world
        .logistics
        .states
        .get_ref(&reference)
        .or_else(|| {
            detached
                .and_then(|unit| find_in_unit(unit, &reference))
                .or_else(|| world.building_ref_parts(units).find_payload(&reference))
                .and_then(|payload| payload.logistics.as_deref())
        })
        .expect("CoreBuild retains its canonical logistics state");
    let LogisticsState::Core(state) = state else {
        unreachable!("Teams.cores contains CoreBuild objects");
    };
    let current = core.items.as_ref().unwrap().get(item);
    if state.accept_item(current, rules.core_incinerates)
        && world.resolve_block(&core.block).has_items
        && source_team == core.team
    {
        (state.maximum_accepted(rules.core_incinerates) - current).min(amount)
    } else {
        0
    }
}
#[derive(Clone, Debug)]
pub enum MiningEvent {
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
    TakeEffect {
        building: BuildingRef,
        unit: UnitRef,
        item: ContentId,
    },
    DepositEffect {
        building: BuildingRef,
        item: ContentId,
        amount: i32,
        x: f32,
        y: f32,
    },
    AddItem {
        unit: UnitRef,
        item: ContentId,
    },
    TransferDone,
}
#[derive(Default)]
pub struct MiningRuntime {
    pub events: Vec<MiningEvent>,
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
        let result = if definition.mine_floor
            && tile.block == world.block_ref(crate::content::Blocks::AIR)
        {
            world
                .resolve_block(&tile.overlay)
                .item_drop
                .or(world.resolve_block(&tile.floor).item_drop)
        } else if definition.mine_walls {
            let block = world.resolve_block(&tile.block);
            if !block.solid {
                None
            } else if block.item_drop.is_some() {
                block.item_drop
            } else if world.floor(&tile.overlay).unwrap().wall_ore && !block.synthetic() {
                world.resolve_block(&tile.overlay).item_drop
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
    pub fn transfer_to_building(
        unit: &mut Unit,
        world: &mut World,
        item: ContentId,
        amount: i32,
        x: f32,
        y: f32,
        building: &BuildingRef,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let build =
            world.resolve_building_ref_with_detached(access.world, building, &[], &[&*unit], &[]);
        if build.items.is_none() {
            return Ok(());
        }
        if unit.stack.item == item {
            unit.stack.amount = (unit.stack.amount - amount).max(0);
        }
        for index in 0..(amount / 3).clamp(1, 8) {
            world.timers.run(
                index as f32 * 3.0,
                crate::entities::simulation_timers::SimulationTask::Mining(
                    MiningTask::DepositEffect {
                        building: building.clone(),
                        item,
                        amount,
                        x,
                        y,
                    },
                ),
            );
        }
        if amount > 0 {
            crate::world::blocks::distribution::stack_refs::handle_stack_ref(
                world,
                combat,
                access,
                frame,
                building,
                item,
                amount,
                Some(unit.team),
                Some(unit),
                None,
            )?;
        }
        Ok(())
    }
    pub fn transfer_to_unit(
        &mut self,
        unit: &Unit,
        world: &World,
        units: &UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        item: ContentId,
        x: f32,
        y: f32,
    ) {
        create_item_transfer(
            world,
            units,
            frame,
            item,
            1,
            x,
            y,
            std::rc::Rc::new(unit.unit_ref()),
            Some(MiningTask::AddItem {
                unit: unit.unit_ref(),
                item,
            }),
            Some(unit),
        );
    }
    pub fn update_unit(
        &mut self,
        unit: &mut Unit,
        world: &mut World,
        definition: &UnitType,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> std::io::Result<()> {
        let network_client = access.network_client;
        let headless = access.headless;
        let editor = frame.state.rules.editor;
        let Some(position) = unit.mine_tile else {
            return Ok(());
        };
        let core = frame
            .state
            .teams
            .closest_core(unit.x, unit.y, unit.team, world, access.world)
            .map(|core| core.object_ref());
        let item = unit.get_mine_result(world.tile_at(position), definition, world);
        if let (Some(reference), Some(item)) = (core.as_ref(), item) {
            let core = world.resolve_building_ref_with_detached(
                access.world,
                reference,
                &[],
                &[&*unit],
                &[],
            );
            if !unit.accepts_item(item, definition)
                && unit.within(core.x, core.y, MINE_TRANSFER_RANGE)
                && !unit.offload_immediately()
            {
                let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                    world,
                    access,
                    frame,
                    reference,
                    unit.stack.item,
                    unit.stack.amount,
                    Some(unit.team),
                    Some(unit),
                    None,
                );
                if accepted > 0 {
                    let tile = world.tile_at(position).unwrap();
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                    let transferred_item = unit.stack.item;
                    Self::transfer_to_building(
                        unit,
                        world,
                        transferred_item,
                        accepted,
                        x,
                        y,
                        reference,
                        combat,
                        access,
                        frame,
                    )?;
                    unit.clear_item();
                }
            }
        }
        if (!network_client || unit.local)
            && !unit.valid_mine(world.tile_at(position), true, definition, world)
        {
            unit.mine_tile = None;
            unit.mine_timer = 0.0;
        } else if unit.mining(definition, world, &frame.state.rules, editor) {
            if let Some(item) = item {
                let rate =
                    delta * definition.mine_speed * frame.state.rules.unit_mine_speed(unit.team);
                unit.mine_timer += rate;
                let tile = world.tile_at(position).unwrap();
                let (x, y) = (tile.worldx(), tile.worldy());
                if world.rng.chance((0.035 * rate) as f64) {
                    frame.emit_plain_effect(
                        &world.timers,
                        "unitMine",
                        x + world.rng.range(2.0),
                        y + world.rng.range(2.0),
                        0.0,
                        world.items[item as usize].color,
                    );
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
                    if let Some(sector) = frame.state.rules.sector
                        && unit.team == frame.state.rules.default_team
                    {
                        // MinerComp.handleProduction records unit mining in the
                        // active sector's rolling production statistics.  The
                        // event below is retained for the existing runtime
                        // consumers, but it is not the statistics owner.
                        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                            .info
                            .handle_production(item, 1, world.item_count);
                        self.events.push(MiningEvent::Produced {
                            team: unit.team,
                            item,
                            amount: 1,
                        });
                    }
                    let direct = core.as_ref().filter(|reference| {
                        let core = world.resolve_building_ref_with_detached(
                            access.world,
                            reference,
                            &[],
                            &[&*unit],
                            &[],
                        );
                        unit.within(core.x, core.y, MINE_TRANSFER_RANGE)
                            && crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                                world,
                                access,
                                frame,
                                reference,
                                item,
                                1,
                                Some(unit.team),
                                Some(unit),
                                None,
                            ) == 1
                            && unit.offload_immediately()
                    });
                    if let Some(reference) = direct {
                        if unit.stack.item == item && !network_client {
                            unit.add_item(item, 1, definition);
                        }
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        Self::transfer_to_building(
                            unit, world, item, 1, x, y, reference, combat, access, frame,
                        )?;
                    } else if unit.accepts_item(item, definition) {
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        self.transfer_to_unit(unit, world, access.world, frame, item, x, y);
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
        Ok(())
    }
}
/// InputHandler.createItemTransfer: create the effect before scheduling done.
/// A non-null empty Runnable still occupies the original shared Time queue.
pub fn create_item_transfer(
    world: &World,
    units: &UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    item: ContentId,
    amount: i32,
    x: f32,
    y: f32,
    target: crate::entities::effect::EffectData,
    done: Option<MiningTask>,
    detached: Option<&Unit>,
) {
    let effect_id = frame.effects.find("itemTransfer").unwrap().id;
    if !frame.services.headless {
        let parent_data = target.clone();
        let parent_id = if let Some(unit) = target.downcast_ref::<UnitRef>() {
            unit.id()
        } else {
            target.downcast_ref::<BuildingRef>().unwrap().current_id()
        };
        frame.effects.create(
            crate::entities::effect::EffectSpawn {
                effect: effect_id,
                x,
                y,
                rotation: amount as f32,
                color: world.items[item as usize].color,
                data: Some(target),
                parent: Some(parent_id),
            },
            frame.services.effect_viewport.unwrap(),
            false,
            frame.services.settings.get_bool_or("effects", true),
            &world.timers,
            |_| {
                crate::entities::effect::strong_position_parent(
                    &parent_data,
                    world,
                    units,
                    detached,
                )
            },
        );
    }
    if let Some(done) = done {
        let lifetime = frame.effects.get(effect_id).unwrap().lifetime;
        world.timers.run(
            lifetime,
            crate::entities::simulation_timers::SimulationTask::Mining(done),
        );
    }
}

/// Invoked by the single simulation-wide Time.update queue in insertion order.
pub fn run_task(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    task: MiningTask,
) {
    match task {
        MiningTask::TakeEffect {
            building,
            unit,
            item,
        } => {
            let building = world.resolve_building_ref(units, &building, None);
            let (x, y) = (building.x, building.y);
            create_item_transfer(
                world,
                units,
                frame,
                item,
                1,
                x,
                y,
                std::rc::Rc::new(unit),
                None,
                None,
            );
        }
        MiningTask::DepositEffect {
            building,
            item,
            amount,
            x,
            y,
        } => {
            create_item_transfer(
                world,
                units,
                frame,
                item,
                amount,
                x,
                y,
                std::rc::Rc::new(building),
                Some(MiningTask::TransferDone),
                None,
            );
        }
        MiningTask::AddItem { unit, item } => {
            let type_id = units.resolve_ref(world, &unit, None).type_id;
            let definition = units.unit_type_ref(type_id);
            units
                .resolve_ref_mut(world, &unit, None)
                .add_item(item, 1, &definition);
        }
        // Original transferItemTo supplies () -> {}, not a null callback.
        MiningTask::TransferDone => {}
    }
}
