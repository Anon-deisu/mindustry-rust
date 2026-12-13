// Source: Arc Tooltip/HandCursorListener; Mindustry UI.loadSync/StatValues.withTooltip.
//! Adapts the existing native scene's input and laid-out actors to its one
//! TooltipManager. There is no separate clock, event loop, or world snapshot.
use super::Application;
use mindustry::{
    arc::scene::event::CursorChange,
    ctype::RuntimeUnlockContext,
    input::Key,
    ui::{UiInput, fragments::placement_fragment::PlacementContext},
};

impl Application {
    fn native_tooltip_touched(&self) -> bool {
        self.input_controller.as_mobile().is_some_and(|mobile| mobile.touched_primary())
            || [Key::MouseLeft, Key::MouseRight, Key::MouseMiddle, Key::MouseBack, Key::MouseForward]
            .into_iter().any(|key| self.input.pressed(key))
    }

    pub(super) fn sync_native_tooltips(&mut self) {
        if self.ui.tooltips.mouse_over_scene() {
            let touched = self.native_tooltip_touched();
            self.ui.tooltips.set_touched(touched);
        }
        let dialog_hover = !self.ui.loading.captures_input() && self.ui.error_message.text.is_none()
            && !self.ui.menus.shown() && !self.ui.effects.shown && !self.ui.menu.console_shown;
        let logic_hover = self.ui.logic_dialog.shown && dialog_hover;
        let campaign_hover = self.ui.planet_dialog.campaign_rules.shown && dialog_hover
            && !self.ui.logic_dialog.shown && !self.ui.difficulty_guide.shown && !self.ui.menu.platform.mobile;
        // The full map's opaque, touchable actor covers the HUD even outside the texture.
        let map_covers_hud = self.input_controller.as_desktop().is_some() && self.ui.minimapfrag.shown();
        let in_game = self.logic.state.is_game() && !self.ui.planet_dialog.shown && self.ui.hud.shown()
            && !map_covers_hud;
        let hover_enabled = in_game && !self.ui.has_dialog()
            && !self.input_controller.handler().plan_config.borrow().has_config_mouse(self.input.pointer)
            && !self.ui.config.has_config_mouse(self.input.pointer)
            && !self.ui.inventory.has_mouse(self.input.pointer);
        let plan_hover = self.logic.state.is_game() && !self.ui.planet_dialog.shown
            && !self.ui.has_dialog() && !self.ui.minimapfrag.shown()
            && self.input_controller.handler().plan_config.borrow().has_mouse(self.input.pointer);
        // The input-owned plan actor is above placement/inventory/config, and
        // its ItemSelection buttons retain their own Arc Tooltip listeners.
        let mut targets = if in_game && !self.ui.menu.platform.mobile && !plan_hover {
            let mut targets = self.ui.placement.consumption_tooltip_targets();
            targets.extend(self.ui.hud.editor_blocks.tooltip_targets());
            targets.extend(self.ui.hud.core_info.targets());
            targets.extend(self.ui.hud_unit_info.targets());
            targets
        } else { Vec::new() };
        if self.logic.state.is_game() && !self.ui.planet_dialog.shown && !map_covers_hud {
            targets.extend(self.input_controller.handler().plan_config.borrow().tooltip_targets());
        }
        if campaign_hover {
            let dialog = &mut self.ui.planet_dialog.campaign_rules;
            let planet = &self.planets.all[dialog.planet.unwrap() as usize];
            targets = dialog.tooltip_targets(planet, &self.ui.bundle);
        } else if self.ui.logic_dialog.shown {
            targets = if logic_hover && !self.ui.menu.platform.mobile {
                self.ui.logic_dialog.tooltip_targets(&self.ui.bundle, &self.ui.styles,
                    self.native.as_ref().unwrap().renderer.font_metrics())
            } else {
                self.ui.logic_dialog.canvas.clear_tooltips();
                Vec::new()
            };
        }
        let map_hover = self.ui.custom.list.shown && !self.ui.custom.play.shown
            && !self.ui.menu.platform.mobile && !self.ui.menu.console_shown
            && !self.ui.loading.captures_input() && self.ui.error_message.text.is_none()
            && !self.ui.menus.shown() && !self.ui.editor.shown && !self.ui.logic_dialog.shown;
        if map_hover {
            targets = self.ui.custom.list.tooltip_targets();
        }
        let generate_hover = dialog_hover && self.ui.editor.shown && !self.ui.menu.platform.mobile
            && !self.ui.logic_dialog.shown && (self.ui.editor.generate.shown || self.ui.editor.info_generate.shown);
        if generate_hover {
            let editor = &mut self.ui.editor;
            let dialog = if editor.info_generate.shown { &mut editor.info_generate } else { &mut editor.generate };
            targets = dialog.tooltip_targets(&self.logic.world, &self.ui.bundle);
        }
        let mods_hover = dialog_hover && self.ui.mods.shown && !self.ui.menu.platform.mobile
            && !self.ui.mod_browser.shown && !self.ui.mod_content.shown && !self.ui.content_info.shown;
        if mods_hover {
            targets = self.ui.mods.tooltip_targets(&self.ui.bundle);
        } else {
            self.ui.mods.clear_tooltips();
        }
        let content_hover = dialog_hover && !self.ui.menu.platform.mobile
            && !self.desktop_game_over_menu_focused() && !self.ui.controls.shown
            && !self.ui.difficulty_guide.shown && !self.ui.logic_dialog.shown
            && !self.ui.editor.processors.shown && !self.ui.message_config.shown
            && !self.ui.content_info.shown && !self.ui.campaign_complete.shown
            && !self.ui.full_text.shown && !self.ui.player_palette.shown
            && !self.ui.building_color.shown && !self.ui.canvas.shown
            && !self.ui.game_data.shown && !self.ui.language.shown && !self.ui.discord.shown;
        let saves_hover = content_hover && (self.ui.save_dialog.shown || self.ui.load_dialog.shown);
        let database_hover = content_hover && !saves_hover && self.ui.database.shown
            && !self.ui.mod_content.shown && !self.ui.settings.shown;
        let planet_hover = content_hover && self.ui.planet_dialog.shown
            && !saves_hover && !self.ui.database.shown && !self.ui.settings.shown
            && !self.ui.research_dialog.shown && !self.ui.planet_dialog.loadouts.shown
            && !self.ui.planet_dialog.campaign_rules.shown && !self.ui.wave_info.shown;
        if saves_hover {
            let dialog = if self.ui.save_dialog.shown { &self.ui.save_dialog.dialog } else { &self.ui.load_dialog };
            targets = dialog.tooltip_targets(&self.ui.bundle);
        } else if database_hover {
            targets = self.ui.database.tooltip_targets();
        } else if planet_hover {
            targets = self.ui.planet_dialog.tooltip_targets();
        }
        let editor_hover = content_hover && !saves_hover && !self.ui.settings.shown
            && !self.ui.mod_content.shown && !self.ui.database.shown && !self.ui.mod_browser.shown
            && !self.ui.restart.shown && !self.ui.planet_dialog.shown && !self.ui.research_dialog.shown
            && !self.ui.planet_dialog.loadouts.shown && !self.ui.planet_dialog.campaign_rules.shown
            && !self.ui.schematics.shown;
        let wave_hover = editor_hover && self.ui.wave_info.shown;
        let objectives_hover = editor_hover && !wave_hover && self.ui.editor.shown
            && self.ui.editor.objectives.shown && !self.ui.editor_maps.shown();
        let palette_hover = editor_hover && self.ui.editor_scene_active();
        if wave_hover {
            targets = self.ui.wave_info.tooltip_targets(&self.logic.units, &self.ui.bundle);
        } else if objectives_hover {
            targets = self.ui.editor.objectives.fields.tooltip_targets();
        } else if palette_hover {
            targets = self.ui.editor.tooltip_targets(&self.logic.world);
        }
        self.ui.tooltips.sync_targets(targets, campaign_hover || logic_hover || hover_enabled || plan_hover || map_hover || generate_hover || mods_hover || saves_hover || database_hover
            || planet_hover || wave_hover || objectives_hover || palette_hover,
            self.native.as_ref().unwrap().renderer.font_metrics());
        let clickable = if hover_enabled && self.ui.tooltips.mouse_over_scene() && !self.ui.menu.platform.mobile {
            let visibility = super::visibility(&self.logic);
            let advanced = super::advanced_launch_unlocked(&self.logic);
            let unlock = RuntimeUnlockContext {
                state: &self.logic.state, network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            let player = self.logic.players.player(self.local_player_id);
            let core = player.core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|building| building.items.as_ref());
            let context = PlacementContext {
                logic: &self.logic, unlock: &unlock, visibility: &visibility, core,
                player_is_builder: player.is_builder(&self.logic.world, &self.logic.units),
                advanced_launch_pad_unlocked: advanced, sun_id: mindustry::content::Planets::SUN,
            };
            self.ui.hud.core_info.attack_hit(self.input.pointer)
                || self.ui.placement.consumption_hand_cursor_at(
                    self.input.pointer, self.input_controller.handler().block.as_ref(), &context)
        } else { false };
        let clickable = clickable || (hover_enabled && self.ui.tooltips.mouse_over_scene()
            && !self.ui.menu.platform.mobile && self.ui.hints.consumes_pointer_down(self.input.pointer));
        let clickable = clickable || (self.ui.tooltips.mouse_over_scene()
            && ((wave_hover && self.ui.wave_info.team_hand_cursor_at(self.input.pointer))
                || (objectives_hover && self.ui.editor.objectives.fields.hand_cursor_at(self.input.pointer))));
        let research_hand = self.ui.research_dialog.shown && dialog_hover
            && !self.ui.content_info.shown && !self.ui.database.shown
            && !self.ui.planet_dialog.loadouts.shown && !self.ui.planet_dialog.campaign_rules.shown
            && self.ui.research_dialog.hand_cursor_at(
                &mindustry::ui::dialogs::research_dialog::CampaignView {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    tree: &self.tech_tree,
                    bundle: &self.ui.bundle,
                },
                self.input.pointer,
            );
        let clickable = clickable || research_hand;
        if let Some(change) = self.ui.hand_cursor.sync_hover(clickable) {
            self.native.as_ref().unwrap().surface.set_cursor_icon(match change {
                CursorChange::Hand => crate::client_surface::SurfaceCursor::Pointer,
                CursorChange::Restore => crate::client_surface::SurfaceCursor::Default,
            });
        }
    }

