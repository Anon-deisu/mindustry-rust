// Source: core/src/mindustry/editor/MapLoadDialog.java
// Source: core/src/mindustry/editor/MapEditorDialog.java (createDialog/import and export choices)
use crate::{
    arc::scene::ui::scroll_pane::ScrollPane,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    maps::{Map, map::MapRef},
    ui::{
        Bundle, Styles, UiInput,
        border_image::BorderImage,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, WHITE, rgba},
        fonts::icon_code,
        menu_builder::PaneGesture,
    },
};
use std::{collections::HashMap, time::Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapImportChoice {
    Map,
    File,
    Image,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapExportChoice {
    File,
    Image,
}

#[derive(Default)]
pub struct MapLoadDialog {
    pub shown: bool,
    pub import_shown: bool,
    pub export_shown: bool,
    frame: DialogFrame,
    selected: Option<usize>,
    scroll: ScrollPane,
    gesture: Option<PaneGesture>,
}
impl MapLoadDialog {
    pub fn show_import(&mut self) {
        self.import_shown = true;
        self.export_shown = false;
        self.frame.pressed = None;
    }
    pub fn show_export(&mut self) {
        self.export_shown = true;
        self.import_shown = false;
        self.frame.pressed = None;
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.rebuild();
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.selected = None;
        self.rebuild();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if self.shown {
            self.rebuild();
        }
    }
    fn rebuild(&mut self) {
        self.scroll = ScrollPane::default();
        self.scroll.disable[0] = true;
        self.gesture = None;
        self.frame.pressed = None;
    }
    pub fn act(&mut self, delta_seconds: f32) {
        if self.shown {
            self.scroll.act(delta_seconds);
        }
    }
    fn columns(&self) -> usize {
        ((self.frame.width / (300. * self.frame.scale)) as usize).max(1)
    }
    fn content_height(&self, count: usize) -> f32 {
        (count.div_ceil(self.columns()) as f32 * 98. + 20.) * self.frame.scale
    }
    fn pane(&self, count: usize) -> Bounds {
        let s = self.frame.scale;
        let w = (self.columns().min(count.max(1)) as f32 * 258. + 20.) * s;
        let available = self.frame.height - 160. * s;
        let h = self.content_height(count).min(available);
        Bounds::new(
            (self.frame.width - w) / 2.,
            82. * s + (available - h) / 2.,
            w,
            h,
        )
    }
    fn card(&self, index: usize, count: usize) -> Bounds {
        let s = self.frame.scale;
        let p = self.pane(count);
        Bounds::new(
            p.x + (14. + (index % self.columns()) as f32 * 258.) * s,
            p.y + p.height - (104. + (index / self.columns()) as f32 * 98.) * s
                + self.scroll.visual_scroll(1),
            250. * s,
            90. * s,
        )
    }
    fn choice(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            (self.frame.width - 360. * s) / 2.,
            self.frame.height / 2.
                + (47.5 * (self.choice_count() as f32 - 2.) - index as f32 * 95.) * s,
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
    fn choice_count(&self) -> usize {
        if self.export_shown { 2 } else { 3 }
    }
    fn hide_choice(&mut self) {
        self.import_shown = false;
        self.export_shown = false;
        self.frame.pressed = None;
    }
    fn input_choice(&mut self, event: UiInput) -> Option<usize> {
        let count = self.choice_count();
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::KeyEscape => self.hide_choice(),
            UiInput::PointerDown => {
                self.frame.pressed = (0..count).find(|&i| {
                    self.choice(i)
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                });
                if self
                    .frame
                    .footer(0, 1)
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
                {
                    self.frame.pressed = Some(count);
                }
            }
            UiInput::PointerUp => {
                if let Some(i) = self.frame.pressed.take() {
                    if i == count
                        && self
                            .frame
                            .footer(0, 1)
                            .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        self.hide_choice();
                    } else if i < count
                        && self
                            .choice(i)
                            .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        return Some(i);
                    }
                }
            }
            _ => {}
        }
        None
    }
    pub fn input_import(&mut self, event: UiInput) -> Option<MapImportChoice> {
        self.input_choice(event).map(|index| {
            [MapImportChoice::Map, MapImportChoice::File, MapImportChoice::Image][index]
        })
    }
    pub fn input_export(&mut self, event: UiInput) -> Option<MapExportChoice> {
        self.input_choice(event).map(|index| {
            [MapExportChoice::File, MapExportChoice::Image][index]
        })
    }
    /// Returns the canonical catalog index. The caller invokes loader before hide,
    /// matching the source callback order; this component owns no copied Maps.
    pub fn input(&mut self, event: UiInput, maps: &[Map]) -> Option<usize> {
        let p = self.pane(maps.len());
        let height = self.content_height(maps.len());
        self.scroll.layout(p.width, p.height, [p.width, height]);
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if let Some(gesture) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        [x, y], 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        if self.scroll.pan(dx, dy) {
                            self.frame.pressed = None;
                        }
                    }
                }
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::PointerDown => {
                self.frame.pressed = self.hit(maps.len());
                let [x, y] = self.frame.pointer;
                if self.scroll.scroll[1] && p.contains(x, y) {
                    self.scroll.gesture_touch_down();
                    self.gesture = Some(PaneGesture::new(0, [x, y], 0, Instant::now()));
                }
            }
            UiInput::PointerUp => {
                if let Some(mut gesture) = self.gesture.take() {
                    if gesture.up(self.frame.pointer, 0, Instant::now(), &mut self.scroll) {
                        self.frame.pressed = None;
                    }
                }
                let hit = self.frame.pressed.take();
                if hit.is_some() && hit == self.hit(maps.len()) {
                    match hit.unwrap() {
                        0 => self.hide(),
                        1 => return self.selected,
                        i => self.selected = Some(i - 2),
                    }
                }
            }
            UiInput::Scroll { amount } => {
                if p.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    self.scroll.wheel(0.0, amount);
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
        if self.import_shown || self.export_shown {
            self.frame.background(list, bundle, styles,
                if self.export_shown { "@editor.export" } else { "@editor.import" });
            let choices: &[(&str, &str, &str)] = if self.export_shown {
                &[
                    ("@editor.exportfile", "@editor.exportfile.description", "file"),
                    ("@editor.exportimage", "@editor.exportimage.description", "fileImage"),
                ]
            } else { &[
                (
                    "@editor.importmap",
                    "@editor.importmap.description",
                    "download",
                ),
                (
                    "@editor.importfile",
                    "@editor.importfile.description",
                    "file",
                ),
                (
                    "@editor.importimage",
                    "@editor.importimage.description",
                    "fileImage",
                ),
            ] };
            for (i, &(name, description, icon)) in choices.iter().enumerate() {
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
                self.choice_count(),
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
                [self.frame.width / 2., p.y + p.height + 20. * s],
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
                } else if self.selected == Some(i) {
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
                let image = Bounds::new(
                    b.x + 13.0 * s,
                    b.y + b.height / 2.0 - 32.0 * s,
                    64.0 * s,
                    64.0 * s,
                );
                BorderImage::fit(image, w, h, 2.0 * s).draw(list, name);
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
