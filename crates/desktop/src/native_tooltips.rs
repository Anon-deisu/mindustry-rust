// Source: Arc Tooltip/HandCursorListener; Mindustry UI.loadSync/StatValues.withTooltip.
//! Adapts the existing native scene's input and laid-out actors to its one
//! TooltipManager. There is no separate clock, event loop, or world snapshot.
use super::Application;
use mindustry::{
    ctype::RuntimeUnlockContext,
    input::{Key, TouchEvent, TouchPhase},
    ui::fragments::placement_fragment::PlacementContext,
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
        let map_assets = self.ui.editor.assets.shown
            && !self.ui.menu.platform.mobile
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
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
        let logic_dialog = self.ui.logic_dialog.shown
            && !self.ui.effects.shown
            && !self.ui.menu.platform.mobile
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let hud_hover = in_game
            && !self.ui.has_dialog()
            && !self.ui.inventory.has_mouse(self.input.pointer);
        let config_hover = hud_hover && self.ui.config.has_config_mouse(self.input.pointer);
        let hover_enabled = hud_hover && !config_hover;
        let preferences = self.ui.settings_active();
        let content_dialog = (self.ui.content_info.shown || self.ui.mod_content.shown || self.ui.database.shown)
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown()
            && !self.ui.menu.platform.mobile;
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
        let menu = self.ui.menu.visible && !self.ui.has_dialog()
            && !self.ui.menu.console_shown() && !self.ui.menu.be_check;
        let paused = self.ui.pause_active();
        let schematics = self.ui.schematics.shown
            && !self.ui.menus.shown()
            && !self.ui.error_message.shown()
            && !self.ui.loading.captures_input()
            && !self.ui.planet_dialog.shown
            && !self.ui.research_dialog.shown;
        let map_list = (self.ui.editor_maps.list_active()
            || (self.ui.custom.list.shown && !self.ui.custom.play.shown))
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let saves = (self.ui.load_dialog.shown || self.ui.save_dialog.shown)
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let banned = self.ui.active_banned_content()
            .filter(|_| !self.ui.menu.platform.mobile
                && !self.ui.loading.captures_input()
                && !self.ui.error_message.shown()
                && !self.ui.menus.shown())
            .map(|dialog| dialog.tooltip_targets().to_vec());
        let ban_dialog = banned.is_some();
        let rules = [
            &self.ui.editor.info_rules,
            &self.ui.game_rules,
            &self.ui.custom.play.custom_rules,
        ]
        .into_iter()
        .find(|rules| rules.shown)
        .filter(|_| !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown());
        let wave_info = self.ui.wave_info.shown
            && !self.ui.menu.platform.mobile
            && !self.ui.loading.captures_input()
            && !self.ui.error_message.shown()
            && !self.ui.menus.shown();
        let targets = if self.ui.file_chooser.is_some() {
            Vec::new()
        } else if content_dialog && self.ui.content_info.shown {
            self.ui.content_info.tooltip_targets().to_vec()
        } else if content_dialog && self.ui.mod_content.shown {
            self.ui.mod_content.tooltip_targets().to_vec()
        } else if content_dialog {
            self.ui.database.tooltip_targets().to_vec()
        } else if preferences {
            self.ui.settings.tooltip_targets().to_vec()
        } else if wave_info {
            self.ui.wave_info.tooltip_targets().to_vec()
        } else if let Some(targets) = banned {
            targets
        } else if let Some(rules) = rules {
            rules.tooltip_targets().to_vec()
        } else if menu {
            vec![self.ui.menu.discord_tooltip_target()]
        } else if saves && self.ui.save_dialog.shown {
            self.ui.save_dialog.tooltip_targets(&self.ui.bundle)
        } else if saves {
            self.ui.load_dialog.tooltip_targets(&self.ui.bundle)
        } else if map_list && self.ui.editor_maps.list_active() {
            self.ui.editor_maps.list.tooltip_targets(&self.ui.bundle)
        } else if map_list {
            self.ui.custom.list.tooltip_targets(&self.ui.bundle)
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
        } else if schematics {
            self.ui.schematics.tooltip_targets().to_vec()
        } else if map_assets {
            self.ui.editor.assets.tooltip_targets().to_vec()
        } else if locale_icons {
            self.ui.editor.locales.icon_tooltip_targets()
        } else if logic_dialog {
            self.ui.logic_dialog.tooltip_targets()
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
            targets.extend(self.ui.placement.command_tooltip_targets(&self.logic, &self.ui.bundle));
            if self.ui.hud.shown() && !self.logic.state.is_editor() {
                targets.extend_from_slice(self.ui.hud.status_tooltip_targets());
            }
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
            map_assets || menu || saves || map_list || paused || campaign || network_dialog || content_dialog || preferences
                || schematics || generator || locale_icons || logic_dialog || editor || hud_hover || ban_dialog || wave_info
                || rules.is_some(),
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
                || self.ui.placement.command_at(self.input.pointer).is_some()
                || editor_hud && self.ui.hud.editor_blocks.clickable_at(self.input.pointer)
                || self.ui.placement.consumption_hand_cursor_at(
                    self.input.pointer,
                    self.desktop_input.handler.block().as_ref(),
                    &context,
                )
        } else {
            false
        };
        self.ui.hand_cursor.sync_hover(clickable);
    }

    // Scene PointerMoved is also generated for the primary touch. Only the
    // native mouse event may enter listeners with Arc's mouse pointer (-1).
    #[cfg(not(target_os = "ios"))]
    pub(super) fn mouse_native_tooltips(&mut self, point: [f32; 2]) {
        self.sync_native_tooltips();
        let touched = self.native_tooltip_touched();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        self.ui.tooltips.pointer_moved(point, -1, touched, mobile, metrics);
    }

    pub(super) fn button_native_tooltips(&mut self, key: Key, down: bool) {
        let button = match key {
            Key::MouseLeft => 0,
            Key::MouseRight => 1,
            Key::MouseMiddle => 2,
            Key::MouseBack => 3,
            Key::MouseForward => 4,
            _ => unreachable!("mouse button event"),
        };
        self.sync_native_tooltips();
        if down {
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
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.native.as_ref().unwrap().set_cursor(mindustry::ui::fonts::Cursor::Arrow);
    }

    pub(super) fn touch_native_tooltips(&mut self, touch: TouchEvent) {
        self.input.pointer = touch.position;
        self.sync_native_tooltips();
        let native = self.native.as_ref().unwrap();
        let mobile = self.ui.menu.platform.mobile;
        let metrics = native.renderer.font_metrics();
        match touch.phase {
            TouchPhase::Down | TouchPhase::Drag => {
                self.ui
                    .tooltips
                    .pointer_moved(touch.position, touch.pointer as i32, true, mobile, metrics);
                if touch.phase == TouchPhase::Down {
                    self.ui
                        .tooltips
                        .touch_down(Some(touch.pointer as u64), 0, mobile, metrics);
                }
            }
            TouchPhase::Up | TouchPhase::Cancel => {
                self.ui.tooltips.touch_up(Some(touch.pointer as u64), 0, false);
                self.ui.tooltips.pointer_left();
            }
        }
    }
}
