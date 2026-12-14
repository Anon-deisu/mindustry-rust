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

use super::Application;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    core::Logic,
    ctype::{ContentType, UnlockableContent},
    entities::abilities::Ability,
    game::{Schematic, SchematicHandle},
    graphics::{
        Layer, Pal,
        draw::{
            BlendMode, DrawCommand, DrawList, FontKind, Primitive, TextureRegion, align,
            glyph_drawable_rect,
        },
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
        element::{Bounds, TextMetrics},
        fragments::hud_fragment::HudPlayerDisplay,
    },
    world::blocks::distribution::runtime::LogisticsBlock,
};
use std::{collections::HashMap, error::Error, io, rc::Rc};

type ContextInput = (Vec<UiAction>, Vec<(SaveDialogKind, SaveDialogCommand)>);

/// SchematicImage submits between the background and border. Resolve the GPU
/// texture after text layout releases the renderer's font borrow.
struct PreviewSubmission {
    index: usize,
    schematic: SchematicHandle,
    bounds: Bounds,
    z: f32,
    color: Color,
    mix: Color,
    blend: BlendMode,
    transform: Mat,
}

/// All renderer capabilities in this synchronous event scope borrow the same
/// original Renderer. Each method releases its Ref before another listener runs.
struct NativeUniverseMinimap<'scope, 'renderer> {
    renderer: &'scope std::cell::RefCell<&'renderer mut crate::renderer::Renderer>,
}
impl mindustry::graphics::minimap_renderer::MinimapMutation for NativeUniverseMinimap<'_, '_> {
    fn world_loaded(&mut self, context: &mindustry::graphics::minimap_renderer::MinimapWorld<'_>) -> io::Result<()> {
        self.renderer.borrow_mut().minimap_world_loaded(context)
            .map_err(|error| io::Error::other(error.to_string()))
    }
    fn tile_pre_change(&mut self, world: &mindustry::core::World, tile: &mindustry::world::Tile) {
        self.renderer.borrow_mut().minimap.tile_pre_change(world, tile);
    }
    fn update_tile(
        &mut self, world: &mindustry::core::World, tile: &mindustry::world::Tile, is_game: bool,
    ) {
        self.renderer.borrow_mut().minimap.update_tile(world, tile, is_game);
    }
    fn update_pixel(&mut self, tile: &mindustry::world::Tile) {
        self.renderer.borrow_mut().minimap.update_pixel(tile);
    }
    fn update_all(&mut self, context: &mindustry::graphics::minimap_renderer::MinimapWorld<'_>) {
        self.renderer.borrow_mut().minimap.update_all(context);
    }
}
struct NativeUniverseDrawHost<'scope, 'renderer> {
    renderer: &'scope std::cell::RefCell<&'renderer mut crate::renderer::Renderer>,
    scene: &'scope mut PlanetScene,
    params: &'scope mut mindustry::graphics::g3d::PlanetParams,
}
impl mindustry::graphics::g3d::UniverseDrawHost for NativeUniverseDrawHost<'_, '_> {
    fn camera(&self) -> &mindustry::graphics::g3d::Camera3D { &self.scene.camera }
    fn camera_mut(&mut self) -> &mut mindustry::graphics::g3d::Camera3D { &mut self.scene.camera }
    fn params(&self) -> &mindustry::graphics::g3d::PlanetParams { self.params }
    fn params_mut(&mut self) -> &mut mindustry::graphics::g3d::PlanetParams { self.params }
    fn region(&self, name: &str) -> TextureRegion {
        mindustry::graphics::draw::RegionSource::region(&**self.renderer.borrow(), name)
    }
    fn draw_mesh(
        &mut self,
        mesh: &mindustry::graphics::g3d::mesh_builder::MeshData,
        transform: &mindustry::graphics::g3d::camera::Matrix4,
        cull: bool,
    ) {
        self.renderer.borrow_mut().draw_universe_mesh(self.scene, mesh, transform, cull);
    }
    fn draw_commands(&mut self, commands: &mut DrawList) -> io::Result<()> {
        self.renderer.borrow_mut().draw_universe_commands(commands, self.scene.camera.viewport)
            .map_err(|error| io::Error::other(error.to_string()))
    }
    fn draw_projection(
        &mut self,
        projection: &mindustry::graphics::g3d::planet_renderer::PlanetProjection,
    ) -> io::Result<()> {
        self.renderer.borrow_mut().draw_universe_projection(self.scene, projection)
            .map_err(|error| io::Error::other(error.to_string()))
    }
}

impl Application {
    pub(super) fn resume_content_pointer(&mut self) {
        // Re-enter the image under the current pointer when its covering
        // ContentInfoDialog is removed, including a posted keyboard close.
        if self.ui.mod_content.shown {
            self.ui.mod_content.resume_pointer(self.input.pointer);
        } else if self.ui.database.shown {
            self.ui.database.resume_pointer(self.input.pointer);
        } else if self.ui.research_dialog.shown {
            self.ui.research_dialog.resume_pointer(self.input.pointer);
        } else if self.ui.mods.shown {
            self.ui.mods.resume_pointer(self.input.pointer);
        } else {
            return;
        }
        self.refresh_native_content_cursor();
    }

    fn refresh_native_content_cursor(&self) {
        let hand_cursor = if self.ui.mod_content.shown {
            self.ui.mod_content.hand_cursor()
        } else if self.ui.research_dialog.shown {
            self.ui.research_dialog.hand_cursor_at(
                &CampaignView {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    bundle: &self.ui.bundle,
                },
                self.input.pointer,
            )
        } else {
            let visibility = super::visibility(&self.logic);
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic,
                planets: &self.planets,
                presets: &self.sector_presets,
                registry: &self.content,
                visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            self.ui.database.hand_cursor_at(&context, self.input.pointer)
        };
        self.native.as_ref().unwrap().surface.set_cursor_icon(
            if hand_cursor {
                crate::client_surface::SurfaceCursor::Pointer
            } else {
                crate::client_surface::SurfaceCursor::Default
            },
        );
    }

    pub(super) fn update_native_chat(&mut self) {
        // MinimapFragment requests keyboard focus until ChatFragment takes it.
        let player_list_overlay = self.ui.player_list_binding_available();
        let other_focus = (self.ui.has_dialog() && !player_list_overlay)
            || self.native_text_focus() && self.ui.chat.focused_text_field_id().is_none()
            || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus();
        if self.ui.chat.shown {
            self.ui.chat.set_world_size(self.logic.world.width(), self.logic.world.height());
        }
        self.ui.chat.update_bindings(
            &self.input,
            &self.bindings,
            other_focus,
            self.ui.minimapfrag.shown(),
            self.ui.console.shown(),
            self.native.as_ref().unwrap().renderer.font_metrics(),
        );
    }

    // DesktopInput.update and PlayerListFragment.build share the live desktop binding.
    pub(super) fn update_native_player_list(&mut self) {
        let was_shown = self.ui.players.shown;
        let toggle = self.input_controller.as_desktop().is_some()
            && self.net.active() && self.logic.state.is_game()
            && self.input.tap(&self.bindings, mindustry::input::Binding::PlayerList)
            && self.ui.player_list_binding_available()
            && (!self.native_text_focus() || self.ui.players.focused_text_field_id().is_some())
            && !self.ui.chat.shown && !self.ui.console.shown()
            && !self.ui.config.has_keyboard_focus()
            && !self.input_controller.handler().plan_config.borrow().has_keyboard_focus();
        if toggle {
            self.ui.players.toggle();
        }
        self.sync_native_player_list(toggle);
        if was_shown && !self.ui.players.shown {
            self.native.as_ref().unwrap().surface.set_cursor_icon(crate::client_surface::SurfaceCursor::Default);
        }
    }

    fn sync_native_player_list(&mut self, force: bool) {
        let logic = &self.logic;
        self.ui.players.sync(logic, self.local_player_id, &self.net, force, |id| {
            hud_player_display(logic, id).icon.clone()
        });
    }

    // Arc hits the frontmost dialog. draw_context_ui draws the result above
    // the database and settings, then draws message and text dialogs over it.
    pub(super) fn desktop_game_over_menu_focused(&self) -> bool {
        let ui = &self.ui;
        !ui.menu.platform.mobile && ui.restart.shows_menu_button()
            && !ui.message_config.shown && !ui.full_text.shown
            && !ui.campaign_complete.shown && !ui.difficulty_guide.shown
    }

    fn input_restart_dialog(&mut self, event: UiInput) -> ContextInput {
        let actions = self.ui.input_restart(
            event,
            self.input.pointer,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        );
        (actions, Vec::new())
    }

