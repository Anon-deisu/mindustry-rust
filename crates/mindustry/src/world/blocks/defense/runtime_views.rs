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
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    world::{Block, Building},
};

impl DefenseRuntime {
    pub(crate) fn draw_light(
        &self,
        world: &World,
        building: &Building,
        regions: &dyn crate::graphics::draw::RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        lod: crate::graphics::Lod,
    ) -> bool {
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return false;
        };
        let config = definition.borrow();
        let block = world.resolve_block(&building.block);
        match (&*config, &self.states[&building.id]) {
            (
                DefenseBlock::Mend(config),
                DefenseState::Mend {
                    smooth_efficiency, ..
                },
            ) => {
                lights.add(
                    lighting,
                    building.x,
                    building.y,
                    block.light_radius * smooth_efficiency,
                    config.base_color,
                    0.7 * smooth_efficiency,
                );
            }
            (
                DefenseBlock::Overdrive(config),
                DefenseState::Overdrive {
                    smooth_efficiency, ..
                },
            ) => {
                lights.add(
                    lighting,
                    building.x,
                    building.y,
                    block.light_radius * smooth_efficiency,
                    config.base_color,
                    0.7 * smooth_efficiency,
                );
            }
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
                state.draw_light(config, &mut context, regions, lights, lighting);
            }
            _ => return false,
        }
        true
    }

    pub fn base_turret_config(
        &self,
        block: &crate::ctype::ContentRef,
    ) -> Option<std::cell::Ref<'_, super::turrets::BaseTurret>> {
        if let Some(definition) = self.blocks.get(&block.object_id()) {
            return std::cell::Ref::filter_map(
                definition.borrow(),
                |definition| match definition {
                    DefenseBlock::BuildTurret(config) => Some(&config.base),
                    _ => None,
                },
            )
            .ok();
        }
        self.turrets.base_config(block)
    }
    pub fn base_turret_state(&self, id: EntityId) -> Option<&super::turrets::BaseTurretBuild> {
        if let Some(DefenseState::BuildTurret(state)) = self.states.get(&id) {
            return Some(&state.base);
        }
        self.turrets.base_state(id)
    }
    pub fn build_turret_status(
        world: &World,
        units: &UnitWorld,
        combat: &crate::entities::CombatWorld,
        rules: &crate::game::Rules,
        building: &Building,
        tick: f64,
    ) -> Option<crate::world::meta::BlockStatus> {
        use crate::world::meta::BlockStatus;
        let turrets = &world.defense.turrets;
        let base = world.defense.base_turret_state(building.id)?;
        let turret = turrets.states.get(&building.id).map(|state| {
            let config = turrets.blocks[&building.block.object_id()].borrow();
            (state, config)
        });
        if let Some((state, config)) = &turret {
            if building.enabled
                && !state.has_ammo(config, building, combat, rules.teams.get(building.team).cheat)
            {
                return Some(BlockStatus::NoInput);
            }
        }
        if base.activation_timer > 0.0 {
            return Some(BlockStatus::Inactive);
        }
        let should_consume = if let Some((state, config)) = turret {
            state.should_consume(&config, building)
        } else if let Some(state) = turrets.point_states.get(&building.id) {
            state.should_consume(building)
        } else if let Some(state) = turrets.tractor_states.get(&building.id) {
            state.should_consume(building)
        } else if let Some(DefenseState::BuildTurret(build)) = world.defense.states.get(&building.id) {
            let block = world.resolve_block(&building.block);
            !units.resolve_ref(world, &build.unit, None).plans.is_empty()
                && !building.is_heal_suppressed(block.suppressable, world.time)
        } else {
            building.should_consume()
        };
        Some(building.status(tick, should_consume, true))
    }
    pub fn generated_icons(
        &self,
        block: &Block,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let definition = self.blocks.get(&block.reference().object_id())?;
        let config = definition.borrow();
        match &*config {
            DefenseBlock::Wall(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::Door(_)
            | DefenseBlock::AutoDoor(_) => Some(vec![if regions.has_region(&block.name) {
                regions.region(&block.name)
            } else {
                regions.region(&format!("{}1", block.name))
            }]),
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
            let definition = units.unit_type(unit.type_id);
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
    pub fn draw_base_turret_place(
        &self,
        config: &super::turrets::BaseTurret,
        block: &Block,
        x: i32,
        y: i32,
        fog: bool,
        draw: &mut DrawList,
    ) {
        use crate::graphics::{Drawf, Pal};
        let (x, y) = (x as f32 * 8.0 + block.offset, y as f32 * 8.0 + block.offset);
        Drawf::dash_circle(draw, x, y, config.range, Pal::PLACING);
        if config.fog_radius_multiplier < 0.99 && fog {
            Drawf::dash_circle(
                draw,
                x,
                y,
                config.range * config.fog_radius_multiplier,
                Pal::LIGHTISH_GRAY,
            );
        }
        if let Some(turret) = self.turrets.blocks.get(&block.reference().object_id()) {
            let turret = turret.borrow();
            if turret.draw_min_range {
                Drawf::dash_circle(draw, x, y, turret.min_range, Pal::PLACING);
            }
        }
    }
    pub(crate) fn draw_projector_targets<'a>(
        world: &World,
        targets: impl IntoIterator<Item = &'a Building>,
        mut color: Color,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        color.a = crate::arc::math::Mathf::absin(world.time, 4.0, 1.0);
        let select = regions.region("block-select");
        for target in targets {
            let block = world.resolve_block(&target.block);
            crate::graphics::Drawf::selected(
                draw,
                target.tile_x(),
                target.tile_y(),
                block.size,
                block.offset,
                color,
                &select,
            );
        }
    }
    pub fn draw_select(
        &self,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        bullets: &[crate::entities::bullet::BulletDefinition],
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        use crate::graphics::Drawf;
        let key = building.block.object_id();
        if !self.handles(&building.block) {
            return false;
        }
        let color = crate::game::Team::get(building.team as i32).color;
        let live = world
            .buildings
            .get(&building.id)
            .is_some_and(|other| other.reference == building.reference);
        let payload = || {
            world
                .building_ref_parts(units)
                .find_payload(&building.reference)
                .unwrap()
                .defense
                .as_deref()
                .unwrap()
        };
        if let Some(definition) = self.turrets.blocks.get(&key) {
            let turret = definition.borrow();
            let state = if live {
                &self.turrets.states[&building.id]
            } else {
                payload().turret.as_ref().unwrap()
            };
            let range = state.range(&turret, building, bullets);
            Drawf::dash_circle(draw, building.x, building.y, range, color);
            if turret.draw_min_range {
                let min_range = state.min_range(&turret, building, bullets);
                Drawf::dash_circle(draw, building.x, building.y, min_range, color);
            }
            return true;
        }
        if let Some(config) = self.base_turret_config(&building.block) {
            Drawf::dash_circle(draw, building.x, building.y, config.range, color);
            return true;
        }
        let config = self.blocks[&key].borrow();
        let state = if live {
            &self.states[&building.id]
        } else {
            payload().defense.as_ref().unwrap()
        };
        let projector = |range, color, overdrive: bool, draw: &mut DrawList| {
            let targets = world.block_indexer.each_block(
                world,
                Some(building.team),
                building.x,
                building.y,
                range,
                |other| !overdrive || world.resolve_block(&other.block).can_overdrive,
            );
            Self::draw_projector_targets(
                world,
                targets.into_iter().map(|id| &world.buildings[&id]),
                color,
                regions,
                draw,
            );
            Drawf::dash_circle(draw, building.x, building.y, range, color);
        };
        match (&*config, state) {
            (DefenseBlock::Mend(mend), DefenseState::Mend { phase_heat, .. }) => projector(
                mend.range + phase_heat * mend.phase_range_boost,
                mend.base_color,
                false,
                draw,
            ),
            (DefenseBlock::Overdrive(boost), DefenseState::Overdrive { phase_heat, .. }) => {
                projector(
                    boost.range + phase_heat * boost.phase_range_boost,
                    boost.base_color,
                    true,
                    draw,
                )
            }
            (DefenseBlock::RepairTurret(config), _) => config.draw_select(building, draw),
            (DefenseBlock::RepairTower(config), _) => config.draw_select(building, draw),
            (_, DefenseState::Radar(state)) => {
                state.draw_select(building, world.resolve_block(&building.block), draw);
            }
            (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                state.draw_select(building, config, color, draw);
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                state.draw_select(building, config, draw);
            }
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                state.draw_select(building, config, world, units, regions, draw);
            }
            (_, DefenseState::TargetDummy(state)) => state.draw_select(building, color, draw),
            _ => return false,
        }
        true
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
                    world,
                    units,
                    building,
                    config,
                    state,
                    regions,
                    rules,
                    editor,
                    animate_shields,
                    draw,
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
        display: &impl super::target_dummy::TargetDummyDisplay,
    ) -> bool {
        if !world.defense.handles(&building.block) {
            return false;
        }
        let block = world.resolve_block(&building.block);
        let previous_z = draw.z;
        if block.draw_cached {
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
        if block.draw_dynamic {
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
    pub fn fog_radius(
        &self,
        building: &Building,
        block: &Block,
        combat: &crate::entities::CombatWorld,
        rules: &crate::game::Rules,
    ) -> Option<f32> {
        if let Some(definition) = self.turrets.blocks.get(&building.block.object_id()) {
            let config = definition.borrow();
            return Some(self.turrets.states[&building.id].fog_radius(
                &config,
                building,
                combat,
                rules.teams.get(building.team).cheat,
            ));
        }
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
        if matches!(&*config, DefenseBlock::Force(_)) {
            return Some(false);
        }
        let DefenseBlock::BaseShield(_) = &*config else {
            return None;
        };
        let DefenseState::BaseShield(state) = &self.states[&building.id] else {
            unreachable!()
        };
        Some(state.in_fog_to(viewer))
    }
    pub fn draw_target_dummy_fields(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        config: &super::target_dummy::TargetDummy,
        state: &super::target_dummy::TargetDummyBuild,
        regions: &dyn crate::graphics::draw::RegionSource,
        display: &impl super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
        lod: &crate::graphics::Lod,
        draw: &mut DrawList,
    ) {
        let unit = state
            .unit
            .as_ref()
            .map(|reference| units.resolve_ref(world, reference, None));
        let definition = units.unit_type(config.unit_type);
        let flying_layer = match unit {
            Some(unit) => units.unit_type(unit.type_id).flying_layer,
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
            regions.is_found(&tether).then_some(&tether),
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
        units: &UnitWorld,
        plan: &crate::entities::units::BuildPlan,
        plans: &[&crate::entities::units::BuildPlan],
        plan_team: Option<TeamId>,
        regions: &impl RegionSource,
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
            DefenseBlock::TargetDummy(config) => {
                crate::graphics::schematic_renderer::PlanRenderer::draw_default_plan_region(
                    world, plan, plans, plan_team, regions, draw,
                );
                let icon = units.unit_type(config.unit_type).full_icon.as_ref().unwrap();
                crate::world::draw::sprite(draw, icon, context.x, context.y, 0.0);
            }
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
        if access == LAccess::Range && !self.turrets.blocks.contains_key(&building.block.object_id()) {
            if let Some(config) = self.turrets.base_config(&building.block) {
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
                DefenseBlock::Shockwave(config),
                Some(DefenseState::Shockwave(state)),
                LAccess::Progress,
            ) => Some(state.progress(config) as f64),
            (DefenseBlock::Shockwave(_), Some(DefenseState::Shockwave(state)), LAccess::Heat) => {
                Some(state.heat as f64)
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
    /// Projectors set the period before Block.setStats displays their consumers.
    pub fn stats_time_period(&self, reference: &crate::ctype::ContentRef) -> Option<f32> {
        let config = self.blocks.get(&reference.object_id())?.borrow();
        match &*config {
            DefenseBlock::Mend(mend) => Some(mend.use_time),
            DefenseBlock::Overdrive(overdrive) => Some(overdrive.use_time),
            DefenseBlock::Regen(regen) => Some(regen.optional_use_time),
            DefenseBlock::Force(force) if force.item_consumer.is_some() => Some(force.phase_use_time),
            _ => None,
        }
    }
    pub fn append_stats(
        &self,
        stats: &mut crate::world::meta::Stats,
        block: &Block,
        bullets: &mut [crate::entities::bullet::BulletDefinition],
        liquids: &[crate::type_::Liquid],
        bundle: &crate::ui::Bundle,
    ) -> bool {
        use crate::world::consumers::{Consumer, ConsumerRef};
        use crate::world::meta::{SpeedBoosterLiquids, Stat, StatUnit, StatValue};
        let localize = |key: &str| bundle.get(key).unwrap().to_owned();
        let items = || block.find_consumer(|c| matches!(c, Consumer::Items(_)));
        let item_boosters = |stats: &mut crate::world::meta::Stats,
                             consumer: &ConsumerRef,
                             unit: String,
                             speed_boost: f32,
                             range_boost: f32| {
            let consumer = consumer.borrow();
            let Consumer::Items(items) = &*consumer else {
                return false;
            };
            stats.replace(
                Stat::BOOSTER,
                StatValue::ItemBoosters {
                    unit,
                    time_period: stats.time_period,
                    speed_boost,
                    range_boost,
                    stacks: items.items.clone(),
                },
            );
            true
        };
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
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        mend.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, mend.range / 8.0, StatUnit::BLOCKS);
                    if let Some(consumer) = items() {
                        item_boosters(
                            stats,
                            &consumer,
                            format!("{{0}}{}", StatUnit::TIMES_SPEED.localized(localize)),
                            (mend.phase_boost + mend.heal_percent) / mend.heal_percent,
                            mend.phase_range_boost,
                        );
                    }
                }
                DefenseBlock::Overdrive(overdrive) => {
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
                    if overdrive.has_boost {
                        if let Some(consumer) = items() {
                            item_boosters(
                                stats,
                                &consumer,
                                "+{0}%".to_owned(),
                                overdrive.speed_boost_phase * 100.0,
                                overdrive.phase_range_boost,
                            );
                        }
                    }
                }
                DefenseBlock::Force(force) => {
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
                    if force.item_consumer.as_ref().is_some_and(|consumer| {
                        item_boosters(
                            stats,
                            consumer,
                            format!("+{{0}} {}", StatUnit::SHIELD_HEALTH.localized(localize)),
                            force.phase_shield_boost,
                            force.phase_radius_boost,
                        )
                    }) {
                        stats.add(
                            Stat::BOOSTER,
                            StatValue::ForceCoolants { block: block.reference() },
                        );
                    }
                }
                DefenseBlock::TargetDummy(_)
                | DefenseBlock::Radar(_)
                | DefenseBlock::BaseShield(_) => {}
                DefenseBlock::ShockMine(config) => {
                    let text = bundle.format(
                        "bullet.lightning",
                        &[
                            &config.tendrils.to_string(),
                            &crate::arc::util::strings::auto_fixed(config.damage, 2),
                        ],
                    );
                    stats.add(Stat::DAMAGE, StatValue::Text(text.replace("[stat]", "[white]")));
                }
                DefenseBlock::Regen(config) => {
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        config.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, config.range as f32, StatUnit::BLOCKS);
                    if let Some(consumer) = items() {
                        item_boosters(
                            stats,
                            &consumer,
                            format!("{{0}}{}", StatUnit::TIMES_SPEED.localized(localize)),
                            config.optional_multiplier,
                            0.0,
                        );
                    }
                }
                DefenseBlock::Shockwave(config) => {
                    stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
                    stats.add_value(Stat::DAMAGE, config.bullet_damage);
                    stats.add_number(Stat::RANGE, config.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::RepairTower(config) => config.append_stats(stats),
                DefenseBlock::RepairTurret(config) => {
                    config.append_stats(block, stats, liquids, bundle.get("bar.strength").unwrap())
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
        let base_stats = |stats: &mut crate::world::meta::Stats, config: &super::turrets::BaseTurret| {
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
        };
        let reload_stats = |stats: &mut crate::world::meta::Stats, config: &super::turrets::ReloadTurret| {
            base_stats(stats, &config.base);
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
        };
        if let Some(definition) = self.turrets.base_blocks.get(&object_id) {
            base_stats(stats, &definition.borrow());
            return true;
        }
        if let Some(definition) = self.turrets.reload_blocks.get(&object_id) {
            reload_stats(stats, &definition.borrow());
            return true;
        }
        if let Some(definition) = self.turrets.point_blocks.get(&object_id) {
            let config = definition.borrow();
            reload_stats(stats, &config.base);
            stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
            stats.add_value(Stat::DAMAGE, config.bullet_damage);
            return true;
        }
        if let Some(definition) = self.turrets.tractor_blocks.get(&object_id) {
            let config = definition.borrow();
            base_stats(stats, &config.base);
            stats.add_bool(Stat::TARGETS_AIR, config.target_air);
            stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
            if config.damage > 0.0 {
                stats.add_number(Stat::DAMAGE, config.damage * 60.0, StatUnit::PER_SECOND);
            }
            if config.status != crate::content::StatusEffects::NONE && config.status_chance > 0.0 {
                stats.add(
                    Stat::STATUS,
                    StatValue::StatusEffect {
                        status: config.status,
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
        reload_stats(stats, &config.base);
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
        use crate::ctype::{ContentKey, ContentType};
        use crate::world::blocks::payloads::PayloadContent;
        let mut show_unit = false;
        let mut block_name = None;
        let entries = match &*config {
            TurretDefinition::Item(config) => {
                block_name = Some(block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            PayloadContent::Other(ContentKey {
                                content_type: ContentType::Item,
                                id,
                            }),
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::Liquid(config) => {
                block_name = Some(block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            PayloadContent::Other(ContentKey {
                                content_type: ContentType::Liquid,
                                id,
                            }),
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::Power(config) => {
                vec![(PayloadContent::Block(block.reference()), config.shoot_type)]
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
                vec![(PayloadContent::Block(block.reference()), config.shoot_type)]
            }
            TurretDefinition::Continuous(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                vec![(PayloadContent::Block(block.reference()), config.shoot_type)]
            }
            TurretDefinition::ContinuousLiquid(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                for &(_, bullet) in &config.ammo_types {
                    bullets[bullet as usize].stat_liquid_consumed = config.liquid_consumed;
                }
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            PayloadContent::Other(ContentKey {
                                content_type: ContentType::Liquid,
                                id,
                            }),
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::PayloadAmmo(config) => {
                stats.remove(&Stat::ITEM_CAPACITY);
                show_unit = true;
                config.ammo_types.clone()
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
    /// Only the tile that passed the renderer's viewport and fog checks runs
    /// its draw callbacks. In particular WallBuild.draw decays hit while visible.
    pub(crate) fn draw_visible_overlay(
        world: &mut World,
        units: &UnitWorld,
        id: EntityId,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        lod: crate::graphics::Lod,
        delta: f32,
        paused: bool,
        animate_shields: bool,
        display: &impl super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
    ) {
        let building = &world.buildings[&id];
        let Some(definition) = world.defense.blocks.get(&building.block.object_id()) else {
            return;
        };
        let block = world.blocks.resolve(&building.block);
        if !block.draw_dynamic {
            return;
        }
        let config = definition.borrow();
        if let DefenseBlock::TargetDummy(config) = &*config {
            let DefenseState::TargetDummy(state) = &world.defense.states[&id] else {
                unreachable!()
            };
            Self::draw_target_dummy_fields(
                world, units, building, config, state, regions, display, ui_scale, &lod, draw,
            );
            return;
        }
        Self::draw_overlay_fields(
            building,
            block,
            &config,
            world.defense.states.get_mut(&id).unwrap(),
            regions,
            world.time,
            lod,
            delta,
            paused,
            animate_shields,
            draw,
        );
    }
    fn draw_overlay_fields(
        building: &Building,
        block: &Block,
        config: &DefenseBlock,
        state: &mut DefenseState,
        regions: &dyn RegionSource,
        time: f32,
        lod: crate::graphics::Lod,
        delta: f32,
        paused: bool,
        animate_shields: bool,
        draw: &mut DrawList,
    ) {
        let team_color = crate::game::Team::get(building.team as i32).color;
        match (config, state) {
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
                    time,
                    animate_shields,
                    draw,
                )
            }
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
                time,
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
                OverdriveBuild::draw_fields(
                    building,
                    config,
                    block,
                    *heat,
                    *phase_heat,
                    &regions.region(&format!("{}-top", block.name)),
                    time,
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
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-team-top", block.name)),
                    team_color,
                    draw,
                );
            }
            (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                state.draw_shield(building, config, team_color, animate_shields, draw);
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-heat", block.name)),
                    time,
                    draw,
                );
            }
            (DefenseBlock::RepairTower(config), DefenseState::RepairTower(state)) => {
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-glow", block.name)),
                    time,
                    draw,
                );
            }
            (DefenseBlock::Door(_), DefenseState::Door(_))
            | (DefenseBlock::AutoDoor(_), DefenseState::AutoDoor(_))
            | (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(_))
            | (DefenseBlock::BuildTurret(_), DefenseState::BuildTurret(_))
            | (DefenseBlock::TargetDummy(_), DefenseState::TargetDummy(_))
            | (DefenseBlock::Radar(_), DefenseState::Radar(_))
            | (DefenseBlock::Regen(_), DefenseState::Regen(_)) => {}
            _ => unreachable!("Defense configuration and state must match"),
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
        display: &impl super::target_dummy::TargetDummyDisplay,
    ) {
        let block = world.resolve_block(&building.block);
        if state.standalone.is_some() {
            crate::graphics::BlockRenderer::draw_building_default(building, block, regions, draw);
            return;
        }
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
        match (&*config, &mut *state) {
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
                    world,
                    units,
                    building,
                    config,
                    state,
                    regions,
                    rules,
                    editor,
                    animate_shields,
                    draw,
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
            (
                DefenseBlock::Overdrive(_)
                | DefenseBlock::Force(_)
                | DefenseBlock::ShockMine(_)
                | DefenseBlock::BaseShield(_)
                | DefenseBlock::Shockwave(_)
                | DefenseBlock::RepairTower(_),
                _,
            ) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
            }
            (
                DefenseBlock::Wall(_)
                | DefenseBlock::Thruster(_)
                | DefenseBlock::ShieldWall(_)
                | DefenseBlock::Mend(_),
                _,
            ) => {}
            _ => unreachable!("Defense payload retains its original subclass state"),
        }
        Self::draw_overlay_fields(
            building,
            block,
            &config,
            state,
            regions,
            world.time,
            lod,
            delta,
            paused,
            animate_shields,
            draw,
        );
    }
}

#[cfg(test)]
mod projector_light_tests {
    use super::*;
    use crate::{
        core::{Logic, World},
        graphics::{
            draw::{Primitive, TextureRegion},
            light_renderer::Lighting,
        },
        world::{
            Block, BlockClass, BlockStore,
            blocks::defense::{
                MendProjector, OverdriveProjector, regen_projector::RegenProjector,
                runtime::DefenseBlock,
            },
            draw::DrawPlasma,
        },
    };

    struct Regions;
    impl RegionSource for Regions {
        fn region(&self, name: &str) -> TextureRegion {
            TextureRegion::new(name, 32.0, 32.0)
        }
        fn has_region(&self, name: &str) -> bool {
            name == "white"
        }
        fn is_found(&self, region: &TextureRegion) -> bool {
            self.has_region(&region.name)
        }
    }

    #[test]
    fn projector_light_uses_building_efficiency_and_regen_drawer_state() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut mend_block = Block::new(1, "mend");
        let mut mend = MendProjector::new(&mut mend_block);
        mend.base_color = Color::new(0.2, 0.4, 0.6, 0.8);
        let mend_ref = blocks.declare(mend_block, BlockClass::MendProjector);
        let mut overdrive_block = Block::new(2, "overdrive");
        let mut overdrive = OverdriveProjector::new(&mut overdrive_block);
        overdrive.base_color = Color::new(0.7, 0.3, 0.1, 0.9);
        let overdrive_ref = blocks.declare(overdrive_block, BlockClass::OverdriveProjector);
        let mut regen_block = Block::new(3, "regen");
        let mut regen = RegenProjector::new(&mut regen_block);
        let plasma = DrawPlasma::default();
        regen.drawer = plasma.clone().into();
        let regen_ref = blocks.declare(regen_block, BlockClass::RegenProjector);
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 0);
        let world = &mut logic.world;
        world.defense.register(&mend_ref, DefenseBlock::Mend(mend));
        world
            .defense
            .register(&overdrive_ref, DefenseBlock::Overdrive(overdrive));
        world
            .defense
            .register(&regen_ref, DefenseBlock::Regen(regen));
        for (id, reference, x) in [
            (1, &mend_ref, 10.0),
            (2, &overdrive_ref, 20.0),
            (3, &regen_ref, 30.0),
        ] {
            let mut building = Building::new(world.resolve_block(reference), 1, (0, 0), 0);
            building.set_id(id);
            building.x = x;
            building.y = 40.0;
            world.buildings.insert(id, building);
        }
        world.defense.states.insert(
            1,
            DefenseState::Mend {
                heat: 0.0,
                charge: 0.0,
                phase_heat: 0.0,
                smooth_efficiency: 0.5,
            },
        );
        world.defense.states.insert(
            2,
            DefenseState::Overdrive {
                heat: 0.0,
                charge: 0.0,
                phase_heat: 0.0,
                smooth_efficiency: 0.25,
                use_progress: 0.0,
            },
        );
        world.defense.states.insert(
            3,
            DefenseState::Regen(
                crate::world::blocks::defense::regen_projector::RegenProjectorBuild {
                    warmup: 0.5,
                    total_time: 0.0,
                    ..Default::default()
                },
            ),
        );
        let lighting = Lighting {
            lighting: true,
            ambient_light: Color::WHITE,
            draw_light: true,
            enable_light: true,
            screen_width: 800,
            screen_height: 600,
        };
        let mut lights = LightRenderer::new();
        for id in 1..=3 {
            assert!(world.defense.draw_light(
                world,
                &world.buildings[&id],
                &Regions,
                &mut lights,
                &lighting,
                crate::graphics::Lod::default(),
            ));
        }
        assert_eq!(lights.pending_count(), 3);
        let commands = lights.take_frame(&lighting).unwrap().commands;
        let lights = commands
            .iter()
            .map(|command| {
                let Primitive::Sprite {
                    region,
                    center,
                    size,
                    ..
                } = &command.primitive
                else {
                    unreachable!()
                };
                (region.as_str(), *center, *size, command.color)
            })
            .collect::<Vec<_>>();
        assert_eq!(lights[0].0, "circle-shadow");
        assert_eq!(lights[0].1, [10.0, 40.0]);
        assert_eq!(lights[0].2, [50.0, 50.0]);
        assert_eq!(
            lights[0].3,
            Color {
                a: 0.35,
                ..mend_color()
            }
        );
        assert_eq!(lights[1].0, "circle-shadow");
        assert_eq!(lights[1].1, [20.0, 40.0]);
        assert_eq!(lights[1].2, [25.0, 25.0]);
        assert_eq!(
            lights[1].3,
            Color {
                a: 0.175,
                ..overdrive_color()
            }
        );
        assert_eq!(lights[2].0, "circle-shadow");
        assert_eq!(lights[2].1, [30.0, 40.0]);
        assert_eq!(lights[2].2, [112.5, 112.5]);
        let mut plasma_light = plasma.plasma2;
        plasma_light.lerp(
            plasma.plasma1,
            crate::arc::math::Mathf::absin(0.0, 7.0, 0.2),
        );
        assert_eq!(
            lights[2].3,
            Color {
                a: 0.4,
                r: plasma_light.r,
                g: plasma_light.g,
                b: plasma_light.b,
            }
        );
    }

    fn mend_color() -> Color {
        Color::new(0.2, 0.4, 0.6, 1.0)
    }
    fn overdrive_color() -> Color {
        Color::new(0.7, 0.3, 0.1, 1.0)
    }
}
