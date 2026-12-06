// Source: core/src/mindustry/core/Control.java
use crate::{
    arc::graphics::Color,
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{CombatWorld, UnitCombatAccess, UnitWorld, simulation_timers::SimulationTask},
    io::type_io::Object,
    world::{BuildingRef, building_configuration::configuration_for_reference},
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Default)]
struct Pending {
    buildings: Vec<BuildingRef>,
    configs: Vec<(BuildingRef, Object)>,
}
/// The one Control collection, shared with original Time.run closures.
#[derive(Clone, Default)]
pub struct LandingBuildings(Rc<RefCell<Pending>>);
#[derive(Clone)]
pub enum LandingTask {
    Place(LandingBuildings, BuildingRef),
    Configure(LandingBuildings),
    Shockwave(BuildingRef, f32),
}
impl LandingBuildings {
    pub fn reset(&self) {
        let mut p = self.0.borrow_mut();
        p.buildings.clear();
        p.configs.clear();
    }
    pub fn stage(
        &self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
        core_delay: f32,
    ) -> io::Result<()> {
        let mut frame = UnitFrameContext {
            detached_turrets: Vec::new(),
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services,
        };
        self.stage_parts(
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            &mut frame,
            core_delay,
        )
    }
    pub fn stage_parts(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        core_delay: f32,
    ) -> io::Result<()> {
        let Some(sector) = frame.state.rules.sector else {
            return Ok(());
        };
        if frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
            .info
            .import_rate_cache
            .is_some()
        {
            let sectors = &mut frame.services.planets[sector.planet as usize].sectors;
            let (before, after) = sectors.split_at_mut(sector.id as usize);
            let (target, after) = after.split_first_mut().unwrap();
            let sources = before
                .iter()
                .chain(after.iter())
                .filter(|source| {
                    source.has_base(&frame.state)
                        && source.info.destination == Some(sector)
                        && source.info.any_exports()
                })
                .map(|source| &source.info);
            target.info.refresh_import_rates(world.item_count, sources);
        }
        if !frame.services.planets[sector.planet as usize].prebuild_base {
            return Ok(());
        }
        self.0.borrow_mut().buildings.clear();
        let radius = frame.state.rules.enemy_core_build_radius * 1.5;
        let building_index = frame
            .state
            .teams
            .get(frame.state.rules.default_team)
            .unwrap()
            .building_index
            .clone();
        let mut index = 0;
        loop {
            let id = building_index.borrow().buildings.get(index).copied();
            let Some(id) = id else {
                break;
            };
            let reference = world.buildings[&id].object_ref();
            let build = world.resolve_building_ref(units, &reference, None);
            if world.resolve_block(&build.block).delay_landing_config {
                let config = configuration_for_reference(world, units, &reference)?;
                self.0.borrow_mut().configs.push((reference, config));
            }
            index += 1;
        }
        let refs: Vec<_> = frame
            .state
            .teams
            .get(frame.state.rules.default_team)
            .unwrap()
            .buildings()
            .iter()
            .map(|id| world.buildings[id].object_ref())
            .collect();
        let mut any = false;
        let mut max_delay = 0.0f32;
        for reference in refs {
            let build = world.resolve_building_ref(units, &reference, None);
            if world.logistics.definitions.get(&build.block.object_id()).is_some_and(|definition| matches!(
                &*definition.borrow(),
                crate::world::blocks::distribution::runtime::LogisticsBlock::Core(_)
            )) || world.resolve_block(&build.block).privileged
            {
                continue;
            }
            let Some(core) = frame
                .state
                .teams
                .closest_core(build.x, build.y, build.team, world, &units)
            else {
                continue;
            };
            let core = core.object_ref();
            let (id, block, position) = (build.id, build.block.clone(), build.tile);
            any = true;
            if !frame.services.net.active() && !frame.state.rules.pause_disabled {
                // Each existing take/restore pair executes that original subtype's pickedUp.
                if let Some(state) = world.production.take_payload_state(id, &block) {
                    world.production.restore_payload_state(id, state);
                }
                let state = world.defense.take_payload_state(id);
                world.defense.restore_payload_state(id, state);
                if let Some(state) = world.take_logistics_payload_state(position) {
                    world
                        .logistics
                        .states
                        .insert_for(&reference, position, state);
                }
                if let Some(state) = world.payloads.take_payload_state(id) {
                    world.payloads.restore_payload_state(id, state);
                }
                world.set_block(
                    position >> 16,
                    position as i16 as i32,
                    0,
                    crate::game::team::DERELICT,
                    0,
                    combat,
                    &mut UnitCombatAccess::new(units),
                    frame,
                )?;
                self.0.borrow_mut().buildings.push(reference.clone());
                let build = world.resolve_building_ref(units, &reference, None);
                let core = world.resolve_building_ref(units, &core, None);
                let delay = ((build.x - core.x).powi(2) + (build.y - core.y).powi(2)).sqrt() / 2.0
                    + core_delay;
                max_delay = max_delay.max(delay);
                world.timers.run(
                    delay,
                    SimulationTask::ControlLanding(LandingTask::Place(self.clone(), reference)),
                );
            } else {
                Self::effects(world, units, frame, &reference);
            }
        }
        if any {
            world.timers.run(
                max_delay + 1.0,
                SimulationTask::ControlLanding(LandingTask::Configure(self.clone())),
            );
            for core in frame.state.teams.cores(frame.state.rules.default_team) {
                world.timers.run(
                    core_delay,
                    SimulationTask::ControlLanding(LandingTask::Shockwave(core.clone(), radius)),
                );
            }
        }
        Ok(())
    }
    fn effects(
        world: &World,
        units: &UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &BuildingRef,
    ) {
        let build = world.resolve_building_ref(units, reference, None);
        let block = world.resolve_block(&build.block);
        if !frame.services.headless {
            let effect = frame.effects.find("coreBuildBlock").unwrap().id;
            frame.effects.create(
                crate::entities::effect::EffectSpawn {
                    effect,
                    x: build.x,
                    y: build.y,
                    rotation: 0.0,
                    color: Color::WHITE,
                    data: Some(Rc::new(crate::entities::effect::BlockEffectData {
                        block: build.block.clone(),
                    })),
                    parent: None,
                },
                frame.services.effect_viewport.unwrap(),
                false,
                frame.services.settings.get_bool_or("effects", true),
                &world.timers,
                |_| None,
                |random, sound, x, y, pitch, volume| {
                    frame.services.logic_sound_at(random, sound, x, y, pitch, volume, true);
                },
            );
        }
        frame.emit_position_effect(
            world,
            &block.place_effect,
            build.x,
            build.y,
            block.size as f32,
            Color::WHITE,
        );
    }
    fn place(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &BuildingRef,
    ) -> io::Result<()> {
        let build = world.resolve_building_ref(units, reference, None);
        let (position, block, team, rotation) =
            (build.tile, build.block.clone(), build.team, build.rotation);
        let id = world
            .set_block_from_ref(
                position >> 16,
                position as i16 as i32,
                block,
                team,
                rotation,
                reference,
                combat,
                &mut UnitCombatAccess::new(units),
                frame,
            )?
            .unwrap();
        world.dropped_payload(id).map_err(io::Error::other)?;
        Self::effects(world, units, frame, reference);
        Ok(())
    }
    fn configure(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let mut index = 0;
        loop {
            let next = self.0.borrow().configs.get(index).cloned();
            let Some((reference, value)) = next else {
                break;
            };
            crate::net::input_calls::building_configure_any(
                frame, world, units, combat, &reference, &value,
            )?;
            index += 1;
        }
        self.0.borrow_mut().configs.clear();
        Ok(())
    }
    pub fn force_place_all(
        &self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let mut frame = UnitFrameContext {
            detached_turrets: Vec::new(),
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services,
        };
        self.force_place_all_parts(
            &mut logic.world,
            &mut logic.units,
            &mut logic.combat,
            &mut frame,
        )
    }
    pub fn force_place_all_parts(
        &self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let mut index = 0;
        loop {
            let next = self.0.borrow().buildings.get(index).cloned();
            let Some(reference) = next else {
                break;
            };
            Self::place(world, units, combat, frame, &reference)?;
            index += 1;
        }
        self.configure(world, units, combat, frame)?;
        self.0.borrow_mut().buildings.clear();
        Ok(())
    }
}
impl LandingTask {
    pub fn run(
        self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        match self {
            Self::Place(pending, reference) => {
                let build = world.resolve_building_ref(units, &reference, None);
                let already = world
                    .build_at(build.tile)
                    .is_some_and(|current| current.object_ref() == reference);
                if !already {
                    LandingBuildings::place(world, units, combat, frame, &reference)?;
                    let mut p = pending.0.borrow_mut();
                    if let Some(index) = p.buildings.iter().position(|b| *b == reference) {
                        p.buildings.swap_remove(index);
                    }
                }
            }
            Self::Configure(pending) => pending.configure(world, units, combat, frame)?,
            Self::Shockwave(reference, radius) => {
                let build = world.resolve_building_ref(units, &reference, None);
                frame.emit_position_effect(
                    world,
                    "coreBuildShockwave",
                    build.x,
                    build.y,
                    radius,
                    Color::WHITE,
                );
            }
        }
        Ok(())
    }
}