    pub(super) fn input_context_ui(&mut self, event: UiInput) -> io::Result<Option<ContextInput>> {
        if self.ui.custom.list.shown {
            self.ui.custom.sync_pointer(self.input.pointer);
        }
        // MenuFragment.checkPlay reads Mods.hasContentErrors at the actual click.
        // Scripts live beside Mods in this launcher; the original predicate includes both.
        self.ui.menu.content_errors = self.mods.has_content_errors()
            || self.scripts.as_ref().is_some_and(|scripts| scripts.has_errored());
        if matches!(&event, UiInput::KeyEscape) && self.ui.editor.shown
            && !self.ui.editor_scene_active()
        {
            self.ui.editor.consume_shortcut_event();
        }
        if self.ui.loading.captures_input() {
            return Ok(Some((self.ui.input(event), Vec::new())));
        }
        if self.ui.error_message.text.is_some() {
            if self.ui.error_message.details_expanded() {
                let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
                if let Some(action) = self.ui.error_message.input_details(&event, metrics) {
                    return Ok(Some((vec![action], Vec::new())));
                }
            }
            let actions = self.ui.input(event);
            self.resume_schematic_import_errors();
            return Ok(Some((actions, Vec::new())));
        }
        if let UiInput::Scroll { amount } = &event {
            if self.ui.menu.visible && !self.ui.menu.platform.mobile && !self.ui.has_dialog() {
                self.ui.menu.scroll(self.input.scroll_event_x, *amount);
                return Ok(Some((Vec::new(), Vec::new())));
            }
        }
        if self.ui.menus.shown() {
            let actions = match event {
                UiInput::Scroll { amount } => self.ui.input_menu_scroll(self.input.scroll_event_x, amount),
                event => self.ui.input(event),
            };
            return Ok(Some((actions, Vec::new())));
        }
        if self.desktop_game_over_menu_focused() {
            return Ok(Some(self.input_restart_dialog(event)));
        }
        if self.ui.controls.shown {
            self.ui.controls.sync_pointer(self.input.pointer);
            return Ok(Some((
                self.ui.input_controls(
                    event, &self.bindings, self.native.as_ref().unwrap().renderer.font_metrics(),
                )?,
                Vec::new(),
            )));
        }
        if self.ui.difficulty_guide.shown {
            return Ok(Some((
                self.ui.input_difficulty_guide(
                    event,
                    self.input.pointer,
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                ),
                Vec::new(),
            )));
        }
        if self.ui.effects.shown {
            if let Some(entry) = self.ui.effects.input(event) {
                let statement = self.ui.effects_statement.take().unwrap();
                self.ui.logic_dialog.canvas.choose(statement, 0, &entry.borrow().name);
            }
            if !self.ui.effects.shown {
                self.ui.effects_statement = None;
                if self.ui.logic_dialog.shown {
                    self.ui.logic_dialog.dialog_closing();
                }
            }
            self.native.as_ref().unwrap().surface.set_cursor_icon(if self.ui.effects.hand_cursor() {
                crate::client_surface::SurfaceCursor::Pointer
            } else { crate::client_surface::SurfaceCursor::Default });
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
            self.ui.editor.processors.resume_pointer(self.input.pointer);
            use mindustry::editor::map_processors_dialog::MapProcessorsCommand;
            if matches!(&event, UiInput::Scroll { .. }) {
                self.ui.editor.processors.scroll_horizontal(self.input.scroll_event_x);
            }
            let commands = self.ui.editor.processors.input(event, &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics());
            let mut actions = Vec::new();
            for command in commands {
                match command {
                    MapProcessorsCommand::TextField(commands) => actions.extend(commands.into_iter().map(UiAction::TextFieldCommand)),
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
            || self.ui.full_text.shown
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
            let result = if self.ui.save_dialog.shown || self.ui.load_dialog.shown {
                let renderer = &self.native.as_ref().unwrap().renderer;
                self.ui.save_dialog.set_text_styles(&self.ui.styles, renderer);
                self.ui.load_dialog.set_text_styles(&self.ui.styles, renderer);
                if self.ui.save_dialog.shown {
                    self.ui.save_dialog.set_pointer(self.input.pointer);
                } else {
                    self.ui.load_dialog.set_pointer(self.input.pointer);
                }
                self.ui.input_saves(event, &self.saves, renderer.font_metrics())
            } else {
                self.ui.input_game_with_saves(event, &mut self.logic, &self.saves)
            };
            if content_was_shown {
                self.ui.content_info.post_binding_hide(&self.bindings, &self.logic.world);
                if !self.ui.content_info.shown {
                    self.resume_content_pointer();
                }
            }
            return Ok(Some(result));
        }
        if self.ui.settings.shown {
            let renderer = &self.native.as_ref().unwrap().renderer;
            return Ok(Some((
                self.ui.input_settings(event, renderer.font_metrics(), renderer),
                Vec::new(),
            )));
        }
        if self.ui.mod_content.shown {
            let actions = self.ui.mod_content.input(event);
            if self.ui.mod_content.shown {
                self.refresh_native_content_cursor();
            } else {
                self.resume_content_pointer();
            }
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
                event, &context, renderer.font_metrics(), renderer.content_icons(),
                self.input.pressed(mindustry::input::Key::ShiftLeft),
            )?;
            self.refresh_native_content_cursor();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.mod_browser.shown {
            use mindustry::ui::dialogs::mod_browser_dialog::ModBrowserCommand;
            let actions = self.ui.mod_browser.input(
                event, &self.ui.bundle, self.native.as_ref().unwrap().renderer.font_metrics(),
            ).into_iter().map(|command| match command {
                ModBrowserCommand::TextField(command) => UiAction::TextFieldCommand(command),
                command => UiAction::ModBrowserCommand(command),
            }).collect();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.restart.shown {
            return Ok(Some(self.input_restart_dialog(event)));
        }
        if self.ui.planet_dialog.loadouts.shown {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.planet_dialog.loadouts.set_text_styles(&self.ui.styles, renderer);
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
                    .input_launch_loadout(event, &context, &mut self.universe, renderer.font_metrics())?,
                Vec::new(),
            )));
        }
        if self.ui.research_dialog.shown
            || self.ui.planet_dialog.shown
            || self.ui.planet_dialog.campaign_rules.shown
        {
            if let UiInput::KeyBindingEvent(key) = &event {
                use mindustry::input::{Binding, BindingValue};
                let research_back = self.ui.research_dialog.shown && *key == mindustry::input::Key::Back
                    && self.bindings.get(Binding::Research) != BindingValue::Key(*key);
                if !self.ui.planet_dialog.campaign_rules.shown && !research_back {
                    let action = if self.ui.research_dialog.shown
                        && self.bindings.get(Binding::Research) == BindingValue::Key(*key)
                    {
                        let command = self.ui.research_dialog.close_from_binding();
                        self.native_campaign.binding_handled = command.is_some();
                        command.map(UiAction::ResearchCommand)
                    } else if !self.ui.research_dialog.shown
                        && self.bindings.get(Binding::PlanetMap) == BindingValue::Key(*key)
                    {
                        let (handled, command) = self.ui.planet_dialog.close_from_binding();
                        self.native_campaign.binding_handled = handled;
                        command.map(UiAction::PlanetCommand)
                    } else {
                        None
                    };
                    // Arc posts hide after this update. Do not reopen from
                    // the same tap in the later DesktopInput polling pass.
                    self.native_campaign.binding_closed_this_frame |= action.is_some();
                    return Ok(Some((action.into_iter().collect(), Vec::new())));
                }
            }
            let renderer = &self.native.as_ref().unwrap().renderer;
            return Ok(Some((
                self.ui.input_campaign(
                    event,
                    &self.logic,
                    &mut self.planets,
                    &self.sector_presets,
                    &self.tech_tree,
                    &self.saves,
                    renderer.font_metrics(),
                    renderer.content_icons(),
                ),
                Vec::new(),
            )));
        }
        if self.ui.schematics.shown {
            self.ui.schematics.set_text_styles(&self.ui.styles, &self.native.as_ref().unwrap().renderer);
            let clipboard = if self.ui.schematics.import_shown() {
                self.services.clipboard_text()?
            } else {
                None
            };
            let icons = self.schematic_content_tags();
            let context = self.schematic_ui_context(clipboard.as_deref());
            let catalog = SchematicCatalog {
                schematics: self.schematics.all(),
                tags: &self.schematic_tags,
                icons: &icons,
            };
            let actions = self.ui.input_schematics(
                event,
                &catalog,
                context,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            );
            self.resume_schematic_import_errors();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.wave_info.shown {
            let clipboard = self.clipboard_text().map_err(|error| io::Error::other(error.to_string()))?;
            self.ui.wave_info.set_clipboard_available(clipboard.as_deref());
            let was_shown = self.ui.wave_info.shown;
            let commands = self.ui.wave_info.input(
                event, &mut self.logic.state.rules.borrow_mut(), &self.logic.units, &self.content,
                &mut self.logic.world, &mut self.logic.spawner, &mut self.waves,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            )?;
            if was_shown && !self.ui.wave_info.shown && self.ui.editor.shown {
                self.ui.editor.saved = false;
            }
            let actions = commands.into_iter().map(|command| match command {
                mindustry::editor::wave_info_dialog::WaveInfoCommand::TextField(command) => UiAction::TextFieldCommand(command),
                command => UiAction::WaveInfo(command),
            }).collect();
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.editor_maps.shown() {
            let renderer = &self.native.as_ref().unwrap().renderer;
            let actions = self.ui.input_editor_maps(event, renderer.font_metrics(), renderer)
                .map_err(|error| io::Error::other(error.to_string()))?;
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.editor.shown {
            if (self.ui.editor.generate.shown || self.ui.editor.info_generate.shown)
                && matches!(&event, UiInput::PointerMiddleDown | UiInput::PointerMiddleUp
                    | UiInput::PointerRightDown | UiInput::PointerRightUp)
            {
                let clipboard = if event == UiInput::PointerRightUp {
                    self.clipboard_text().map_err(|error| io::Error::other(error.to_string()))?
                } else {
                    None
                };
                let editor = &mut self.ui.editor;
                let dialog = if editor.info_generate.shown { &mut editor.info_generate } else { &mut editor.generate };
                if let Some(text) = dialog.block_shortcut(&event, &self.logic.world, clipboard.as_deref()) {
                    self.copy_text(&text).map_err(|error| io::Error::other(error.to_string()))?;
                    self.ui.show_info_fade("@copied");
                }
                return Ok(Some((Vec::new(), Vec::new())));
            }
            if self.ui.editor.objectives.shown {
                if !matches!(&event, UiInput::PointerMoved { .. }) {
                    self.ui.editor.objectives.sync_pointer(self.input.pointer);
                }
                let visibility = super::visibility(&self.logic);
                let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                    logic: &self.logic, planets: &self.planets, presets: &self.sector_presets,
                    registry: &self.content, visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                let commands = self.ui.editor.objectives.input(event, &self.ui.bundle,
                    self.native.as_ref().unwrap().renderer.font_metrics(), &context, mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer))?;
                return Ok(Some((commands.into_iter().map(UiAction::MapObjectivesCommand).collect(), Vec::new())));
            }
            if self.ui.editor.resize_dialog.shown {
                let commands = self.ui.editor.resize_dialog.input(event,
                    self.native.as_ref().unwrap().renderer.font_metrics());
                if !self.ui.editor.resize_dialog.shown {
                    self.ui.editor.sync_view_pointer(self.input.pointer, &self.logic.world);
                }
                let actions = commands.into_iter().map(|command| match command {
                    mindustry::editor::map_resize_dialog::MapResizeCommand::Text(command) => UiAction::TextFieldCommand(command),
                    command => UiAction::MapResizeCommand(command),
                }).collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info.shown {
                let commands = self.ui.editor.info.input(event, &mut self.ui.editor.editor.tags,
                    self.native.as_ref().unwrap().renderer.font_metrics())?;
                let actions = commands.into_iter().map(|command| match command {
                    mindustry::editor::map_info_dialog::MapInfoCommand::Text(command) => UiAction::TextFieldCommand(command),
                    command => UiAction::MapInfoCommand(command),
                }).collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info_rules.shown {
                self.input_editor_info_rules(event)?;
                let actions = self.ui.editor.info_rules.take_text_commands()
                    .into_iter().map(UiAction::TextFieldCommand).collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.info_generate.shown {
                self.input_editor_info_generate(event)?;
                self.open_filter_logic();
                return Ok(Some((Vec::new(), Vec::new())));
            }
            if self.ui.editor.sector_generate.shown {
                use mindustry::editor::sector_generate_dialog::SectorGenerateCommand;
                let commands = self.ui.editor.sector_generate.input(
                    event, &self.planets, self.native.as_ref().unwrap().renderer.font_metrics(),
                );
                let actions = commands.into_iter().map(|command| match command {
                    SectorGenerateCommand::TextField(command) => UiAction::TextFieldCommand(command),
                    command => UiAction::SectorGenerateCommand(command),
                }).collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.assets.shown {
                let clipboard = self.clipboard_text().map_err(|error| io::Error::other(error.to_string()))?;
                self.ui.editor.assets.clipboard_available = clipboard.is_some();
                let commands = self.ui.editor.assets.input(event, self.native.as_ref().unwrap().renderer.font_metrics())?;
                if commands.contains(&mindustry::editor::map_assets_dialog::MapAssetsCommand::Closed) {
                    self.ui.editor.rebuild_block_selection();
                }
                let actions = commands.into_iter().map(|command| match command {
                    mindustry::editor::map_assets_dialog::MapAssetsCommand::Text(command) => UiAction::TextFieldCommand(command),
                    command => UiAction::MapAssetsCommand(command),
                }).collect();
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.editor.map_load.export_shown {
                use mindustry::editor::map_load_dialog::MapExportChoice;
                let commands = self.ui.editor.map_load.input_export(event).map(|choice| {
                    UiAction::EditorCommand(match choice {
                        MapExportChoice::File => mindustry::ui::dialogs::map_editor_dialog::EditorCommand::ExportFile,
                        MapExportChoice::Image => mindustry::ui::dialogs::map_editor_dialog::EditorCommand::ExportImage,
                    })
                }).into_iter().collect();
                return Ok(Some((commands, Vec::new())));
            }
            if self.ui.editor.map_load.import_shown {
                use mindustry::editor::map_load_dialog::MapImportChoice;
                let commands = self.ui.editor.map_load.input_import(event).map(|choice| {
                    UiAction::EditorCommand(match choice {
                        MapImportChoice::Map => mindustry::ui::dialogs::map_editor_dialog::EditorCommand::ImportMap,
                        MapImportChoice::File => mindustry::ui::dialogs::map_editor_dialog::EditorCommand::ImportFile,
                        MapImportChoice::Image => mindustry::ui::dialogs::map_editor_dialog::EditorCommand::ImportImage,
                    })
                }).into_iter().collect();
                return Ok(Some((commands, Vec::new())));
            }
            if self.ui.editor.map_load.shown {
                let commands = self.ui.editor.map_load.input(event, &self.ui.custom.list.maps)
                    .map(|index| UiAction::EditorCommand(mindustry::ui::dialogs::map_editor_dialog::EditorCommand::LoadMap(index)))
                    .into_iter().collect();
                return Ok(Some((commands, Vec::new())));
            }
            if self.ui.editor.locales.active() {
                use mindustry::editor::map_locales_dialog::MapLocalesCommand;
                let commands = self.ui.editor.locales.with_applied_state(
                    &mut self.logic.state.map_locales, |dialog| dialog.input(
                        event, self.native.as_ref().unwrap().renderer.font_metrics(),
                    ),
                )?;
                let mut actions = Vec::new();
                for command in commands {
                    match command {
                        MapLocalesCommand::Copy(text) => {
                            self.copy_text(&text).map_err(|error| io::Error::other(error.to_string()))?;
                            self.ui.show_info_fade("@copied");
                        }
                        MapLocalesCommand::Paste => {
                            if let Some(text) = self.clipboard_text().map_err(|error| io::Error::other(error.to_string()))? {
                                self.ui.editor.locales.with_applied_state(
                                    &mut self.logic.state.map_locales, |dialog| dialog.receive_clipboard(text),
                                )?;
                            }
                        }
                        MapLocalesCommand::Info(text) => self.ui.show_info(text),
                        MapLocalesCommand::Text(command) => actions.push(UiAction::TextFieldCommand(command)),
                    }
                }
                if self.ui.editor.locales.commit_to(
                    &mut self.ui.editor.editor.tags, &mut self.logic.state.map_locales,
                )? {
                    self.ui.editor.saved = false;
                }
                return Ok(Some((actions, Vec::new())));
            }
            if self.ui.custom.play.custom_rules.shown {
                let renderer = &self.native.as_ref().unwrap().renderer;
                self.ui.custom.play.custom_rules.set_text_styles(&self.ui.styles, renderer);
                return Ok(Some((self.ui.input_rules(event, &mut self.logic, renderer.font_metrics()), Vec::new())));
            }
            if self.ui.custom.play.shown {
                return Ok(Some((
                    self.ui.input_game(event, &mut self.logic),
                    Vec::new(),
                )));
            }
            if !self.ui.editor.has_child_dialog() || self.ui.editor.color_picker.shown {
                if matches!(&event, UiInput::PointerDown | UiInput::PointerMiddleDown
                    | UiInput::PointerRightDown | UiInput::Scroll { .. })
                {
                    self.ui.editor.sync_view_pointer(self.input.pointer, &self.logic.world);
                }
                let renderer = &self.native.as_ref().unwrap().renderer;
                if let Some(commands) = self.ui.editor.input_fields(
                    &event, self.input.pointer, &mut self.logic.world, &self.ui.bundle, renderer.font_metrics(),
                    &self.ui.styles, renderer,
                ) {
                    return Ok(Some((
                        commands.into_iter().map(UiAction::TextFieldCommand).collect(),
                        Vec::new(),
                    )));
                }
            }
            let actions = self.with_editor_simulation(|editor, logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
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
            if self.ui.editor.generate.shown {
                self.open_filter_logic();
            }
            return Ok(Some((
                actions.into_iter().map(UiAction::EditorCommand).collect(),
                Vec::new(),
            )));
        }
        let chat_pointer = self.native_chat_input_ready()
            && self.ui.chat.captures_pointer(&event, self.input.pointer);
        if !chat_pointer && self.input_native_minimap(&event)? {
            return Ok(Some((Vec::new(), Vec::new())));
        }
        // These former simple-dialog fields now need the same live metrics as
        // ChatFragment. Preserve their position below rules and above chat.
        let rules_input = self.ui.game_rules.shown || self.ui.custom.play.custom_rules.has_content_child();
        if rules_input {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.game_rules.set_text_styles(&self.ui.styles, renderer);
            self.ui.custom.play.custom_rules.set_text_styles(&self.ui.styles, renderer);
            return Ok(Some((self.ui.input_rules(event, &mut self.logic, renderer.font_metrics()), Vec::new())));
        }
        if !rules_input && self.ui.mods.shown {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.mods.set_text_styles(&self.ui.styles, renderer);
            return Ok(Some((self.ui.input_mods(event, renderer.font_metrics()), Vec::new())));
        }
        let chat_keyboard = self.ui.chat.focused_text_field_id().is_some()
            && !matches!(&event, UiInput::PointerDown | UiInput::PointerUp
                | UiInput::PointerRightDown | UiInput::PointerRightUp
                | UiInput::PointerMiddleDown | UiInput::PointerMiddleUp
                | UiInput::PointerMoved { .. } | UiInput::Scroll { .. });
        if self.native_chat_input_ready() && (chat_keyboard || chat_pointer) {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.chat.set_text_styles(&self.ui.styles, renderer);
            let mut actions = Vec::new();
            if chat_pointer && matches!(&event, UiInput::PointerDown) {
                // The full map received hover. Give the field the actual press position.
                let [x, y] = self.input.pointer;
                actions.extend(self.ui.input_chat(UiInput::PointerMoved { x, y }, renderer.font_metrics()));
            }
            actions.extend(self.ui.input_chat(event, renderer.font_metrics()));
            return Ok(Some((actions, Vec::new())));
        }
        if self.ui.player_list_input_available() {
            // A network poll can remove or replace the pressed player between frames.
            if self.ui.players.needs_live_target(&event) {
                self.sync_native_player_list(true);
                if !self.ui.players.shown {
                    self.native.as_ref().unwrap().surface.set_cursor_icon(crate::client_surface::SurfaceCursor::Default);
                    return Ok(Some((Vec::new(), Vec::new())));
                }
            }
            let renderer = &self.native.as_ref().unwrap().renderer;
            let actions = self.ui.players.input(
                event, &self.ui.bundle, &self.ui.styles, renderer.font_metrics(), renderer,
            );
            if !self.ui.players.shown {
                self.native.as_ref().unwrap().surface.set_cursor_icon(crate::client_surface::SurfaceCursor::Default);
            }
            return Ok(Some((actions, Vec::new())));
        }
        // Keep the context-backed dialogs above and the original simple-dialog
        // priority ahead of ChatFragment, without passing text through twice.
        if !rules_input && self.ui.host.shown
            && !self.ui.traces.shown && !self.ui.players.shown && !self.ui.admins.shown
            && !self.ui.bans.shown
        {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.host.set_text_styles(&self.ui.styles, renderer);
            return Ok(Some((self.ui.input_host(event, renderer.font_metrics()), Vec::new())));
        }
        if !rules_input && self.ui.join.shown
            && !self.ui.traces.shown && !self.ui.players.shown && !self.ui.admins.shown
            && !self.ui.bans.shown && !self.ui.host.shown
        {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.join.set_text_styles(&self.ui.styles, renderer);
            return Ok(Some((self.ui.input_join(event, renderer.font_metrics()), Vec::new())));
        }
        if self.ui.custom.play.custom_rules.shown
            && !self.ui.traces.shown && !self.ui.players.shown && !self.ui.admins.shown
            && !self.ui.bans.shown && !self.ui.paused_dialog.shown && !self.ui.about.shown
        {
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.custom.play.custom_rules.set_text_styles(&self.ui.styles, renderer);
            return Ok(Some((self.ui.input_rules(event, &mut self.logic, renderer.font_metrics()), Vec::new())));
        }
        if self.ui.custom.list.shown && !self.ui.custom.play.shown
            && !self.ui.traces.shown && !self.ui.players.shown && !self.ui.admins.shown
            && !self.ui.bans.shown && !self.ui.paused_dialog.shown && !self.ui.about.shown
        {
            let renderer = &self.native.as_ref().unwrap().renderer;
            if let Some(actions) = self.ui.custom.list.input_search(
                &event, &self.ui.bundle, &self.ui.styles, renderer, renderer.font_metrics(),
            ) {
                return Ok(Some((actions, Vec::new())));
            }
        }
        Ok(None)
    }

    /// Returns true only when the planet scene has already been presented. The
    /// caller then swaps without running the world renderer's clearing pass.
    pub(super) fn draw_context_ui(&mut self, delta_ticks: f32) -> Result<bool, Box<dyn Error>> {
        // UI.draw establishes the screen-space batch after world/effect rendering.
        // Already submitted world commands retain their own transform and blend.
        self.native.as_mut().unwrap().renderer.clear_minimap_submissions();
        self.draw_list.reset();
        self.draw_list.transform = Mat::new();
        self.draw_list.set_z_transform(None);
        self.draw_list.blend = BlendMode::Normal;
        self.draw_list.text_integer_positions = true;
        self.draw_list.text_markup = true;
        if self.ui.error_message.text.is_none() {
            let services = &mut self.services;
            if let Some(error) = self.ui.logic_dialog.update_clipboard(|| services.clipboard_text()) {
                self.ui.show_error_message(error.to_string());
            }
        }
        let clipboard = if self.ui.schematics.import_shown() || self.ui.editor.locales.active() || self.ui.editor.assets.shown || self.ui.editor.generate.shown || self.ui.editor.info_generate.shown {
            self.clipboard_text()?
        } else {
            None
        };
        if self.ui.editor.locales.active() {
            self.ui.editor.locales.clipboard_available = clipboard.is_some();
        }
        if self.ui.editor.assets.shown {
            self.ui.editor.assets.clipboard_available = clipboard.is_some();
            let views = self.editor_audio_views()?;
            self.ui.editor.assets.set_audio_views(views);
        }
        self.ui.editor.generate.clipboard_available = clipboard.is_some();
        self.ui.editor.info_generate.clipboard_available = clipboard.is_some();
        let schematic_context = self.schematic_ui_context(clipboard.as_deref());
        let icons = if self.ui.schematics.shown {
            self.schematic_content_tags()
        } else {
            Vec::new()
        };
        let mut dates = HashMap::new();
        let previews = if self.ui.load_dialog.shown || self.ui.save_dialog.shown {
            for slot in self
                .saves
                .get_save_slots()
                .iter()
                .filter(|slot| !slot.is_hidden())
            {
                let timestamp = slot.timestamp();
                dates.insert(
                    timestamp,
                    mindustry::service::date_format::format_save_date(timestamp)?,
                );
            }
            self.save_preview_regions()?
        } else {
            HashMap::new()
        };
        if self.ui.players.shown {
            self.ui.players.act(delta_ticks / 60.0, self.input.pointer);
        }
        self.update_plan_config(delta_ticks / 60.0);
        let scene = self.prepare_campaign_scene(delta_ticks);
        if scene.is_some() {
            self.draw_list.commands.clear();
            self.draw_list.world_requests.clear();
            self.draw_list.lights.clear();
        } else {
            self.draw_game_ui();
            self.draw_native_minimap()?;
        }
        self.sync_native_tooltips();

        let mut handles = HashMap::new();
        if self.ui.schematics.shown || self.ui.planet_dialog.loadouts.shown {
            for handle in self
                .schematics
                .all()
                .iter()
                .cloned()
                .chain(self.schematics.loadouts().values().flatten().flatten().cloned())
                .chain(self.loadouts.all())
            {
                let address = {
                    let schematic = handle.borrow();
                    (&*schematic) as *const Schematic
                };
                handles.insert(address, handle);
            }
            // Universe's selected loadout is the same source object even when it
            // is not a member of the editable library (built-in core loadouts).
            if let Some(handle) = &self.ui.planet_dialog.loadouts.selected {
                handles.insert((&*handle.borrow()) as *const Schematic, Rc::clone(handle));
            }
        }
        let mut preview_submissions = Vec::new();
        let mut preview = |schematic: &Schematic, list: &mut DrawList, bounds: Bounds| {
            preview_submissions.push(PreviewSubmission {
                index: list.commands.len(),
                schematic: Rc::clone(&handles[&(schematic as *const Schematic)]),
                bounds,
                z: list.z,
                color: list.color,
                mix: list.mix,
                blend: list.blend,
                transform: list.transform,
            });
        };
        let core_items = self
            .logic
            .players
            .player(self.local_player_id)
            .core(&self.logic.state, &self.logic.world, &self.logic.units)
            .and_then(|core| core.items.as_ref())
            .map(|items| {
                let mut result = ItemSeq::new(self.logic.world.item_count);
                result.add_module(items, &self.logic.world.items);
                result
            });
        let native = self.native.as_mut().unwrap();
        self.ui.prepare(native.renderer.font_metrics());
        self.draw_list.z = Layer::MAX + 1.0;
        self.draw_list.reset();
        if scene.is_none() {
            self.ui.menu.draw(
                &mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer,
            );
        }
        self.ui.draw_editor_maps(&mut self.draw_list, native.renderer.font_metrics(), &native.renderer);
        if self.ui.editor.shown && self.logic.world.width() != 0 && self.logic.world.height() != 0 {
            let masks = self.ui.editor.prepare_renderer(
                &mut self.logic.world, &mut self.logic.units, &self.logic.state.rules.borrow(),
                &native.renderer, self.frames,
            )?;
            native.renderer.prepare_editor_caches(self.ui.editor.rendered_map(), &masks)?;
            self.ui.editor.prepare_palette(&self.logic.world, &self.ui.styles, &native.renderer);
        }
        self.ui.draw_editor(&mut self.draw_list, &self.logic.world);
        if self.ui.editor.shown && (!self.ui.editor.has_child_dialog() || self.ui.editor.color_picker.shown) {
            self.ui.editor.draw_fields(
                &mut self.draw_list, &self.logic.world, &self.ui.bundle, native.renderer.font_metrics(),
                &self.ui.styles, &native.renderer,
            );
        }
        if self.ui.editor.shown {
            self.ui.editor.map_load.draw(&mut self.draw_list, &self.ui.custom.list.maps,
                &self.ui.custom.list.previews, &self.ui.bundle, &self.ui.styles);
        }
        if self.ui.wave_info.shown {
            self.ui.wave_info.draw(
                &mut self.draw_list, &self.logic.units, &self.logic.world,
                &self.ui.bundle, &self.ui.styles, native.renderer.font_metrics(),
                native.renderer.content_icons(),
                &native.renderer,
            );
        }
        if self.ui.editor.locales.active() {
            self.ui.editor.locales.with_applied_state(
                &mut self.logic.state.map_locales, |dialog| dialog.draw(
                    &mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                    native.renderer.font_metrics(), &native.renderer,
                ),
            );
        }
        if self.ui.editor.info.shown {
            self.ui.editor.info.draw(&mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer);
        }
        if self.ui.editor.info_rules.shown {
            let renderer = &native.renderer;
            self.ui.editor.info_rules.set_text_styles(&self.ui.styles, renderer);
            self.ui.editor.info_rules.draw(&mut self.draw_list, &self.logic.state.rules.borrow(), &self.ui.bundle, &self.ui.styles, renderer.font_metrics());
            self.ui.editor.info_rules.draw_content(&mut self.draw_list, &self.logic.state.rules.borrow(), &self.logic, &self.ui.bundle, &self.ui.styles, renderer.font_metrics());
        }
        if self.ui.editor.info_generate.shown {
            self.ui.editor.info_generate.draw(&mut self.draw_list, &self.logic.world, &self.ui.bundle, &self.ui.styles);
        }
        if self.ui.editor.sector_generate.shown {
            self.ui.editor.sector_generate.draw(
                &mut self.draw_list, &self.planets, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer,
            );
        }
        if self.ui.editor.assets.shown {
            self.ui.editor.assets.draw(
                &mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer,
            );
        }
        if self.ui.editor.objectives.shown {
            let visibility = super::visibility(&self.logic);
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic, planets: &self.planets, presets: &self.sector_presets,
                registry: &self.content, visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            self.ui.editor.objectives.draw(&mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer, &context, delta_ticks, self.logic.world.time);
        }
        let power = |reference: &mindustry::ctype::ContentRef| displayed_power_production(&self.logic, reference);
        if self.ui.editor.resize_dialog.shown {
            self.ui.editor.resize_dialog.draw(
                &mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer,
            );
        }
        let details = SchematicDetails {
            blocks: &self.logic.world.blocks,
            items: &self.logic.world.items,
            core_items: core_items.as_ref(),
            infinite_resources: self.logic.state.rules.borrow().infinite_resources,
            power_production: &power,
        };
        self.ui.schematics.set_text_styles(&self.ui.styles, &native.renderer);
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
        self.ui.draw_campaign(
            &mut self.draw_list,
            &self.logic,
            &self.planets,
            &self.sector_presets,
            &self.tech_tree,
            &self.saves,
            native.renderer.font_metrics(),
            native.renderer.content_icons(),
            &native.renderer,
        );
        self.ui.planet_dialog.loadouts.set_text_styles(&self.ui.styles, &native.renderer);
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
            &mut preview,
        );
        self.ui.draw_dialogs(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.editor.processors.shown {
            self.ui.editor.processors.draw(&mut self.draw_list, &self.ui.bundle, &self.ui.styles,
                native.renderer.font_metrics(), &native.renderer);
        }
        if self.ui_actions.map_processors.icon_select.shown {
            let visibility = super::visibility(&self.logic);
            let context = mindustry::ui::dialogs::database_context::DatabaseContext {
                logic: &self.logic, planets: &self.planets, presets: &self.sector_presets,
                registry: &self.content, visibility: &visibility,
                advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
            };
            let size = native.surface.inner_size();
            self.ui_actions.map_processors.resize(size.width, size.height,
                self.ui_scale);
            self.ui_actions.map_processors.icon_select.draw(&mut self.draw_list, &context, &self.ui.bundle, &self.ui.styles);
        }
        self.ui.draw_logic(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            &native.renderer,
        );
        if self.ui.effects.shown {
            let size = native.surface.inner_size();
            let lighting = mindustry::graphics::light_renderer::Lighting {
                lighting: self.logic.state.is_game() && self.logic.state.rules.borrow().lighting,
                ambient_light: self.logic.state.rules.borrow().ambient_light,
                draw_light: self.ui.settings.settings.get_bool("drawlight"),
                enable_light: self.logic.state.is_game() && self.logic.state.rules.borrow().lighting,
                screen_width: size.width, screen_height: size.height,
            };
            self.ui.effects.localized = self.ui.settings.settings.get_bool("logiclocalization");
            self.ui.effects.paused = self.logic.state.is_paused();
            self.ui.effects.animate_shields = self.ui.settings.settings.get_bool("animatedwater");
            self.ui.effects.draw(
                &mut self.draw_list, &mut self.logic.effects, &self.logic.world,
                &self.logic.units, &self.logic.combat, &native.renderer, &native.renderer, &mut self.lights, &lighting, &self.ui.styles,
                &self.ui.bundle, self.logic.time.global_time,
            );
        }
        self.ui.draw_controls(
            &mut self.draw_list, &self.bindings, native.renderer.font_metrics(), &native.renderer,
        );
        self.ui.draw_rules_content(&mut self.draw_list, &self.logic, native.renderer.font_metrics());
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
                &self.ui.bundle, &self.ui.styles, native.renderer.font_metrics(),
                &native.renderer, self.ui.settings.settings.get_bool("console"), delta_ticks,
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
            &self.planets,
            &self.sector_presets,
        );
        if self.ui.players.shown && self.ui.player_list_binding_available() {
            native.surface.set_cursor_icon(if self.ui.players.hand_cursor() {
                crate::client_surface::SurfaceCursor::Pointer
            } else {
                crate::client_surface::SurfaceCursor::Default
            });
        }
        // StatValues.withTooltip installs the hand cursor on visible item links.
        // Re-hit the laid-out links when scrolling moves an icon under the mouse.
        let result_covers_icons = self.ui.restart.shows_menu_button();
        if (self.ui.content_info.shown || result_covers_icons)
            && (self.ui.database.shown || self.ui.mod_content.shown)
            && !self.ui.menu.platform.mobile && self.ui.tooltips.mouse_over_scene()
            && !self.ui.loading.captures_input() && self.ui.error_message.text.is_none()
            && !self.ui.menus.shown() && !self.ui.menu.console_shown
        {
            let hand = !result_covers_icons && self.ui.content_info.item_hand_cursor_at(self.input.pointer);
            native.surface.set_cursor_icon(if hand {
                crate::client_surface::SurfaceCursor::Pointer
            } else {
                crate::client_surface::SurfaceCursor::Default
            });
        }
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
            .draw_text_dialogs(&mut self.draw_list, native.renderer.font_metrics());
        self.ui.chat.set_text_styles(&self.ui.styles, &native.renderer);
        self.ui.draw_chat(&mut self.draw_list, native.renderer.font_metrics(), delta_ticks);
        self.ui.draw_menus(
            &mut self.draw_list,
            &native.renderer,
            native.renderer.font_metrics(),
        );
        self.ui.draw_announcements(&mut self.draw_list);
        let overlay_size = native.surface.inner_size();
        self.native_launch.draw_overlay(
            &mut self.draw_list,
            overlay_size.width as f32,
            overlay_size.height as f32,
        );
        self.ui.draw_overlays(
            &mut self.draw_list,
            &native.renderer,
            native.renderer.font_metrics(),
        );
        self.draw_list.z = Layer::MAX + 2.0;
        self.ui.tooltips.draw(&mut self.draw_list);

        native
            .renderer
            .set_schematic_render_options(PlanRenderOptions {
                player_team: Some(self.logic.players.player(self.local_player_id).team),
                bridge_opacity: self.ui.settings.settings.get_int("bridgeopacity") as f32 / 100.0,
                laser_opacity: self.ui.settings.settings.get_int("lasersopacity") as f32 / 100.0,
                lod: self.blocks.lod,
            });
        native.renderer.prepare_schematic_previews(
            self.ui.menu.platform.mobile,
            preview_submissions.iter().map(|request| &request.schematic),
        );
        // Keep the cache in draw order. Each preceding insertion moves this slot by one.
        for (inserted, request) in preview_submissions.into_iter().enumerate() {
            let region = native
                .renderer
                .schematic_preview(&request.schematic, &self.logic.world);
            let [x, y, width, height] = glyph_drawable_rect(
                request.bounds.rect(),
                [region.width * self.ui_scale, region.height * self.ui_scale],
                true,
            );
            self.draw_list.insert_command(
                request.index + inserted,
                DrawCommand {
                    z: request.z,
                    color: request.color,
                    mix: request.mix,
                    blend: request.blend,
                    force_nearest: false,
                    transform: request.transform,
                    primitive: Primitive::Sprite {
                        region: region.name,
                        center: [x + width / 2.0, y + height / 2.0],
                        size: [width, height],
                        origin: [width / 2.0, height / 2.0],
                        rotation: 0.0,
                    },
                },
            );
        }
        // User-requested OS process overlay is screen-space in both world and
        // planet presentation paths, with no dependency on simulation updates.
        let performance_size = native.surface.inner_size();
        self.draw_list.z = Layer::MAX + 3.0;
        self.ui.console.draw(
            &mut self.draw_list, &self.ui.styles,
            native.renderer.font_metrics(), &native.renderer,
        );
        self.ui.fade_in.draw(
            &mut self.draw_list,
            [performance_size.width as f32, performance_size.height as f32],
        );
        mindustry::core::perf_counter::with_counters(|counters| {
            self.ui.performance.draw(
                &mut self.draw_list, &self.ui.styles, native.renderer.font_metrics(), counters,
                self.ui.settings.settings.get_bool_or("showperformance", false),
                [performance_size.width as f32, performance_size.height as f32],
                self.input.pointer, self.ui_scale,
            );
        });
        self.performance_overlay.draw(
            &mut self.draw_list,
            native.renderer.font_metrics(),
            [performance_size.width as f32, performance_size.height as f32],
            self.ui_scale,
            self.ui.bundle.locale(),
        );
        if let Some(mut scene) = scene {
            use mindustry::{
                core::simulation_events::{CombatEventScope, SimulationEventContext, TileRenderContext},
                entities::UnitCombatAccess,
                graphics::g3d::UniverseDrawPhase,
                service::AchievementContext,
            };
            native.renderer.sync_planet_meshes(&mut self.planet_renderer)?;
            let events = self.simulation_events.clone();
            let declared_sounds = self.logic.declared_sounds.clone();
            let mut sound = crate::native_audio_host::NativeSoundHost::new(
                &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
            );
            let logic = &mut self.logic;
            let planets = &mut self.planets;
            let presets = &self.sector_presets;
            let planet_renderer = &mut self.planet_renderer;
            let planet_dialog = &mut self.ui.planet_dialog;
            let settings = &mut self.ui.settings.settings;
            let bundle = &self.ui.bundle;
            let tree = &mut self.tech_tree;
            let registry = &self.content;
            let script_events = self.script_events.clone();
            let net = &mut self.net;
            let service = &mut self.service;
            let username = &self.os_username;
            let console_shown = self.ui.console.shown();
            let local_player_id = self.local_player_id;
            let pointer = self.input.pointer;
            let universe = &mut self.universe;
            let schematics = &mut self.schematics;
            let schematic_errors = &mut self.ui.error_message;
            let net_server = &mut self.net_server;
            let net_client = &mut self.net_client;
            let fog_renderer = &mut self.fog_renderer;
            let player_units = &mut self.player_units;
            let announcements = self.ui.announcements.clone();
            let placement = self.ui.placement.categories_handle();
            let command_selection = self.input_controller.handler().command_units.clone();
            let cutscene = self.input_controller.handler().cutscene.clone();
            let system_language = self.ui.system_locale.split('_').next().unwrap();
            let mobile = self.ui.menu.platform.mobile;
            let blocks = &mut self.blocks;
            let window_size = native.surface.inner_size();
            let tile_viewport = self.camera.view(window_size.width, window_size.height);
            let script_cursor = self.camera.world_point(pointer, window_size.width, window_size.height);
            native.renderer.render_planet_scene(&mut scene, |phase, renderer, scene| {
                {
                    let renderer_cell = std::cell::RefCell::new(&mut *renderer);
                    let regions = crate::renderer::marker_runtime::RendererView { owner: &renderer_cell };
                    let mut marker_graphics = crate::renderer::marker_gpu::NativeMarkerGraphics { renderer: &renderer_cell };
                    let mut minimap = NativeUniverseMinimap { renderer: &renderer_cell };
                    let mut draw = NativeUniverseDrawHost {
                        renderer: &renderer_cell,
                        scene: &mut *scene,
                        params: &mut planet_dialog.state,
                    };
                    let script_tree = std::cell::RefCell::new(&mut *tree);
                    let mut context = SimulationEventContext {
            game_over_save: None,
                        detached_bullets: Vec::new(),
                        actions: mindustry::core::simulation_events::ScriptEventActions {
                            effects: &mut logic.effects,
                            unit_physics: &mut logic.physics,
                            net_server: &mut *net_server,
                            net_client: Some(&mut *net_client),
                            universe: &mut *universe,
                            schematics: Some(&mut *schematics),
                            schematic_errors: Some(&mut *schematic_errors),
                            logic_text: mindustry::logic::message_runtime::LogicText {
                                bundle, icons: &regions, system_language, mobile,
                            },
                            marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&regions),
                            marker_graphics: Some(&mut marker_graphics),
                            announcements: Some(announcements.clone()),
                            placement: Some(placement.clone()),
                            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                                bundle, layout: &regions, icons: &regions,
                            }),
                            fog_renderer: Some(&mut *fog_renderer),
                            player_units: &mut *player_units,
                            command_selection: Some(command_selection.clone()),
                            cutscene: Some(cutscene.clone()),
                            regions: Some(&regions),
                            effect_viewport: Some(tile_viewport),
                        },
                        detached_turrets: Vec::new(),
                        weather: &mut logic.weather,
                        scripts: mindustry::modding::console_event_host::ScriptEventScope {
                            registry, tech_tree: &script_tree, bundle,
                            mouse_world: (script_cursor[0], script_cursor[1]),
                            headless: false, events: script_events.clone(),
                        },
                        sound: Some(&mut sound),
                        universe_draw: Some(&mut draw),
                        render: Some(TileRenderContext {
                            blocks: &mut *blocks,
                            minimap: &mut minimap,
                            regions: &regions,
                            viewport: tile_viewport,
                        }),
                        control: None,
                        capture: None,
                        world: &mut logic.world,
                        units: UnitCombatAccess::new(&mut logic.units),
                        combat: Some(CombatEventScope { combat: &mut logic.combat, detached_bullet: None }),
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        spawner: &mut logic.spawner,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        local_player_id: Some(local_player_id),
                        planets: &mut planets.all,
                        presets: &presets.all,
                        net: &mut *net,
                        settings: &mut *settings,
                        service: service.as_mut(),
                        achievement: AchievementContext { console_shown, username },
                        detached_units: Vec::new(),
                        detached_buildings: Vec::new(),
                    };
                    events.fire_trigger(&mut context, phase.trigger())?;
                }
                match phase {
                    UniverseDrawPhase::Begin => {
                        scene.draw_skybox = planet_dialog.state.draw_skybox;
                    }
                    UniverseDrawPhase::Draw => {
                        planet_renderer.refresh_scene(
                            scene,
                            &planet_dialog.state,
                            &planets.all,
                            universe.secondsf(logic.network_client),
                            logic.time.global_time,
                            settings.get_bool("atmosphere"),
                        );
                        let planet = &planets.all[planet_dialog.state.planet as usize];
                        if planet.has_grid() && planet_dialog.state.draw_ui && planet_dialog.state.ui_alpha > 0.02 {
                            planet_renderer.update_mouse(scene, planet, pointer[0], pointer[1]);
                        }
                        let view = CampaignView { logic, planets, presets, tree, bundle };
                        planet_dialog.add_overlays(scene, &view, logic.time.global_time);
                    }
                    UniverseDrawPhase::End => {
                        scene.projections.clear();
                        let view = CampaignView { logic, planets, presets, tree, bundle };
                        planet_dialog.populate_projections(scene, &view, |name| renderer.large_icon_region(name));
                    }
                }
                Ok(())
            })?;
            planet_renderer.finish_scene(&scene);
            let size = native.surface.inner_size();
            native
                .renderer
                .draw_planet_overlay(&mut self.draw_list, size.width, size.height)?;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    pub(super) fn run_native_app_tasks(&mut self) -> std::io::Result<()> {
        let queue = self.logic.world.app_tasks.clone();
        queue.try_run(|task| {
            match task {
                mindustry::entities::application_tasks::ApplicationTask::PlanetMeshReady(ready) => {
                    ready.install();
                    self.native.as_mut().unwrap().renderer
                        .sync_planet_meshes(&mut self.planet_renderer)
                        .map_err(|error| io::Error::other(error.to_string()))?;
                }
                task => self.with_campaign_control(|logic, services, host| {
                    logic.run_app_task(task, services, Some(host))?;
                    mindustry::modding::console_event_host::ScriptEventRegistry::dispatch_post(logic, services)
                })?,
            }
            if self.ui.content_info.apply_posted_hide() {
                self.resume_content_pointer();
            }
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
            let renderer = &self.native.as_ref().unwrap().renderer;
            self.ui.announcements.announce(
                text,
                2.0,
                mindustry::ui::announcements::AnnouncementText {
                    bundle: &self.ui.bundle,
                    layout: renderer.font_metrics(),
                    icons: renderer.content_icons(),
                },
            );
        }
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let scene = self.planet_renderer.begin_scene(
            &mut self.ui.planet_dialog.state,
            &self.planets.all,
            seconds,
            [size.width, size.height],
        );
        let planet = &self.planets.all[self.ui.planet_dialog.state.planet as usize];
        let [x, y] = self.input.pointer;
        if planet.has_grid() {
            let covered = self.ui.research_dialog.shown
                || self.ui.planet_dialog.loadouts.shown
                || self.ui.planet_dialog.campaign_rules.shown
                || self.ui.content_info.shown
                || self.ui.database.shown
                || self.ui.wave_info.shown
                || self.ui.settings.shown
                || self.ui.controls.shown
                || self.ui.difficulty_guide.shown
                || self.ui.campaign_complete.shown
                || self.ui.full_text.shown
                || self.ui.loading.captures_input()
                || self.ui.error_message.text.is_some()
                || self.ui.menus.shown();
            self.ui.planet_dialog.set_hovered(if covered {
                None
            } else {
                PlanetRenderer::pick_sector(&scene, planet, x, y)
            });
        } else if !planet.is_landable() {
            self.ui.planet_dialog.set_hovered(None);
            self.ui.planet_dialog.selected = None;
        }
        Some(scene)
    }

    fn schematic_ui_context<'a>(&self, clipboard: Option<&'a str>) -> SchematicContext<'a> {
        SchematicContext {
            menu: self.logic.state.is_menu(),
            schematics_allowed: self.logic.state.rules.borrow().schematics_allowed,
            poll_search_shortcut: self.logic.state.is_game() && self.input_controller.as_desktop().is_some(),
            clipboard_schematic: clipboard.filter(|text| text.starts_with("bXNjaA")),
            workshop: self.ui.menu.platform.steam,
        }
    }

    fn schematic_content_tags(&self) -> Vec<SchematicIconTag> {
        let content_icons = self.native.as_ref().unwrap().renderer.content_icons();
        let mut result = Vec::new();
        let mut add = |content: &UnlockableContent, hidden: bool| {
            if !hidden
                && content.unlocked_now_rules(
                    self.logic.state.is_campaign(),
                    self.logic.network_client,
                    &self.logic.state.rules.borrow().researched,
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
                block.is_hidden(&self.logic.state.rules.borrow(), Some(&visibility), advanced),
            );
        }
        for unit in self.logic.units.unit_types.values() {
            add(&unit.unlockable, unit.is_hidden());
        }
        for status in self.logic.units.status_effects.active() {
            add(&status.unlockable, status.is_hidden());
        }
        result
    }

    pub(super) fn update_native_core_info(&mut self, delta_seconds: f32) {
        let native = self.native.as_ref().unwrap();
        let size = native.surface.inner_size();
        let mobile = self.ui.menu.platform.mobile;
        self.ui.hud.mobile = mobile;
        self.ui.hud.update_editor_blocks(
            &self.logic, self.input_controller.handler().block.as_ref(), &self.ui.settings.settings,
            &self.ui.styles, &self.ui.bundle, native.renderer.font_metrics(), &native.renderer, delta_seconds,
        );
        self.ui.placement.set_mobile(mobile);
        // UI.updateMargins adds equal side margins in landscape, leaving the
        // top center unchanged. In portrait the HUD root ends below the top inset.
        let core_top = if !mobile && size.height > size.width {
            let padding = self.ui.settings.settings.get_int("uiEdgePadding");
            size.height as f32 - (padding as f32 * self.ui_scale).trunc()
        } else {
            size.height as f32
        };
        self.ui.hud.core_info.act(
            &self.logic, self.local_player_id, &self.ui.bundle,
            native.renderer.font_metrics(), self.ui.hud.shown(), mobile,
            self.ui.hud.waiting_for_players,
            self.ui.settings.settings.get_bool("coreitems"),
            self.ui.settings.settings.get_bool("macnotch"),
            [size.width as f32, core_top],
            self.ui_scale, delta_seconds,
        );
        self.ui.hud_unit_info.update(
            &self.logic, self.local_player_id, self.ui.hud.shown(), &native.renderer,
        );
    }

    // UI.update runs Scene.act after Renderer.update/draw. Use the restored
    // screen camera here, after input and simulation, exactly once per frame.
    fn update_plan_config(&mut self, delta_seconds: f32) {
        if !self.logic.state.is_game() {
            return;
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        let native = self.native.as_ref().unwrap();
        let size = native.surface.inner_size();
        let scale = self.ui_scale;
        let camera = &self.camera;
        let unlock = mindustry::ctype::RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |key| self.unlock_events.push(key),
        };
        let player = self.logic.players.player(self.local_player_id);
        self.input_controller.handler().plan_config.borrow_mut().update(
            delta_seconds, &self.logic.world, &self.logic.units, &unlock,
            &mindustry::world::plan_configuration::PlanConfigurationContext {
                rules: &self.logic.state.rules.borrow(),
                visibility: Some(&visibility),
                advanced_launch_pad_unlocked: advanced,
                planet: Some(self.logic.state.get_planet()),
                sun: mindustry::content::Planets::SUN,
            },
            &self.input_controller.handler().select_plans,
            player.unit(&self.logic.world, &self.logic.units).map(|unit| &unit.plans),
            player.dead(&self.logic.world, &self.logic.units),
            scale, [self.ui.menu.platform.margin_left, self.ui.menu.platform.margin_bottom],
            |x, y| [(x - camera.x) * camera.scale + size.width as f32 * 0.5,
                    (y - camera.y) * camera.scale + size.height as f32 * 0.5],
        );
    }

    // Source: core/src/mindustry/ui/fragments/HintsFragment.java (Group.update)
    pub(super) fn update_native_hints(&mut self, delta_seconds: f32, skip: bool) {
        let hint_uncovered = !self.native_non_hint_mouse_captured();
        self.ui.hints.sync_pointer(self.input.pointer, hint_uncovered);
        let native = self.native.as_ref().unwrap();
        let size = native.surface.inner_size();
        let context = mindustry::ui::fragments::hints_fragment::HintContext {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            input: &self.input,
            bindings: &self.bindings,
            handler: self.input_controller.handler(),
            player_id: self.local_player_id,
            network_active: self.net.active(),
            is_cutscene: self.native_launch.renderer.is_cutscene(),
            planet_dialog_shown: self.ui.planet_dialog.shown,
            content_info_shown: self.ui.content_info.shown,
            mobile: self.ui.menu.platform.mobile,
            mouse_world: self.camera.world_point(self.input.pointer, size.width, size.height),
            total_playtime_millis: self.saves.get_total_playtime(),
        };
        self.ui.hints.resize(size.width as f32, size.height as f32,
            self.ui_scale);
        if skip {
            self.ui.hints.complete(&context, &mut self.ui.settings.settings, &self.ui.bundle,
                native.renderer.content_icons());
            self.ui.hints.prepare(context.mobile, native.renderer.font_metrics());
        } else {
            self.ui.hints.act(&context, &mut self.ui.settings.settings, &self.ui.bundle,
                native.renderer.content_icons(), native.renderer.font_metrics(), self.ui.hud.shown(), delta_seconds);
        }
    }

    fn draw_game_ui(&mut self) {
        if !self.logic.state.is_game() {
            return;
        }
        self.refresh_native_command_panel();
        let native_size = self.native.as_ref().unwrap().surface.inner_size();
        // Arc only acts the visible placement group. Trigger.update continues
        // sampling the previous flow target while the HUD is hidden.
        if self.ui.hud.shown() {
            let cursor = self.camera.world_point(self.input.pointer, native_size.width, native_size.height);
            let scene_has_mouse = self.performance_overlay.captures_pointer(self.input.pointer)
                || self.native_world_mouse_captured();
            self.ui.placement.update_building_hover(
                &self.logic, self.local_player_id, cursor, scene_has_mouse, self.input_controller.handler().block.as_ref(),
            );
        }
        // Arc only acts the visible waves table. Timer text can change its own template.
        let objectives = if self.ui.hud.shown() && !self.logic.state.is_editor() {
            mindustry::game::objective_text::hud_objective_texts(
                &mut self.logic,
                &self.content,
                &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.content_icons(),
                mindustry::type_::MapLocales::current_locale(
                    self.ui.settings.settings.get_string_or("locale", "default"),
                    self.ui.system_locale.split('_').next().unwrap(),
                ),
                |key| match key.content_type {
                    ContentType::Planet => &self.planets.all[key.id as usize].localized_name,
                    ContentType::Sector => &self.sector_presets.all[key.id as usize].localized_name,
                    _ => unreachable!(
                        "Map objective content must name canonical UnlockableContent: {key:?}"
                    ),
                },
            )
        } else {
            Vec::new()
        };
        if let Some(desktop) = self.input_controller.as_desktop_mut() {
            desktop.draw_build_hint(
                &self.logic, self.local_player_id, &self.bindings, &self.ui.settings.settings,
                self.ui.hud.shown(), native_size.width as f32, self.ui_scale, &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(), &mut self.draw_list,
            );
            desktop.draw_schematic_controls(
                &mut self.draw_list, native_size.width as f32,
                self.ui_scale,
                self.input.pointer, self.ui.hud.shown(), self.ui.settings.settings.get_bool("hints"),
                &self.bindings, &self.ui.bundle, &self.ui.styles,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            );
        }
        let mobile_ui_view = self.mobile_ui_view();
        self.ui.hints.draw(&mut self.draw_list, &self.ui.bundle);
        let player = hud_player_display(&self.logic, self.local_player_id);
        self.ui
            .draw_hud(&mut self.draw_list, &self.logic, &objectives, Some(&player),
                self.native.as_ref().unwrap().renderer.font_metrics(),
                self.native.as_ref().unwrap().renderer.content_icons(),
                mindustry::graphics::draw::RegionSource::region(&self.native.as_ref().unwrap().renderer, "bar-top").width);
        // HudFragment's saving label is a separate child of the in-game group.
        if self.saves.is_saving() {
            let height = TextMetrics::line_height(
                self.native.as_ref().unwrap().renderer.font_metrics(),
                FontKind::Outline,
                self.ui_scale,
            );
            self.draw_list.z = Layer::MAX + 1.0;
            self.draw_list.reset();
            self.draw_list.text(
                self.ui.bundle.resolve("@saving"),
                [native_size.width as f32 * 0.5, height * 0.5],
                self.ui_scale,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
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
        if self.ui.hud.shown() {
            if self.input_controller.as_desktop().is_some() {
                self.ui.placement.prepare_block_header(
                    self.input_controller.handler().block.as_ref(),
                    self.logic.players.player(self.local_player_id).team, &context,
                    &self.bindings, &self.ui.bundle, self.native.as_ref().unwrap().renderer.font_metrics(),
                );
            }
            self.ui.placement.draw(
                &mut self.draw_list,
                self.input_controller.handler().block.as_ref(),
                &context,
                &self.ui.bundle,
                &self.ui.styles,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            );
            self.ui.placement.draw_building_hover(
                &mut self.draw_list,self.input_controller.handler().block.as_ref(),&self.logic,
                self.logic.players.player(self.local_player_id).team,self.net.active(),
                &self.ui.bundle,&self.ui.styles,self.native.as_ref().unwrap().renderer.font_metrics(),
                mindustry::graphics::draw::RegionSource::region(&self.native.as_ref().unwrap().renderer, "bar-top").width,
                &*unlock.settings, self.native.as_ref().unwrap().renderer.content_icons(),
                &self.planets, &self.sector_presets,
            );
        }
        if let Some(mobile) = self.input_controller.as_mobile() {
            mobile.controller.draw_mobile_ui(
                &mut self.draw_list, mobile.pointer, &mobile_ui_view,
                self.logic.players.player(self.local_player_id),
                &self.logic.world, &self.logic.units, &*unlock.settings,
                &self.ui.bundle, &self.ui.styles,
            );
        }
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
        self.ui
            .inventory
            .draw(&mut self.draw_list, &self.logic.world, &self.logic.units, &self.ui.bundle);
        let mut plan_config = self.input_controller.handler().plan_config.borrow_mut();
        plan_config.layout_text(self.native.as_ref().unwrap().renderer.font_metrics());
        plan_config.draw(
            &mut self.draw_list, &self.logic.world, &self.logic.units, &unlock,
            &mindustry::world::plan_configuration::PlanConfigurationContext {
                rules: &self.logic.state.rules.borrow(),
                visibility: Some(&visibility),
                advanced_launch_pad_unlocked: advanced,
                planet: Some(self.logic.state.get_planet()),
                sun: mindustry::content::Planets::SUN,
            },
            &self.ui.bundle, &self.ui.styles,
        );
    }
}

fn displayed_power_production(logic: &Logic, reference: &mindustry::ctype::ContentRef) -> f32 {
    let definition = logic.world.logistics.definitions.get(&reference.object_id()).map(|definition| definition.borrow());
    match definition.as_deref() {
        Some(LogisticsBlock::PowerGenerator(block)) => block.power_production,
        Some(LogisticsBlock::SolarGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::ThermalGenerator(block)) => block.displayed_power_production(),
        Some(LogisticsBlock::ConsumeGenerator(block)) => block.generator.power_production,
        Some(LogisticsBlock::HeaterGenerator(block)) => block.consumer.generator.power_production,
        Some(LogisticsBlock::NuclearReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::ImpactReactor(block)) => block.generator.power_production,
        Some(LogisticsBlock::VariableReactor(block)) => block.generator.power_production,
        _ => 0.0,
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
    let icon: &TextureRegion = if dead {
        let type_ref = player
            .best_core(&logic.state, &logic.world, &logic.units)
            .map(|reference| {
                let core = logic
                    .world
                    .resolve_building_ref(&logic.units, &reference, None);
                let config = logic.world.logistics.definitions[&core.block.object_id()].borrow();
                let LogisticsBlock::Core(definition) = &*config else {
                    unreachable!("Player.bestCore selects a CoreBlock")
                };
                definition.unit_type.clone()
            })
            .unwrap_or_else(|| logic.units.unit_types.builtin_ref(mindustry::content::UnitTypes::ALPHA).clone());
        logic.units.resolve_unit_type(&type_ref).ui_icon.as_ref().unwrap()
    } else if let Some(proxy) = block_unit {
        let building =
            logic
                .world
                .resolve_building_ref(&logic.units, proxy.tile.as_ref().unwrap(), None);
        logic.world.resolve_block(&building.block)
            .ui_icon
            .as_ref()
            .unwrap()
    } else {
        logic
            .units
            .resolve_unit_type(unit.unwrap().type_ref())
            .ui_icon
            .as_ref()
            .unwrap()
    };
    let live_unit = unit.filter(|_| !dead);
    let health_fraction = live_unit.map_or(0.0, |unit| unit.health_comp.health_fraction());
    let has_payloads = unit.is_some_and(|unit| !unit.payloads.is_empty());
    let shield_fraction = live_unit.and_then(|unit| {
        unit.abilities
            .iter()
            .find_map(|ability| match &**ability {
                Ability::ForceField(ability) => Some((unit.shield_comp.shield, ability.max)),
                Ability::ShieldArc(ability) => Some((ability.base.data.get(), ability.max)),
                _ => None,
            })
            .and_then(|(amount, maximum)| (maximum > 0.0).then_some(amount / maximum))
    });
    let right_fraction = if dead {
        0.0
    } else if let Some(proxy) = block_unit {
        proxy.ammof()
    } else if has_payloads {
        let unit = unit.unwrap();
        unit.payload_used(&logic.world, &logic.units)
            / logic.units.resolve_unit_type(unit.type_ref()).payload_capacity
    } else {
        health_fraction
    };
    HudPlayerDisplay {
        team: player.team,
        near_spawn: logic.spawner.player_near(
            &logic.world, &logic.state, dead, player.team, player.x, player.y,
        ),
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
