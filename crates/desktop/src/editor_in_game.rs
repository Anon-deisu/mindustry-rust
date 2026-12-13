// Source: core/src/mindustry/editor/MapEditorDialog.java (editInGame)
use mindustry::{
    content::UnitTypes,
    core::runtime_context::UnitFrameContext,
    entities::unit_creation::UnitCreateContext,
    game::{Gamemode, State, Teams},
    maps::Map,
    world::{TILE_SIZE, blocks::distribution::runtime::LogisticsBlock, meta::env},
};
use std::{collections::HashMap, io};

impl super::Application {
    pub(super) fn schedule_editor_in_game(&mut self) {
        self.ui.editor.menu_shown = false;
        self.schedule_editor_load(super::ui_actions::EditorLoadTask::EditInGame);
    }

    pub(super) fn edit_in_game(&mut self) -> io::Result<()> {
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        self.with_editor_simulation(|editor, logic, services| {
            editor.hide_completed();
            // The source deliberately does not call Logic.reset: the existing
            // buildings, units, payloads and editor tiles remain the originals.
            logic.state.teams = Teams::default();
            logic.bind_team_building_indices();
            logic.players.resolve_handle_mut(&player).reset(
                &mut logic.world, &mut logic.units, &logic.state.rules.borrow(),
            ).map_err(io::Error::other)?;

            // Rules.copy is the source's JSON copy. Only the editor-mode copy
            // is new; resumeEditing receives the original Rules handle.
            let mut playing_rules = logic.state.rules.borrow().copy(services.registry, &logic.world.blocks, &|reference| logic.world.resolve_building_ref(&logic.units, reference, None).tile, &mindustry::io::json_io::JsonReadContext { building: &|position| logic.world.current_build_ref(position), marker_textures: services.marker_textures, unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal })
                .map_err(io::Error::other)?;
            Gamemode::Editor.apply(&mut playing_rules);
            let saved_rules = std::mem::replace(&mut logic.state.rules, mindustry::game::RulesRef::new(playing_rules));
            logic.units.rules = logic.state.rules.clone();
            logic.world.processors.rules = logic.state.rules.clone();
            editor.preserve_rules_for_edit_in_game(saved_rules);
            logic.state.rules.borrow_mut().limit_map_area = false;
            logic.state.rules.borrow_mut().sector = None;
            logic.state.rules.borrow_mut().fog = false;
            logic.state.map = Map::from_tags(HashMap::from([
                ("name".into(), "Editor Playtesting".into()),
                ("width".into(), logic.world.width().to_string()),
                ("height".into(), logic.world.height().to_string()),
            ]), &services.settings.get_data_directory().join("maps"));
            logic.set_state(State::Playing, services)
        })?;

        // This is the established complete World.endMapLoad host, including
        // the real world-load subscribers and their player/camera services.
        self.with_save_runtime(|runtime| runtime.finish_world_load())?;
        let display = self.native.as_ref().unwrap().surface.inner_size();
        let position = self.with_editor_simulation(|editor, logic, services| {
            {
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    weather: &mut logic.weather,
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
                frame.set_player_unit(&mut logic.world, &mut logic.units, &mut logic.combat, &player, None)?;
            }

            // Java's enhanced-for uses Seq's own incrementing iterator, not
            // EntityGroup.each's removal-adjusted cursor or a copied sequence.
            let mut index = 0;
            while index < logic.units.unit_group.size() {
                let reference = logic.units.unit_group.index(index);
                index += 1;
                if logic.units.resolve_ref(&logic.world, &reference, None).spawned_by_core {
                    logic.units.remove_ref(
                        &mut logic.world, &mut logic.combat, services, &reference, None,
                    );
                }
            }
            logic.weather.clear(&mut logic.world, services);
            logic.play(services)?;

            let center = editor.project_view_point(
                &logic.world, display.width as f32 / 2.0, display.height as f32 / 2.0,
            );
            let best = logic.players.resolve_handle(&player).best_core(
                &logic.state, &logic.world, &logic.units,
            );
            {
                let current = logic.players.resolve_handle_mut(&player);
                current.x = center.0 as f32 * TILE_SIZE;
                current.y = center.1 as f32 * TILE_SIZE;
            }
            let unit_type = match best {
                Some(core) => {
                    let block = &logic.world.resolve_building_ref(&logic.units, &core, None).block;
                    let definition = logic.world.logistics.definition_handle(block).unwrap();
                    let definition = definition.borrow();
                    let LogisticsBlock::Core(config) = &*definition else {
                        unreachable!("Player.bestCore returns a CoreBuild");
                    };
                    config.unit_type.clone()
                }
                None if logic.state.rules.borrow().has_env(env::SCORCHING) => logic.units.builtin_unit_type_ref(UnitTypes::EVOKE),
                None => logic.units.builtin_unit_type_ref(UnitTypes::ALPHA),
            };
            let current = logic.players.resolve_handle(&player);
            let (x, y) = (current.x, current.y);
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                weather: &mut logic.weather,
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
            let unit = logic.units.spawn_ref_type(
                &unit_type, editor.editor.draw_team, x, y, 0.0,
                &mut UnitCreateContext { world: &mut logic.world, frame: &mut frame },
            )?;
            logic.units.resolve_ref_mut(&mut logic.world, &unit, None).spawned_by_core = true;
            frame.set_player_unit(&mut logic.world, &mut logic.units, &mut logic.combat, &player, Some(unit.clone()))?;
            let unit = logic.units.resolve_ref(&logic.world, &unit, None);
            let current = frame.players.resolve_handle_mut(&player);
            current.x = unit.x;
            current.y = unit.y;
            Ok((unit.x, unit.y))
        })?;
        self.camera.x = position.0;
        self.camera.y = position.1;
        self.map_render_dirty = true;
        Ok(())
    }
}
