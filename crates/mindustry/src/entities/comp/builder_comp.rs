// Source: core/src/mindustry/entities/comp/BuilderComp.java
use super::unit_comp::Unit;
use crate::{
    core::World,
    entities::units::{BuildPlan, BuildPlanRef},
    game::Rules,
    type_::UnitType,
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
        if let Some(index) = self.plans.iter().position(|other| {
            let other = other.borrow();
            other.x == x && other.y == y
        }) {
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
        if let Some(index) = self.plans.iter().position(|plan| {
            let plan = plan.borrow();
            plan.x == x && plan.y == y && plan.breaking == breaking
        }) {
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
            let plan = plan.borrow();
            let Some(tile) = world.tile(plan.x, plan.y) else {
                return false;
            };
            let build = tile.build_id().and_then(|id| world.buildings.get(&id));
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
    pub fn should_skip_build(
        &self,
        plan: &BuildPlan,
        inventory: Option<&crate::world::modules::ItemModule>,
        world: &World,
        rules: &Rules,
    ) -> bool {
        if rules.is_infinite_resources(self.team)
            || plan.breaking
            || inventory.is_none()
            || plan.is_rotation(self.team, world)
            || plan.is_derelict_repair(world, rules)
        {
            return false;
        }
        let items = inventory.unwrap();
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        plan.stuck && block.requirements.iter().any(|stack| {
            let stack = stack.borrow();
            !items.has_amount(stack.item.as_ref().unwrap(), stack.amount)
        }) || block.requirements.iter().any(|stack| {
            let stack = stack.borrow();
            !items.has_amount(stack.item.as_ref().unwrap(), stack.amount.min(15))
                && crate::arc::math::Mathf::round(stack.amount as f32 * rules.build_cost_multiplier) > 0
        })
    }
}

impl Unit {
    fn construct_actor(&self) -> crate::world::blocks::construct_block::ConstructActor {
        crate::world::blocks::construct_block::ConstructActor {
            id: self.id,
            unit: self.unit_ref(),
            team: self.team,
            is_player: self.is_player(),
        }
    }

    /// Call.beginPlace / Call.beginBreak. Read the arguments before callbacks,
    /// then run the authoritative body before writing the generated packet.
    fn begin_build_plan(
        &mut self,
        plan: std::cell::RefMut<'_, BuildPlan>,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        use crate::{
            entities::UnitCombatAccess,
            io::{player_serialization, type_io::{self, Object}},
            net::{rpc::RpcPacket, rpc_schema::RpcId},
            world::build::Build,
        };
        let team = self.team;
        let (x, y, rotation) = (plan.x, plan.y, plan.rotation);
        let block = (!plan.breaking).then(|| plan.block.as_ref().unwrap().clone());
        let config = if block.as_ref().is_some_and(|b| world.resolve_block(b).instant_build) {
            plan.config.clone()
        } else {
            None
        };
        drop(plan);
        let rpc = if block.is_some() { RpcId::BeginPlace } else { RpcId::BeginBreak };
        if frame.services.net.invokes_locally(rpc) {
            let actor = Some(self.construct_actor());
            let mut access = UnitCombatAccess::new(units);
            if let Some(result) = &block {
                Build::begin_place(
                    world, &mut access, actor, result.clone(), team, x, y, rotation,
                    config.clone(), combat, frame, Some(self),
                )?;
            } else {
                Build::begin_break(
                    world, &mut access, actor, team, x, y, combat, frame, Some(self),
                )?;
            }
        }
        if frame.services.net.transmits(rpc) {
            let packet = RpcPacket::new(rpc, |output| {
                player_serialization::write_unit_reference_with_detached(
                    output, Some(&self.reference), world, units, frame.services.player_units,
                    Some(&*self),
                )?;
                if let Some(result) = &block {
                    output.write_i16(result.id())?;
                }
                output.write_u8(team)?;
                output.write_i32(x)?;
                output.write_i32(y)?;
                if block.is_some() {
                    output.write_i32(rotation)?;
                    type_io::write_object(
                        output,
                        config.as_deref().unwrap_or(&Object::Null),
                        &|reference| {
                            world.resolve_building_ref_with_detached(
                                units, reference, &[], &[&*self], &[],
                            ).tile
                        },
                    )?;
                }
                Ok(())
            })?;
            frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }

    /// Runs BuilderComp at its generated component-order position, just after velocity.
    pub fn update_build_logic(
        &mut self,
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
        headless: bool,
        network_client: bool,
    ) -> std::io::Result<()> {
        use crate::{
            arc::math::Mathf,
            world::{
                blocks::{
                    construct_block::ConstructRuntime,
                    storage::core_lifecycle::core_state_in_world,
                },
                build::Build,
            },
        };
        let definition = units.resolve_unit_type(self.type_ref());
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
                    &frame.state.rules.borrow(),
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
        let range = if frame.state.rules.borrow().infinite_resources {
            f32::MAX
        } else {
            definition.build_range
        };
        let infinite = frame.state.rules.borrow().is_infinite_resources(self.team);
        self.build_counter += delta;
        if !self.build_counter.is_finite() {
            self.build_counter = 0.0;
        }
        self.build_counter = self.build_counter.min(10.0);
        let instant = frame.state.rules.borrow().instant_build && frame.state.rules.borrow().infinite_resources;
        let max_per_frame = if instant { self.plans.len() } else { 10 };
        // BuilderComp keeps the same CoreBuild across all attempts in this update.
        let core = frame.state.teams.cores(self.team).first().cloned();
        if core.is_none() && !infinite {
            return Ok(());
        }
        let core_items = |world: &World, units: &crate::entities::UnitWorld| {
            core.as_ref().map(|reference| {
                world.resolve_building_ref(units, reference, None)
                    .items.as_ref().unwrap().share()
            })
        };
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
            let items = core_items(world, units);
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
                    if within && !self.should_skip_build(
                        &plan, items.as_ref(), world, &frame.state.rules.borrow(),
                    ) {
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
            let tile_ref = tile.object_ref();
            let tile_block = world.resolve_block(&tile.block);
            let (tx, ty) = (tile.drawx(tile_block), tile.drawy(tile_block));
            self.build_alpha = 1.0;
            if current.breaking {
                self.last_build_size = tile_block.size;
            }
            if !self.within(tx, ty, range) {
                continue;
            }
            if !headless {
                frame.services.sound_loop_at("loopBuild", tx, ty, 1.3, 1.0);
            }
            let allow = current.block.as_ref().is_some_and(|reference| {
                let block = world.resolve_block(reference);
                frame.state.is_editor()
                    || (frame.state.rules.borrow().waves
                        && self.team == frame.state.rules.borrow().wave_team
                        && block.is_visible(
                            &frame.state.rules.borrow(),
                            Some(&visibility),
                            advanced_launch_pad_unlocked,
                        ))
                    || (block.unlocked_now_host_rules(
                        frame.state.is_campaign(),
                        network_client,
                        &frame.state.rules.borrow().researched,
                    ) && block.environment_buildable(
                        Some(frame.state.rules.borrow().planet),
                        crate::content::Planets::SUN,
                    ) && block.is_placeable(
                        &frame.state.rules.borrow(),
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
                            || building.tile_ref() != &tile_ref))
                {
                    self.plans.pop_front();
                    continue;
                }
            } else if !current.initialized
                && !current.breaking
                && allow
                && Build::valid_place_ignore_units(
                    &crate::world::build::BuildEnvironment {
                        state: &*frame.state,
                        fog: &*frame.fog,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked,
                        sun_id: crate::content::Planets::SUN,
                    }
                    .context(world, units),
                    current.block.as_ref().unwrap(),
                    self.team,
                    current.x,
                    current.y,
                    current.rotation,
                    true,
                    true,
                )
            {
                let block = world.resolve_block(current.block.as_ref().unwrap());
                if Build::check_no_unit_overlap_with(
                    block,
                    current.x,
                    current.y,
                    world,
                    units,
                    Some(self),
                ) {
                    let derelict = world.build(current.x, current.y).is_some_and(|build| {
                        build.team == 0
                            && current.block.as_ref() == Some(&build.block)
                            && block.allow_derelict_repair
                            && frame.state.rules.borrow().derelict_repair
                    });
                    let has_all = infinite
                        || current.is_rotation(self.team, world)
                        || derelict
                        || block.requirements.iter().all(|stack| {
                            let stack = stack.borrow();
                            items.as_ref().unwrap().has_amount(
                                stack.item.as_ref().unwrap(),
                                Mathf::round(
                                    stack.amount as f32
                                        * frame.state.rules.borrow().build_cost_multiplier,
                                )
                                .min(1),
                            )
                        });
                    if has_all {
                        self.begin_build_plan(current, world, units, combat, frame)?;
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
                self.begin_build_plan(current, world, units, combat, frame)?;
                current = current_handle.borrow_mut();
            } else {
                self.plans.pop_front();
                continue;
            }
            if !current.initialized && world.resolve_tile(&tile_ref).build_id()
                .is_some_and(|id| world.construction.states.contains_key(&id))
            {
                let mut event = crate::game::event_type::BuildSelectEvent::new(
                    tile_ref.clone(), self.team, self.unit_ref(), current.breaking,
                );
                drop(current);
                frame.fire_event(world, units, combat, &mut event, Some(self), None)?;
                current = current_handle.borrow_mut();
                current.initialized = true;
            }
            // Selection listeners can change the construction on this very tile.
            let Some(target) = world.tile_build_ref(&tile_ref)
                .filter(|reference| world.construction.states.contains_key(&reference.id()))
            else {
                continue;
            };
            let id = target.id();
            let build_cost = world.construction.states[&id].build_cost;
            let bs = 1.0 / build_cost
                * units.resolve_unit_type(self.type_ref()).build_speed
                * self.build_speed_multiplier
                * frame.state.rules.borrow().build_speed(self.team);
            let mut inventory = core_items(world, units);
            if current.breaking {
                let capacity = core.as_ref().map_or(0, |reference| {
                    core_state_in_world(world, units, reference).storage_capacity
                });
                let unlocked: Vec<_> = world
                    .items
                    .iter()
                    .map(|item| {
                        item.unlocked_now_host_rules(
                            frame.state.is_campaign(),
                            network_client,
                            &frame.state.rules.borrow().researched,
                        )
                    })
                    .collect();
                drop(current);
                ConstructRuntime::deconstruct(
                    world,
                    id,
                    self.construct_actor(),
                    inventory.as_mut(),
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
                let config = current.config.clone();
                drop(current);
                ConstructRuntime::construct(
                    world,
                    id,
                    self.construct_actor(),
                    inventory.as_mut(),
                    bs,
                    config,
                    network_client,
                    combat,
                    &mut crate::entities::UnitCombatAccess::new(units),
                    frame,
                    Some(self),
                )?;
                current = current_handle.borrow_mut();
            }
            // Finish may replace the building before the plan reads entity.progress.
            let progress = match world.building_owned_state(&target) {
                Some(owned) => owned.construction.as_deref().unwrap().progress,
                None => world.construction.states[&target.id()].progress,
            };
            current.stuck = Mathf::equal(current.progress, progress);
            current.progress = progress;
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub enum BuilderEvent {
    Selected {
        tile: crate::TilePosition,
        team: crate::TeamId,
        unit: crate::EntityId,
        breaking: bool,
    },
    BuildSound {
        x: f32,
        y: f32,
        volume: f32,
    },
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
