// Source: core/src/mindustry/ui/dialogs/CustomGameDialog.java
use super::{map_list_dialog::MapListDialog, map_play_dialog::MapPlayDialog};
use crate::ui::{Bundle, Styles, UiAction, UiInput};
use crate::{graphics::draw::DrawList, maps::Map};

pub struct CustomGameDialog {
    pub list: MapListDialog,
    pub play: MapPlayDialog,
    button_clicked: bool,
}
impl Default for CustomGameDialog {
    fn default() -> Self {
        Self {
            list: MapListDialog::new("@customgame", false),
            play: MapPlayDialog::default(),
            button_clicked: false,
        }
    }
}
impl CustomGameDialog {
    pub fn set_maps(&mut self, maps: Vec<Map>) {
        self.list.set_maps(maps);
        if self.list.shown {
            self.list.filters_changed();
        }
    }
    pub(in crate::ui) fn take_button_click(&mut self) -> bool {
        std::mem::take(&mut self.button_clicked)
    }
    pub fn show(&mut self) {
        self.list.show();
    }
    pub fn shown(&self) -> bool {
        self.list.shown || self.play.shown
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.list.resize_custom(width, height, scale, !self.play.shown);
        if self.list.shown {
            self.list.clamp_scroll();
        }
        self.play.resize(width, height, scale);
    }
    // Opening or closing a child does not generate a new cursor move.
    pub fn sync_pointer(&mut self, pointer: [f32; 2]) {
        self.list.set_pointer(pointer);
        self.list.filters.set_pointer(pointer);
        self.play.set_pointer(pointer);
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<UiAction> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.sync_pointer([*x, *y]);
        }
        let release = matches!(event, UiInput::PointerUp);
        if self.play.shown {
            let help = self.play.help_shown;
            let prepared = self.play.rules().is_some();
            let actions = self.play.input(event, bundle);
            // Clicking a mode (including the current one) reapplies its preset.
            self.button_clicked |= release && (!self.play.shown || self.play.help_shown != help
                || self.play.custom_rules.shown || (prepared && self.play.rules().is_none()));
            if actions
                .iter()
                .any(|action| matches!(action, UiAction::PlayMap { .. }))
            {
                self.list.shown = false;
                self.list.closed();
            }
            return actions;
        }
        if self.list.filters.shown {
            // A toggle changes exactly one mode or planet membership. Right-click
            // can clear multiple planets without closing the filter dialog.
            let filters = |list: &MapListDialog| {
                let view = &list.settings;
                (
                    view.show_custom, view.show_built_in, view.show_modded,
                    view.search_author, view.search_description, view.search_modname,
                    view.priority, view.planets.len(), list.modes.len(),
                )
            };
            let previous = filters(&self.list);
            let planets = self.list.filters.planets_shown;
            self.list.input(event);
            let changed = previous != filters(&self.list);
            self.button_clicked |= release && (changed || !self.list.filters.shown
                || planets != self.list.filters.planets_shown);
            if changed {
                self.list.filters_changed();
            }
        } else {
            let selection = self.list.input(event);
            self.button_clicked |= release
                && (selection.is_some() || !self.list.shown || self.list.filters.shown);
            if let Some(index) = selection {
                let map = self.list.maps[index].clone();
                let preview = self.list.previews.get(&map.reference()).cloned();
                self.play.show(map, preview);
            } else if !self.list.shown {
                self.list.closed();
            }
        }
        Vec::new()
    }
    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles,
                metrics: &impl crate::ui::element::TextMetrics, assets: &impl crate::ui::menu_builder::MenuAssetSource) {
        if self.list.shown {
            let hover_cards = !self.play.shown && !self.list.filters.shown && self.list.pointer_in_pane();
            self.list.draw_custom(list, bundle, styles, hover_cards, metrics, assets);
        }
        if self.play.shown {
            self.play.draw(list, bundle, styles, metrics);
        }
    }
}
