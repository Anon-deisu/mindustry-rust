// Source: core/src/mindustry/editor/MapInfoDialog.java
//! Map information and its original child dialogs act on canonical editor tags/rules.
use mindustry::{
    editor::map_info_dialog::MapInfoCommand,
    ui::{
        UiInput,
        dialogs::{
            custom_rules_dialog::RulesClipboardCommand, map_editor_dialog::EditorCommand,
            map_generate_dialog::GenerateCommand,
        },
    },
};
use std::{error::Error, io};

impl super::Application {
    pub(super) fn show_editor_map_info(&mut self) -> io::Result<()> {
        self.ui.editor.info.show(
            &mut self.ui.editor.editor.tags,
            self.native.as_ref().unwrap().renderer.font_metrics(),
            self.ui.menu.platform.mobile,
        )?;
        self.ui.editor.menu_shown = false;
        Ok(())
    }
    pub(super) fn map_info_command(
        &mut self,
        command: MapInfoCommand,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            MapInfoCommand::Rules => {
                self.ui.editor.info_rules.set_planets(&self.planets);
                self.ui.editor.info_rules.in_game = self.logic.state.is_game();
                self.ui.editor.info_rules.show(&self.logic.state.rules);
                self.ui.editor.info.hide();
            }
            MapInfoCommand::Waves => {
                self.editor_command(EditorCommand::Waves)?;
                self.ui.editor.info.hide();
            }
            MapInfoCommand::Objectives => {
                self.show_map_objectives()?;
                self.ui.editor.info.hide();
            }
            MapInfoCommand::Generation => {
                let text = self
                    .ui
                    .editor
                    .editor
                    .tags
                    .get("genfilters")
                    .map(String::as_str)
                    .unwrap_or("");
                let mut filters =
                    mindustry::maps::maps::read_filters(text, &self.logic.world, &self.content)?;
                for filter in &mut filters {
                    filter.randomize(&mut self.logic.world.rng);
                }
                self.ui.editor.info_generate.filters = filters;
                self.ui.editor.info_generate.show(&self.logic.world, self.ui.editor.mobile);
                self.ui.editor.info.hide();
            }
            MapInfoCommand::Locales => {
                self.editor_command(EditorCommand::Locales)?;
                self.ui.editor.info.hide();
            }
            MapInfoCommand::Processors => self.show_map_processors()?,
            MapInfoCommand::Assets => self.show_editor_assets()?,
            MapInfoCommand::Text(_) => {
                unreachable!("native text commands route through the field dispatcher")
            }
        }
        Ok(())
    }
    pub(super) fn input_editor_info_rules(
        &mut self,
        event: UiInput,
    ) -> io::Result<Vec<mindustry::ui::UiAction>> {
        let mut actions = Vec::new();
        let dialog = &mut self.ui.editor.info_rules;
        if dialog.has_content_child() {
            let response = dialog.input_content_parts(
                event,
                &mut self.logic.state.rules,
                &mut self.logic.world,
                &self.logic.units,
                &self.logic.weather.definitions,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            actions = response.actions;
            if let Some(message) = response.message {
                self.ui.show_info(message);
            }
        } else {
            dialog.input_with_reset(
                event,
                &mut self.logic.state.rules,
                mindustry::game::Rules::default,
                &self.ui.bundle,
            );
            dialog.open_content_child_parts(&mut self.logic.state.rules, &self.logic.world.items);
            if let Some(id) = dialog.take_planet_choice() {
                dialog
                    .apply_planet(
                        &mut self.logic.state.rules,
                        &self.planets.all[id as usize],
                        &self.content,
                    )
                    .map_err(io::Error::other)?;
            }
            if let Some(command) = dialog.take_clipboard_command() {
                self.editor_info_rules_clipboard(command)?;
            }
        }
        if self.ui.editor.info_rules.changed {
            self.ui.editor.saved = false;
        }
        Ok(actions)
    }
    fn editor_info_rules_clipboard(&mut self, command: RulesClipboardCommand) -> io::Result<()> {
        match command {
            RulesClipboardCommand::Read => {
                let text = self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.ui
                    .editor
                    .info_rules
                    .set_clipboard_available(text.as_deref());
            }
            RulesClipboardCommand::Copy => {
                self.ui.show_info_fade("@copied");
                // CustomRulesDialog temporarily removes the original spawn list
                // during its clipboard serialization, then restores that list.
                let spawns = std::mem::take(&mut self.logic.state.rules.spawns);
                let text = mindustry::io::json_io::write(
                    &self.logic.state.rules,
                    &self.content,
                    &self.logic.world.blocks,
                )
                .map_err(io::Error::other)?;
                self.copy_text(&text)
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.logic.state.rules.spawns = spawns;
                self.ui.editor.info_rules.clipboard_completed();
            }
            RulesClipboardCommand::Paste => {
                let text = self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?
                    .unwrap();
                let result =
                    mindustry::io::json_io::read::<mindustry::game::Rules>(&text, &self.content);
                match result {
                    Ok(mut rules) => {
                        // JsonIO.copy(newRules, rules) is the source's shallow
                        // field copy; retain the original map-specific objects.
                        rules.spawns = std::mem::take(&mut self.logic.state.rules.spawns);
                        rules.objectives = std::mem::take(&mut self.logic.state.rules.objectives);
                        self.logic.state.rules = rules;
                        self.ui.editor.info_rules.show(&self.logic.state.rules);
                        self.ui.editor.info_rules.changed = true;
                    }
                    Err(error) => {
                        crate::native_log::error!("[Rules] {error}");
                        self.ui.show_error_message("@rules.invaliddata");
                    }
                }
                self.ui.editor.info_rules.clipboard_completed();
            }
        }
        Ok(())
    }
    pub(super) fn input_editor_info_generate(&mut self, event: UiInput) -> io::Result<()> {
        let commands =
            self.ui
                .editor
                .info_generate
                .input(event, &mut self.logic.world, &self.content);
        for command in commands {
            self.handle_generate_command(command)?;
        }
        Ok(())
    }

    pub(super) fn handle_generate_command(&mut self, command: GenerateCommand) -> io::Result<()> {
        let clipboard = if matches!(command, GenerateCommand::Paste | GenerateCommand::PasteBlock(..)) {
            self.clipboard_text().map_err(|error| io::Error::other(error.to_string()))?
        } else {
            None
        };
        let dialog = if self.ui.editor.info_generate.shown {
            &mut self.ui.editor.info_generate
        } else {
            &mut self.ui.editor.generate
        };
        match command {
            GenerateCommand::Store => {
                dialog.hide();
                for filter in &mut dialog.filters {
                    filter.seed = 0;
                }
                let text = dialog
                    .copy_text(&self.content, &self.logic.world.blocks)
                    .map_err(io::Error::other)?;
                self.ui.editor.editor.tags.insert("genfilters".into(), text);
                self.ui.editor.saved = false;
            }
            GenerateCommand::Reset => {
                dialog.filters = mindustry::maps::maps::read_filters(
                    "", &self.logic.world, &self.content,
                ).map_err(io::Error::other)?;
                dialog.rebuild(&self.logic.world);
            }
            GenerateCommand::Copy => {
                let text = dialog
                    .copy_text(&self.content, &self.logic.world.blocks)
                    .map_err(io::Error::other)?;
                self.copy_text(&text).map_err(|error| io::Error::other(error.to_string()))?;
            }
            GenerateCommand::Paste => {
                if let Some(text) = clipboard {
                    if let Err(error) = dialog.paste_text(&text, &self.content, &self.logic.world) {
                        self.ui.show_exception("", &io::Error::other(error));
                    }
                }
            }
            GenerateCommand::CopyBlock(name) => {
                self.copy_text(&name).map_err(|error| io::Error::other(error.to_string()))?;
                self.ui.show_info_fade("@copied");
            }
            GenerateCommand::PasteBlock(index, option) => {
                if let Some(name) = clipboard {
                    dialog.paste_block(index, option, &name, &self.content, &self.logic.world);
                }
            }
            GenerateCommand::EditLogic(code) => {
                if let Err(error) = self.ui.logic_dialog.show_script(
                    &code, true, &self.logic.world.processors.globals,
                ) {
                    crate::native_log::error!("[LogicDialog] {error}");
                }
                self.ui.logic_dialog.in_editor = true;
                self.refresh_logic_clipboard().map_err(|error| io::Error::other(error.to_string()))?;
            }
            GenerateCommand::Apply => self.load_and("@loading", |app| {
                app.with_editor_simulation(|editor, logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    editor.generate.hide();
                    editor.editor.apply_filters(
                        &mut logic.world,
                        &mut editor.generate.filters,
                        &mut logic.combat,
                        &mut mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                        &mut frame,
                    )?;
                    editor.saved = false;
                    Ok(())
                })
            }),
        }
        Ok(())
    }
}