    pub(super) fn input_native_tooltips(&mut self, event: &UiInput) {
        self.sync_native_tooltips();
        let touched = self.native_tooltip_touched();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        match event {
            UiInput::PointerMoved { x, y } => self.ui.tooltips.pointer_moved([*x, *y], if mobile { 0 } else { -1 }, touched, mobile, metrics),
            _ => {},
        }
    }

    pub(super) fn button_native_tooltips(&mut self, state: crate::client_input::ElementState, button: crate::client_input::MouseButton) {
        use crate::client_input::{ElementState, MouseButton};
        let button = match button {
            MouseButton::Left => 0, MouseButton::Right => 1, MouseButton::Middle => 2,
            MouseButton::Back => 3, MouseButton::Forward => 4,
            MouseButton::Other(_) => return,
        };
        self.sync_native_tooltips();
        if state == ElementState::Pressed {
            self.ui.tooltips.touch_down(None, button, self.ui.menu.platform.mobile,
                self.native.as_ref().unwrap().renderer.font_metrics());
        } else {
            let touched = self.native_tooltip_touched();
            self.ui.tooltips.touch_up(None, button, touched);
        }
    }

    pub(super) fn leave_native_tooltips(&mut self) {
        self.ui.tooltips.pointer_left();
        self.ui.tooltips.cancel_touch_focus();
        if self.ui.hand_cursor.sync_hover(false).is_some() {
            self.native.as_ref().unwrap().surface.set_cursor_icon(crate::client_surface::SurfaceCursor::Default);
        }
    }

    pub(super) fn touch_native_tooltips(&mut self, touch: crate::client_input::Touch) {
        let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
        let point = [touch.location.x as f32, height - touch.location.y as f32];
        self.touch_native_tooltips_at(touch, point);
    }

    /// Mobile input passes the canonical bottom-left point from NativeMobileInput.
    pub(super) fn touch_native_tooltips_at(&mut self, touch: crate::client_input::Touch, point: [f32; 2]) {
        self.input.pointer = point;
        self.sync_native_tooltips();
        let native = self.native.as_ref().unwrap();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = native.renderer.font_metrics();
        use crate::client_input::TouchPhase;
        match touch.phase {
            TouchPhase::Started | TouchPhase::Moved => {
                self.ui.tooltips.pointer_moved(point, 0, true, mobile, metrics);
                if touch.phase == TouchPhase::Started { self.ui.tooltips.touch_down(Some(touch.id), 0, mobile, metrics); }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.ui.tooltips.touch_up(Some(touch.id), 0, false);
                self.ui.tooltips.pointer_left();
            }
        }
    }
}
