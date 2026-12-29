// Source: core/src/mindustry/entities/comp/BuilderComp.java
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    arc::math::Mathf,
    core::World,
    entities::units::{BuildPlan, BuildPlanRef},
    game::Rules,
    type_::UnitType,
    world::{BuildingRef, modules::ItemModule},
};
impl Unit {
    pub fn can_build(&self, def: &UnitType) -> bool {
        def.build_speed > 0.0 && self.build_speed_multiplier > 0.0
    }
    pub fn is_building(&self) -> bool {
        !self.plans.is_empty()
    }
    pub fn build_plan_ref(&self) -> Option<&BuildPlanRef> {
        match self.plans.front() {
            Some(plan) if !plan.is_null() => Some(plan),
            _ => None,
        }
    }
    pub fn build_plan(&self) -> Option<std::cell::Ref<'_, BuildPlan>> {
        self.build_plan_ref().map(BuildPlanRef::borrow)
    }
    pub fn clear_building(&mut self) {
        self.plans.clear();
    }
    pub fn add_build(
        &mut self,
        plan: impl Into<BuildPlanRef>,
        tail: bool,
        definition: &UnitType,
        world: &World,
    ) {
        if !self.can_build(definition) {
            return;
        }
        let plan = plan.into();
        let (x, y) = {
            let value = plan.borrow();
            (value.x, value.y)
        };
        let duplicate = self.plans.iter().position(|other| {
            if other.is_null() {
                return false;
            }
            let other = other.borrow();
            other.x == x && other.y == y
        });
        if let Some(index) = duplicate {
            self.plans.remove(index);
        }
        if let Some(state) = world
            .build(x, y)
            .and_then(|build| world.construction.states.get(&build.id))
        {
            plan.borrow_mut().progress = state.progress;
        }
        if tail {
            self.plans.push_back(plan);
        } else {
            self.plans.push_front(plan);
        }
    }
    pub fn remove_build(&mut self, x: i32, y: i32, breaking: bool) {
        let matching = self.plans.iter().position(|plan| {
            if plan.is_null() {
                return false;
            }
            let plan = plan.borrow();
            plan.x == x && plan.y == y && plan.breaking == breaking
        });
        if let Some(index) = matching {
            self.plans.remove(index);
        }
    }
    pub fn actively_building(
        &self,
        def: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
    ) -> bool {
        if let Some(plan) = self.build_plan() {
            if !editor
                && !self.within(
                    plan.draw_x(world),
                    plan.draw_y(world),
                    if rules.infinite_resources {
                        f32::MAX
                    } else {
                        def.build_range
                    },
                )
            {
                return false;
            }
        }
        self.is_building() && self.update_building
    }
    pub fn validate_plans(&mut self, world: &World) {
        self.plans.retain(|plan| {
            if plan.is_null() {
                return false;
            }
            let plan = plan.borrow();
            let Some(tile) = world.tile(plan.x, plan.y) else {
                return false;
            };
            let build = plan.build(world);
            let same_derelict = build.is_some_and(|b| {
                plan.block.as_ref() == Some(&tile.block)
                    && b.tile_x() == plan.x
                    && b.tile_y() == plan.y
                    && b.team == 0
            });
            if plan.breaking {
                return tile.block != world.block_ref(crate::content::Blocks::AIR);
            }
            let reference = plan.block.as_ref().unwrap();
            let block = world.resolve_block(reference);
            let same_rotation = build
                .is_some_and(|b| b.rotation == plan.rotation && !same_derelict)
                || !block.rotate;
            !(same_rotation
                && ((&tile.block == reference && !same_derelict)
                    || (block.is_overlay() && &tile.overlay == reference)
                    || (block.is_floor() && &tile.floor == reference)))
        });
    }
    fn builder_core_items<'a>(
        &'a self,
        world: &'a World,
        units: &'a crate::entities::UnitWorld,
        core: &BuildingRef,
    ) -> &'a ItemModule {
        world
            .resolve_building_ref_with_detached(units, core, &[], &[self], &[])
            .items
            .as_ref()
            .unwrap()
    }

    pub fn should_skip_build(
        &self,
        plan: &BuildPlan,
        core: Option<&BuildingRef>,
        world: &World,
        units: &crate::entities::UnitWorld,
        rules: &Rules,
    ) -> bool {
        if rules.is_infinite_resources(self.team)
            || plan.breaking
            || core.is_none()
            || plan.is_rotation(self.team, world)
            || plan.is_derelict_repair(world, rules)
        {
            return false;
        }
        let items = self.builder_core_items(world, units, core.unwrap());
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        plan.stuck && !items.has_stacks(&block.requirements, 1.0)
            || block.requirements.iter().any(|stack| {
                !items.has_amount(stack.item, stack.amount.min(15))
                    && Mathf::round(stack.amount as f32 * rules.build_cost_multiplier) > 0
            })
    }
}

