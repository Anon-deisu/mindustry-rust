// Source: core/src/mindustry/editor/MapLoadDialog.java
// Source: core/src/mindustry/editor/MapEditorDialog.java (createDialog/import and export)
use crate::{
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::{Map, map::MapRef},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
    },
};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapFileChoice {
    ImportMap,
    ImportFile,
    ImportImage,
    ExportMap,
    ExportImage,
}
impl MapFileChoice {
    fn labels(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::ImportMap => ("@editor.importmap", "@editor.importmap.description", "download"),
            Self::ImportFile => ("@editor.importfile", "@editor.importfile.description", "file"),
            Self::ImportImage => ("@editor.importimage", "@editor.importimage.description", "fileImage"),
            Self::ExportMap => ("@editor.exportfile", "@editor.exportfile.description", "file"),
            Self::ExportImage => ("@editor.exportimage", "@editor.exportimage.description", "fileImage"),
        }
    }
}

#[derive(Default)]
pub struct MapLoadDialog {
    pub shown: bool,
    pub chooser_shown: bool,
    exporting: bool,
    frame: DialogFrame,
    selected: Option<MapRef>,
    scroll: f32,
}
impl MapLoadDialog {
    pub fn show_import(&mut self) {
        self.chooser_shown = true;
        self.exporting = false;
        self.frame.pressed = None;
    }
    pub fn show_export(&mut self) {
        self.chooser_shown = true;
        self.exporting = true;
        self.frame.pressed = None;
    }
    fn choices(&self) -> &'static [MapFileChoice] {
        use MapFileChoice::*;
        if self.exporting { &[ExportMap, ExportImage] } else { &[ImportMap, ImportFile, ImportImage] }
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.rebuild();
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.selected = None;
        self.frame.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if self.shown {
            self.rebuild();
        }
    }
    fn rebuild(&mut self) {
        self.scroll = 0.;
        self.frame.pressed = None;
    }
    fn columns(&self) -> usize {
        ((self.frame.width / (300. * self.frame.scale)) as usize).max(1)
    }
    fn pane(&self, count: usize) -> Bounds {
        let s = self.frame.scale;
        let w = (self.columns().min(count.max(1)) as f32 * 258. + 20.) * s;
        let available = self.frame.height - 160. * s;
        let rows = count.div_ceil(self.columns());
        let h = ((rows as f32 * 98. + 20.) * s).min(available);
        Bounds::new(
            (self.frame.width - w) / 2.,
            82. * s + (available - h) / 2.,
            w,
            h,
        )
    }
    fn message_position(&self, count: usize) -> [f32; 2] {
        let pane = self.pane(count);
        if count == 0 {
            [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0]
        } else {
            [
                self.frame.width / 2.0,
                pane.y + pane.height + 20.0 * self.frame.scale,
            ]
        }
    }
    fn selected_index(&self, maps: &[Map]) -> Option<usize> {
        let selected = self.selected.as_ref()?;
        maps.iter().position(|map| map.reference() == *selected)
    }
    fn card(&self, index: usize, count: usize) -> Bounds {
        let s = self.frame.scale;
        let p = self.pane(count);
        Bounds::new(
            p.x + (14. + (index % self.columns()) as f32 * 258.) * s,
            p.y + p.height - (104. + (index / self.columns()) as f32 * 98.) * s + self.scroll,
            250. * s,
            90. * s,
        )
    }
    fn choice(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            (self.frame.width - 360. * s) / 2.,
            self.frame.height / 2. + (self.choices().len() as f32 * 47.5 - 95.0 - index as f32 * 95.) * s,
            360. * s,
            90. * s,
        )
    }
    fn hit(&self, count: usize) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.frame.footer(0, 2).contains(x, y) {
            return Some(0);
        }
        if self.frame.footer(1, 2).contains(x, y) && self.selected.is_some() {
            return Some(1);
        }
        if self.pane(count).contains(x, y) {
            for i in 0..count {
                if self.card(i, count).contains(x, y) {
                    return Some(i + 2);
                }
            }
        }
        None
    }
    pub fn input_chooser(&mut self, event: UiInput) -> Option<MapFileChoice> {
        let choices = self.choices();
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::KeyEscape => {
                self.chooser_shown = false;
                self.frame.pressed = None;
            }
            UiInput::PointerDown => {
                self.frame.pressed = (0..choices.len()).find(|&i| {
                    self.choice(i)
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                });
                if self
                    .frame
                    .footer(0, 1)
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
                {
                    self.frame.pressed = Some(choices.len());
                }
            }
            UiInput::PointerUp => {
                if let Some(i) = self.frame.pressed.take() {
                    if i == choices.len()
                        && self
                            .frame
                            .footer(0, 1)
                            .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        self.chooser_shown = false;
                    } else if i < choices.len()
                        && self
                            .choice(i)
                            .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        self.chooser_shown = false;
                        return Some(choices[i]);
                    }
                }
            }
            _ => {}
        }
        None
    }
    /// Returns the canonical catalog index. The caller invokes loader before hide,
    /// matching the source callback order; this component owns no copied Maps.
    pub fn input(&mut self, event: UiInput, maps: &[Map]) -> Option<usize> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::KeyEscape => self.hide(),
            UiInput::PointerDown => self.frame.pressed = self.hit(maps.len()),
            UiInput::PointerUp => {
                let hit = self.frame.pressed.take();
                if hit.is_some() && hit == self.hit(maps.len()) {
                    match hit.unwrap() {
                        0 => self.hide(),
                        1 => return self.selected_index(maps),
                        i => self.selected = Some(maps[i - 2].reference()),
                    }
                }
            }
            UiInput::Scroll { amount } => {
                let p = self.pane(maps.len());
                if p.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    let height =
                        (maps.len().div_ceil(self.columns()) as f32 * 98. + 20.) * self.frame.scale;
                    self.scroll = (self.scroll + amount * p.height.min(p.height * 0.9 / 4.))
                        .clamp(0., (height - p.height).max(0.));
                }
            }
            _ => {}
        }
        None
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        maps: &[Map],
        previews: &HashMap<MapRef, TextureRegion>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        let s = self.frame.scale;
        if self.chooser_shown {
            self.frame.background(list, bundle, styles,
                if self.exporting { "@editor.export" } else { "@editor.import" });
            for (i, choice) in self.choices().iter().enumerate() {
                let (name, description, icon) = choice.labels();
                let b = self.choice(i);
                let state = if self.frame.pressed == Some(i) {
                    "down"
                } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("defaultt")
                    .drawable(state)
                    .unwrap()
                    .draw(list, b, s, 1.);
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).unwrap(),
                    [b.x + 30. * s, b.y + b.height / 2.],
                );
                list.text_wrapped(
                    bundle.resolve(name),
                    [b.x + 65. * s, b.y + 61. * s],
                    285. * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
                list.color = rgba(0x7f7f7fff);
                list.text_wrapped(
                    bundle.resolve(description),
                    [b.x + 65. * s, b.y + 30. * s],
                    285. * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            self.frame.button(
                list,
                bundle,
                styles,
                self.choices().len(),
                self.frame.footer(0, 1),
                "@back",
                true,
            );
        } else if self.shown {
            self.frame
                .background(list, bundle, styles, "@editor.loadmap");
            let p = self.pane(maps.len());
            list.color = WHITE;
            list.text(
                bundle.resolve(if maps.is_empty() {
                    "@maps.none"
                } else {
                    "@editor.selectmap"
                }),
                self.message_position(maps.len()),
                s,
                0.,
                align::CENTER,
                FontKind::Default,
            );
            list.push_clip(p.rect());
            for (i, map) in maps.iter().enumerate() {
                let b = self.card(i, maps.len());
                let state = if self.frame.pressed == Some(i + 2) {
                    "down"
                } else if self.selected.as_ref() == Some(&map.reference()) {
                    "checked"
                } else if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("squareTogglet")
                    .drawable(state)
                    .unwrap()
                    .draw(list, b, s, 1.);
                let preview = previews.get(&map.reference());
                // Map.safeTexture's explicit original error texture when no preview exists.
                let (name, w, h) = preview
                    .map(|r| (r.name.as_str(), r.width, r.height))
                    .unwrap_or(("error", 1., 1.));
                let fit = (64. * s / w).min(64. * s / h);
                list.color = WHITE;
                let center = [b.x + 45. * s, b.y + b.height / 2.];
                list.sprite(name, center[0], center[1], w * fit, h * fit, 0.);
                list.color = crate::graphics::Pal::GRAY;
                // BorderImage outlines the fitted image, not its 64px cell.
                let x = center[0] - w * fit / 2.;
                let y = center[1] - h * fit / 2.;
                let iw = w * fit;
                let ih = h * fit;
                list.rect(x - s, y - s, iw + 2. * s, 2. * s);
                list.rect(x - s, y + ih - s, iw + 2. * s, 2. * s);
                list.rect(x - s, y + s, 2. * s, ih - 2. * s);
                list.rect(x + iw - s, y + s, 2. * s, ih - 2. * s);
                list.color = WHITE;
                list.text_wrapped(
                    map.name(),
                    [b.x + 82. * s, b.y + b.height / 2.],
                    160. * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            list.pop_clip();
            self.frame.button(
                list,
                bundle,
                styles,
                0,
                self.frame.footer(0, 2),
                "@cancel",
                true,
            );
            self.frame.button(
                list,
                bundle,
                styles,
                1,
                self.frame.footer(1, 2),
                "@load",
                self.selected.is_some(),
            );
        }
        list.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::MapLoadDialog;

    #[test]
    fn empty_catalog_message_is_centered_in_the_map_pane() {
        let mut dialog = MapLoadDialog::default();
        dialog.resize(1280.0, 800.0, 1.0);

        let pane = dialog.pane(0);
        let message = dialog.message_position(0);
        assert_eq!(
            message,
            [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0]
        );
    }

    #[test]
    fn populated_catalog_prompt_remains_above_the_map_pane() {
        let mut dialog = MapLoadDialog::default();
        dialog.resize(1280.0, 800.0, 1.0);

        let pane = dialog.pane(4);
        assert_eq!(
            dialog.message_position(4),
            [dialog.frame.width / 2.0, pane.y + pane.height + 20.0]
        );
    }
}
