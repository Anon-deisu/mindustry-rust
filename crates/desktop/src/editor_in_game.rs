// Source: core/src/mindustry/editor/MapEditorDialog.java (editInGame)
use mindustry::{
    content::UnitTypes,
    core::runtime_context::UnitFrameContext,
    entities::unit_creation::UnitCreateContext,
    game::{Gamemode, State, Teams},
    maps::Map,
    ui::{UiAction, UiInput, fragments::hud_fragment::EditorBlockAction},
    world::{TILE_SIZE, blocks::distribution::runtime::LogisticsBlock, meta::env},
};
use std::{collections::HashMap, io};

impl super::Application {
    pub(super) fn schedule_editor_in_game(&mut self) {
        self.ui.editor.menu_shown = false;
        self.schedule_editor_load(super::ui_actions::EditorLoadTask::EditInGame);
    }

    pub(super) fn edit_in_game(&mut self) -> io::Result<()> {
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        self.hide_editor_dialog();
        self.with_editor_simulation(|editor, logic, services| {
            // The source deliberately does not call Logic.reset: the existing
            // buildings, units, payloads and editor tiles remain the originals.
            logic.state.teams = Teams::default();
            logic.bind_team_building_indices();
            logic
                .players
                .resolve_handle_mut(&player)
                .reset(&mut logic.world, &mut logic.units, &logic.state.rules)
                .map_err(io::Error::other)?;

            // Rules.copy is the source's JSON copy. Only the editor-mode copy
            // is new; resumeEditing receives the original owned Rules value.
            let mut playing_rules = logic
                .state
                .rules
                .copy(services.registry, &logic.world.blocks)
                .map_err(io::Error::other)?;
            Gamemode::Editor.apply(&mut playing_rules);
            let saved_rules = std::mem::replace(&mut logic.state.rules, playing_rules);
            editor.preserve_rules_for_edit_in_game(saved_rules);
            logic.state.rules.limit_map_area = false;
            logic.state.rules.sector = None;
            logic.state.rules.fog = false;
            logic.state.map = Map::from_tags(
                HashMap::from([
                    ("name".into(), "Editor Playtesting".into()),
                    ("width".into(), logic.world.width().to_string()),
                    ("height".into(), logic.world.height().to_string()),
                ]),
                &services.settings.get_data_directory().join("maps"),
            );
            logic.set_state(State::Playing, services)
        })?;

        // This is the established complete World.endMapLoad host, including
        // the real world-load subscribers and their player/camera services.
        self.with_save_runtime(|runtime| runtime.finish_world_load())?;
        self.native
            .as_mut()
            .unwrap()
            .renderer
            .flush_minimap_texture()
            .map_err(|error| io::Error::other(error.to_string()))?;
        let display = self.native.as_ref().unwrap().window.inner_size();
        let position = self.with_editor_simulation(|editor, logic, services| {
            {
                let mut frame = UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                frame.set_player_unit(&mut logic.world, &mut logic.units, &player, None)?;
            }

            // Java's enhanced-for uses Seq's own incrementing iterator, not
            // EntityGroup.each's removal-adjusted cursor or a copied sequence.
            let mut index = 0;
            while index < logic.units.unit_group.size() {
                let reference = logic.units.unit_group.index(index);
                index += 1;
                if logic
                    .units
                    .resolve_ref(&logic.world, &reference, None)
                    .spawned_by_core
                {
                    logic
                        .units
                        .remove_ref(&mut logic.world, &mut logic.combat, &reference, None);
                }
            }
            logic.weather.clear(&mut logic.world);
            logic.play(services)?;

            let center = editor.project_view_point(
                &logic.world,
                display.width as f32 / 2.0,
                display.height as f32 / 2.0,
            );
            let best = logic.players.resolve_handle(&player).best_core(
                &logic.state,
                &logic.world,
                &logic.units,
            );
            {
                let current = logic.players.resolve_handle_mut(&player);
                current.x = center.0 as f32 * TILE_SIZE;
                current.y = center.1 as f32 * TILE_SIZE;
            }
            let unit_type = match best {
                Some(core) => {
                    let block = &logic
                        .world
                        .resolve_building_ref(&logic.units, &core, None)
                        .block;
                    let definition = logic.world.logistics.definition_handle(block).unwrap();
                    let definition = definition.borrow();
                    let LogisticsBlock::Core(config) = &*definition else {
                        unreachable!("Player.bestCore returns a CoreBuild");
                    };
                    config.unit_type
                }
                None if logic.state.rules.has_env(env::SCORCHING) => UnitTypes::EVOKE,
                None => UnitTypes::ALPHA,
            };
            let current = logic.players.resolve_handle(&player);
            let (x, y) = (current.x, current.y);
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            let unit = logic.units.spawn_ref(
                unit_type,
                editor.editor.draw_team,
                x,
                y,
                0.0,
                &mut UnitCreateContext {
                    world: &mut logic.world,
                    frame: &mut frame,
                },
            )?;
            logic
                .units
                .resolve_ref_mut(&mut logic.world, &unit, None)
                .spawned_by_core = true;
            frame.set_player_unit(
                &mut logic.world,
                &mut logic.units,
                &player,
                Some(unit.clone()),
            )?;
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

    // HudFragment.java: editorMain uses the same InputHandler.block on both backends.
    fn editor_blocks_visible(&self) -> bool {
        self.logic.state.is_game() && self.logic.state.is_editor() && self.ui.hud.shown()
    }

    pub(super) fn editor_blocks_scroll_focus(&self) -> bool {
        self.editor_blocks_visible() && self.ui.hud.editor_blocks.has_scroll_focus(self.input.pointer)
    }

    pub(super) fn input_editor_blocks(&mut self, event: UiInput) -> io::Result<Option<Vec<UiAction>>> {
        if self.ui.hud.editor_blocks.color_picker.shown {
            self.ui.hud.editor_blocks.input_color_picker(event, &mut self.logic.world);
            return Ok(Some(Vec::new()));
        }
        if !self.editor_blocks_visible() || self.ui.has_dialog() || self.ui.chat.shown {
            return Ok(None);
        }
        let action = self.ui.hud.editor_blocks.input(
            &event,
            self.input.pointer,
            self.ui.menu.platform.mobile,
            &mut self.desktop_input.handler.block_mut(),
            &mut self.logic.world,
            &mut self.ui.settings.settings,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        )?;
        match action {
            None => return Ok(None),
            Some(EditorBlockAction::Team(team)) => self.submit_editor_team(team)?,
            Some(EditorBlockAction::Favorite(added)) => {
                if let Some(audio) = &mut self.audio {
                    let audio = &mut *audio.borrow_mut();
                    let (volume, pitch) = if added { (0.6, 2.0) } else { (0.35, 0.67) };
                    audio.play_sound(
                        audio.sound_id("uiFavorite"),
                        volume * audio.sfx_volume,
                        pitch, 0.0, false, true,
                    );
                }
            }
            Some(EditorBlockAction::Text(commands)) => {
                return Ok(Some(commands.into_iter().map(UiAction::TextFieldCommand).collect()));
            }
        }
        Ok(Some(Vec::new()))
    }

    pub(super) fn draw_editor_blocks(&mut self) {
        if !self.editor_blocks_visible() {
            return;
        }
        let player = self.logic.players.player(self.local_player_id);
        let handler = &self.desktop_input.handler;
        let mobile_controls = self.mobile_input.as_ref().map(|mobile| {
            let input = &mobile.input;
            (input.has_schematic(handler), input.show_cancel(
                handler, player, &self.logic.world, &self.logic.units, self.ui.menu.console_shown(),
            ))
        });
        let renderer = &self.native.as_ref().unwrap().renderer;
        self.ui.hud.draw_editor_blocks(
            &mut self.draw_list,
            &self.logic.world,
            self.logic.state.rules.planet,
            player.team,
            handler.block().as_ref(),
            self.input.pointer,
            mobile_controls,
            &self.ui.settings.settings,
            &self.ui.bundle,
            &self.ui.styles,
            renderer.font_metrics(),
            renderer,
        );
    }
}
