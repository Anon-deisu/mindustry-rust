// Source: core/src/mindustry/core/UI.java
// Source: core/src/mindustry/ui/dialogs/PlanetDialog.java
// Source: core/src/mindustry/ui/dialogs/ResearchDialog.java
// Source: core/src/mindustry/ui/dialogs/LaunchLoadoutDialog.java
// Source: core/src/mindustry/ui/dialogs/SchematicsDialog.java
// Source: core/src/mindustry/editor/MapEditorDialog.java
// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
// Source: core/src/mindustry/ui/fragments/HudFragment.java
//! Scene-thread views of Application's canonical game, campaign, and content owners.
//! Commands leave this module without being executed; presentation owns no game state.

use super::{
    Application,
    native_mobile_ui::{MobileLayer, MobileLayout},
};
use mindustry::{
    arc::math::Mat,
    core::Logic,
    ctype::{ContentType, UnlockableContent},
    entities::abilities::Ability,
    game::{SchematicHandle, event_type::Trigger},
    graphics::{
        Layer, Pal,
        draw::{BlendMode, DrawList, TextureRegion},
        g3d::{PlanetRenderer, PlanetScene},
        schematic_renderer::PlanRenderOptions,
    },
    type_::ItemSeq,
    ui::{
        LaunchUiContext, UiAction, UiInput,
        dialogs::{
            load_dialog::{SaveDialogCommand, SaveDialogKind},
            research_dialog::CampaignView,
            schematic_tags::SchematicIconTag,
            schematics_dialog::{SchematicCatalog, SchematicContext, SchematicDetails},
        },
        element::Bounds,
        fragments::hud_fragment::HudPlayerDisplay,
    },
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::{collections::HashMap, error::Error, io, rc::Rc};

type ContextInput = (Vec<UiAction>, Vec<(SaveDialogKind, SaveDialogCommand)>);

impl Application {
    /// Refreshes the native player list from the canonical logic player group.
    /// The fragment owns only a render snapshot, so it must be rebuilt after
    /// the binding toggles it and before the next frame is drawn.
    pub(super) fn sync_native_player_list(&mut self) {
        let logic = &self.logic;
        let local = logic.players.player(self.local_player_id);
        let players: Vec<_> = logic.players.iter_group().collect();
        self.ui
            .players
            .sync(players, local, &logic.state, &self.net, |player| {
                (
                    !player.dead(&logic.world, &logic.units),
                    hud_player_display(logic, player.id).icon.name.clone(),
                )
            });
    }

    /// Chat ping parsing needs tile bounds, which change with every map load.
    pub(super) fn sync_native_chat_world_size(&mut self) {
        self.ui
            .chat
            .set_world_size(self.logic.world.width(), self.logic.world.height());
    }

    pub(super) fn native_content_hand_cursor(&self) -> bool {
        let visibility = super::visibility(&self.logic);
        let context = mindustry::ui::dialogs::database_context::DatabaseContext {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            registry: &self.content,
            visibility: &visibility,
            advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
        };
        if self.ui.mod_content.shown {
            self.ui.mod_content.hand_cursor()
        } else {
            self.ui
                .database
                .hand_cursor_at(&context, self.input.pointer)
        }
    }

    fn resume_content_pointer(&mut self) {
        // Removing the covering dialog re-enters the underlying image at the
        // current pointer, not the image hovered when the dialog opened.
        if self.ui.mod_content.shown {
            self.ui.mod_content.resume_pointer(self.input.pointer);
        } else if self.ui.database.shown {
            self.ui.database.resume_pointer(self.input.pointer);
        }
    }

    pub(super) fn input_context_ui(&mut self, event: UiInput) -> io::Result<Option<ContextInput>> {
        if let Some(actions) = self.ui.input_overlays(
            &event,
            self.native.as_ref().unwrap().renderer.font_metrics(),
            self.input.scroll_event_x,
        )? {
            return Ok(Some((actions, Vec::new())));
        }
        if let Some(chooser) = &mut self.ui.file_chooser {
            let (actions, selected) = chooser.input(
                event,
                &mut self.ui.settings.settings,
                self.native.as_ref().unwrap().renderer.font_metrics(),
                self.input.scroll_event_x,
            )?;
            if !chooser.shown {
                self.ui.file_chooser = None;
                self.platform_file_result(Ok(selected.into_iter().collect()))?;
            }
            return Ok(Some((actions, Vec::new())));
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if self.workshop.dialog.is_some() {
            return Ok(Some((self.input_workshop(event), Vec::new())));
        }
        if matches!(event, UiInput::Scroll { .. })
            && !self.ui.planet_dialog.loadouts.shown
            && let Some(owner) = self.ui.active_loadout_owner()
        {
            self.ui.loadout_mut(owner).scroll_horizontal(self.input.scroll_event_x);
        }
        if matches!(event, UiInput::Scroll { .. }) && self.ui.custom.play.help_shown() {
            self.ui.custom.play.scroll_help_horizontal(self.input.scroll_event_x);
        }
        if self.ui.chat.shown && !self.ui.menu.visible && !self.ui.has_dialog() {
            let renderer = &self.native.as_ref().unwrap().renderer;
            if let Some(commands) = self.ui.chat.input(
                &event,
                self.input.pointer,
                renderer.font_metrics(),
                renderer.content_icons(),
            ) {
                let actions = commands.into_iter().map(UiAction::TextFieldCommand).collect();
                return Ok(Some((actions, Vec::new())));
            }
        }
        if self.ui.controls.shown {
            let renderer = &self.native.as_ref().unwrap().renderer;
            return Ok(Some((
                self.ui.input_controls(
                    event, &self.bindings, renderer.font_metrics(), renderer, self.input.scroll_event_x,
                ),
                Vec::new(),
            )));
        }
        if self.ui.difficulty_guide.shown {
            return Ok(Some((
                self.ui.input_difficulty_guide(
                    event,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                ),
                Vec::new(),
            )));
        }
        if self.ui.effects.shown {
            if let Some(entry) = self.ui.effects.input(event) {
                let statement = self.ui.effects_statement.take().unwrap();
                self.ui
                    .logic_dialog
                    .canvas
                    .choose(statement, 0, &entry.borrow().name);
            }
            if !self.ui.effects.shown {
                self.ui.effects_statement = None;
            }
            return Ok(Some((Vec::new(), Vec::new())));
        }
        if self.ui_actions.map_processors.icon_select.shown {
            self.input_map_processor_icon(event)?;
            return Ok(Some((Vec::new(), Vec::new())));
        }
        if self.ui.logic_dialog.shown {
            let renderer = &self.native.as_ref().unwrap().renderer;
            return Ok(Some((
                self.ui
                    .input_logic(event, renderer.font_metrics(), renderer),
                Vec::new(),
            )));
        }
        if self.ui.editor.processors.shown {
            use mindustry::editor::map_processors_dialog::MapProcessorsCommand;
            if matches!(&event, UiInput::Scroll { .. }) {
                self.ui
                    .editor
                    .processors
                    .scroll_horizontal(self.input.scroll_event_x);
            }
            let commands = self.ui.editor.processors.input(
                event,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            );
            let mut actions = Vec::new();
            for command in commands {
                match command {
                    MapProcessorsCommand::TextField(commands) => {
                        actions.extend(commands.into_iter().map(UiAction::TextFieldCommand))
                    }
                    command => actions.push(UiAction::MapProcessorsCommand(command)),
                }
            }
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.message_config.shown {
            return Ok(Some((
                self.ui.input_message(
                    event,
                    &self.logic.world,
                    &self.logic.units,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                ),
                Vec::new(),
            )));
        }
        // These are children of context-backed dialogs too (research content,
        // editor settings, building message/color editors), not a second scene.
        if self.ui.content_info.shown
            || self.ui.campaign_complete.shown
            || self.ui.full_text.visible()
            || self.ui.player_palette.shown
            || self.ui.building_color.shown
            || self.ui.canvas.shown
            || self.ui.game_data.shown
            || self.ui.language.shown
            || self.ui.discord.shown
            || self.ui.load_dialog.shown
            || self.ui.save_dialog.shown
        {
            let content_was_shown = self.ui.content_info.shown;
            if content_was_shown {
                if matches!(&event, UiInput::KeyBindingEvent(_)) {
                    // ContentInfoDialog posts hide after this frame's placement
                    // shortcuts have seen the covering dialog.
                    self.post_native(|app| {
                        app.ui.content_info.shown = false;
                        app.resume_content_pointer();
                        Ok(())
                    });
                    return Ok(Some((Vec::new(), Vec::new())));
                }
                if matches!(&event, UiInput::Scroll { .. }) {
                    self.ui.content_info.scroll_horizontal(self.input.scroll_event_x);
                }
            }
            if self.ui.language.shown && matches!(event, UiInput::KeyEscape) {
                self.post_native(|app| {
                    app.ui.language.hide();
                    Ok(())
                });
                return Ok(Some((Vec::new(), Vec::new())));
            }
            let result = self.ui.input_game_with_saves(
                event,
                &mut self.logic,
                &self.saves,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            if content_was_shown && !self.ui.content_info.shown {
                self.resume_content_pointer();
            }
            return Ok(Some(result));
        }
        if self.ui.host.shown {
            let actions = self.ui.host.input_with_metrics(
                event,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.join.shown {
            let actions = self.ui.join.input_with_metrics(
                event,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
                &mut self.ui.menus,
            )?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.settings.shown {
            return Ok(Some((
                self.ui
                    .input_settings(event, self.native.as_ref().unwrap().renderer.font_metrics()),
                Vec::new(),
            )));
        }
        if self.ui.mod_content.shown {
            let actions = self.ui.mod_content.input(event);
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.database.shown {
            let visibility = super::visibility(&self.logic);
            let renderer = &self.native.as_ref().unwrap().renderer;
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                registry: &self.content,
                visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            let actions = self.ui.database.input(
                event,
                &context,
                renderer.font_metrics(),
                renderer.content_icons(),
                self.input.pressed(mindustry::input::Key::ShiftLeft),
            )?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.mod_browser.shown {
            use mindustry::ui::dialogs::mod_browser_dialog::ModBrowserCommand;
            let actions = self
                .ui
                .mod_browser
                .input(
                    event,
                    &self.ui.bundle,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                )
                .into_iter()
                .map(|command| match command {
                    ModBrowserCommand::TextField(command) => UiAction::TextFieldCommand(command),
                    command => UiAction::ModBrowserCommand(command),
                })
                .collect();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.mods.shown {
            let actions = self.ui.mods.input_with_metrics(
                event,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.restart.shown {
            return Ok(Some((
                self.ui.input_restart(
                    event,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                ),
                Vec::new(),
            )));
        }
        if self.ui.planet_dialog.loadouts.shown {
            if matches!(&event, UiInput::Scroll { .. }) {
                self.ui.planet_dialog.loadouts.scroll_horizontal(self.input.scroll_event_x);
            }
            let context = LaunchUiContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                registry: &self.content,
                schematics: &self.schematics,
                loadouts: &self.loadouts,
            };
            return Ok(Some((
                self.ui
                    .input_launch_loadout(event, &context, &mut self.universe)?,
                Vec::new(),
            )));
        }
        if self.ui.research_dialog.shown
            || self.ui.planet_dialog.shown
            || self.ui.planet_dialog.campaign_rules.shown
        {
            return Ok(Some((
                self.ui.input_campaign(
                    event,
                    &self.logic,
                    &mut self.planets,
                    &self.sector_presets,
                    &self.tech_tree,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                    self.input.pressed(mindustry::input::Key::ShiftLeft)
                        || self.input.pressed(mindustry::input::Key::ShiftRight),
                )?,
                Vec::new(),
            )));
        }
        if self.ui.schematics.shown {
            if matches!(&event, UiInput::Scroll { .. }) {
                self.ui.schematics.scroll_horizontal(self.input.scroll_event_x);
            }
            let clipboard_available = self.ui.schematics.importing()
                && self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?
                    .is_some_and(|text| text.starts_with("bXNjaA"));
            let icons = self.schematic_content_tags();
            let context = self.schematic_ui_context(clipboard_available);
            let catalog = SchematicCatalog {
                schematics: self.schematics.all(),
                tags: &self.schematic_tags,
                icons: &icons,
            };
            return Ok(Some((
                self.ui.input_schematics(
                    event,
                    &catalog,
                    context,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                )?,
                Vec::new(),
            )));
        }
        if self.ui.wave_info.shown {
            if matches!(&event, UiInput::Scroll { .. }) {
                self.ui.wave_info.scroll_horizontal(self.input.scroll_event_x);
            }
            let clipboard = self
                .clipboard_text()
                .map_err(|error| io::Error::other(error.to_string()))?;
            self.ui
                .wave_info
                .set_clipboard_available(clipboard.as_deref());
            let was_shown = self.ui.wave_info.shown;
            let commands = self.ui.wave_info.input(
                event,
                &mut self.logic.state.rules,
                &self.logic.units,
                &self.content,
                &mut self.logic.world,
                &mut self.logic.spawner,
                &mut self.waves,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            if was_shown && !self.ui.wave_info.shown && self.ui.editor.shown {
                self.ui.editor.saved = false;
            }
            let actions = commands
                .into_iter()
                .map(|command| match command {
                    mindustry::editor::wave_info_dialog::WaveInfoCommand::TextField(command) => {
                        UiAction::TextFieldCommand(command)
                    }
                    command => UiAction::WaveInfo(command),
                })
                .collect();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.editor_maps.shown() {
            let renderer = &self.native.as_ref().unwrap().renderer;
            let actions = self
                .ui
                .input_editor_maps(event, renderer.font_metrics())
                .map_err(|error| io::Error::other(error.to_string()))?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.editor.shown {
            if self.ui.editor.objectives.shown {
                use mindustry::editor::map_objectives_dialog::MapObjectivesCommand;
                let clipboard = self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.ui
                    .editor
                    .objectives
                    .set_clipboard_available(clipboard.as_deref());
                let visibility = super::visibility(&self.logic);
                let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                let commands = self.ui.editor.objectives.input(
                    event,
                    &self.ui.bundle,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                    &context,
                )?;
                let actions = commands
                    .into_iter()
                    .map(|command| match command {
                        MapObjectivesCommand::Text(command) => UiAction::TextFieldCommand(command),
                        command => UiAction::MapObjectivesCommand(command),
                    })
                    .collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.resize_dialog.shown {
                let commands = self
                    .ui
                    .editor
                    .resize_dialog
                    .input(event, self.native.as_ref().unwrap().renderer.font_metrics());
                let actions = commands
                    .into_iter()
                    .map(|command| match command {
                        mindustry::editor::map_resize_dialog::MapResizeCommand::Text(command) => {
                            UiAction::TextFieldCommand(command)
                        }
                        command => UiAction::MapResizeCommand(command),
                    })
                    .collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info.shown {
                let commands = self.ui.editor.info.input(
                    event,
                    &mut self.ui.editor.editor.tags,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                )?;
                let actions = commands
                    .into_iter()
                    .map(|command| match command {
                        mindustry::editor::map_info_dialog::MapInfoCommand::Text(command) => {
                            UiAction::TextFieldCommand(command)
                        }
                        command => UiAction::MapInfoCommand(command),
                    })
                    .collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info_rules.shown {
                let actions = self.input_editor_info_rules(event)?;
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info_generate.shown {
                self.input_editor_info_generate(event)?;
                return Ok(Some((Vec::new(), Vec::new())));
            }
            if self.ui.editor.sector_generate.shown {
                use mindustry::editor::sector_generate_dialog::SectorGenerateCommand;
                let commands = self.ui.editor.sector_generate.input(
                    event,
                    &self.planets,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                );
                let actions = commands
                    .into_iter()
                    .map(|command| match command {
                        SectorGenerateCommand::TextField(command) => {
                            UiAction::TextFieldCommand(command)
                        }
                        command => UiAction::SectorGenerateCommand(command),
                    })
                    .collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.assets.shown {
                if matches!(&event, UiInput::Scroll { .. }) {
                    self.ui.editor.assets.scroll_horizontal(self.input.scroll_event_x);
                }
                let clipboard = self
                    .clipboard_text()
                    .map_err(|error| io::Error::other(error.to_string()))?;
                self.ui.editor.assets.clipboard_available = clipboard.is_some();
                let commands = self
                    .ui
                    .editor
                    .assets
                    .input(event, self.native.as_ref().unwrap().renderer.font_metrics())?;
                let actions = commands
                    .into_iter()
                    .map(|command| match command {
                        mindustry::editor::map_assets_dialog::MapAssetsCommand::Text(command) => {
                            UiAction::TextFieldCommand(command)
                        }
                        command => UiAction::MapAssetsCommand(command),
                    })
                    .collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.map_load.chooser_shown {
                use mindustry::{editor::map_load_dialog::MapFileChoice, ui::dialogs::map_editor_dialog::EditorCommand};
                let commands = self.ui.editor.map_load.input_chooser(event).map(|choice| {
                    UiAction::EditorCommand(match choice {
                        MapFileChoice::ImportMap => EditorCommand::ImportMap,
                        MapFileChoice::ImportFile => EditorCommand::ImportFile,
                        MapFileChoice::ImportImage => EditorCommand::ImportImage,
                        MapFileChoice::ExportMap => EditorCommand::ExportMap,
                        MapFileChoice::ExportImage => EditorCommand::ExportImage,
                    })
                }).into_iter().collect();
                return Ok(Some((commands, Vec::new())));
            }
            if self.ui.editor.map_load.shown {
                let commands = self
                    .ui
                    .editor
                    .map_load
                    .input(event, &self.ui.custom.list.maps)
                    .map(|index| {
                        UiAction::EditorCommand(
                            mindustry::ui::dialogs::map_editor_dialog::EditorCommand::LoadMap(
                                index,
                            ),
                        )
                    })
                    .into_iter()
                    .collect();
                return Ok(Some((commands, Vec::new())));
            }
            if self.ui.editor.locales.active() {
                use mindustry::editor::map_locales_dialog::MapLocalesCommand;
                let commands = self.ui.editor.locales.with_applied_state(
                    &mut self.logic.state.map_locales,
                    |dialog| {
                        dialog.input(event, self.native.as_ref().unwrap().renderer.font_metrics())
                    },
                )?;
                let mut actions = Vec::new();
                for command in commands {
                    match command {
                        MapLocalesCommand::Copy(text) => {
                            self.copy_text(&text)
                                .map_err(|error| io::Error::other(error.to_string()))?;
                            self.ui.show_info_fade("@copied");
                        }
                        MapLocalesCommand::Paste => {
                            if let Some(text) = self
                                .clipboard_text()
                                .map_err(|error| io::Error::other(error.to_string()))?
                            {
                                self.ui.editor.locales.with_applied_state(
                                    &mut self.logic.state.map_locales,
                                    |dialog| dialog.receive_clipboard(text),
                                )?;
                            }
                        }
                        MapLocalesCommand::Info(text) => self.ui.show_info(text),
                        MapLocalesCommand::Text(command) => {
                            actions.push(UiAction::TextFieldCommand(command))
                        }
                    }
                }
                if self.ui.editor.locales.commit_to(
                    &mut self.ui.editor.editor.tags,
                    &mut self.logic.state.map_locales,
                )? {
                    self.ui.editor.saved = false;
                }
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.custom.play.shown {
                return Ok(Some((
                    self.ui.input_game(
                        event,
                        &mut self.logic,
                        self.native.as_ref().unwrap().renderer.font_metrics(),
                    )?,
                    Vec::new(),
                )));
            }
            let renderer = &self.native.as_ref().unwrap().renderer;
            if let Some(actions) = self.ui.input_editor_selection(
                &event,
                &mut self.logic.world,
                renderer.font_metrics(),
                renderer,
            )? {
                return Ok(Some((actions, Vec::new())));
            }
            let actions = self.with_editor_simulation(|editor, logic, services| {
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
                let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
                editor.input(
                    event,
                    &mut logic.world,
                    &mut logic.combat,
                    &mut access,
                    &mut frame,
                )
            })?;
            return Ok(Some((
                actions.into_iter().map(UiAction::EditorCommand).collect(),
                Vec::new(),
            )));
        }
        if let Some(actions) = self.input_editor_blocks(event)? {
            return Ok(Some((actions, Vec::new())));
        }
        Ok(None)
    }

    /// Returns true only when the planet scene has already been presented. The
    /// caller then swaps without running the world renderer's clearing pass.
    pub(super) fn draw_context_ui(&mut self, delta_ticks: f32) -> Result<bool, Box<dyn Error>> {
        self.ui.custom.list.prepare_planet_filters(&self.content, &mut self.waves)?;
        self.ui.editor_maps.list.prepare_planet_filters(&self.content, &mut self.waves)?;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.draw_list.cursor.begin(self.ui.tooltips.mouse_over_scene().then_some(self.input.pointer));
        // UI.draw establishes the screen-space batch after world/effect rendering.
        // Already submitted world commands retain their own transform and blend.
        self.draw_list.reset();
        self.draw_list.transform = Mat::new();
        self.draw_list.set_z_transform(None);
        self.draw_list.blend = BlendMode::Normal;
        self.draw_list.text_integer_positions = true;
        self.draw_list.text_markup = true;
        if self.ui.planet_dialog.shown {
            self.draw_list.commands.clear();
            self.draw_list.lights.clear();
        }
        self.draw_list.z = Layer::MAX + 1.0;
        let size = self.native.as_ref().unwrap().window.inner_size();
        let screen = mindustry::graphics::Viewport {
            x: size.width as f32 * 0.5,
            y: size.height as f32 * 0.5,
            width: size.width as f32,
            height: size.height as f32,
        };
        self.fire_render_trigger(Trigger::UiDrawBegin, screen)?;
        self.ui.act_notifications(delta_ticks / 60.0, self.logic.state.is_menu());
        let clipboard = if self.ui.schematics.importing()
            || self.ui.logic_dialog.showing_edit()
            || self.ui.editor.locales.active()
            || self.ui.editor.assets.shown
            || self.ui.editor.generate.shown
            || self.ui.editor.info_generate.shown
        {
            self.clipboard_text()?
        } else {
            None
        };
        if self.ui.logic_dialog.shown {
            self.ui.logic_dialog.clipboard_available = clipboard.is_some();
            if let Some(audio) = &self.audio {
                self.ui.logic_dialog.canvas.update_sound_preview(|id| {
                    audio.borrow().logic_preview_active(id)
                });
            }
        }
        if self.ui.editor.locales.active() {
            self.ui.editor.locales.clipboard_available = clipboard.is_some();
        }
        if self.ui.editor.assets.shown {
            self.ui.editor.assets.clipboard_available = clipboard.is_some();
            let views = self.editor_audio_views()?;
            self.ui.editor.assets.set_audio_views(views);
        }
        for dialog in [&mut self.ui.editor.generate, &mut self.ui.editor.info_generate] {
            if dialog.shown {
                dialog.clipboard_available = clipboard.is_some();
                dialog.prepare(
                    &self.ui.styles,
                    &self.native.as_ref().unwrap().renderer,
                    delta_ticks / 60.0,
                );
            }
        }
        let schematic_context = self.schematic_ui_context(
            clipboard
                .as_ref()
                .is_some_and(|text| text.starts_with("bXNjaA")),
        );
        let icons = self.schematic_content_tags();
        let mut dates = HashMap::new();
        let previews = if self.ui.load_dialog.shown || self.ui.save_dialog.shown {
            for slot in self
                .saves
                .get_save_slots()
                .iter()
                .filter(|slot| !slot.is_hidden())
            {
                let timestamp = slot.timestamp();
                dates.insert(timestamp, self.save_dates.format(timestamp)?);
            }
            self.save_preview_regions()?
        } else {
            HashMap::new()
        };
        self.update_campaign_editor(delta_ticks)?;
        let scene = self.prepare_campaign_scene(delta_ticks);
        let mobile = self.ui.menu.platform.mobile.then(|| self.mobile_layout());
        if scene.is_none() {
            self.draw_game_ui(delta_ticks, mobile.as_ref())?;
        }
        self.sync_native_tooltips();

        let core_items = self
            .logic
            .players
            .player(self.local_player_id)
            .core(&self.logic.state, &self.logic.world, &self.logic.units)
            .and_then(|core| core.items.as_ref())
            .map(|items| {
                let mut result = ItemSeq::new(self.logic.world.item_count);
                result.add_module(items);
                result
            });
        let renderer = &self.native.as_ref().unwrap().renderer;
        self.ui.sync_entry_pointer(self.input.pointer);
        self.ui.prepare(renderer.font_metrics(), renderer);
        self.draw_list.z = Layer::MAX + 1.0;
        self.draw_list.reset();
        if scene.is_none() {
            self.ui.draw_menu(&mut self.draw_list, renderer.font_metrics(), renderer);
            // ChatFragment.build adds itself directly to the scene root,
            // above hudGroup (including the map and players), below dialogs.
            self.ui.draw_chat(&mut self.draw_list, renderer.font_metrics());
            if let Some(layout) = &mobile {
                if self.ui.menu.visible && !self.logic.state.is_game() {
                    self.draw_mobile_layer(layout, MobileLayer::Hud);
                }
                if self.ui.menu.console_shown() {
                    self.draw_mobile_layer(layout, MobileLayer::Console);
                }
            }
        }
        let native = self.native.as_mut().unwrap();
        for dialog in [&mut self.ui.editor.generate, &mut self.ui.editor.info_generate] {
            use mindustry::ui::dialogs::map_generate_dialog::PreviewUpdate;
            match dialog.take_preview_update(&self.logic.world) {
                Some(PreviewUpdate::Upload(name, image)) => {
                    native.renderer.register_nearest_rgba(
                        name, image.width, image.height, &image.pixels,
                    )?;
                }
                Some(PreviewUpdate::Dispose(name)) => native.renderer.remove_generated_texture(name),
                None => {}
            }
        }
        self.ui.draw_editor_maps(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.editor.shown {
            let active = self.ui.editor_selection_active() && !self.ui.menu.console_shown();
            self.ui.editor.act_map_view(&self.input, &self.bindings, delta_ticks, active);
            self.ui.editor.renderer.frame_id = self.frames;
            self.ui.editor.renderer.fog = self.logic.state.rules.fog;
            self.ui.editor.renderer.team = self.logic.players.player(self.local_player_id).team;
        }
        self.ui.draw_editor(
            &mut self.draw_list,
            &self.logic.world,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.editor.shown {
            if let Some((width, height, pixels)) = self.ui.editor.renderer.take_shadow_update() {
                native.renderer.register_linear_rgba(
                    mindustry::editor::editor_renderer::SHADOW_REGION, width, height, pixels,
                )?;
            }
            self.ui.editor.map_load.draw(
                &mut self.draw_list,
                &self.ui.custom.list.maps,
                &self.ui.custom.list.previews,
                &self.ui.bundle,
                &self.ui.styles,
            );
        }
        if self.ui.wave_info.shown {
            self.ui.wave_info.draw(
                &mut self.draw_list,
                &self.logic.units,
                &self.logic.world,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                native.renderer.content_icons(),
                &native.renderer,
                delta_ticks / 60.0,
                self.ui.menu.platform.mobile,
            );
        }
        if self.ui.editor.locales.active() {
            self.ui.editor.locales.with_applied_state(
                &mut self.logic.state.map_locales,
                |dialog| {
                    dialog.draw(
                        &mut self.draw_list,
                        &self.ui.bundle,
                        &self.ui.styles,
                        native.renderer.font_metrics(),
                        &native.renderer,
                    )
                },
            );
        }
        if self.ui.editor.info.shown {
            self.ui.editor.info.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
            );
        }
        if self.ui.editor.info_rules.shown {
            self.ui.editor.info_rules.draw(
                &mut self.draw_list,
                &self.logic.state.rules,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                self.ui.menu.platform.mobile,
            );
            self.ui.editor.info_rules.draw_content(
                &mut self.draw_list,
                &self.logic.state.rules,
                &self.logic,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                self.ui.menu.platform.mobile,
            );
        }
        if self.ui.editor.info_generate.shown {
            self.ui.editor.info_generate.draw(
                &mut self.draw_list,
                &self.logic.world,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
            );
        }
        if self.ui.editor.sector_generate.shown {
            self.ui.editor.sector_generate.draw(
                &mut self.draw_list,
                &self.planets,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
            );
        }
        if self.ui.editor.assets.shown {
            self.ui.editor.assets.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                delta_ticks / 60.0,
            );
        }
        if self.ui.editor.objectives.shown {
            let visibility = super::visibility(&self.logic);
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                registry: &self.content,
                visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            self.ui.editor.objectives.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                &context,
                delta_ticks,
                self.logic.world.time,
            );
        }
        let power = |reference: &mindustry::ctype::ContentRef| {
            displayed_power_production(&self.logic, reference)
        };
        if self.ui.editor.resize_dialog.shown {
            self.ui.editor.resize_dialog.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
            );
        }
        let details = SchematicDetails {
            blocks: &self.logic.world.blocks,
            items: &self.logic.world.items,
            core_items: core_items.as_ref(),
            infinite_resources: self.logic.state.rules.infinite_resources,
            power_production: &power,
        };
        let mut pending_previews = Vec::new();
        let mut preview = |schematic: &SchematicHandle, list: &mut DrawList, bounds: Bounds| {
            if let Some(region) = native.renderer.cached_schematic_preview(schematic) {
                let [x, y, width, height] = mindustry::graphics::draw::glyph_drawable_rect(
                    bounds.rect(),
                    [region.width, region.height],
                    true,
                );
                list.sprite_sized(
                    region.name,
                    [x + width / 2.0, y + height / 2.0],
                    [width, height],
                    0.0,
                );
            } else {
                pending_previews.push(Rc::clone(schematic));
                list.sprite_sized(
                    native.renderer.icon_region("refresh").name,
                    [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                    [bounds.width / 4.0, bounds.height / 4.0],
                    0.0,
                );
            }
        };
        self.ui.draw_schematics(
            &mut self.draw_list,
            &SchematicCatalog {
                schematics: self.schematics.all(),
                tags: &self.schematic_tags,
                icons: &icons,
            },
            schematic_context,
            &details,
            native.renderer.font_metrics(),
            &native.renderer,
            &mut preview,
        );
        if let Some(scene) = &scene {
            let view = CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            };
            self.ui.planet_dialog.draw_hover(
                &mut self.draw_list,
                scene,
                &view,
                native.renderer.content_icons(),
            );
        }
        self.ui.draw_paused(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        self.ui.draw_campaign(
            &mut self.draw_list,
            &self.logic,
            &self.planets,
            &self.sector_presets,
            &self.tech_tree,
            &self.saves,
            native.renderer.font_metrics(),
            &native.renderer,
            native.renderer.content_icons(),
        );
        self.ui.draw_launch_loadout(
            &mut self.draw_list,
            &LaunchUiContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                registry: &self.content,
                schematics: &self.schematics,
                loadouts: &self.loadouts,
            },
            native.renderer.font_metrics(),
            &native.renderer,
            &mut preview,
        );
        self.ui.draw_dialogs(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.editor.processors.shown {
            self.ui.editor.processors.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                delta_ticks / 60.0,
            );
        }
        if self.ui_actions.map_processors.icon_select.shown {
            let visibility = super::visibility(&self.logic);
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                registry: &self.content,
                visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            let size = native.window.inner_size();
            self.ui_actions.map_processors.resize(
                size.width,
                size.height,
                native.window.scale_factor() as f32 * self.ui_scale,
            );
            self.ui_actions.map_processors.icon_select.draw(
                &mut self.draw_list,
                &context,
                &self.ui.bundle,
                &self.ui.styles,
            );
        }
        self.ui.draw_logic(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.effects.shown {
            let size = native.window.inner_size();
            let lighting = mindustry::graphics::light_renderer::Lighting {
                lighting: self.logic.state.is_game() && self.logic.state.rules.lighting,
                ambient_light: self.logic.state.rules.ambient_light,
                draw_light: self.ui.settings.settings.get_bool("drawlight"),
                enable_light: self.logic.state.is_game() && self.logic.state.rules.lighting,
                screen_width: size.width,
                screen_height: size.height,
            };
            self.ui.effects.localized = self.ui.settings.settings.get_bool("logiclocalization");
            self.ui.effects.paused = self.logic.state.is_paused();
            self.ui.effects.animate_shields = self.ui.settings.settings.get_bool("animatedwater");
            self.ui.effects.draw(
                &mut self.draw_list,
                &mut self.logic.effects,
                &self.logic.world,
                &self.logic.units,
                &native.renderer,
                &native.renderer,
                &mut self.lights,
                &lighting,
                &self.ui.styles,
                &self.ui.bundle,
                self.logic.time.global_time,
            );
        }
        self.ui.draw_controls(
            &mut self.draw_list,
            &self.bindings,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        self.ui.draw_rules_content(
            &mut self.draw_list,
            &self.logic,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.database.shown {
            let visibility = super::visibility(&self.logic);
            self.ui.database.draw(
                &mut self.draw_list,
                &mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                },
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                self.ui.settings.settings.get_bool("console"),
                delta_ticks,
            );
        }
        if self.ui.mod_content.shown {
            let visibility = super::visibility(&self.logic);
            self.ui.mod_content.draw(
                &mut self.draw_list,
                &mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                },
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                delta_ticks,
            );
        }
        self.ui.draw_content_dialog(
            &mut self.draw_list,
            &self.logic,
            self.logic.network_client,
            native.renderer.font_metrics(),
            &native.renderer,
            native.renderer.content_icons(),
        );
        self.ui.draw_saves(
            &mut self.draw_list,
            &self.saves,
            native.renderer.font_metrics(),
            &native.renderer,
            |slot| previews.get(&slot.id).cloned(),
            |timestamp| dates[&timestamp].clone(),
        );
        self.ui.draw_restart(
            &mut self.draw_list,
            native.renderer.font_metrics(),
        );
        self.ui.draw_message(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        self.ui
            .draw_text_dialogs(&mut self.draw_list, native.renderer.font_metrics(), &native.renderer);
        if self.ui.hud.editor_blocks.color_picker.shown {
            self.ui.hud.editor_blocks.color_picker.draw(
                &mut self.draw_list, &self.ui.bundle, &self.ui.styles,
            );
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some((_, dialog)) = &mut self.workshop.dialog {
            let size = native.window.inner_size();
            dialog.draw(
                &mut self.draw_list,
                &self.ui.bundle,
                &self.ui.styles,
                native.renderer.font_metrics(),
                &native.renderer,
                [size.width as f32, size.height as f32],
                native.window.scale_factor() as f32 * self.ui_scale,
                delta_ticks / 60.0,
            );
        }
        self.ui.draw_menus(
            &mut self.draw_list,
            &native.renderer,
            native.renderer.font_metrics(),
        );
        self.ui.draw_announcements(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            self.logic.state.is_menu(),
        );
        let size = native.window.inner_size();
        self.ui.announcements.draw_hud_toasts(
            &mut self.draw_list,
            &mindustry::ui::announcements::HudToastView {
                campaign: CampaignView {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    bundle: &self.ui.bundle,
                },
                registry: &self.content,
                icons: native.renderer.content_icons(),
                metrics: native.renderer.font_metrics(),
                glyph_size: &|icon| {
                    native
                        .renderer
                        .glyph_min_size(icon, mindustry::graphics::draw::FontKind::Icon)
                },
                viewport: [size.width as f32, size.height as f32],
                scale: native.window.scale_factor() as f32 * self.ui_scale,
                hud_shown: self.ui.hud.shown(),
            },
        );
        for _ in 0..self.ui.announcements.take_toast_sounds() {
            if let Some(audio) = &mut self.audio {
                audio.borrow_mut().play_ui("uiNotify");
            }
        }
        // CoreBlock/Accelerator move the transition image in front of the HUD,
        // then move LoadFrag above it. Scene actions already ran in update.
        self.native_launch.draw_overlay(
            &mut self.draw_list,
            size.width as f32,
            size.height as f32,
        );
        self.ui.draw_overlays(
            &mut self.draw_list,
            &native.renderer,
            native.renderer.font_metrics(),
        );
        if self.ui.menu.console_shown() && !self.ui.menu.platform.mobile {
            self.ui.menu.console.borrow_mut().draw(
                &mut self.draw_list,
                self.ui.menu.platform,
                &self.ui.styles,
                &native.renderer,
                native.renderer.font_metrics(),
                size.width as f32,
                native.window.scale_factor() as f32 * self.ui_scale,
            );
        }
        self.draw_list.z = Layer::MAX + 2.0;
        self.ui.tooltips.draw(&mut self.draw_list);

        // IOSLauncher.didFinishLaunching: a scene table brought to front,
        // with the standard wrapping Label (left aligned, vertically centred).
        #[cfg(target_os = "ios")]
        if self.platform.landscape_overlay.get() {
            use mindustry::graphics::draw::{FontKind, align};
            let scale = native.window.scale_factor() as f32 * self.ui_scale;
            let bounds = Bounds::new(0.0, 0.0, size.width as f32, size.height as f32);
            let z = self.draw_list.z;
            self.draw_list.z = Layer::MAX + 4.0;
            self.ui.styles.drawables["black9"].draw(&mut self.draw_list, bounds, scale, 1.0);
            self.draw_list.reset();
            self.draw_list.text_wrapped(
                "Rotate the device to landscape orientation to use the editor.",
                [0.0, bounds.height / 2.0],
                bounds.width,
                scale,
                align::LEFT,
                FontKind::Default,
            );
            self.draw_list.z = z;
        }

        native
            .renderer
            .set_schematic_render_options(PlanRenderOptions {
                player_team: Some(self.logic.players.player(self.local_player_id).team),
                bridge_opacity: self.ui.settings.settings.get_int("bridgeopacity") as f32 / 100.0,
                laser_opacity: self.ui.settings.settings.get_int("lasersopacity") as f32 / 100.0,
                lod: self.blocks.lod,
            });
        mindustry::ui::fragments::performance_fragment::PerformanceFragment::draw(
            &mut self.draw_list,
            &mut self.logic.perf,
            &self.ui,
            native.renderer.font_metrics(),
            size.height as f32,
            native.window.scale_factor() as f32 * self.ui_scale,
            self.input.pointer,
        );
        // User-requested OS process overlay is screen-space in both world and
        // planet presentation paths, with no dependency on simulation updates.
        let performance_size = native.window.inner_size();
        self.performance_overlay.draw(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            [
                performance_size.width as f32,
                performance_size.height as f32,
            ],
            native.window.scale_factor() as f32 * self.ui_scale,
            self.ui.bundle.locale(),
        );
        self.draw_settings_icons(screen)?;
        // SchematicImage posts setPreview: on a cache miss the current frame
        // contains only the refresh glyph, never an in-progress framebuffer.
        for schematic in pending_previews {
            self.post_native(move |app| {
                app.native.as_mut().unwrap().renderer.schematic_preview(
                    &schematic,
                    &app.logic.world,
                    &app.logic.units,
                );
                Ok(())
            });
        }
        if let Some(scene) = &scene {
            self.render_universe(scene, None)?;
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .render_planet_projections(scene)?;
        }
        self.fire_render_trigger(Trigger::UiDrawEnd, screen)?;
        if scene.is_some() {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .draw_planet_overlay(&mut self.draw_list, size.width, size.height)?;
        }
        Ok(scene.is_some())
    }

    pub(super) fn run_native_app_tasks(&mut self) -> std::io::Result<()> {
        let queue = self.logic.world.app_tasks.clone();
        queue.try_run(|task| {
            // ClientLauncher posts four times before its second resize. Query
            // the drawable here, not when the first size was recorded at load.
            if matches!(
                task,
                mindustry::entities::application_tasks::ApplicationTask::FinishLaunch {
                    remaining_posts: 1, ..
                }
            ) {
                self.resize_client()?;
            }
            self.with_simulation(|logic, services| logic.run_app_task(task, services))?;
            self.dispatch_native_task()?;
            self.ui.research_dialog.apply_pending_unlock(&CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            });
            Ok(())
        })
    }

    fn prepare_campaign_scene(&mut self, delta_ticks: f32) -> Option<PlanetScene> {
        if !self.ui.planet_dialog.shown {
            return None;
        }
        let seconds = self.universe.secondsf(self.logic.network_client);
        let announcement = self.ui.planet_dialog.update(
            delta_ticks / 60.0,
            seconds,
            &CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            },
        );
        if let Some(text) = announcement {
            self.ui.announcements.announce(text, 2.0);
        }
        let size = self.native.as_ref().unwrap().window.inner_size();
        let mut scene = self.planet_renderer.scene(
            &mut self.ui.planet_dialog.state,
            &self.planets.all,
            seconds,
            self.logic.time.global_time,
            [size.width, size.height],
            self.ui.settings.settings.get_bool("atmosphere"),
        );
        let planet = &self.planets.all[self.ui.planet_dialog.state.planet as usize];
        let [x, y] = self.input.pointer;
        self.planet_renderer.update_mouse(&mut scene, planet, x, y);
        self.ui.planet_dialog.set_camera(&scene.camera);
        if planet.has_grid() {
            let covered = self.ui.research_dialog.shown || self.campaign_dialog_covered();
            self.ui.planet_dialog.set_hovered(if covered {
                None
            } else {
                PlanetRenderer::pick_sector(&scene, planet, x, y)
            });
        }
        let view = CampaignView {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            tree: &self.tech_tree,
            bundle: &self.ui.bundle,
        };
        self.ui
            .planet_dialog
            .add_overlays(&mut scene, &view, self.logic.time.global_time);
        let renderer = &self.native.as_ref().unwrap().renderer;
        self.ui
            .planet_dialog
            .populate_projections(&mut scene, &view, renderer, |name| {
                renderer.large_icon_region(name)
            });
        Some(scene)
    }

    fn schematic_ui_context(&self, clipboard_available: bool) -> SchematicContext {
        SchematicContext {
            menu: self.logic.state.is_menu(),
            schematics_allowed: self.logic.state.rules.schematics_allowed,
            clipboard_available,
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            workshop: self.ui.menu.platform.steam,
        }
    }

    fn schematic_content_tags(&self) -> Vec<SchematicIconTag> {
        if !self.ui.schematics.tags.choosing_icon() {
            return Vec::new();
        }
        let content_icons = self.native.as_ref().unwrap().renderer.content_icons();
        let mut result = Vec::new();
        let mut add = |content: &UnlockableContent, hidden: bool| {
            if !hidden
                && content.unlocked_now_rules(
                    self.logic.state.is_campaign(),
                    self.logic.network_client,
                    &self.logic.state.rules.researched,
                )
                && content_icons.has_unicode_str(&content.name)
            {
                result.push(SchematicIconTag {
                    tag: content_icons.unicode_str(&content.name).to_owned(),
                    region: content.ui_icon.as_ref().unwrap().clone(),
                    title: content.localized_name.clone(),
                    group: content.content_type,
                });
            }
        };
        // Vars.defaultContentIcons order is part of the tag dialog's grouping.
        for item in &self.logic.world.items {
            add(&item.unlockable, item.is_hidden());
        }
        for liquid in &self.logic.world.liquids {
            add(&liquid.unlockable, liquid.hidden);
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        for block in self.logic.world.blocks.iter() {
            add(
                &block.content,
                block.is_hidden(&self.logic.state.rules, Some(&visibility), advanced),
            );
        }
        for unit in self.logic.units.unit_types.values() {
            add(&unit.unlockable, unit.is_hidden());
        }
        for status in &self.logic.units.status_effects {
            add(&status.unlockable, status.is_hidden());
        }
        result
    }

    fn draw_game_ui(
        &mut self,
        delta_ticks: f32,
        mobile: Option<&MobileLayout>,
    ) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() {
            self.desktop_controls = Default::default();
            return Ok(());
        }
        // InputHandler.added puts the backend controls at the back, but
        // inserts inventory, configuration and plan configuration immediately
        // before HudFragment's overlaymarker.
        self.draw_desktop_controls(delta_ticks);
        if let Some(layout) = mobile {
            self.draw_mobile_layer(layout, MobileLayer::Input);
        }
        self.ui.hud.draw_pause_state(
            &mut self.draw_list,
            &self.logic,
            &self.ui.bundle,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        );
        if !self.ui.minimapfrag.shown() {
            self.draw_native_minimap()?;
        }
        self.draw_native_hints();
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        self.ui.inventory.draw(
            &mut self.draw_list,
            &self.logic.world,
            &self.logic.units,
            self.logic.players.player(self.local_player_id),
            &self.logic.state,
            &self.ui.bundle,
        );
        let unlock = mindustry::ctype::RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |key| self.unlock_events.push(key),
        };
        self.ui
            .config
            .layout_text(self.native.as_ref().unwrap().renderer.font_metrics());
        self.ui.config.draw(
            &mut self.draw_list,
            &self.logic.world,
            &unlock,
            &mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                units: &self.logic.units,
                game: &self.logic.state,
                visibility: &visibility,
                advanced_launch_pad_unlocked: advanced,
                planet: self.logic.state.get_planet(),
                sun: mindustry::content::Planets::SUN,
            },
            &self.ui.bundle,
            &self.ui.styles,
        );
        if let Some(layout) = mobile {
            self.draw_mobile_layer(layout, MobileLayer::Hud);
        }
        let native_size = self.native.as_ref().unwrap().window.inner_size();
        let cursor =
            self.camera
                .world_point(self.input.pointer, native_size.width, native_size.height);
        let scene_has_mouse = self.native_world_mouse_captured();
        self.ui.placement.update_building_hover(
            &self.logic,
            self.local_player_id,
            cursor,
            scene_has_mouse,
            self.desktop_input.handler.block().as_ref(),
        );
        let objectives = mindustry::game::objective_text::hud_objective_texts(
            &mut self.logic,
            &self.content,
            &self.ui.bundle,
            self.native.as_ref().unwrap().renderer.content_icons(),
            mindustry::type_::MapLocales::current_locale(
                self.ui.settings.settings.get_string_or("locale", "default"),
                self.ui.bundle.default_locale(),
            ),
            |key| match key.content_type {
                ContentType::Planet => &self.planets.all[key.id as usize].localized_name,
                ContentType::Sector => &self.sector_presets.all[key.id as usize].localized_name,
                _ => unreachable!(
                    "Map objective content must name canonical UnlockableContent: {key:?}"
                ),
            },
        );
        let player = hud_player_display(&self.logic, self.local_player_id);
        let renderer = &self.native.as_ref().unwrap().renderer;
        self.ui.draw_hud(
            &mut self.draw_list,
            &self.logic,
            &objectives,
            &player,
            renderer.font_metrics(),
            renderer,
        );
        self.draw_editor_blocks();
        let renderer = &self.native.as_ref().unwrap().renderer;
        if self.ui.hud.shown() && self.ui.settings.settings.get_bool("fps") {
            self.ui.hud.draw_fps(
                &mut self.draw_list,
                &self.ui.bundle,
                renderer.font_metrics(),
                self.network_state.fps,
                crate::startup_launcher::hud_heaps()?,
                self.net.client().then(|| (self.net_client.get_ping(), self.logic.state.server_tps)),
            );
        }
        self.ui.hud.draw_core_info(
            &mut self.draw_list,
            &self.logic,
            self.local_player_id,
            self.ui.settings.settings.get_bool("coreitems"),
            &self.ui.bundle,
            renderer.font_metrics(),
            renderer.content_icons(),
            mindustry::graphics::draw::RegionSource::region(renderer, "bar-top").width,
        );
        self.ui
            .hud
            .draw_saving(&mut self.draw_list, &self.ui.bundle, &self.saves);
        let unlock = mindustry::ctype::RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |key| self.unlock_events.push(key),
        };
        let core = self
            .logic
            .players
            .player(self.local_player_id)
            .core(&self.logic.state, &self.logic.world, &self.logic.units)
            .and_then(|build| build.items.as_ref());
        let context = mindustry::ui::fragments::placement_fragment::PlacementContext {
            logic: &self.logic,
            unlock: &unlock,
            visibility: &visibility,
            core,
            player_is_builder: self
                .logic
                .players
                .player(self.local_player_id)
                .is_builder(&self.logic.world, &self.logic.units),
            advanced_launch_pad_unlocked: advanced,
            sun_id: mindustry::content::Planets::SUN,
        };
        self.ui.placement.draw(
            &mut self.draw_list,
            self.desktop_input.handler.block().as_ref(),
            &context,
            &self.ui.bundle,
            &self.ui.styles,
            (!self.ui.menu.platform.mobile).then_some(&self.bindings),
            renderer.font_metrics(),
        );
        self.ui.placement.draw_building_hover(
            &mut self.draw_list,
            self.desktop_input.handler.block().as_ref(),
            &CampaignView {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                tree: &self.tech_tree,
                bundle: &self.ui.bundle,
            },
            self.logic.players.player(self.local_player_id).team,
            self.net.active(),
            &self.ui.styles,
            self.native.as_ref().unwrap().renderer.font_metrics(),
            mindustry::graphics::draw::RegionSource::region(
                &self.native.as_ref().unwrap().renderer,
                "bar-top",
            )
            .width,
            self.native.as_ref().unwrap().renderer.content_icons(),
        );
        if let Some(layout) = mobile {
            self.draw_mobile_layer(layout, MobileLayer::Toolbar);
        }
        if self.ui.minimapfrag.shown() {
            self.draw_native_minimap()?;
        }
        if self.ui.players.shown {
            self.ui.players.draw(&mut self.draw_list, &self.ui.bundle, &self.ui.styles);
        }
        Ok(())
    }
}

fn displayed_power_production(logic: &Logic, reference: &mindustry::ctype::ContentRef) -> f32 {
    let definition = logic
        .world
        .logistics
        .definitions
        .get(&reference.object_id())
        .map(|definition| definition.borrow());
    match definition.as_deref() {
        Some(LogisticsBlock::ThermalGenerator(block)) => block.displayed_power_production(),
        other => other
            .and_then(LogisticsBlock::power_generator)
            .map_or(0.0, |generator| generator.displayed_power_production()),
    }
}

// Source: PlayerComp.icon/displayAmmo and HudFragment.makeStatusTable.
fn hud_player_display(logic: &Logic, player_id: mindustry::EntityId) -> HudPlayerDisplay<'_> {
    let player = logic.players.player(player_id);
    let dead = player.dead(&logic.world, &logic.units);
    let unit = player.unit(&logic.world, &logic.units);
    let block_unit = player.unit.as_ref().and_then(|reference| {
        logic
            .units
            .block_units
            .values()
            .find(|proxy| &proxy.unit.reference == reference)
    });
    let icon: &TextureRegion = player
        .icon(&logic.state, &logic.world, &logic.units)
        .unwrap();
    let live_unit = unit.filter(|_| !dead);
    let health_fraction = live_unit.map_or(0.0, |unit| unit.health_comp.health_fraction());
    let has_payloads = unit.is_some_and(|unit| !unit.payloads.is_empty());
    let shield_fraction = live_unit.and_then(|unit| {
        unit.abilities
            .iter()
            .find_map(|ability| match ability {
                Ability::ForceField(ability) => Some(
                    (ability.max > 0.0).then(|| unit.shield_comp.shield / ability.max),
                ),
                Ability::ShieldArc(ability) => Some((ability.max > 0.0).then(|| {
                    ability.base.data / (ability.max * logic.state.rules.unit_health(unit.team))
                })),
                _ => None,
            })
            .flatten()
    });
    let right_fraction = if dead {
        0.0
    } else if let Some(proxy) = block_unit {
        proxy.ammof()
    } else if has_payloads {
        let unit = unit.unwrap();
        unit.payload_used(&logic.world.blocks)
            / logic.units.unit_type(unit.type_id).payload_capacity
    } else {
        health_fraction
    };
    HudPlayerDisplay {
        player_id,
        icon,
        health_fraction,
        shield_fraction,
        right_fraction,
        right_color: if block_unit.is_some() {
            Pal::AMMO
        } else if has_payloads {
            Pal::ITEMS
        } else {
            Pal::HEALTH
        },
        flash_right: block_unit.is_none() && !has_payloads,
        has_payloads,
    }
}
