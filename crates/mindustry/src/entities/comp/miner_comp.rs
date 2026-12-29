// Source: core/src/mindustry/entities/comp/MinerComp.java
// Source: core/src/mindustry/input/InputHandler.java (item transfer timing)
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    ContentId, TeamId,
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

    fn transfer_to_building(
        &mut self,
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
        crate::net::item_transfer_calls::transfer_item_to(
            world, access.world, combat, frame, self, item, amount, x, y, building,
        )
    }
    fn transfer_to_unit(
        &self,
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
            std::rc::Rc::new(self.unit_ref()),
            Some(MiningTask::AddItem {
                unit: self.unit_ref(),
                item,
            }),
            Some(self),
        );
    }
    pub(in crate::entities) fn update_mining(
        &mut self,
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
        let Some(position) = self.mine_tile else {
            return Ok(());
        };
        let core = frame
            .state
            .teams
            .closest_core(self.x, self.y, self.team, world, access.world)
            .map(|core| core.object_ref());
        let item = self.get_mine_result(world.tile_at(position), definition, world);
        if let (Some(reference), Some(item)) = (core.as_ref(), item) {
            let core = world.resolve_building_ref_with_detached(
                access.world,
                reference,
                &[],
                &[&*self],
                &[],
            );
            if !self.accepts_item(item, definition)
                && self.within(core.x, core.y, MINE_TRANSFER_RANGE)
                && !self.offload_immediately()
            {
                let accepted = crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                    world,
                    access,
                    frame,
                    reference,
                    self.stack.item,
                    self.stack.amount,
                    Some(self.team),
                    Some(self),
                    None,
                );
                if accepted > 0 {
                    let tile = world.tile_at(position).unwrap();
                    let (x, y) = (tile.worldx(), tile.worldy());
                    let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                    let transferred_item = self.stack.item;
                    self.transfer_to_building(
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
                    self.clear_item();
                }
            }
        }
        if (!network_client || self.local)
            && !self.valid_mine(world.tile_at(position), true, definition, world)
        {
            self.mine_tile = None;
            self.mine_timer = 0.0;
        } else if self.mining(definition, world, &frame.state.rules, editor) {
            if let Some(item) = item {
                let rate =
                    delta * definition.mine_speed * frame.state.rules.unit_mine_speed(self.team);
                self.mine_timer += rate;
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
                if self.mine_timer
                    >= 50.0
                        + if definition.mine_hardness_scaling {
                            world.items[item as usize].hardness as f32 * 15.0
                        } else {
                            15.0
                        }
                {
                    self.mine_timer = 0.0;
                    if let Some(sector) = frame.state.rules.sector
                        && self.team == frame.state.rules.default_team
                    {
                        frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                            .info
                            .handle_production(item, 1, world.item_count);
                    }
                    let direct = core.as_ref().filter(|reference| {
                        let core = world.resolve_building_ref_with_detached(
                            access.world,
                            reference,
                            &[],
                            &[&*self],
                            &[],
                        );
                        self.within(core.x, core.y, MINE_TRANSFER_RANGE)
                            && crate::world::blocks::distribution::stack_refs::accept_stack_ref(
                                world,
                                access,
                                frame,
                                reference,
                                item,
                                1,
                                Some(self.team),
                                Some(self),
                                None,
                            ) == 1
                            && self.offload_immediately()
                    });
                    if let Some(reference) = direct {
                        if self.stack.item == item && !network_client {
                            self.add_item(item, 1, definition);
                        }
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        self.transfer_to_building(
                            world, item, 1, x, y, reference, combat, access, frame,
                        )?;
                    } else if self.accepts_item(item, definition) {
                        let (x, y) = (x + world.rng.range(4.0), y + world.rng.range(4.0));
                        self.transfer_to_unit(world, access.world, frame, item, x, y);
                    } else {
                        self.mine_tile = None;
                        self.mine_timer = 0.0;
                    }
                }
                if !headless
                    && definition.mine_sound != "none"
                    && definition.mine_sound_volume > 0.00001
                {
                    self.events.push(UnitEvent::SoundLoop {
                        name: definition.mine_sound.clone(),
                        x: self.x,
                        y: self.y,
                        volume: definition.mine_sound_volume,
                        pitch: 1.0,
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
