// Source: core/src/mindustry/world/blocks/power/PowerGenerator.java (GeneratorBuild.onExplosion)

use std::io;

use super::PowerGenerator;
use crate::{
    TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        BulletSpawn, CombatWorld, FireContext, Fires, PuddleContext, Puddles, Unit,
        UnitCombatAccess, combat_world::CombatEvent, decals::Decals,
        simulation_timers::SimulationTask,
    },
    game::team::DERELICT,
    graphics::{TextureRegion, draw::RegionSource},
    world::{
        Building, BuildingRef, TILE_SIZE,
        blocks::{
            construct_block::ConstructRuntime,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        building_ref::BuildingRefParts,
    },
};

/// The current fire boundary stores a position; Java captures the original Tile.
/// Migrating this delayed reference requires the shared Fires/TileRef owner.
/// Rules and network state are read when the shared Time.run queue executes it.
#[derive(Clone, Debug)]
pub struct PowerGeneratorIgnition {
    pub tile: Option<TilePosition>,
}

impl PowerGeneratorIgnition {
    pub fn run(
        self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        context: FireContext,
    ) -> io::Result<()> {
        if Fires::create(world, self.tile, context) {
            frame.fire_combat_trigger(
                world, access, combat, crate::game::event_type::Trigger::FireCreate,
                None, None,
            )?;
        }
        Ok(())
    }
}

fn parts<'a>(world: &'a World, access: &'a UnitCombatAccess<'_>) -> BuildingRefParts<'a> {
    BuildingRefParts {
        buildings: &world.buildings,
        retired_buildings: &world.retired_buildings,
        payloads: &world.payloads.states,
        units: &access.world.units,
        block_units: &access.world.block_units,
        retired_units: &access.world.retired_units,
    }
}

fn source<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> &'a Building {
    parts(world, access).resolve(
        reference,
        detached_building.as_slice(),
        detached_unit.as_slice(),
        &[],
    )
}

fn source_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached_unit: Option<&'a Unit>,
    detached_building: Option<&'a Building>,
) -> &'a LogisticsState {
    crate::world::blocks::distribution::state_refs::state(
        world,
        access,
        reference,
        detached_unit,
        detached_building,
    )
    .unwrap()
}

/// GeneratorBuild.onDestroyed's subclass tail, after the base destruction body.
pub fn dispatch_on_explosion(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    detached_unit: Option<&mut Unit>,
    detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if !frame.state.rules.borrow().reactor_explosions {
        return Ok(());
    }
    let build = source(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let Some(definition) = world.logistics.definitions.get(&build.block.object_id()).cloned() else {
        return Ok(());
    };
    let definition_body = definition.borrow();
    if !matches!(&*definition_body,
        LogisticsBlock::SolarGenerator(_) | LogisticsBlock::ThermalGenerator(_)
        | LogisticsBlock::PowerGenerator(_)
        | LogisticsBlock::ConsumeGenerator(_) | LogisticsBlock::HeaterGenerator(_)
        | LogisticsBlock::NuclearReactor(_) | LogisticsBlock::ImpactReactor(_)
        | LogisticsBlock::VariableReactor(_)) {
        return Ok(());
    }
    let state = source_state(
        world,
        access,
        reference,
        detached_unit.as_deref(),
        detached_building.as_deref(),
    );
    let (_, should_explode) = match (&*definition_body, state) {
        (LogisticsBlock::PowerGenerator(config), LogisticsState::PowerGenerator(state)) => (
            config,
            state.should_explode(config, build.enabled),
        ),
        (LogisticsBlock::SolarGenerator(config), LogisticsState::SolarGenerator(state)) => (
            &config.generator,
            state.should_explode(&config.generator, build.enabled),
        ),
        (LogisticsBlock::ThermalGenerator(config), LogisticsState::ThermalGenerator(state)) => (
            &config.generator,
            state
                .generator
                .should_explode(&config.generator, build.enabled),
        ),
        (LogisticsBlock::ConsumeGenerator(config), LogisticsState::ConsumeGenerator(state)) => (
            &config.generator,
            state.warmup >= config.generator.explosion_min_warmup,
        ),
        (LogisticsBlock::HeaterGenerator(config), LogisticsState::HeaterGenerator(state)) => (
            &config.consumer.generator,
            state.consumer.warmup >= config.consumer.generator.explosion_min_warmup,
        ),
        (LogisticsBlock::NuclearReactor(config), LogisticsState::NuclearReactor(state)) => {
            (&config.generator, state.should_explode(config, build))
        }
        (LogisticsBlock::VariableReactor(config), LogisticsState::VariableReactor(state)) => (&config.generator, state.should_explode()),
        (LogisticsBlock::ImpactReactor(config), LogisticsState::ImpactReactor(state)) => {
            (&config.generator, state.should_explode(config, build))
        }
        _ => unreachable!(),
    };
    drop(definition_body);
    if should_explode {
        on_explosion(
            &definition,
            world,
            combat,
            access,
            frame,
            reference,
            detached_unit,
            detached_building,
        )?;
    }
    Ok(())
}

struct Atlas<'a>(&'a dyn RegionSource);

