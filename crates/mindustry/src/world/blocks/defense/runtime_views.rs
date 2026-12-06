// Source: core/src/mindustry/world/blocks/defense (drawing, stats and read-only views)
use super::{
    ForceBuild, MendBuild, OverdriveBuild, ShieldWallBuild, Wall, WallBuild,
    runtime::{DefenseBlock, DefensePayloadState, DefenseRuntime, DefenseState},
    runtime_execution::neighbor_bits,
    turrets::runtime::TurretRuntime,
};
use crate::{
    EntityId, TeamId,
    arc::graphics::Color,
    core::World,
    entities::UnitWorld,
    graphics::draw::{DrawList, TextureRegion},
    world::{Block, Building},
};

impl DefenseRuntime {
    pub fn build_turret_status(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        tick: f64,
    ) -> Option<crate::world::meta::BlockStatus> {
        let DefenseState::BuildTurret(state) = world.defense.states.get(&building.id)? else {
            return None;
        };
        Some(if state.base.activation_timer > 0.0 {
            crate::world::meta::BlockStatus::Inactive
        } else {
            let block = world.resolve_block(&building.block);
            let should_consume = !units.resolve_ref(world, &state.unit, None).plans.is_empty()
                && !building.is_heal_suppressed(block.suppressable, world.time);
            building.status(tick, should_consume, true)
        })
    }
    pub fn generated_icons(
        &self,
        block: &Block,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let definition = self.blocks.get(&block.reference().object_id())?;
        let config = definition.borrow();
        match &*config {
            DefenseBlock::Thruster(config) => Some(vec![
                regions.region(&block.name),
                regions.region(&format!("{}-top", block.name)),
            ]),
            DefenseBlock::Regen(config) => Some(config.icons(block, regions)),
            DefenseBlock::RepairTurret(config) => Some(config.icons(block, regions)),
            DefenseBlock::BuildTurret(_) => Some(vec![
                Self::build_turret_base_region(block, regions),
                regions.region(&block.name),
            ]),
            DefenseBlock::Radar(config) => Some(vec![
                regions.region(&format!("{}-base", block.name)),
                regions.region(&block.name),
            ]),
            DefenseBlock::TargetDummy(config) => {
                let preview = format!("{}-preview", block.name);
                Some(vec![regions.region(if regions.has_region(&preview) {
                    &preview
                } else {
                    &block.name
                })])
            }
            _ => None,
        }
    }
    pub fn outline_regions(
        &self,
        block: &Block,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let definition = self.blocks.get(&block.reference().object_id())?;
        let config = definition.borrow();
        match &*config {
            DefenseBlock::Regen(config) => Some(config.drawer.outline_regions(block, regions)),
            _ => None,
        }
    }
    /// RepairTurret.draw mutates the original offset and lastEnd used by its next update.
    pub fn draw_repair_turret(
        world: &mut World,
        units: &UnitWorld,
        id: EntityId,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        lod: &crate::graphics::Lod,
    ) -> bool {
        let building = &world.buildings[&id];
        let Some(definition) = world.defense.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = definition.borrow();
        let DefenseBlock::RepairTurret(config) = &*config else {
            return false;
        };
        let DefenseState::RepairTurret(state) = &world.defense.states[&id] else {
            unreachable!()
        };
        let target = state.target.as_ref().map(|reference| {
            crate::world::blocks::units::repair_turret_render::beam_target(
                units.resolve_ref(world, reference, None),
            )
        });
        let block = world.blocks.resolve(&building.block);
        let DefenseState::RepairTurret(state) = world.defense.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.draw(
            building, block, config, target, regions, world.time, draw, lod,
        );
        true
    }
    fn build_turret_base_region(
        block: &Block,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> TextureRegion {
        let base = format!("{}-base", block.name);
        regions.region(&if regions.has_region(&base) {
            base
        } else {
            format!("block-{}", block.size)
        })
    }
    fn draw_build_turret_fields(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        config: &super::build_turret::BuildTurret,
        state: &super::build_turret::BuildTurretBuild,
        regions: &dyn crate::graphics::draw::RegionSource,
        rules: &crate::game::Rules,
        editor: bool,
        animate_shields: bool,
        draw: &mut DrawList,
    ) {
        let block = world.resolve_block(&building.block);
        let glow = regions.region(&format!("{}-glow", block.name));
        state.draw(
            building,
            config,
            &Self::build_turret_base_region(block, regions),
            &regions.region(&block.name),
            regions.is_found(&glow).then_some(&glow),
            draw,
        );
        if building.efficiency > 0.0 {
            use crate::arc::math::{Angles, Mathf};
            let unit = units.resolve_ref(world, &state.unit, None);
            let definition = units.resolve_unit_type(unit.type_ref());
            if !unit.actively_building(definition, world, rules, editor)
                && unit.last_active_plan.is_none()
            {
                return;
            }
            draw.z = crate::graphics::Layer::FLYING_UNIT;
            draw.defer_builder_plan(&state.unit);
            if definition.draw_build_beam {
                let focus = definition.build_beam_offset + Mathf::absin(world.time, 3.0, 0.6);
                unit.draw_building_beam(
                    unit.x + Angles::trnsx(unit.rotation, focus),
                    unit.y + Angles::trnsy(unit.rotation, focus),
                    definition,
                    world,
                    rules,
                    editor,
                    world.time,
                    animate_shields,
                    draw,
                );
            }
        }
    }
    pub fn draw_build_turret_place(
        config: &super::build_turret::BuildTurret,
        block: &Block,
        x: i32,
        y: i32,
        fog: bool,
        draw: &mut DrawList,
    ) {
        use crate::graphics::{Drawf, Pal};
        let (x, y) = (x as f32 * 8.0 + block.offset, y as f32 * 8.0 + block.offset);
        Drawf::dash_circle(draw, x, y, config.base.range, Pal::PLACING);
        if config.base.fog_radius_multiplier < 0.99 && fog {
            Drawf::dash_circle(
                draw, x, y, config.base.range * config.base.fog_radius_multiplier,
                Pal::LIGHTISH_GRAY,
            );
        }
    }
    /// Full draw overrides which replace Building.draw; additive overlays retain their separate pass.
    pub fn draw_building(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        rules: &crate::game::Rules,
        editor: bool,
        animate_shields: bool,
    ) -> bool {
        let Some(definition) = world.defense.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = definition.borrow();
        let block = world.resolve_block(&building.block);
        match (&*config, &world.defense.states[&building.id]) {
            (DefenseBlock::BuildTurret(config), DefenseState::BuildTurret(state)) => {
                Self::draw_build_turret_fields(
                    world, units, building, config, state, regions, rules, editor,
                    animate_shields, draw,
                );
            }
            (DefenseBlock::Door(config), DefenseState::Door(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (DefenseBlock::AutoDoor(config), DefenseState::AutoDoor(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (DefenseBlock::Thruster(config), DefenseState::Wall { .. }) => config.draw_cached(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-top", block.name)),
                draw,
            ),
            (DefenseBlock::Radar(config), DefenseState::Radar(state)) => state.draw(
                building,
                config,
                &regions.region(&format!("{}-base", block.name)),
                &regions.region(&block.name),
                &regions.region(&format!("{}-glow", block.name)),
                world.time,
                draw,
            ),
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                let mut context = crate::world::draw::DrawContext {
                    world,
                    building,
                    block: world.resolve_block(&building.block),
                    warmup: state.warmup,
                    total_progress: state.total_time,
                    progress: 0.0,
                    heat: 0.0,
                    heat_fraction: 0.0,
                    heat_requirement: 0.0,
                    lod,
                    side_heat: [0.0; 4],
                    liquid_drop: None,
                    output_liquids: &[],
                    liquid_output_directions: &[],
                };
                state.draw(config, &mut context, regions, draw, random);
            }
            _ => return false,
        }
        true
    }
    /// Building.drawCached / draw on the selected original Building and subclass state.
    pub(crate) fn draw_world_phase(
        world: &mut World,
        units: &mut UnitWorld,
        reference: &crate::world::BuildingRef,
        regions: &impl crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        phase: crate::world::blocks::distribution::payload_render::PayloadDrawPhase,
        context: &crate::graphics::block_draw::BuildingDrawContext<'_>,
    ) -> bool {
        use crate::world::building_ref::{BuildingRefTarget, with_building_ref};
        let building = world.resolve_building_ref(units, reference, None);
        if !world.defense.handles(&building.block) {
            return false;
        }
        with_building_ref(world, units, reference, |target, world, units| {
            match target {
                BuildingRefTarget::Live(id) => {
                    // Borrow only the actual draw state; pickup's reset hooks do not run.
                    let mut state = DefensePayloadState {
                        defense: world.defense.states.remove(&id),
                        turret: world.defense.turrets.states.remove(&id),
                        point: world.defense.turrets.point_states.remove(&id),
                        tractor: world.defense.turrets.tractor_states.remove(&id),
                    };
                    let handled = Self::draw_phase_fields(
                        world, &world.buildings[&id], &mut state, regions, draw, random,
                        lod, phase, context.delta, context.animate_shields, units,
                        context.rules, context.editor, context.paused, context.ui_scale,
                        context.display,
                    );
                    world.defense.restore_payload_state(id, state);
                    handled
                }
                BuildingRefTarget::Payload(payload) => Self::draw_phase_fields(
                    world, &payload.build, payload.defense.as_deref_mut().unwrap(),
                    regions, draw, random, lod, phase, context.delta,
                    context.animate_shields, units, context.rules, context.editor,
                    context.paused, context.ui_scale, context.display,
                ),
            }
        })
    }
    /// Building.payloadDraw over the exact carried subclass state and its original Building.
    pub fn draw_payload(
        world: &World,
        building: &mut Building,
        state: &mut DefensePayloadState,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        delta: f32,
        animate_shields: bool,
        units: &UnitWorld,
        rules: &crate::game::Rules,
        editor: bool,
        paused: bool,
        ui_scale: f32,
        display: &dyn super::target_dummy::TargetDummyDisplay,
    ) -> bool {
        Self::draw_phase_fields(
            world, building, state, regions, draw, random, lod,
            crate::world::blocks::distribution::payload_render::PayloadDrawPhase::Complete,
            delta, animate_shields, units, rules, editor, paused, ui_scale, display,
        )
    }
    fn draw_phase_fields(
        world: &World,
        building: &Building,
        state: &mut DefensePayloadState,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        phase: crate::world::blocks::distribution::payload_render::PayloadDrawPhase,
        delta: f32,
        animate_shields: bool,
        units: &UnitWorld,
        rules: &crate::game::Rules,
        editor: bool,
        paused: bool,
        ui_scale: f32,
        display: &dyn super::target_dummy::TargetDummyDisplay,
    ) -> bool {
        if !world.defense.handles(&building.block) {
            return false;
        }
        let block = world.resolve_block(&building.block);
        let previous_z = draw.z;
        if phase.cached() && block.draw_cached {
            draw.z = block.building_cache_layer.layer();
            let configuration = world
                .defense
                .blocks
                .get(&building.block.object_id())
                .map(|definition| definition.borrow());
            let cached = match (configuration.as_deref(), state.defense.as_ref()) {
                (Some(DefenseBlock::Wall(config)), Some(DefenseState::Wall { bits, .. })) => {
                    WallBuild::draw_cached_fields(
                        building,
                        config,
                        block,
                        *bits,
                        regions,
                        draw,
                        |building, draw| {
                            crate::graphics::BlockRenderer::draw_building_default(
                                building, block, regions, draw,
                            )
                        },
                    );
                    true
                }
                (
                    Some(DefenseBlock::ShieldWall(config)),
                    Some(DefenseState::ShieldWall { bits, .. }),
                ) => {
                    WallBuild::draw_cached_fields(
                        building,
                        &config.wall,
                        block,
                        *bits,
                        regions,
                        draw,
                        |building, draw| {
                            crate::graphics::BlockRenderer::draw_building_default(
                                building, block, regions, draw,
                            )
                        },
                    );
                    true
                }
                (Some(DefenseBlock::Thruster(config)), Some(DefenseState::Wall { .. })) => {
                    config.draw_cached(
                        building,
                        &regions.region(&block.name),
                        &regions.region(&format!("{}-top", block.name)),
                        draw,
                    );
                    true
                }
                (Some(DefenseBlock::Mend(_)), Some(DefenseState::Mend { .. })) => {
                    crate::graphics::BlockRenderer::draw_building_default(
                        building, block, regions, draw,
                    );
                    true
                }
                _ => false,
            };
            if !cached {
                Self::draw_payload_dynamic(
                    world,
                    building,
                    state,
                    regions,
                    draw,
                    random,
                    lod,
                    delta,
                    animate_shields,
                    units,
                    rules,
                    editor,
                    paused,
                    ui_scale,
                    display,
                );
            }
        }
        if phase.dynamic() && block.draw_dynamic {
            draw.z = previous_z;
            Self::draw_payload_dynamic(
                world,
                building,
                state,
                regions,
                draw,
                random,
                lod,
                delta,
                animate_shields,
                units,
                rules,
                editor,
                paused,
                ui_scale,
                display,
            );
        }
        true
    }
    pub fn fog_radius(&self, building: &Building, block: &Block) -> Option<f32> {
        let definition = self.blocks.get(&building.block.object_id())?;
        let config = definition.borrow();
        let DefenseBlock::Radar(_) = &*config else {
            return None;
        };
        let DefenseState::Radar(state) = &self.states[&building.id] else {
            unreachable!()
        };
        Some(state.fog_radius(block))
    }
    pub fn in_fog_to(&self, building: &Building, viewer: TeamId) -> Option<bool> {
        let definition = self.blocks.get(&building.block.object_id())?;
        let config = definition.borrow();
        let DefenseBlock::BaseShield(_) = &*config else {
            return None;
        };
        let DefenseState::BaseShield(state) = &self.states[&building.id] else {
            unreachable!()
        };
        Some(state.in_fog_to(viewer))
    }
    pub fn draw_target_dummy(
        &self,
        world: &World,
        units: &UnitWorld,
        id: EntityId,
        regions: &dyn crate::graphics::draw::RegionSource,
        display: &dyn super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
        lod: &crate::graphics::Lod,
        draw: &mut DrawList,
    ) -> bool {
        let building = &world.buildings[&id];
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = definition.borrow();
        let DefenseBlock::TargetDummy(config) = &*config else {
            return false;
        };
        let DefenseState::TargetDummy(state) = &self.states[&id] else {
            unreachable!()
        };
        Self::draw_target_dummy_fields(
            world, units, building, config, state, regions, display, ui_scale, lod, draw,
        );
        true
    }
    pub fn draw_target_dummy_fields(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        config: &super::target_dummy::TargetDummy,
        state: &super::target_dummy::TargetDummyBuild,
        regions: &dyn crate::graphics::draw::RegionSource,
        display: &dyn super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
        lod: &crate::graphics::Lod,
        draw: &mut DrawList,
    ) {
        let unit = state
            .unit
            .as_ref()
            .map(|reference| units.resolve_ref(world, reference, None));
        let definition = units.resolve_unit_type(&config.unit_type);
        let flying_layer = match unit {
            Some(unit) => units.resolve_unit_type(unit.type_ref()).flying_layer,
            None => definition.flying_layer,
        };
        let block = world.resolve_block(&building.block);
        let tether_name = format!("{}-tether", block.name);
        let end_name = format!("{}-tether-end", block.name);
        let tether = regions.region(if regions.has_region(&tether_name) {
            &tether_name
        } else {
            &block.name
        });
        let end = regions.region(if regions.has_region(&end_name) {
            &end_name
        } else {
            &block.name
        });
        state.draw_overlay(
            building,
            config,
            block,
            unit,
            definition.ground_layer,
            definition.hit_size,
            flying_layer,
            Some(&tether),
            &end,
            crate::game::Team::get(building.team as i32).color,
            lod,
            ui_scale,
            display,
            draw,
        );
    }
    pub fn outputs_items(&self, block: &crate::ctype::ContentRef) -> Option<bool> {
        if self.turrets.blocks.contains_key(&block.object_id()) {
            return Some(false);
        }
        let definition = self.blocks.get(&block.object_id())?;
        let config = definition.borrow();
        match &*config {
            DefenseBlock::Mend(_)
            | DefenseBlock::Overdrive(_)
            | DefenseBlock::Force(_)
            | DefenseBlock::Regen(_) => Some(false),
            DefenseBlock::Wall(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::TargetDummy(_)
            | DefenseBlock::Radar(_)
            | DefenseBlock::BaseShield(_)
            | DefenseBlock::Shockwave(_) => None,
            DefenseBlock::Thruster(_) | DefenseBlock::Door(_) | DefenseBlock::AutoDoor(_) => None,
            DefenseBlock::ShockMine(_)
            | DefenseBlock::RepairTower(_)
            | DefenseBlock::BuildTurret(_)
            | DefenseBlock::RepairTurret(_) => None,
        }
    }
    /// Turret.rotatedOutput override; BaseTurret-derived Point/Tractor inherit Block.
    pub fn rotated_output(
        &self,
        block: &crate::ctype::ContentRef,
        _x: i32,
        _y: i32,
    ) -> Option<bool> {
        self.turrets
            .blocks
            .contains_key(&block.object_id())
            .then_some(false)
    }
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &crate::entities::units::BuildPlan,
        _plans: &[&crate::entities::units::BuildPlan],
        plan_team: Option<TeamId>,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let context = crate::world::draw::PlanContext {
            world,
            block,
            x: plan.x as f32 * 8.0 + block.offset,
            y: plan.y as f32 * 8.0 + block.offset,
            rotation: plan.rotation,
            plan_team,
            output_liquids: &[],
            liquid_output_directions: &[],
        };
        let object_id = block.reference().object_id();
        if let Some(definition) = self.turrets.blocks.get(&object_id) {
            definition
                .borrow()
                .drawer
                .draw_plan(&context, regions, draw);
            return true;
        }
        let Some(definition) = self.blocks.get(&object_id) else {
            return false;
        };
        let config = definition.borrow();
        match &*config {
            DefenseBlock::Door(_) => {
                let open = matches!(
                    plan.config.as_deref(),
                    Some(crate::io::type_io::Object::Boolean(true))
                );
                let region = regions.region(&if open {
                    format!("{}-open", block.name)
                } else {
                    block.name.clone()
                });
                draw.sprite(
                    &region.name,
                    context.x,
                    context.y,
                    region.width * region.scale,
                    region.height * region.scale,
                    0.0,
                );
            }
            DefenseBlock::Regen(config) => config.draw_plan_region(&context, regions, draw),
            DefenseBlock::Thruster(config) => config.draw_plan_region(
                context.x,
                context.y,
                plan.rotation,
                &regions.region(&block.name),
                &regions.region(&format!("{}-top", block.name)),
                draw,
            ),
            _ => return false,
        }
        true
    }
    /// Ranged.range in world units; only source classes implementing Ranged participate.
    pub fn range(
        &self,
        building: &Building,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) -> Option<f32> {
        if let Some(range) = self.turrets.range(building, bullets) {
            return Some(range);
        }
        let definition = self.blocks.get(&building.block.object_id())?;
        let config = definition.borrow();
        match &*config {
            DefenseBlock::BuildTurret(config) => Some(config.base.range),
            DefenseBlock::RepairTurret(config) => Some(config.repair_radius),
            DefenseBlock::RepairTower(config) => Some(config.range),
            DefenseBlock::Mend(config) => Some(config.range),
            DefenseBlock::Overdrive(config) => Some(config.range),
            DefenseBlock::Force(config) => {
                let DefenseState::Force {
                    phase_heat, radscl, ..
                } = &self.states[&building.id]
                else {
                    unreachable!()
                };
                Some((config.radius + phase_heat * config.phase_radius_boost) * radscl)
            }
            DefenseBlock::Wall(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::TargetDummy(_)
            | DefenseBlock::Radar(_)
            | DefenseBlock::BaseShield(_)
            | DefenseBlock::Shockwave(_)
            | DefenseBlock::Regen(_) => None,
            DefenseBlock::Thruster(_) | DefenseBlock::Door(_) | DefenseBlock::AutoDoor(_) => None,
            DefenseBlock::ShockMine(_) => None,
        }
    }
    pub fn sense(&self, building: &Building, access: crate::logic::LAccess) -> Option<f64> {
        self.sense_state(building, self.states.get(&building.id), access)
    }
    pub fn sense_state(
        &self,
        building: &Building,
        state: Option<&DefenseState>,
        access: crate::logic::LAccess,
    ) -> Option<f64> {
        use crate::logic::LAccess;
        if let Some(definition) = self.turrets.point_blocks.get(&building.block.object_id()) {
            let config = definition.borrow();
            if access == LAccess::Range {
                return Some((config.range / 8.0) as f64);
            }
        }
        if let Some(definition) = self.turrets.tractor_blocks.get(&building.block.object_id()) {
            let config = definition.borrow();
            if access == LAccess::Range {
                return Some((config.range / 8.0) as f64);
            }
        }
        let definition = self.blocks.get(&building.block.object_id())?;
        let config = definition.borrow();
        match (&*config, state, access) {
            (DefenseBlock::BuildTurret(config), _, LAccess::Range) => {
                Some((config.base.range / 8.0) as f64)
            }
            (DefenseBlock::Door(_), Some(DefenseState::Door(state)), LAccess::Enabled) => {
                Some(state.sense_enabled())
            }
            (DefenseBlock::AutoDoor(_), Some(DefenseState::AutoDoor(state)), LAccess::Enabled) => {
                Some(state.sense_enabled())
            }
            (
                DefenseBlock::Mend(config),
                Some(DefenseState::Mend { charge, .. }),
                LAccess::Progress,
            ) => Some((charge / config.reload).clamp(0.0, 1.0) as f64),
            (DefenseBlock::RepairTower(config), _, LAccess::Range) => {
                Some((config.range / 8.0) as f64)
            }
            (DefenseBlock::RepairTurret(config), _, LAccess::Range) => {
                Some((config.repair_radius / 8.0) as f64)
            }
            (DefenseBlock::Mend(config), _, LAccess::Range) => Some((config.range / 8.0) as f64),
            (DefenseBlock::Overdrive(config), _, LAccess::Range) => {
                Some((config.range / 8.0) as f64)
            }
            (DefenseBlock::Force(_), Some(DefenseState::Force { buildup, .. }), LAccess::Heat) => {
                Some(*buildup as f64)
            }
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    broken,
                    buildup,
                    phase_heat,
                    ..
                }),
                LAccess::Shield,
            ) => Some(if *broken {
                0.0
            } else {
                (config.shield_health + config.phase_shield_boost * phase_heat - buildup).max(0.0)
                    as f64
            }),
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    phase_heat, radscl, ..
                }),
                LAccess::Range,
            ) => Some(
                ((config.radius + phase_heat * config.phase_radius_boost) * radscl / 8.0) as f64,
            ),
            _ => None,
        }
    }
    pub fn append_stats(
        &self,
        stats: &mut crate::world::meta::Stats,
        block: &Block,
        bullets: &mut [crate::entities::bullet::BulletDefinition],
        liquids: &crate::type_::LiquidStore,
        strength_label: &str,
        status_none: &crate::type_::StatusEffectRef,
    ) -> bool {
        use crate::world::meta::{SpeedBoosterLiquids, Stat, StatUnit, StatValue};
        let wall_stats = |stats: &mut crate::world::meta::Stats, wall: &Wall| {
            if wall.chance_deflect > 0.0 {
                stats.add_value(Stat::BASE_DEFLECT_CHANCE, wall.chance_deflect);
            }
            if wall.lightning_chance > 0.0 {
                stats.add_number(
                    Stat::LIGHTNING_CHANCE,
                    wall.lightning_chance * 100.0,
                    StatUnit::PERCENT,
                );
                stats.add_value(Stat::LIGHTNING_DAMAGE, wall.lightning_damage);
            }
        };
        let object_id = block.reference().object_id();
        if let Some(definition) = self.blocks.get(&object_id) {
            let config = definition.borrow();
            match &*config {
                DefenseBlock::Wall(wall) => wall_stats(stats, wall),
                DefenseBlock::Thruster(config) => wall_stats(stats, &config.wall),
                DefenseBlock::Door(config) => wall_stats(stats, &config.wall),
                DefenseBlock::AutoDoor(config) => wall_stats(stats, &config.wall),
                DefenseBlock::ShieldWall(wall) => {
                    wall_stats(stats, &wall.wall);
                    stats.add_value(Stat::SHIELD_HEALTH, wall.shield_health);
                }
                DefenseBlock::Mend(mend) => {
                    stats.time_period = mend.use_time;
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        mend.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, mend.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::Overdrive(overdrive) => {
                    stats.time_period = overdrive.use_time;
                    stats.add(
                        Stat::SPEED_INCREASE,
                        StatValue::Text(format!(
                            "+{}%",
                            (overdrive.speed_boost * 100.0 - 100.0) as i32
                        )),
                    );
                    stats.add_number(Stat::RANGE, overdrive.range / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        overdrive.use_time / 60.0,
                        StatUnit::SECONDS,
                    );
                }
                DefenseBlock::Force(force) => {
                    if force.item_consumer.is_some() {
                        stats.time_period = force.phase_use_time;
                    }
                    stats.add_value(Stat::SHIELD_HEALTH, force.shield_health);
                    stats.add_number(Stat::RANGE, force.radius / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::REGENERATION_RATE,
                        force.cooldown_normal * 60.0,
                        StatUnit::PER_SECOND,
                    );
                    stats.add_number(
                        Stat::COOLDOWN_TIME,
                        (force.shield_health / force.cooldown_broken_base / 60.0) as i32 as f32,
                        StatUnit::SECONDS,
                    );
                }
                DefenseBlock::TargetDummy(_)
                | DefenseBlock::Radar(_)
                | DefenseBlock::BaseShield(_) => {}
                DefenseBlock::ShockMine(_) => {}
                DefenseBlock::Regen(config) => {
                    stats.time_period = config.optional_use_time;
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        config.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, config.range as f32, StatUnit::BLOCKS);
                }
                DefenseBlock::Shockwave(config) => {
                    stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
                    stats.add_value(Stat::DAMAGE, config.bullet_damage);
                    stats.add_number(Stat::RANGE, config.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::RepairTower(config) => config.append_stats(stats),
                DefenseBlock::RepairTurret(config) => {
                    config.append_stats(block, stats, liquids, strength_label)
                }
                DefenseBlock::BuildTurret(config) => {
                    stats.add_number(Stat::SHOOT_RANGE, config.base.range / 8.0, StatUnit::BLOCKS);
                    if config.base.activation_time > 0.0 {
                        stats.add_number(
                            Stat::ACTIVATION_TIME,
                            config.base.activation_time / 60.0,
                            StatUnit::SECONDS,
                        );
                    }
                    stats.add_percent(Stat::BUILD_SPEED, config.build_speed);
                }
            }
            return true;
        }
        if let Some(definition) = self.turrets.point_blocks.get(&object_id) {
            let config = definition.borrow();
            if let Some(coolant) = &config.coolant {
                stats.remove(&Stat::BOOSTER);
                stats.add(
                    Stat::BOOSTER,
                    StatValue::Boosters {
                        reload: config.reload,
                        max_used: coolant.amount(),
                        multiplier: config.coolant_multiplier,
                        base_reload: true,
                        liquids: SpeedBoosterLiquids::Consumer(coolant.consumer().clone()),
                    },
                );
            }
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
            stats.add_value(Stat::DAMAGE, config.bullet_damage);
            return true;
        }
        if let Some(definition) = self.turrets.tractor_blocks.get(&object_id) {
            let config = definition.borrow();
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            stats.add_bool(Stat::TARGETS_AIR, config.target_air);
            stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
            if config.damage > 0.0 {
                stats.add_number(Stat::DAMAGE, config.damage * 60.0, StatUnit::PER_SECOND);
            }
            if config.status.as_ref() != Some(status_none) && config.status_chance > 0.0 {
                stats.add(
                    Stat::STATUS,
                    StatValue::StatusEffect {
                        status: config.status.as_ref().unwrap().clone(),
                        duration: config.status_duration,
                        chance: config.status_chance,
                    },
                );
            }
            return true;
        }
        let Some(definition) = self.turrets.blocks.get(&object_id) else {
            return false;
        };
        let config = definition.borrow();
        if let Some(coolant) = &config.coolant {
            stats.remove(&Stat::BOOSTER);
            stats.add(
                Stat::BOOSTER,
                StatValue::Boosters {
                    reload: config.reload,
                    max_used: coolant.amount(),
                    multiplier: config.coolant_multiplier,
                    base_reload: true,
                    liquids: SpeedBoosterLiquids::Consumer(coolant.consumer().clone()),
                },
            );
        }
        stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
        if config.activation_time > 0.0 {
            stats.add_number(
                Stat::ACTIVATION_TIME,
                config.activation_time / 60.0,
                StatUnit::SECONDS,
            );
        }
        stats.add_number(
            Stat::INACCURACY,
            config.inaccuracy as i32 as f32,
            StatUnit::DEGREES,
        );
        stats.add_number(
            Stat::RELOAD,
            60.0 / (config.reload
                + if config.reload_while_charging {
                    0.0
                } else {
                    config.shoot.base().first_shot_delay
                })
                * config.shoot.base().shots as f32,
            StatUnit::PER_SECOND,
        );
        stats.add_bool(Stat::TARGETS_AIR, config.target_air);
        stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
        if config.ammo_per_shot != 1 {
            stats.add_number(
                Stat::AMMO_USE,
                config.ammo_per_shot as f32,
                StatUnit::PER_SHOT,
            );
        }
        if config.heat_requirement > 0.0 {
            stats.add_number(Stat::INPUT, config.heat_requirement, StatUnit::HEAT_UNITS);
            if config.max_heat_efficiency > 0.0 {
                stats.add_number(
                    Stat::MAX_EFFICIENCY,
                    (config.max_heat_efficiency * 100.0) as i32 as f32,
                    StatUnit::PERCENT,
                );
            }
        }
        if matches!(&*config, super::turrets::TurretDefinition::Item(_)) {
            stats.remove(&Stat::ITEM_CAPACITY);
            stats.add_number(
                Stat::AMMO_CAPACITY,
                (config.max_ammo / config.ammo_per_shot.max(1)) as f32,
                StatUnit::SHOTS,
            );
        }
        use super::turrets::TurretDefinition;
        use crate::ctype::ContentValue;
        use crate::world::blocks::payloads::PayloadContent;
        let mut show_unit = false;
        let mut block_name = None;
        let entries = match &*config {
            TurretDefinition::Item(config) => {
                block_name = Some(block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|(reference, bullet)| {
                        (ContentValue::Item(reference.clone()), *bullet)
                    })
                    .collect()
            }
            TurretDefinition::Liquid(config) => {
                block_name = Some(block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|(reference, bullet)| {
                        (
                            ContentValue::Liquid(reference.clone()),
                            *bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::Power(config) => {
                vec![(ContentValue::Block(block.reference()), config.shoot_type)]
            }
            TurretDefinition::Laser(config) => {
                stats.remove(&Stat::BOOSTER);
                if let Some(coolant) = &config.coolant {
                    stats.add(
                        Stat::INPUT,
                        StatValue::Boosters {
                            reload: config.reload,
                            max_used: coolant.amount(),
                            multiplier: config.coolant_multiplier,
                            base_reload: false,
                            liquids: SpeedBoosterLiquids::Block(block.reference()),
                        },
                    );
                }
                vec![(ContentValue::Block(block.reference()), config.shoot_type)]
            }
            TurretDefinition::Continuous(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                vec![(ContentValue::Block(block.reference()), config.shoot_type)]
            }
            TurretDefinition::ContinuousLiquid(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                for (_, bullet) in &config.ammo_types {
                    bullets[*bullet as usize].stat_liquid_consumed = config.liquid_consumed;
                }
                config
                    .ammo_types
                    .iter()
                    .map(|(reference, bullet)| {
                        (
                            ContentValue::Liquid(reference.clone()),
                            *bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::PayloadAmmo(config) => {
                stats.remove(&Stat::ITEM_CAPACITY);
                show_unit = true;
                config.ammo_types.iter().map(|(content, bullet)| {
                    let content = match content {
                        PayloadContent::Block(reference) => ContentValue::Block(reference.clone()),
                        PayloadContent::Unit(reference) => ContentValue::Unit(reference.clone()),
                        PayloadContent::Other(key) => ContentValue::Other(*key),
                    };
                    (content, *bullet)
                }).collect()
            }
            TurretDefinition::Base(_) => return true,
        };
        stats.add(
            Stat::AMMO,
            StatValue::Ammo {
                entries,
                show_unit,
                block_name,
            },
        );
        true
    }
    pub fn wall_region(&self, world: &World, building: &Building) -> Option<String> {
        let definition = self.blocks.get(&building.block.object_id())?;
        let configuration = definition.borrow();
        let block = world.resolve_block(&building.block);
        let config = match &*configuration {
            DefenseBlock::Wall(config) => config,
            DefenseBlock::Thruster(config) => &config.wall,
            DefenseBlock::ShieldWall(config) => &config.wall,
            _ => return None,
        };
        if !config.autotile {
            return None;
        }
        let bits = neighbor_bits(world, building, block.size)
            .into_iter()
            .enumerate()
            .fold(0, |mask, (i, same)| mask | ((same as usize) << i));
        Some(format!(
            "{}-{}",
            block.name,
            super::super::tile_bitmask::VALUES[bits]
        ))
    }
    /// Draws subclass overlays using the same canonical Building moved out only for this call.
    pub fn draw(
        &mut self,
        world: &mut World,
        delta: f32,
        paused: bool,
        animate_shields: bool,
        mut region: impl FnMut(&str) -> TextureRegion,
        mut team_color: impl FnMut(TeamId) -> Color,
        draw: &mut DrawList,
    ) {
        for (&id, state) in &mut self.states {
            let Some(base) = world.buildings.remove(&id) else {
                continue;
            };
            let definition = &self.blocks[&base.block.object_id()];
            let configuration = definition.borrow();
            let block = world.blocks.resolve(&base.block);
            let base = match (&*configuration, state) {
                (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                    let mut build = WallBuild {
                        base,
                        autotile_bits: *bits,
                        hit: *hit,
                    };
                    build.draw(config, block, delta, paused, draw);
                    *hit = build.hit;
                    build.base
                }
                (DefenseBlock::Thruster(config), DefenseState::Wall { bits, hit }) => {
                    let mut build = WallBuild {
                        base,
                        autotile_bits: *bits,
                        hit: *hit,
                    };
                    build.draw(&config.wall, block, delta, paused, draw);
                    *hit = build.hit;
                    build.base
                }
                (DefenseBlock::ShockMine(config), DefenseState::ShockMine(state)) => {
                    state.draw_overlay(
                        &base,
                        config,
                        &region(&format!("{}-team", block.name)),
                        team_color(base.team),
                        draw,
                    );
                    base
                }
                (
                    DefenseBlock::ShieldWall(config),
                    DefenseState::ShieldWall {
                        bits,
                        hit,
                        shield,
                        radius,
                        break_timer,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ShieldWallBuild {
                        wall: WallBuild {
                            base,
                            autotile_bits: *bits,
                            hit: *hit,
                        },
                        shield: *shield,
                        shield_radius: *radius,
                        break_timer: *break_timer,
                    };
                    build.draw(
                        config,
                        block,
                        &region(&format!("{}-glow", block.name)),
                        color,
                        world.time,
                        animate_shields,
                        draw,
                    );
                    build.wall.base
                }
                (
                    DefenseBlock::Mend(config),
                    DefenseState::Mend {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                    },
                ) => {
                    let build = MendBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                    };
                    build.draw(
                        config,
                        block,
                        &region(&format!("{}-top", block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Overdrive(config),
                    DefenseState::Overdrive {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                        use_progress,
                    },
                ) => {
                    let build = OverdriveBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                        use_progress: *use_progress,
                    };
                    build.draw(
                        config,
                        block,
                        &region(&format!("{}-top", block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Force(config),
                    DefenseState::Force {
                        broken,
                        buildup,
                        radscl,
                        hit,
                        warmup,
                        phase_heat,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ForceBuild {
                        base,
                        broken: *broken,
                        buildup: *buildup,
                        radscl: *radscl,
                        hit: *hit,
                        warmup: *warmup,
                        phase_heat: *phase_heat,
                    };
                    build.draw_overlay(
                        config,
                        &region(&format!("{}-top", block.name)),
                        color,
                        animate_shields,
                        draw,
                    );
                    build.base
                }
                (DefenseBlock::Door(_), DefenseState::Door(_))
                | (DefenseBlock::AutoDoor(_), DefenseState::AutoDoor(_))
                | (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(_))
                | (DefenseBlock::BuildTurret(_), DefenseState::BuildTurret(_))
                | (DefenseBlock::TargetDummy(_), DefenseState::TargetDummy(_))
                | (DefenseBlock::Radar(_), DefenseState::Radar(_))
                | (DefenseBlock::Regen(_), DefenseState::Regen(_)) => base,
                (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                    state.draw_shield(&base, config, team_color(base.team), animate_shields, draw);
                    base
                }
                (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                    state.draw_overlay(
                        &base,
                        config,
                        &region(&format!("{}-heat", block.name)),
                        world.time,
                        draw,
                    );
                    base
                }
                (DefenseBlock::RepairTower(config), DefenseState::RepairTower(state)) => {
                    state.draw_overlay(
                        &base,
                        config,
                        &region(&format!("{}-glow", block.name)),
                        world.time,
                        draw,
                    );
                    base
                }
                _ => unreachable!("defense configuration and state must match"),
            };
            world.buildings.insert(id, base);
        }
    }
    fn draw_payload_dynamic(
        world: &World,
        building: &Building,
        state: &mut DefensePayloadState,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        delta: f32,
        animate_shields: bool,
        units: &UnitWorld,
        rules: &crate::game::Rules,
        editor: bool,
        paused: bool,
        ui_scale: f32,
        display: &dyn super::target_dummy::TargetDummyDisplay,
    ) {
        let block = world.resolve_block(&building.block);
        if let Some(turret) = state.turret.as_ref() {
            TurretRuntime::draw_turret_fields(
                world,
                building,
                &world.defense.turrets.blocks[&building.block.object_id()].borrow(),
                turret,
                regions,
                draw,
                random,
                lod,
            );
            return;
        }
        if let Some(point) = state.point.as_ref() {
            point.draw(
                block,
                &world.defense.turrets.point_blocks[&building.block.object_id()].borrow(),
                building,
                regions,
                draw,
            );
            return;
        }
        if let Some(tractor) = state.tractor.as_ref() {
            tractor.draw(
                block,
                &world.defense.turrets.tractor_blocks[&building.block.object_id()].borrow(),
                building,
                regions,
                draw,
                &lod,
                world.time,
                true,
            );
            return;
        }
        let config = world.defense.blocks[&building.block.object_id()].borrow();
        let state = state.defense.as_mut().unwrap();
        let team_color = crate::game::Team::get(building.team as i32).color;
        match (&*config, state) {
            (DefenseBlock::Wall(config), DefenseState::Wall { hit, .. }) => {
                WallBuild::draw_fields(building, config, block, hit, delta, paused, draw)
            }
            (DefenseBlock::Thruster(config), DefenseState::Wall { hit, .. }) => {
                WallBuild::draw_fields(building, &config.wall, block, hit, delta, paused, draw)
            }
            (DefenseBlock::ShieldWall(config), DefenseState::ShieldWall { hit, radius, .. }) => {
                ShieldWallBuild::draw_fields(
                    building,
                    config,
                    block,
                    *hit,
                    *radius,
                    &regions.region(&format!("{}-glow", block.name)),
                    team_color,
                    world.time,
                    animate_shields,
                    draw,
                )
            }
            (DefenseBlock::Door(_), DefenseState::Door(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (DefenseBlock::AutoDoor(_), DefenseState::AutoDoor(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (
                DefenseBlock::Mend(config),
                DefenseState::Mend {
                    heat, phase_heat, ..
                },
            ) => MendBuild::draw_fields(
                building,
                config,
                block,
                *heat,
                *phase_heat,
                &regions.region(&format!("{}-top", block.name)),
                world.time,
                lod.alpha2,
                lod.l2,
                draw,
            ),
            (
                DefenseBlock::Overdrive(config),
                DefenseState::Overdrive {
                    heat, phase_heat, ..
                },
            ) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                OverdriveBuild::draw_fields(
                    building,
                    config,
                    block,
                    *heat,
                    *phase_heat,
                    &regions.region(&format!("{}-top", block.name)),
                    world.time,
                    lod.alpha2,
                    lod.l2,
                    draw,
                );
            }
            (
                DefenseBlock::Force(config),
                DefenseState::Force {
                    buildup,
                    broken,
                    radscl,
                    hit,
                    phase_heat,
                    ..
                },
            ) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                ForceBuild::draw_overlay_fields(
                    building,
                    config,
                    *buildup,
                    *broken,
                    *radscl,
                    *hit,
                    *phase_heat,
                    &regions.region(&format!("{}-top", block.name)),
                    team_color,
                    animate_shields,
                    draw,
                );
            }
            (DefenseBlock::ShockMine(config), DefenseState::ShockMine(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-team", block.name)),
                    team_color,
                    draw,
                );
            }
            (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_shield(building, config, team_color, animate_shields, draw);
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-heat", block.name)),
                    world.time,
                    draw,
                );
            }
            (DefenseBlock::RepairTower(config), DefenseState::RepairTower(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-glow", block.name)),
                    world.time,
                    draw,
                );
            }
            (DefenseBlock::RepairTurret(config), DefenseState::RepairTurret(state)) => {
                let target = state.target.as_ref().map(|reference| {
                    crate::world::blocks::units::repair_turret_render::beam_target(
                        units.resolve_ref(world, reference, None),
                    )
                });
                state.draw(
                    building, block, config, target, regions, world.time, draw, &lod,
                );
            }
            (DefenseBlock::BuildTurret(config), DefenseState::BuildTurret(state)) => {
                Self::draw_build_turret_fields(
                    world, units, building, config, state, regions, rules, editor,
                    animate_shields, draw,
                );
            }
            (DefenseBlock::TargetDummy(config), DefenseState::TargetDummy(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                Self::draw_target_dummy_fields(
                    world, units, building, config, state, regions, display, ui_scale, &lod, draw,
                );
            }
            (DefenseBlock::Radar(config), DefenseState::Radar(state)) => state.draw(
                building,
                config,
                &regions.region(&format!("{}-base", block.name)),
                &regions.region(&block.name),
                &regions.region(&format!("{}-glow", block.name)),
                world.time,
                draw,
            ),
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                let mut context = crate::world::draw::DrawContext {
                    world,
                    building,
                    block,
                    warmup: state.warmup,
                    total_progress: state.total_time,
                    progress: 0.0,
                    heat: 0.0,
                    heat_fraction: 0.0,
                    heat_requirement: 0.0,
                    lod,
                    side_heat: [0.0; 4],
                    liquid_drop: None,
                    output_liquids: &[],
                    liquid_output_directions: &[],
                };
                state.draw(config, &mut context, regions, draw, random);
            }
            _ => unreachable!("Defense payload retains its original subclass state"),
        }
    }
}
