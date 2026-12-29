// Source: Arc Tooltip/HandCursorListener; Mindustry UI.loadSync/StatValues.withTooltip.
//! Adapts the existing native scene's input and laid-out actors to its one
//! TooltipManager. There is no separate clock, event loop, or world snapshot.
use super::Application;
use mindustry::{
    ctype::RuntimeUnlockContext,
    input::Key,
    ui::{UiInput, fragments::placement_fragment::PlacementContext},
};

impl Application {
    fn native_tooltip_touched(&self) -> bool {
        [
            Key::MouseLeft,
            Key::MouseRight,
            Key::MouseMiddle,
            Key::MouseBack,
            Key::MouseForward,
        ]
        .into_iter()
        .any(|key| self.input.pressed(key))
    }

    pub(super) fn sync_native_tooltips(&mut self) {
        if self.ui.tooltips.mouse_over_scene() {
            let touched = self.native_tooltip_touched();
            self.ui.tooltips.set_touched(touched);
        }
        let in_game = self.logic.state.is_game() && !self.ui.planet_dialog.shown;
        let editor = self.ui.editor_selection_active() && !self.ui.menu.platform.mobile;
        let locale_icons = self.ui.editor.locales.choosing_icon()
            && !self.ui.menu.platform.mobile
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let generator = (self.ui.editor.generate.shown || self.ui.editor.info_generate.shown)
            && !self.ui.menu.platform.mobile
            && !self.ui.logic_dialog.shown
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let editor_hud = in_game && self.logic.state.is_editor() && self.ui.hud.shown();
        let hud_hover = in_game
            && !self.ui.has_dialog()
            && !self.ui.inventory.has_mouse(self.input.pointer);
        let config_hover = hud_hover && self.ui.config.has_config_mouse(self.input.pointer);
        let hover_enabled = hud_hover && !config_hover;
        let network_dialog = (self.ui.host.shown || self.ui.join.shown)
            && !self.ui.player_palette.shown
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        // StatValues.withTooltip registers consumption listeners only on desktop.
        let campaign = self.ui.planet_dialog.shown
            && !self.ui.research_dialog.shown
            && !self.ui.planet_dialog.loadouts.shown
            && !self.ui.content_info.shown
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown()
            && !self.ui.loading.captures_input();
        let menu = self.ui.menu.visible && !self.ui.has_dialog() && !self.ui.menu.console_shown;
        let paused = self.ui.pause_active();
        let saves = (self.ui.load_dialog.shown || self.ui.save_dialog.shown)
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let targets = if menu {
            vec![self.ui.menu.discord_tooltip_target()]
        } else if saves && self.ui.save_dialog.shown {
            self.ui.save_dialog.tooltip_targets(&self.ui.bundle)
        } else if saves {
            self.ui.load_dialog.tooltip_targets(&self.ui.bundle)
        } else if paused {
            self.ui.paused_dialog.tooltip_targets(&self.ui.bundle)
        } else if campaign && self.ui.planet_dialog.campaign_rules.shown {
            self.ui.planet_dialog.campaign_rules.tooltip_targets()
        } else if campaign {
            self.ui.planet_dialog.icon_tooltip_target().into_iter().collect()
        } else if network_dialog && self.ui.host.shown {
            self.ui.host.tooltip_targets(&self.ui.bundle)
        } else if network_dialog {
            self.ui.join.tooltip_targets(&self.ui.bundle)
        } else if locale_icons {
            self.ui.editor.locales.icon_tooltip_targets()
        } else if generator {
            let dialog = if self.ui.editor.info_generate.shown {
                &mut self.ui.editor.info_generate
            } else {
                &mut self.ui.editor.generate
            };
            dialog.tooltip_targets(&self.logic.world, &self.ui.bundle)
        } else if editor {
            self.ui.editor.block_tooltip_targets()
        } else if config_hover {
            self.ui.config.item_tooltip_targets()
        } else if in_game && !self.ui.menu.platform.mobile {
            let mut targets = self.ui.placement.consumption_tooltip_targets();
            targets.extend_from_slice(self.ui.hud.core_tooltip_targets());
            if editor_hud {
                targets.extend(self.ui.hud.editor_blocks.tooltip_targets());
            }
            targets
        } else if in_game {
            self.ui.placement.command_tooltip_targets(&self.logic, &self.ui.bundle)
        } else {
            Vec::new()
        };
        self.ui.tooltips.sync_targets(
            targets,
            menu || saves || paused || campaign || network_dialog || generator || locale_icons || editor || hud_hover,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        );
        let clickable = if editor {
            self.ui.tooltips.mouse_over_scene()
                && self.ui.editor.selection_button_at(self.input.pointer)
        } else if hover_enabled
            && self.ui.tooltips.mouse_over_scene()
            && !self.ui.menu.platform.mobile
        {
            let visibility = super::visibility(&self.logic);
            let advanced = super::advanced_launch_unlocked(&self.logic);
            let unlock = RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            let player = self.logic.players.player(self.local_player_id);
            let core = player
                .core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|building| building.items.as_ref());
            let context = PlacementContext {
                logic: &self.logic,
                unlock: &unlock,
                visibility: &visibility,
                core,
                player_is_builder: player.is_builder(&self.logic.world, &self.logic.units),
                advanced_launch_pad_unlocked: advanced,
                sun_id: mindustry::content::Planets::SUN,
            };
            self.ui.hud.core_attack_hit(self.input.pointer)
                || editor_hud && self.ui.hud.editor_blocks.clickable_at(self.input.pointer)
                || self.ui.placement.consumption_hand_cursor_at(
                    self.input.pointer,
                    self.desktop_input.handler.block.as_ref(),
                    &context,
                )
        } else {
            false
        };
        self.ui.hand_cursor.sync_hover(clickable);
    }

    pub(super) fn input_native_tooltips(&mut self, event: &UiInput) {
        self.sync_native_tooltips();
        let touched = self.native_tooltip_touched();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        match event {
            UiInput::PointerMoved { x, y } => {
                self.ui
                    .tooltips
                    .pointer_moved([*x, *y], -1, touched, mobile, metrics)
            }
            _ => {}
        }
    }

    pub(super) fn button_native_tooltips(
        &mut self,
        state: winit::event::ElementState,
        button: winit::event::MouseButton,
    ) {
        use winit::event::{ElementState, MouseButton};
        let button = match button {
            MouseButton::Left => 0,
            MouseButton::Right => 1,
            MouseButton::Middle => 2,
            MouseButton::Back => 3,
            MouseButton::Forward => 4,
            MouseButton::Other(_) => return,
        };
        self.sync_native_tooltips();
        if state == ElementState::Pressed {
            self.ui.tooltips.touch_down(
                None,
                button,
                self.ui.menu.platform.mobile,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            );
        } else {
            let touched = self.native_tooltip_touched();
            self.ui.tooltips.touch_up(None, button, touched);
        }
    }

    pub(super) fn leave_native_tooltips(&mut self) {
        self.ui.tooltips.pointer_left();
        self.ui.tooltips.cancel_touch_focus();
        self.ui.hand_cursor.sync_hover(false);
        self.native.as_ref().unwrap().set_cursor(mindustry::ui::fonts::Cursor::Arrow);
    }

    pub(super) fn touch_native_tooltips(&mut self, touch: &winit::event::Touch) {
        let height = self.native.as_ref().unwrap().window.inner_size().height as f32;
        let point = [touch.location.x as f32, height - touch.location.y as f32];
        self.input.pointer = point;
        self.sync_native_tooltips();
        let native = self.native.as_ref().unwrap();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = native.renderer.font_metrics();
        use winit::event::TouchPhase;
        match touch.phase {
            TouchPhase::Started | TouchPhase::Moved => {
                self.ui
                    .tooltips
                    .pointer_moved(point, 0, true, mobile, metrics);
                if touch.phase == TouchPhase::Started {
                    self.ui
                        .tooltips
                        .touch_down(Some(touch.id), 0, mobile, metrics);
                }
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                self.ui.tooltips.touch_up(Some(touch.id), 0, false);
                self.ui.tooltips.pointer_left();
            }
        }
    }
}
