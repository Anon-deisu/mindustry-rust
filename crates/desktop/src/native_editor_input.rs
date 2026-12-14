// Source: core/src/mindustry/editor/{MapEditorDialog,MapView}.java
use std::error::Error;

use super::Application;

impl Application {
    /// Run the editor's parent update, its immediate commands, then MapView.act.
    /// The existing service split borrows the one native input state throughout.
    pub(super) fn update_editor_input(&mut self, delta_seconds: f32) -> Result<(), Box<dyn Error>> {
        if !self.ui.editor.shown {
            return Ok(());
        }
        let consumed = self.ui.editor.take_shortcut_event_consumed();
        if self.ui.editor_scene_active() && !self.ui.editor.has_field_focus() && !consumed {
            let commands = self.with_ui_input_maps_simulation(
                |editor, _, _, input, _, logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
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
                    let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
                    editor.do_input(input, &mut logic.world, &mut logic.combat, &mut access, &mut frame)
                },
            )?;
            for command in commands {
                self.editor_command(command)?;
            }
        }

        let scene_active = self.ui.editor_scene_active();
        // Scene.act also changes hover when a modal closes under a stationary cursor.
        if scene_active {
            self.ui.editor.sync_view_pointer(self.input.pointer, &self.logic.world);
        }
        let has_field = self.editor_scene_has_field();
        let keyboard_focus_none = !self.ui.has_dialog() && !has_field;
        let scroll_focused = scene_active && self.ui.editor.has_view_scroll_focus();
        self.ui.editor.act_view(
            &self.input,
            &self.bindings,
            self.logic.time.delta,
            keyboard_focus_none,
            has_field,
            scroll_focused,
            self.ui.menu.console_shown,
        );
        self.ui.editor.act_palette(delta_seconds, &self.logic.world);
        self.ui.editor.map_load.act(delta_seconds);
        self.ui.wave_info.act(delta_seconds);
        if self.ui.editor.info.shown {
            self.ui.editor.info.update(delta_seconds);
        }
        if self.ui.editor.objectives.shown {
            self.ui.editor.objectives.update(delta_seconds);
        }
        Ok(())
    }

    /// Query the actual input recipient in input_context_ui's priority order.
    /// A focused field in a covered parent is not the scene keyboard focus.
    fn editor_scene_has_field(&self) -> bool {
        let ui = &self.ui;
        if ui.loading.captures_input() || ui.error_message.text.is_some() || ui.menus.shown()
            || ui.controls.shown || ui.difficulty_guide.shown || ui.effects.shown
            || self.ui_actions.map_processors.icon_select.shown || ui.logic_dialog.shown
            || ui.editor.processors.shown || ui.message_config.shown || ui.content_info.shown
            || ui.campaign_complete.shown || ui.full_text.shown || ui.player_palette.shown
            || ui.building_color.shown || ui.canvas.shown || ui.game_data.shown
            || ui.language.shown || ui.discord.shown || ui.load_dialog.shown || ui.save_dialog.shown
            || ui.settings.shown || ui.mod_content.shown || ui.database.shown || ui.mod_browser.shown
            || ui.restart.shown || ui.planet_dialog.loadouts.shown || ui.research_dialog.shown
            || ui.planet_dialog.shown || ui.planet_dialog.campaign_rules.shown || ui.schematics.shown
            || ui.wave_info.shown || ui.editor_maps.shown()
        {
            return self.native_text_focus();
        }
        let editor = &ui.editor;
        if editor.objectives.shown { return editor.objectives.focused_text_field_id().is_some(); }
        if editor.resize_dialog.shown { return editor.resize_dialog.focused_text_field_id().is_some(); }
        if editor.info.shown { return editor.info.focused_text_field_id().is_some(); }
        if editor.info_rules.shown { return editor.info_rules.has_field_focus(); }
        if editor.info_generate.shown { return false; }
        if editor.sector_generate.shown { return editor.sector_generate.focused_text_field_id().is_some(); }
        if editor.assets.shown { return editor.assets.focused_text_field_id().is_some(); }
        if editor.map_load.export_shown || editor.map_load.import_shown || editor.map_load.shown {
            return false;
        }
        if editor.locales.active() { return editor.locales.focused_text_field_id().is_some(); }
        if ui.custom.play.shown {
            return if ui.game_rules.shown {
                ui.game_rules.has_field_focus()
            } else {
                ui.custom.play.custom_rules.has_field_focus()
            };
        }
        if editor.generate.shown || editor.menu_shown { return false; }
        editor.has_field_focus()
    }
}
