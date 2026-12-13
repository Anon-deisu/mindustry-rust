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
        let renderer = &self.native.as_ref().unwrap().renderer;
        let metrics = renderer.font_metrics();
        self.ui.editor.info.show(&mut self.ui.editor.editor.tags, metrics)?;
        self.ui.editor.info.layout(&self.ui.bundle, metrics, renderer);
        self.ui.editor.info.sync_pointer(self.input.pointer, metrics);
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
                self.ui.editor.info_rules.show(&self.logic.state.rules.borrow());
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
                self.ui.editor.info_generate.selected = None;
                self.ui.editor.info_generate.show(&self.logic.world, self.input.pointer);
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
    pub(super) fn input_editor_info_rules(&mut self, event: UiInput) -> io::Result<()> {
        let renderer = &self.native.as_ref().unwrap().renderer;
        let dialog = &mut self.ui.editor.info_rules;
        dialog.set_text_styles(&self.ui.styles, renderer);
        if dialog.has_content_child() {
            if let Some(message) = dialog.input_content_parts(
                event,
                &mut self.logic.state.rules.borrow_mut(),
                &mut self.logic.world,
                &self.logic.units,
                &self.logic.weather.definitions,
                &self.ui.bundle,
                renderer.font_metrics(),
            ) {
                self.ui.show_info(message);
            }
        } else {
            dialog.input_with_reset(
                event,
                &mut self.logic.state.rules.borrow_mut(),
                mindustry::game::Rules::default,
                &self.ui.bundle,
                renderer.font_metrics(),
            );
            dialog.open_content_child_parts(&mut self.logic.state.rules.borrow_mut(), &self.logic.world.items);
            if let Some(id) = dialog.take_planet_choice() {
                dialog.apply_planet(
                    &mut self.logic.state.rules.borrow_mut(),
                    &self.planets.all[id as usize],
                    &self.content,
                    &mindustry::io::json_io::JsonReadContext {
                        building: &|position| self.logic.world.current_build_ref(position),
                        marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(renderer),
                        unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
                    },
                );
            }
            if let Some(command) = dialog.take_clipboard_command() {
                self.editor_info_rules_clipboard(command)?;
            }
        }
        if self.ui.editor.info_rules.changed {
            self.ui.editor.saved = false;
        }
        Ok(())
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
                let spawns = std::mem::take(&mut self.logic.state.rules.borrow_mut().spawns);
                let text = mindustry::io::json_io::write(
                    &*self.logic.state.rules.borrow(),
                    &self.content,
                    &self.logic.world.blocks,
                    &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile,
                )
                    .map_err(io::Error::other)?;
                self.copy_text(&text)
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.logic.state.rules.borrow_mut().spawns = spawns;
                self.ui.editor.info_rules.clipboard_completed();
            }
            RulesClipboardCommand::Paste => {
                let text = self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?
                    .unwrap();
                let result =
                    mindustry::io::json_io::read::<mindustry::game::Rules>(&text, &self.content, &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal });
                match result {
                    Ok(mut rules) => {
                        // JsonIO.copy(newRules, rules) is the source's shallow
                        // field copy; retain the original map-specific objects.
                        rules.spawns = std::mem::take(&mut self.logic.state.rules.borrow_mut().spawns);
                        rules.objectives = std::mem::take(&mut self.logic.state.rules.borrow_mut().objectives);
                        *self.logic.state.rules.borrow_mut() = rules;
                        self.ui.editor.info_rules.show(&self.logic.state.rules.borrow());
                        self.ui.editor.info_rules.changed = true;
                    }
                    Err(error) => {
                        eprintln!("[Rules] {error}");
                        self.ui.show_error_message("@rules.invaliddata");
                    }
                }
                self.ui.editor.info_rules.clipboard_completed();
            }
        }
        Ok(())
    }
    pub(super) fn open_filter_logic(&mut self) {
        let editor = &self.ui.editor;
        let dialog = if editor.info_generate.shown { &editor.info_generate } else { &editor.generate };
        if let Some(code) = dialog.logic_code() {
            // LogicDialog.show opens an empty canvas on a parse error.
            if let Err(error) = self.ui.logic_dialog.show(code, true) {
                self.ui.show_error_message(error.to_string());
            }
            self.ui.logic_dialog.in_editor = true;
        }
    }

    pub(super) fn input_editor_info_generate(&mut self, event: UiInput) -> io::Result<()> {
        let commands = self
            .ui
            .editor
            .info_generate
            .input(event, &mut self.logic.world, &self.content);
        for command in commands {
            match command {
                GenerateCommand::Store => {
                    for filter in &mut self.ui.editor.info_generate.filters {
                        filter.seed = 0;
                    }
                    let text = self
                        .ui
                        .editor
                        .info_generate
                        .copy_text(&self.content, &self.logic.world.blocks)
                        .map_err(io::Error::other)?;
                    self.ui.editor.editor.tags.insert("genfilters".into(), text);
                    self.ui.editor.info_generate.finish_apply();
                    self.ui.editor.saved = false;
                }
                GenerateCommand::Reset => {
                    self.ui.editor.info_generate.filters = mindustry::maps::maps::read_filters(
                        "", &self.logic.world, &self.content,
                    ).map_err(io::Error::other)?;
                    self.ui.editor.info_generate.selected = None;
                    self.ui.editor.info_generate.update_preview(&self.logic.world);
                }
                GenerateCommand::Copy => {
                    let text = self
                        .ui
                        .editor
                        .info_generate
                        .copy_text(&self.content, &self.logic.world.blocks)
                        .map_err(io::Error::other)?;
                    self.copy_text(&text)
                        .map_err(|error| io::Error::other(error.to_string()))?;
                    self.ui.show_info_fade("@copied");
                }
                GenerateCommand::Paste => {
                    if let Some(text) = self
                        .clipboard_text()
                        .map_err(|error| io::Error::other(error.to_string()))?
                    {
                        if let Err(error) = self.ui.editor.info_generate
                            .paste_text(&text, &self.content, &self.logic.world)
                        {
                            self.ui.show_exception("", &io::Error::other(error));
                        }
                    }
                }
                GenerateCommand::Apply => unreachable!(
                    "MapInfo generator stores filters rather than applying to the world"
                ),
            }
        }
        Ok(())
    }
}
