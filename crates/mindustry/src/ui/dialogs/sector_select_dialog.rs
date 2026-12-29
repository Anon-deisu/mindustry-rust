// Source: core/src/mindustry/ui/dialogs/SectorSelectDialog.java
use super::{
    campaign_rules_dialog::{close_bounds, draw_close},
    network_widgets::{DialogFields, DialogFrame},
};
use crate::{
    ContentId,
    arc::scene::ui::scroll_pane::ScrollPane,
    content::{Planets, SectorPresets},
    graphics::draw::{DrawList, FontKind, align},
    type_::{SectorId, SectorPreset},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        icon_draw::centered,
        menu_builder::MenuAssetSource,
    },
};

/// Internal preset picker used by PlanetDialog's sector editor.
pub struct SectorSelectDialog {
    pub shown: bool,
    pub planet: ContentId,
    pub search: String,
    target: Option<SectorId>,
    frame: DialogFrame,
    fields: DialogFields<1>,
    request_focus: bool,
    scroll: ScrollPane,
    pressed: Option<Hit>,
    rows: Vec<(ContentId, Bounds)>,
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
            planet: Planets::SERPULO,
            search: String::new(),
            target: None,
            frame: DialogFrame::default(),
            fields: DialogFields::new([0]),
            request_focus: false,
            scroll: ScrollPane::default(),
            pressed: None,
            rows: Vec::new(),
        }
    }
}
impl SectorSelectDialog {
    pub fn show(&mut self, target: SectorId) {
        self.target = Some(target);
        self.planet = target.planet;
        self.search.clear();
        self.fields = DialogFields::new([0]);
        self.fields.fields[0].set_focused(true);
        self.request_focus = true;
        self.scroll = ScrollPane::default();
        self.rows.clear();
        self.pressed = None;
        self.shown = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub(super) fn act(&mut self, delta: f32) {
        if self.shown {
            self.scroll.act(delta);
            if std::mem::take(&mut self.request_focus) {
                self.fields.fields[0].set_focused(true);
            }
        }
    }
    pub(super) fn focused_text_field_id(&self) -> Option<u64> {
        self.fields.focus_id(&[0])
    }
    pub(super) fn cancel_native_repeat(&mut self, id: u64) {
        self.fields.cancel_native_repeat(id);
    }
    pub fn matches(&self, sector: &SectorPreset) -> bool {
        let text = self.search.to_lowercase();
        sector.planet == Some(self.planet)
            && sector.require_unlock
            && (text.is_empty()
                || sector.name.to_lowercase().contains(&text)
                || sector.localized_name.to_lowercase().contains(&text))
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if close_bounds(&self.frame).contains(x, y) {
            return Some(Hit::Back);
        }
        if !self.scroll.area.contains(x, y) {
            return None;
        }
        self.rows
            .iter()
            .find(|(_, bounds)| bounds.contains(x, y))
            .map(|(id, _)| Hit::Sector(*id))
    }
    fn select(&mut self, id: ContentId, planets: &mut Planets) {
        let target = self.target.take().unwrap();
        let sectors = &mut planets.all[target.planet as usize].sectors;
        for sector in sectors.iter_mut() {
            if sector.preset == Some(id) {
                sector.preset = None;
            }
        }
        sectors[target.id as usize].preset = Some(id);
        self.shown = false;
    }
    pub fn input(
        &mut self,
        event: UiInput,
        planets: &mut Planets,
        presets: &SectorPresets,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if let UiInput::PointerMoved { x, y } = event {
            self.frame.pointer = [x, y];
        }
        let [x, y] = self.frame.pointer;
        let target = self.fields.fields[0].bounds.contains(x, y).then_some(0);
        let changes = self
            .fields
            .input(&[0], target, self.frame.pointer, &event, metrics)?;
        if let Some((_, text)) = changes.changed {
            self.search = text;
            self.rows.clear();
            self.scroll.set_scroll_y(0.0);
            self.scroll.update_visual_scroll();
        }
        if changes.enter.is_some()
            && let Some(preset) = presets.all.iter().find(|preset| self.matches(preset))
        {
            self.select(preset.id, planets);
        }
        match event {
            UiInput::PointerMoved { .. } => {
                if self.scroll.drag(self.frame.pointer) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                if !self.scroll.press(self.frame.pointer, true) {
                    self.pressed = self.hit();
                }
            }
            UiInput::PointerUp => {
                let hit = self.hit();
                if !self.scroll.release(self.frame.pointer) && self.pressed.take() == hit {
                    match hit {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Sector(id)) => self.select(id, planets),
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => self.scroll.wheel(0.0, amount),
            _ => {}
        }
        Ok(changes.actions)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        presets: &SectorPresets,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
        mobile: bool,
    ) {
        self.frame
            .background(list, bundle, styles, "@database-category.sector");
        let s = self.frame.scale;
        let zoom = icon_code("zoom").unwrap();
        let size = atlas.glyph_min_size(zoom, FontKind::Icon);
        let search = Bounds::new(
            (self.frame.width + size - 300.0 * s) / 2.0,
            self.frame.height - 118.0 * s,
            300.0 * s,
            48.0 * s,
        );
        list.color = WHITE;
        centered(
            list,
            zoom,
            [search.x - size / 2.0, search.y + search.height / 2.0],
        );
        self.fields
            .prepare(0, &self.search, search, s, mobile, metrics);
        self.fields.draw(0, list, styles, metrics, atlas);

        let pane = Bounds::new(
            8.0 * s,
            82.0 * s,
            self.frame.width - 16.0 * s,
            search.y - 82.0 * s,
        );
        let style = styles.get("defaultPane");
        let entries = presets
            .all
            .iter()
            .filter(|preset| self.matches(preset))
            .collect::<Vec<_>>();
        self.scroll.set_style(style, atlas, s);
        let widget = self
            .scroll
            .layout(pane, [406.0 * s, entries.len() as f32 * 56.0 * s]);
        let center = widget.x + widget.width / 2.0;
        let [x, y] = self.frame.pointer;
        self.rows.clear();
        list.push_clip(self.scroll.area.rect());
        for (index, preset) in entries.into_iter().enumerate() {
            let row = Bounds::new(
                center - 200.0 * s,
                widget.y + widget.height - (index as f32 * 56.0 + 53.0) * s,
                400.0 * s,
                50.0 * s,
            );
            self.rows.push((preset.id, row));
            let state = if row.contains(x, y) && self.scroll.area.contains(x, y) {
                if self.pressed == Some(Hit::Sector(preset.id)) {
                    "down"
                } else {
                    "over"
                }
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, row, s, 1.0);
            let width = metrics.width(&preset.localized_name, FontKind::Default, s);
            let icon = preset.ui_icon.as_ref().unwrap();
            let fit = 32.0 * s / icon.width.max(icon.height);
            let cy = row.y + row.height / 2.0;
            list.color = WHITE;
            list.sprite(
                &icon.name,
                center - width / 2.0 - 2.0 * s,
                cy,
                icon.width * fit,
                icon.height * fit,
                0.0,
            );
            list.text(
                &preset.localized_name,
                [center + 18.0 * s, cy],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.scroll.draw_bars(list, style, s, WHITE);
        draw_close(
            &self.frame,
            self.pressed == Some(Hit::Back),
            list,
            bundle,
            styles,
            metrics,
        );
    }
}
