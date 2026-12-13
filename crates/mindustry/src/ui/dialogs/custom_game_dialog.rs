// Source: core/src/mindustry/ui/dialogs/CustomGameDialog.java
use super::{map_list_dialog::MapListDialog, map_play_dialog::MapPlayDialog};
use crate::ui::{Bundle, Styles, UiAction, UiInput};
use crate::{graphics::draw::DrawList, maps::Map};

pub struct CustomGameDialog {
    pub list: MapListDialog,
    pub play: MapPlayDialog,
}
impl Default for CustomGameDialog {
    fn default() -> Self {
        Self {
            list: MapListDialog::new("@customgame", false),
            play: MapPlayDialog::default(),
        }
    }
}
impl CustomGameDialog {
    pub fn set_maps(&mut self, maps: Vec<Map>) {
        self.list.set_maps(maps);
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
        if self.play.shown {
            let actions = self.play.input(event, bundle);
            if actions
                .iter()
                .any(|action| matches!(action, UiAction::PlayMap { .. }))
            {
                self.list.shown = false;
                self.list.closed();
            }
            return actions;
        }
        let filter_release = self.list.filters.shown && matches!(event, UiInput::PointerUp | UiInput::PointerRightUp);
        if let Some(index) = self.list.input(event) {
            let map = self.list.maps[index].clone();
            let preview = self.list.previews.get(&map.reference()).cloned();
            self.play.show(map, preview);
        } else if !self.list.shown {
            self.list.closed();
        } else if filter_release {
            self.list.filters_changed();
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
