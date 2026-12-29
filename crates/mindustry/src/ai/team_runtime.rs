// Source: core/src/mindustry/core/Logic.java (server-side TeamData updates)
// Source: core/src/mindustry/ai/BaseBuilderAI.java
use super::{BaseBuilderAI, RtsAI, base_builder_ai::core_unit_type};
use crate::{
    TeamId,
    arc::graphics::Color,
    content::{ContentRegistry, Planets, SectorPresets},
    core::{
        Logic, World,
        runtime_context::{RuntimeServices, UnitFrameContext},
    },
    entities::{UnitWorld, unit_creation::UnitCreateContext},
    game::GameState,
    io::type_io,
};
use std::{cell::RefCell, io, path::Path, rc::Rc};

impl Logic {
    /// Sector generation and the server's base AI share the very same schematics.
    pub fn load_ai_bases(
        &self,
        assets: &Path,
        registry: &ContentRegistry,
        planets: &Planets,
        presets: &SectorPresets,
    ) -> io::Result<()> {
        self.bases
            .borrow_mut()
            .load(assets, &self.world, &self.units, registry, &|key| {
                type_io::tech_node_exists(self, registry, &planets.all, &presets.all, key)
            })
    }

    pub(crate) fn update_team_ai(
        &mut self,
        delta: f32,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        let world = &mut self.world;
        let units = &mut self.units;
        let mut frame = UnitFrameContext {
            state: &mut self.state,
            paths: &mut self.pathfinder,
            fog: &mut self.fog,
            players: &mut self.players,
            effects: &mut self.effects,
            spawner: &mut self.spawner,
            unit_physics: &mut self.physics,
            services,
        };
        for team in frame.state.teams.get_active(&frame.state.rules).to_vec() {
            if frame.state.rules.teams.get(team).fill_items {
                fill_core_items(world, units, frame.state, team, false);
            }
            if frame.state.rules.teams.get(team).build_ai && !frame.state.rules.pvp {
                let ai = frame
                    .state
                    .teams
                    .get_mut(team)
                    .build_ai
                    .get_or_insert_with(|| Rc::new(RefCell::new(BaseBuilderAI::new(team))))
                    .clone();
                let mut bases = self.bases.borrow_mut();
                ai.borrow_mut()
                    .update(world, units, &self.combat, &mut frame, &mut bases)?;
            }
            if frame.state.rules.teams.get(team).rts_ai {
                let ai = frame
                    .state
                    .teams
                    .get_mut(team)
                    .rts_ai
                    .get_or_insert_with(|| {
                        Rc::new(RefCell::new(RtsAI::new(
                            team,
                            world.time,
                            &mut world.rng,
                            std::env::var_os("mindustry.debug").is_some(),
                        )))
                    })
                    .clone();
                ai.borrow_mut()
                    .update(world, units, &mut frame, &self.combat, delta)?;
            }
            if frame.state.rules.teams.get(team).prebuild_ai {
                spawn_prebuild_units(world, units, &mut frame, team)?;
            }
        }
        Ok(())
    }
}

/// fillItems restricts itself to visible resources of the active planet;
/// BaseBuilderAI independently replenishes every item.
pub(super) fn fill_core_items(
    world: &mut World,
    units: &mut UnitWorld,
    state: &GameState,
    team: TeamId,
    all_items: bool,
) {
    let Some(reference) = state.teams.cores(team).first() else {
        return;
    };
    let capacity =
        crate::world::blocks::storage::core_lifecycle::core_state_in_world(world, units, reference)
            .maximum_accepted(state.rules.core_incinerates);
    let planet = state.get_planet();
    let items: Vec<_> = world
        .items
        .iter()
        .filter(|item| {
            all_items || item.is_on_planet(Some(planet), Planets::SUN) && !item.is_hidden()
        })
        .map(|item| item.id)
        .collect();
    let inventory = world
        .resolve_building_ref_mut(units, reference, None)
        .items
        .as_mut()
        .unwrap();
    for item in items {
        inventory.set(item, capacity);
    }
}

fn spawn_prebuild_units(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    team: TeamId,
) -> io::Result<()> {
    for core in frame.state.teams.cores(team).to_vec() {
        let unit_type = core_unit_type(world, units, &core);
        let building = world.resolve_building_ref(units, &core, None);
        let (x, y, flag) = (building.x, building.y, f64::from(building.pos()));
        if frame
            .state
            .teams
            .get(team)
            .unwrap()
            .unit_cache(unit_type)
            .is_some_and(|list| {
                list.iter()
                    .any(|unit| units.resolve_ref(world, unit, None).flag == flag)
            })
        {
            continue;
        }

        // UnitType.spawn already adds the unit; the subsequent generated add() is idempotent.
        let reference = units.spawn_ref(
            unit_type,
            team,
            x,
            y,
            0.0,
            &mut UnitCreateContext { world, frame },
        )?;
        units.resolve_ref_mut(world, &reference, None).flag = flag;
        if frame.services.net.server() {
            crate::net::call::unit_spawn_parts(
                frame.services.net,
                world,
                units,
                frame.state.rules.fog,
                &reference,
                frame.services.registry,
            )?;
        }
        let unit = units.resolve_ref(world, &reference, None);
        frame.emit_position_effect(world, "spawn", unit.x, unit.y, 0.0, Color::WHITE);
    }
    Ok(())
}