impl RegionSource for Atlas<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        self.0.region(name)
    }

    fn has_region(&self, name: &str) -> bool {
        self.0.has_region(name)
    }

    fn is_found(&self, region: &TextureRegion) -> bool {
        self.0.is_found(region)
    }
}

fn read_generator<R>(
    definition: &crate::world::Definition<LogisticsBlock>,
    read: impl FnOnce(&PowerGenerator) -> R,
) -> R {
    let body = definition.borrow();
    let config = match &*body {
        LogisticsBlock::PowerGenerator(config) => config,
        LogisticsBlock::SolarGenerator(config) => &config.generator,
        LogisticsBlock::ThermalGenerator(config) => &config.generator,
        LogisticsBlock::ConsumeGenerator(config) => &config.generator,
        LogisticsBlock::HeaterGenerator(config) => &config.consumer.generator,
        LogisticsBlock::NuclearReactor(config) => &config.generator,
        LogisticsBlock::ImpactReactor(config) => &config.generator,
        LogisticsBlock::VariableReactor(config) => &config.generator,
        _ => unreachable!(),
    };
    read(config)
}

/// Every source field read resolves the same definition allocation. No guard
/// survives a damage, deconstruction, bullet, puddle or effect callback.
fn on_explosion(
        definition: &crate::world::Definition<LogisticsBlock>,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &BuildingRef,
        mut detached_unit: Option<&mut Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        if read_generator(definition, |config| config.explosion_damage) > 0 {
            let build = source(
                world,
                access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let (x, y) = (build.x, build.y);
            combat.damage_area_with_detached(
                world,
                access,
                None,
                x,
                y,
                read_generator(definition, |config| config.explosion_radius) as f32 * TILE_SIZE,
                read_generator(definition, |config| config.explosion_damage) as f32,
                false,
                true,
                true,
                detached_unit.as_deref_mut(),
                detached_building.as_deref_mut(),
                frame,
            )?;
        }

        if read_generator(definition, |config| config.explosion_ignition_chance) > 0.0 || read_generator(definition, |config| config.explosion_breaks_props) {
            let build = source(
                world,
                access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let (tile_x, tile_y) = (build.tile_x(), build.tile_y());
            // Geometry.circle iterates x first, then y, and invokes each cell
            // immediately. Keep that order while propagating synchronous errors.
            let circle_radius = read_generator(definition, |config| config.explosion_radius);
            for dx in -circle_radius..=circle_radius {
                for dy in -circle_radius..=circle_radius {
                    if !Mathf::within(dx as f32, dy as f32, 0.0, 0.0, circle_radius as f32)
                    {
                        continue;
                    }
                    let (tx, ty) = (tile_x.wrapping_add(dx), tile_y.wrapping_add(dy));
                    let tile = world.tile(tx, ty).map(|tile| tile.pos());
                    let build = source(
                        world,
                        access,
                        reference,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    );
                    let distance = Mathf::dst(
                        build.tile_x() as f32,
                        build.tile_y() as f32,
                        tx as f32,
                        ty as f32,
                    );
                    if read_generator(definition, |config| config.explosion_ignition_chance) > 0.0
                        && Mathf::chance(
                            &mut world.rng,
                            (read_generator(definition, |config| config.explosion_ignition_chance)
                                * if read_generator(definition, |config| config.explosion_scale_ignition_chance) {
                                    1.0 - Mathf::sqrt(distance / read_generator(definition, |config| config.explosion_radius) as f32)
                                } else {
                                    1.0
                                }) as f64,
                        )
                    {
                        world.timers.run(
                            distance / read_generator(definition, |config| config.explosion_speed),
                            SimulationTask::PowerGeneratorIgnition(PowerGeneratorIgnition { tile }),
                        );
                    }

                    if read_generator(definition, |config| config.explosion_breaks_props) {
                        if let Some(tile) = tile {
                            let block = world.tile_at(tile).unwrap().block.clone();
                            if world.resolve_block(&block).unit_move_breakable {
                                ConstructRuntime::finish_deconstruct_at(
                                    world, tile, block, None, combat, access, frame,
                                )?;
                            }
                        }
                    }
                }
            }
        }

        if read_generator(definition, |config| config.explosion_fireballs) > 0 {
            let amount = world.rng.random_int(1, read_generator(definition, |config| config.explosion_fireballs));
            for _ in 0..amount {
                let build = source(
                    world,
                    access,
                    reference,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let (x, y) = (build.x, build.y);
                let angle = world.rng.random_max(360.0);
                let velocity = world.rng.random(0.5, 1.0);
                let fireball = combat.special_bullets.as_ref().unwrap().fireball.clone();
                let mut spawn = BulletSpawn::new(fireball, DERELICT, x, y, angle);
                spawn.velocity_scale = velocity;
                combat.create_net_with_detached(
                    world,
                    spawn,
                    access,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                    frame,
                )?;
            }
        }

        let build = source(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let (x, y) = (build.x, build.y);
        frame.emit_plain_effect(
            &world.timers,
            &read_generator(definition, |config| config.explode_effect.clone()),
            x,
            y,
            0.0,
            Color::WHITE,
        );
        let sound = read_generator(definition, |config| config.explode_sound.clone());
        frame.services.sound_at(&mut world.rng, &sound, x, y, 1.0, 1.0);

        if read_generator(definition, |config| config.explosion_puddle_liquid.is_some()) {
            let mut i = 0;
            while i < read_generator(definition, |config| config.explosion_puddles) {
                i += 1;
                let angle = world.rng.random_max(360.0);
                let length = world.rng.random_max(read_generator(definition, |config| config.explosion_puddle_range));
                let mut offset = Vec2::default();
                offset.trns(angle, length);
                let build = source(
                    world,
                    access,
                    reference,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let tile = world
                    .tile_world(build.x + offset.x, build.y + offset.y)
                    .map(|tile| tile.pos());
                if let Some(tile) = tile {
                    let context = PuddleContext::from_state(
                        frame.state,
                        combat.environment.delta,
                        frame.services.net.client(),
                        frame.services.headless,
                    );
                    Puddles::deposit_with_detached_ref(
                        world,
                        combat,
                        access,
                        frame,
                        tile,
                        tile,
                        &read_generator(definition, |config| config.explosion_puddle_liquid.clone()).unwrap(),
                        read_generator(definition, |config| config.explosion_puddle_amount),
                        true,
                        false,
                        context,
                        detached_unit.as_deref_mut(),
                        detached_building.as_deref_mut(),
                    )?;
                }
            }
        }

        if read_generator(definition, |config| config.explosion_shake) > 0.0 {
            let build = source(
                world,
                access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            combat.events.push(CombatEvent::Shake {
                x: build.x,
                y: build.y,
                intensity: read_generator(definition, |config| config.explosion_shake),
                duration: read_generator(definition, |config| config.explosion_shake_duration),
            });
        }

        if read_generator(definition, |config| config.explosion_scorch_size) > 0 && !frame.services.headless {
            let build = source(
                world,
                access,
                reference,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            let (x, y) = (build.x, build.y);
            Decals::scorch(
                world,
                &Atlas(frame.services.regions.unwrap()),
                false,
                x,
                y,
                read_generator(definition, |config| config.explosion_scorch_size),
            );
        }
        Ok(())
    }
