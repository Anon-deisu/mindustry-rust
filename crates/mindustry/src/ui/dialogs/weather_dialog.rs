// Source: core/src/mindustry/ui/dialogs/CustomRulesDialog.java (weatherDialog)
use super::custom_rules_dialog::fields::RuleFields;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE},
    fonts::icon_code,
    menu_builder::MenuAssetSource,
};
use crate::{
    ContentId,
    arc::{math::Rand, scene::ui::text_field::TextFieldStyle, util::strings},
    graphics::draw::{DrawList, FontKind, align},
    type_::{Weather, weather::WeatherEntry},
};
use std::io;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Field {
    MinDuration,
    MaxDuration,
    MinFrequency,
    MaxFrequency,
}
impl Field {
    const ALL: [Self; 4] = [
        Self::MinDuration,
        Self::MaxDuration,
        Self::MinFrequency,
        Self::MaxFrequency,
    ];
    fn get(self, entry: &WeatherEntry) -> f32 {
        (match self {
            Self::MinDuration => entry.min_duration,
            Self::MaxDuration => entry.max_duration,
            Self::MinFrequency => entry.min_frequency,
            Self::MaxFrequency => entry.max_frequency,
        }) / 3600.0
    }
    fn set(self, entry: &mut WeatherEntry, value: f32) {
        let value = value * 3600.0;
        match self {
            Self::MinDuration => entry.min_duration = value,
            Self::MaxDuration => entry.max_duration = value,
            Self::MinFrequency => entry.min_frequency = value,
            Self::MaxFrequency => entry.max_frequency = value,
        }
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Add,
    Delete(usize),
    Always(usize),
    Field(usize, Field),
    Weather(ContentId),
}
pub struct WeatherDialog {
    pub shown: bool,
    adding: bool,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    editors: RuleFields<(usize, Field)>,
}
impl Default for WeatherDialog {
    fn default() -> Self {
        Self {
            shown: false,
            adding: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0; 2],
            pressed: None,
            editors: RuleFields::new(),
        }
    }
}
impl WeatherDialog {
    pub fn show(&mut self, entries: &mut Vec<WeatherEntry>) {
        self.shown = true;
        self.adding = false;
        self.scroll = 0.0;
        self.rebuild(entries);
    }
    fn rebuild(&mut self, entries: &mut Vec<WeatherEntry>) {
        entries.retain(|entry| entry.weather.is_some());
        self.pressed = None;
        self.editors = RuleFields::new();
        for (index, entry) in entries.iter().enumerate() {
            for field in Field::ALL {
                self.editors.add_validated(
                    (index, field),
                    strings::auto_fixed(field.get(entry), 2),
                    |text| strings::parse_float(text, f32::NEG_INFINITY) >= 0.0,
                );
            }
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.shown && !self.adding { self.editors.focused_id() } else { None }
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.editors.cancel_native_repeat(id);
    }
    fn layout_fields(&mut self, entries: &[WeatherEntry]) {
        self.editors.begin_layout();
        for (index, entry) in entries.iter().enumerate() {
            for field in Field::ALL {
                let bounds = self.field(index, field);
                self.editors.place((index, field), bounds, entry.always, self.scale);
            }
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn columns(&self) -> usize {
        (self.width / (450.0 * self.scale)).max(1.0) as usize
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            (self.width - self.columns() as f32 * 416.0 * self.scale) / 2.0,
            82.0 * self.scale,
            self.columns() as f32 * 416.0 * self.scale,
            self.height - 154.0 * self.scale,
        )
    }
    fn card(&self, index: usize) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x + (index % self.columns()) as f32 * 416.0 * self.scale,
            p.y + p.height + self.scroll - (index / self.columns() + 1) as f32 * 198.0 * self.scale,
            410.0 * self.scale,
            192.0 * self.scale,
        )
    }
    fn field(&self, index: usize, field: Field) -> Bounds {
        let p = self.card(index);
        Bounds::new(
            p.x + (100.0 + (field as usize % 2) as f32 * 116.0) * self.scale,
            p.y + (96.0 - (field as usize / 2) as f32 * 46.0) * self.scale,
            90.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn delete(&self, index: usize) -> Bounds {
        let p = self.card(index);
        Bounds::new(
            p.x + p.width - 42.0 * self.scale,
            p.y + p.height - 42.0 * self.scale,
            42.0 * self.scale,
            42.0 * self.scale,
        )
    }
    fn always(&self, index: usize) -> Bounds {
        let p = self.card(index);
        Bounds::new(
            p.x + 10.0 * self.scale,
            p.y + 4.0 * self.scale,
            p.width - 20.0 * self.scale,
            36.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 195.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn add(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 + 25.0 * self.scale,
            8.0 * self.scale,
            170.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn option(&self, index: usize, count: usize) -> Bounds {
        let rows = count.div_ceil(2);
        Bounds::new(
            self.width / 2.0 - 140.0 * self.scale + (index % 2) as f32 * 140.0 * self.scale,
            self.height / 2.0 + rows as f32 * 25.0 * self.scale
                - (index / 2 + 1) as f32 * 50.0 * self.scale,
            140.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn hit(&self, entries: &[WeatherEntry], weather: &[Weather]) -> Option<Hit> {
        let has = |b: Bounds| b.contains(self.pointer[0], self.pointer[1]);
        if has(self.back()) {
            return Some(Hit::Back);
        }
        if self.adding {
            let visible: Vec<_> = weather.iter().filter(|w| !w.hidden).collect();
            for (index, w) in visible.iter().enumerate() {
                if has(self.option(index, visible.len())) {
                    return Some(Hit::Weather(w.id));
                }
            }
            return None;
        }
        if has(self.add()) {
            return Some(Hit::Add);
        }
        if !has(self.pane()) {
            return None;
        }
        for (index, entry) in entries.iter().enumerate() {
            if has(self.delete(index)) {
                return Some(Hit::Delete(index));
            }
            if has(self.always(index)) {
                return Some(Hit::Always(index));
            }
            if !entry.always {
                for field in Field::ALL {
                    if has(self.field(index, field)) {
                        return Some(Hit::Field(index, field));
                    }
                }
            }
        }
        None
    }
    pub fn input(
        &mut self,
        event: UiInput,
        entries: &mut Vec<WeatherEntry>,
        weather: &[Weather],
        random: &mut Rand,
        metrics: &impl TextMetrics,
        actions: &mut Vec<UiAction>,
    ) -> io::Result<bool> {
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
        }
        if matches!(event, UiInput::PointerDown) {
            self.pressed = self.hit(entries, weather);
        }
        if !self.adding {
            if self.editors.needs_layout(&event) {
                self.layout_fields(entries);
            }
            let target = match self.pressed {
                Some(Hit::Field(index, field)) => Some((index, field)),
                _ => None,
            };
            if let Some(((index, field), text)) = self.editors.input(
                &event, self.pointer, target, metrics, actions,
            )? {
                field.set(&mut entries[index], strings::parse_float(&text, f32::NEG_INFINITY));
                return Ok(true);
            }
        }
        match event {
            UiInput::KeyEscape => {
                if self.adding {
                    self.adding = false;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(entries, weather) {
                    match pressed {
                        Some(Hit::Back) => {
                            if self.adding {
                                self.adding = false;
                            } else {
                                self.shown = false;
                            }
                        }
                        Some(Hit::Add) => self.adding = true,
                        Some(Hit::Weather(id)) => {
                            let definition = &weather[id as usize];
                            entries.push(WeatherEntry::for_duration(
                                id,
                                definition.duration,
                                random,
                            ));
                            self.adding = false;
                            self.rebuild(entries);
                            return Ok(true);
                        }
                        Some(Hit::Delete(index)) => {
                            entries.remove(index);
                            self.rebuild(entries);
                            return Ok(true);
                        }
                        Some(Hit::Always(index)) => {
                            entries[index].always = !entries[index].always;
                            return Ok(true);
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } if !self.adding => {
                let height = entries.len().div_ceil(self.columns()) as f32 * 198.0 * self.scale;
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (height - self.pane().height).max(0.0));
            }
            _ => {}
        }
        Ok(false)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        entries: &[WeatherEntry],
        weather: &[Weather],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        self.layout_fields(entries);
        let style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve("@rules.weather"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        list.push_clip(self.pane().rect());
        for (index, entry) in entries.iter().enumerate() {
            let card = self.card(index);
            list.color = WHITE;
            list.nine_patch("pane", card.rect(), self.scale);
            list.color = crate::graphics::Pal::GRAY;
            list.rect(
                card.x,
                card.y + card.height - 42.0 * self.scale,
                card.width,
                42.0 * self.scale,
            );
            list.color = WHITE;
            list.text(
                &weather[entry.weather.unwrap() as usize].localized_name,
                [
                    card.x + 6.0 * self.scale,
                    card.y + card.height - 21.0 * self.scale,
                ],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            let delete = self.delete(index);
            list.color = styles
                .get("geni")
                .color(if self.pressed == Some(Hit::Delete(index)) {
                    "imageDownColor"
                } else {
                    "imageUpColor"
                })
                .unwrap();
            crate::ui::icon_draw::centered(
                list,
                icon_code("cancel").unwrap(),
                [delete.x + 21.0 * self.scale, delete.y + 21.0 * self.scale],
            );
            for field in Field::ALL {
                let b = self.field(index, field);
                self.editors.draw((index, field), list, &style, metrics, mobile, None);
                if field as usize % 2 == 0 {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(if field == Field::MinDuration {
                            "@rules.weather.duration"
                        } else {
                            "@rules.weather.frequency"
                        }),
                        [card.x + 10.0 * self.scale, b.y + 20.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.text(
                        bundle.resolve("@waves.to"),
                        [b.x + b.width + 13.0 * self.scale, b.y + 20.0 * self.scale],
                        self.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                } else {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve("@unit.minutes"),
                        [b.x + b.width + 4.0 * self.scale, b.y + 20.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
            let b = self.always(index);
            styles
                .get("defaultCheck")
                .drawable(if entry.always {
                    "checkboxOn"
                } else {
                    "checkboxOff"
                })
                .unwrap()
                .draw(
                    list,
                    Bounds::new(b.x, b.y, 32.0 * self.scale, 32.0 * self.scale),
                    self.scale,
                    1.0,
                );
            list.color = WHITE;
            list.text(
                bundle.resolve("@rules.weather.always"),
                [b.x + 38.0 * self.scale, b.y + 18.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if self.adding {
            list.color = crate::ui::element::rgba(0x000000e6);
            list.rect(0.0, 0.0, self.width, self.height);
            let visible: Vec<_> = weather.iter().filter(|w| !w.hidden).collect();
            for (index, weather) in visible.iter().enumerate() {
                let b = self.option(index, visible.len());
                styles
                    .get("flatt")
                    .drawable("up")
                    .unwrap()
                    .draw(list, b, self.scale, 1.0);
                list.color = WHITE;
                list.text(
                    &weather.localized_name,
                    [b.x + 70.0 * self.scale, b.y + 25.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        for (b, label) in [(self.back(), "@back"), (self.add(), "@add")] {
            if self.adding && label == "@add" {
                continue;
            }
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(label),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
