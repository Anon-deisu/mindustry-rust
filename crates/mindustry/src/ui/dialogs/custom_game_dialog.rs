// Source: core/src/mindustry/ui/dialogs/CustomGameDialog.java
use super::{map_list_dialog::MapListDialog, map_play_dialog::MapPlayDialog};
use crate::arc::settings::Settings;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput, element::TextMetrics,
    fragments::menu_fragment::MenuPlatform, menu_builder::MenuAssetSource,
};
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
        if self.list.resize(width, height, scale)
            && self.list.shown
            && !self.list.filters.shown
            && !self.play.shown
        {
            self.list.setup();
        }
        self.play.resize(width, height, scale);
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        settings: &Settings,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if self.play.shown {
            let actions = self.play.input(event, bundle, metrics)?;
            if actions
                .iter()
                .any(|action| matches!(action, UiAction::PlayMap { .. }))
            {
                self.list.hide();
            }
            return Ok(actions);
        }
        let (actions, chosen) = self.list.input(event, metrics)?;
        if let Some(index) = chosen {
            let map = self.list.maps[index].clone();
            let preview = self.list.previews.get(&map.reference()).cloned();
            let high_score = settings.get_int_or(&map.high_score_key(), 0);
            self.play.show(map, preview, high_score);
        }
        Ok(actions)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        platform: MenuPlatform,
    ) {
        if self.list.shown {
            self.list
                .draw(list, bundle, styles, metrics, assets, platform);
        }
        if self.play.shown {
            self.play.draw(list, bundle, styles, metrics, assets, platform);
        }
    }
}