impl Unit {
    /// Runs BuilderComp at its generated component-order position, just after velocity.
    pub fn update_build_logic(
        &mut self,
        definition: &UnitType,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
        headless: bool,
        network_client: bool,
    ) -> std::io::Result<()> {
        use crate::{
            net::construction_calls,
            world::{
                blocks::{
                    construct_block::{ConstructActor, ConstructRuntime},
                    distribution::runtime::LogisticsState,
                },
                build::Build,
            },
        };
        if definition.build_speed <= 0.0 {
            return Ok(());
        }
        if !headless {
            if self.last_active_plan.is_some() && self.build_alpha <= 0.01 {
                self.last_active_plan = None;
            }
            self.build_alpha = Mathf::lerp_delta(
                self.build_alpha,
                if self.actively_building(
                    definition,
                    world,
                    &frame.state.rules,
                    frame.state.is_editor(),
                ) {
                    1.0
                } else {
                    0.0
                },
                0.15,
                delta,
            );
        }
        self.validate_plans(world);
        if !self.update_building || !self.can_build(definition) {
            return Ok(());
        }
        let range = if frame.state.rules.infinite_resources {
            f32::MAX
        } else {
            definition.build_range
        };
        let infinite = frame.state.rules.is_infinite_resources(self.team);
        self.build_counter += delta;
        if !self.build_counter.is_finite() {
            self.build_counter = 0.0;
        }
        self.build_counter = Mathf::min(self.build_counter, 10.0);
        let instant = frame.state.rules.instant_build && frame.state.rules.infinite_resources;
        let max_per_frame = if instant { self.plans.len() } else { 10 };
        let core = frame
            .state
            .teams
            .get(self.team)
            .and_then(|data| data.core())
            .cloned();
        if core.is_none() && !infinite {
            return Ok(());
        }
        let builder = self.unit_ref();
        let mut count = 0;
        while (self.build_counter >= 1.0 || instant)
            && count < max_per_frame
            && !self.plans.is_empty()
        {
            let visibility = crate::core::logic::frame_build_visibility(world, frame);
            let advanced_launch_pad_unlocked = crate::core::logic::advanced_launch_pad_unlocked_for(
                world,
                frame.state,
                network_client,
            );
            count += 1;
            self.build_counter -= 1.0;
            if self.plans.len() > 1 {
                let size = self.plans.len();
                let mut best_dst = f32::MAX;
                let mut best_index = None;
                let mut found = false;
                for index in 0..size {
                    let plan = self.plans.front().unwrap().borrow();
                    let distance =
                        Mathf::dst2(plan.draw_x(world), plan.draw_y(world), self.x, self.y);
                    let within = distance <= range * range;
                    if within
                        && !self.should_skip_build(
                            &plan, core.as_ref(), world, units, &frame.state.rules,
                        )
                    {
                        found = true;
                        break;
                    } else if within && distance < best_dst {
                        best_index = Some(index);
                        best_dst = distance;
                    }
                    drop(plan);
                    let first = self.plans.pop_front().unwrap();
                    self.plans.push_back(first);
                }
                if !found && best_index.is_some_and(|i| i > 0) {
                    let plan = self.plans.front().unwrap().borrow();
                    let outside = !self.within(plan.draw_x(world), plan.draw_y(world), range);
                    drop(plan);
                    if outside {
                        self.plans.rotate_left(best_index.unwrap());
                    }
                }
            }
            let current_handle = self.plans.front().unwrap().clone();
            self.last_active_plan = Some(current_handle.clone());
            let mut current = current_handle.borrow_mut();
            let tile = world.tile(current.x, current.y).unwrap();
            let tile_reference = tile.object_ref();
            let tile_block = world.resolve_block(&tile.block);
            self.build_alpha = 1.0;
            if current.breaking {
                self.last_build_size = tile_block.size;
            }
            let (tile_x, tile_y) = (tile.drawx(tile_block), tile.drawy(tile_block));
            if !self.within(tile_x, tile_y, range) {
                continue;
            }
            if !headless {
                self.events.push(UnitEvent::SoundLoop {
                    name: "loopBuild".into(),
                    x: tile_x,
                    y: tile_y,
                    volume: 1.3,
                    pitch: 1.0,
                });
            }
            let allow = current.block.as_ref().is_some_and(|reference| {
                let block = world.resolve_block(reference);
                frame.state.is_editor()
                    || (frame.state.rules.waves
                        && self.team == frame.state.rules.wave_team
                        && block.is_visible(
                            &frame.state.rules,
                            Some(&visibility),
                            advanced_launch_pad_unlocked,
                        ))
                    || (block.unlocked_now_host_rules(
                        frame.state.is_campaign(),
                        network_client,
                        &frame.state.rules.researched,
                    ) && block.environment_buildable(
                        Some(frame.state.get_planet()),
                        crate::content::Planets::SUN,
                    ) && block.is_placeable(
                        &frame.state.rules,
                        Some(&visibility),
                        advanced_launch_pad_unlocked,
                    ))
            });
            let construction = tile.build_id().and_then(|id| {
                world
                    .construction
                    .states
                    .get(&id)
                    .map(|state| (id, &state.current))
            });
            if let Some((id, target)) = construction {
                let building = &world.buildings[&id];
                if (building.team != self.team && building.team != 0)
                    || (!current.breaking
                        && (current.block.as_ref() != Some(target)
                            || building.tile_ref() != &tile.object_ref()))
                {
                    self.plans.pop_front();
                    continue;
                }
            } else if !current.initialized
                && !current.breaking
                && let Some(reference) = current.block.as_ref()
                && Build::valid_place_ignore_units(
                    &crate::world::build::BuildEnvironment {
                        state: &*frame.state,
                        fog: &*frame.fog,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked,
                        sun_id: crate::content::Planets::SUN,
                    }
                    .context(world, units),
                    reference,
                    self.team,
                    current.x,
                    current.y,
                    current.rotation,
                    true,
                    true,
                )
                && allow
            {
                let block = world.resolve_block(reference);
                if Build::check_no_unit_overlap_with(
                    block,
                    current.x,
                    current.y,
                    world,
                    units,
                    Some(self),
                ) {
                    let has_all = infinite
                        || current.is_rotation(self.team, world)
                        || (block.allow_derelict_repair
                            && current.is_derelict_repair(world, &frame.state.rules))
                        || block.requirements.iter().all(|stack| {
                            self.builder_core_items(world, units, core.as_ref().unwrap())
                                .has_amount(
                                    stack.item,
                                    Mathf::round(
                                        stack.amount as f32
                                            * frame.state.rules.build_cost_multiplier,
                                    )
                                    .min(1),
                                )
                        });
                    if has_all {
                        let instant_block = block.instant_build;
                        let (x, y, rotation, result, config) = (
                            current.x,
                            current.y,
                            current.rotation,
                            current.block.as_ref().unwrap().clone(),
                            if instant_block {
                                current.config.clone()
                            } else {
                                None
                            },
                        );
                        drop(current);
                        construction_calls::begin_place(
                            world,
                            &mut crate::entities::UnitCombatAccess::new(units),
                            combat,
                            frame,
                            Some(&builder),
                            result,
                            self.team,
                            x,
                            y,
                            rotation,
                            config,
                            Some(self),
                        )?;
                        current = current_handle.borrow_mut();
                        if !network_client
                            && world
                                .resolve_block(current.block.as_ref().unwrap())
                                .instant_build
                        {
                            self.plans.pop_front();
                            continue;
                        }
                    } else {
                        current.stuck = true;
                    }
                } else {
                    let current = self.plans.pop_front().unwrap();
                    self.plans.push_back(current);
                    continue;
                }
            } else if !current.initialized
                && current.breaking
                && Build::valid_break(
                    &crate::world::build::BuildEnvironment {
                        state: &*frame.state,
                        fog: &*frame.fog,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked,
                        sun_id: crate::content::Planets::SUN,
                    }
                    .context(world, units),
                    self.team,
                    current.x,
                    current.y,
                )
            {
                let (x, y) = (current.x, current.y);
                drop(current);
                construction_calls::begin_break(
                    world,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    combat,
                    frame,
                    Some(&builder),
                    self.team,
                    x,
                    y,
                    Some(self),
                )?;
                current = current_handle.borrow_mut();
            } else {
                self.plans.pop_front();
                continue;
            }
            let construction_id = |world: &World| {
                world
                    .resolve_tile(&tile_reference)
                    .build_id()
                    .filter(|id| world.construction.states.contains_key(id))
            };
            if !current.initialized && construction_id(world).is_some() {
                let mut event = crate::game::event_type::BuildSelectEvent::new(
                    tile_reference.clone(),
                    self.team,
                    self.unit_ref(),
                    current.breaking,
                );
                drop(current);
                frame.fire_combat_event(world, units, combat, &mut event, Some(self), None, None)?;
                current = current_handle.borrow_mut();
                current.initialized = true;
            }
            let Some(id) = construction_id(world) else {
                continue;
            };
            let entity = world.buildings[&id].object_ref();
            let actor = ConstructActor {
                id: self.id,
                unit: builder.clone(),
                team: self.team,
                is_player: self.is_player(),
            };
            let build_cost = world.construction.states[&id].build_cost;
            let bs = 1.0 / build_cost
                * units.unit_type(self.type_id).build_speed
                * self.build_speed_multiplier
                * frame.state.rules.build_speed(self.team);
            if current.breaking {
                let capacity = core.as_ref().map_or(0, |reference| {
                    match crate::world::blocks::distribution::state_refs::state(
                        world, units, reference, Some(self), None,
                    ) {
                        Some(LogisticsState::Core(core)) => core.storage_capacity,
                        _ => unreachable!("Team core points at a CoreBuild"),
                    }
                });
                let unlocked: Vec<_> = world
                    .items
                    .iter()
                    .map(|item| {
                        item.unlocked_now_host_rules(
                            frame.state.is_campaign(),
                            network_client,
                            &frame.state.rules.researched,
                        )
                    })
                    .collect();
                drop(current);
                ConstructRuntime::deconstruct(
                    world,
                    id,
                    actor,
                    core.as_ref(),
                    capacity,
                    bs,
                    &unlocked,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    Some(self),
                )?;
                current = current_handle.borrow_mut();
            } else if allow {
                let target = &world.construction.states[&id].current;
                let team = world.buildings[&id].team;
                let placed = frame.state.teams.get(team).map_or(0, |data| data.get_count(target));
                let over = world.resolve_block(target).is_over_placement_limit(
                    team,
                    &frame.state.rules,
                    frame.state.is_campaign(),
                    placed,
                );
                let config = current.config.clone();
                drop(current);
                ConstructRuntime::construct(
                    world,
                    id,
                    actor,
                    core.as_ref(),
                    bs,
                    config,
                    over,
                    network_client,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    Some(self),
                )?;
                current = current_handle.borrow_mut();
            }
            // ConstructBuild can be replaced by a synchronous finish RPC before
            // BuilderComp reads its progress (threshold and infinite-resource cases).
            let progress = if world
                .buildings
                .get(&entity.id())
                .is_some_and(|build| build.reference == entity)
            {
                world.construction.states[&entity.id()].progress
            } else {
                crate::world::building_ref::find_in_unit(self, &entity)
                    .or_else(|| world.building_ref_parts(units).find_payload(&entity))
                    .unwrap()
                    .construction
                    .as_deref()
                    .unwrap()
                    .progress
            };
            current.stuck = Mathf::equal(current.progress, progress);
            current.progress = progress;
        }
        Ok(())
    }
}
impl Unit {
    pub fn draw_building_beam(
        &self,
        px: f32,
        py: f32,
        definition: &UnitType,
        world: &World,
        rules: &Rules,
        editor: bool,
        time: f32,
        animate_shields: bool,
        draw: &mut crate::graphics::DrawList,
    ) {
        use crate::{
            arc::math::{Angles, Mathf},
            graphics::{Drawf, Layer, pal::Pal},
        };
        let active = self.actively_building(definition, world, rules, editor);
        if !active && self.last_active_plan.is_none() {
            return;
        }
        draw.z = Layer::FLYING_UNIT;
        let plan = if active {
            self.plans.front().unwrap().borrow()
        } else {
            self.last_active_plan.as_ref().unwrap().borrow()
        };
        let Some(tile) = world.tile(plan.x, plan.y) else {
            return;
        };
        if !self.within(
            plan.draw_x(world),
            plan.draw_y(world),
            if rules.infinite_resources {
                f32::MAX
            } else {
                definition.build_range
            },
        ) {
            return;
        }
        let size = if plan.breaking {
            if active {
                world.resolve_block(&tile.block).size
            } else {
                self.last_build_size
            }
        } else {
            world.resolve_block(plan.block.as_ref().unwrap()).size
        };
        let (tx, ty) = (plan.draw_x(world), plan.draw_y(world));
        draw.stroke = 1.0;
        draw.color = if plan.breaking {
            Pal::REMOVE
        } else {
            Pal::ACCENT
        };
        draw.z = Layer::BUILD_BEAM;
        draw.color.a = self.build_alpha;
        if !active
            && !tile
                .build_id()
                .is_some_and(|id| world.construction.states.contains_key(&id))
        {
            let radius = size as f32 * 4.0;
            draw.rect(tx - radius, ty - radius, radius * 2.0, radius * 2.0);
        }
        Drawf::build_beam(draw, px, py, tx, ty, size as f32 * 4.0, animate_shields);
        let radius = 1.8 + Mathf::absin(time, 2.2, 1.1);
        let rotation = self.rotation + 45.0;
        draw.quad(
            [
                [-radius, -radius],
                [radius, -radius],
                [radius, radius],
                [-radius, radius],
            ]
            .map(|[x, y]| {
                [
                    px + Angles::trnsx_xy(rotation, x, y),
                    py + Angles::trnsy_xy(rotation, x, y),
                ]
            }),
        );
        draw.reset();
        draw.z = Layer::FLYING_UNIT;
    }
}
