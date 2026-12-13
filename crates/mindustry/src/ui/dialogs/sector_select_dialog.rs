// Source: core/src/mindustry/ui/dialogs/SectorSelectDialog.java
use crate::{
    ContentId,
    content::SectorPresets,
    graphics::draw::{DrawList, FontKind, align},
    type_::SectorPreset,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
        fonts::icon_code,
    },
};

/// Internal preset picker. Selection returns the canonical preset identity to its caller.
pub struct SectorSelectDialog {
    pub shown: bool,
    pub planet: ContentId,
    pub search: String,
    viewport: [f32; 2],
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Sector(ContentId),
}
impl Default for SectorSelectDialog {
    fn default() -> Self {
        Self {
            shown: false,
            planet: crate::content::Planets::SERPULO,
            search: String::new(),
            viewport: [0.0; 2],
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0; 2],
            pressed: None,
        }
    }
}
impl SectorSelectDialog {
    pub fn show(&mut self, planet: ContentId) {
        self.planet = planet;
        self.search.clear();
        self.scroll = 0.0;
        self.pressed = None;
        self.shown = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.viewport = [width, height];
        self.scale = scale;
    }
    pub fn matches(&self, sector: &SectorPreset) -> bool {
        let text = self.search.to_lowercase();
        sector.planet == Some(self.planet)
            && sector.require_unlock
            && (text.is_empty()
                || sector.name.to_lowercase().contains(&text)
                || sector.localized_name.to_lowercase().contains(&text))
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 203.0 * self.scale,
            82.0 * self.scale,
            406.0 * self.scale,
            self.viewport[1] - 218.0 * self.scale,
        )
    }
    fn row(&self, index: usize) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + 3.0 * self.scale,
            p.y + p.height - (index + 1) as f32 * 56.0 * self.scale + self.scroll,
            400.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.viewport[0] / 2.0 - 105.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn hit(&self, presets: &SectorPresets) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.back().contains(x, y) {
            return Some(Hit::Back);
        }
        if self.pane().contains(x, y) {
            for (i, preset) in presets
                .all
                .iter()
                .filter(|preset| self.matches(preset))
                .enumerate()
            {
                if self.row(i).contains(x, y) {
                    return Some(Hit::Sector(preset.id()));
                }
            }
        }
        None
    }
    pub fn input(&mut self, event: UiInput, presets: &SectorPresets) -> Option<ContentId> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown => self.pressed = self.hit(presets),
            UiInput::PointerUp => {
                let hit = self.hit(presets);
                if self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Sector(id)) => {
                            self.shown = false;
                            return Some(id);
                        }
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::KeyEnter => {
                if let Some(preset) = presets.all.iter().find(|preset| self.matches(preset)) {
                    self.shown = false;
                    return Some(preset.id());
                }
            }
            UiInput::Text(text) => {
                self.search.push_str(&text);
                self.scroll = 0.0;
            }
            UiInput::KeyBackspace => {
                self.search.pop();
                self.scroll = 0.0;
            }
            UiInput::Scroll { amount } => {
                let height = presets
                    .all
                    .iter()
                    .filter(|preset| self.matches(preset))
                    .count() as f32
                    * 56.0
                    * self.scale;
                self.scroll = (self.scroll + amount * 32.0 * self.scale)
                    .clamp(0.0, (height - self.pane().height).max(0.0));
            }
            _ => {}
        }
        None
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        presets: &SectorPresets,
    ) {
        if !self.shown {
            return;
        }
        styles.drawables["black9"].draw(
            list,
            Bounds::new(0.0, 0.0, self.viewport[0], self.viewport[1]),
            self.scale,
            1.0,
        );
        list.color = WHITE;
        list.text(
            bundle.resolve("@database-category.sector"),
            [self.viewport[0] / 2.0, self.viewport[1] - 36.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let search = Bounds::new(
            self.viewport[0] / 2.0 - 150.0 * self.scale,
            self.viewport[1] - 116.0 * self.scale,
            300.0 * self.scale,
            48.0 * self.scale,
        );
        list.nine_patch("underline", search.rect(), self.scale);
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 28.0 * self.scale, search.y + search.height / 2.0],
        );
        list.text(
            &self.search,
            [search.x + 8.0 * self.scale, search.y + search.height / 2.0],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.push_clip(self.pane().rect());
        for (i, preset) in presets
            .all
            .iter()
            .filter(|preset| self.matches(preset))
            .enumerate()
        {
            let row = self.row(i);
            styles
                .get("grayt")
                .drawable(if row.contains(self.pointer[0], self.pointer[1]) {
                    "over"
                } else {
                    "up"
                })
                .unwrap()
                .draw(list, row, self.scale, 1.0);
            if let Some(icon) = &preset.ui_icon {
                list.sprite(
                    &icon.name,
                    row.x + 24.0 * self.scale,
                    row.y + row.height / 2.0,
                    32.0 * self.scale,
                    32.0 * self.scale,
                    0.0,
                );
            }
            list.color = WHITE;
            list.text(
                &preset.localized_name,
                [row.x + 48.0 * self.scale, row.y + row.height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        styles
            .get("defaultt")
            .drawable("up")
            .unwrap()
            .draw(list, self.back(), self.scale, 1.0);
        list.color = WHITE;
        list.text(
            bundle.resolve("@back"),
            [self.viewport[0] / 2.0, 40.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
}
