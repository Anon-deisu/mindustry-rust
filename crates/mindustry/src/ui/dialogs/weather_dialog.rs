// Source: core/src/mindustry/ui/dialogs/CustomRulesDialog.java (weatherDialog)
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE},
    fonts::icon_code,
};
use crate::{
    ContentId,
    arc::{
        math::Rand,
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldStyle, next_focus,
        },
    },
    graphics::draw::{DrawList, FontKind, align},
    type_::{Weather, weather::WeatherEntry},
};
use std::{cell::Cell, collections::BTreeMap, rc::Rc};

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
    option_scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    focused: Option<(usize, Field)>,
    editors: BTreeMap<(usize, Field), TextField>,
    change: Rc<Cell<Option<f32>>>,
    always_width: f32,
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
            option_scroll: 0.0,
            pointer: [0.0; 2],
            pressed: None,
            focused: None,
            editors: BTreeMap::new(),
            change: Rc::new(Cell::new(None)),
            always_width: 0.0,
        }
    }
}
impl WeatherDialog {
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 2] {
        [self.shown, self.shown && self.adding]
    }

    pub fn show(&mut self, entries: &mut Vec<WeatherEntry>) {
        self.shown = true;
        self.adding = false;
        self.pressed = None;
        self.scroll = 0.0;
        self.rebuild(entries);
    }
    fn rebuild(&mut self, entries: &mut Vec<WeatherEntry>) {
        entries.retain(|entry| entry.weather.is_some());
        self.editors.clear();
        self.focused = None;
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
            self.always_width,
            36.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - (if self.adding { 105.0 } else { 195.0 }) * self.scale,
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
    fn option_pane(&self, count: usize) -> Bounds {
        let pane = self.pane();
        let height = (count.div_ceil(2) as f32 * 50.0 * self.scale).min(pane.height);
        Bounds::new(
            self.width / 2.0 - 140.0 * self.scale,
            pane.y + (pane.height - height) / 2.0,
            280.0 * self.scale,
            height,
        )
    }
    fn option(&self, index: usize, pane: Bounds) -> Bounds {
        Bounds::new(
            pane.x + (index % 2) as f32 * 140.0 * self.scale,
            pane.y + pane.height + self.option_scroll - (index / 2 + 1) as f32 * 50.0 * self.scale,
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
            let pane = self.option_pane(visible.len());
            if !has(pane) {
                return None;
            }
            for (index, w) in visible.iter().enumerate() {
                if has(self.option(index, pane)) {
                    return Some(Hit::Weather(w.id()));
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
                    if has(self.editors[&(index, field)].bounds) {
                        return Some(Hit::Field(index, field));
                    }
                }
            }
        }
        None
    }
    fn minutes(text: &[u16]) -> Option<f32> {
        let text = String::from_utf16(text).ok()?;
        let value = crate::arc::util::strings::parse_float(&text, f32::NEG_INFINITY);
        (value >= 0.0).then_some(value)
    }
    pub(super) fn focused_text_field_id(&self) -> Option<u64> {
        self.focused.map(|key| self.editors[&key].instance_id())
    }
    pub(super) fn cancel_native_repeat(&mut self, field_id: u64) {
        if let Some(key) = self.focused {
            self.editors.get_mut(&key).unwrap().cancel_native_repeat(field_id);
        }
    }
    fn focus(&mut self, next: Option<(usize, Field)>) {
        if let Some(key) = self.focused {
            self.editors.get_mut(&key).unwrap().set_focused(false);
        }
        self.focused = next;
        if let Some(key) = next {
            self.editors.get_mut(&key).unwrap().set_focused(true);
        }
    }
    pub(super) fn prepare(
        &mut self,
        entries: &[WeatherEntry],
        weather: &[Weather],
        bundle: &Bundle,
        style: &TextFieldStyle,
        metrics: &impl TextMetrics,
    ) {
        let scale = self.scale;
        let height = entries.len().div_ceil(self.columns()) as f32 * 198.0 * scale;
        self.scroll = self.scroll.clamp(0.0, (height - self.pane().height).max(0.0));
        if self.adding {
            let count = weather.iter().filter(|w| !w.hidden).count();
            let height = count.div_ceil(2) as f32 * 50.0 * scale;
            self.option_scroll = self.option_scroll.clamp(
                0.0,
                height - self.option_pane(count).height,
            );
        }
        let width = |key| metrics.width(bundle.resolve(key), FontKind::Default, scale);
        self.always_width = 38.0 * scale + width("@rules.weather.always");
        let label = width("@rules.weather.duration").max(width("@rules.weather.frequency"));
        let gap = width("@waves.to") + 12.0 * scale;
        for (index, entry) in entries.iter().enumerate() {
            let card = self.card(index);
            for field in Field::ALL {
                let editor = self.editors.entry((index, field)).or_insert_with(|| {
                    let text = crate::arc::util::strings::auto_fixed(field.get(entry), 2);
                    let mut editor = TextField::new(&text, metrics);
                    editor.set_validator(Some(Rc::new(|text| Self::minutes(text).is_some())));
                    // Elem.newField calls its setter for each valid change within a typing event.
                    let change = Rc::clone(&self.change);
                    editor.set_change_listener(Some(Rc::new(move |_, text| {
                        if let Some(value) = Self::minutes(text) {
                            change.set(Some(value));
                        }
                        true
                    })));
                    editor
                });
                editor.style = style.clone();
                editor.scale = scale;
                editor.disabled = entry.always;
                let column = (field as usize % 2) as f32;
                let row = (field as usize / 2) as f32;
                editor.set_bounds(
                    Bounds::new(
                        card.x + 16.0 * scale + label + column * (90.0 * scale + gap),
                        card.y + (96.0 - row * 46.0) * scale,
                        90.0 * scale,
                        40.0 * scale,
                    ),
                    metrics,
                );
            }
        }
    }
    fn input_text(
        &mut self,
        event: &UiInput,
        entries: &mut [WeatherEntry],
        metrics: &impl TextMetrics,
        commands: &mut Vec<TextFieldCommand>,
    ) -> bool {
        let Some(key @ (index, field)) = self.focused else {
            return false;
        };
        let editor = self.editors.get_mut(&key).unwrap();
        if matches!(event, UiInput::PointerDown) {
            editor.input(
                &UiInput::PointerMoved {
                    x: self.pointer[0],
                    y: self.pointer[1],
                },
                metrics,
            );
        }
        let response = editor.input(event, metrics);
        let value = self.change.take();
        if let Some(minutes) = value {
            field.set(&mut entries[index], minutes);
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { backwards } => {
                    let fields: Vec<_> = self
                        .editors
                        .iter()
                        .map(|(&id, editor)| TextFieldFocusTarget {
                            id,
                            position: [editor.bounds.x, editor.bounds.y],
                            visible: true,
                            disabled: editor.disabled,
                            focus_traversal: editor.focus_traversal,
                        })
                        .collect();
                    let b = self.editors[&key].bounds;
                    if let Some(next) = next_focus(key, [b.x, b.y], &fields, backwards) {
                        self.focus(Some(next));
                    } else {
                        commands.push(TextFieldCommand::OnscreenKeyboard(false));
                    }
                }
                command => commands.push(command),
            }
        }
        value.is_some()
    }
    pub(super) fn input(
        &mut self,
        event: UiInput,
        entries: &mut Vec<WeatherEntry>,
        weather: &[Weather],
        random: &mut Rand,
        metrics: &impl TextMetrics,
        commands: &mut Vec<TextFieldCommand>,
    ) -> bool {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                self.focus(None);
                if self.adding {
                    self.adding = false;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(entries, weather);
                self.focus(match self.pressed {
                    Some(Hit::Field(index, field)) => Some((index, field)),
                    _ => None,
                });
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
                        Some(Hit::Add) => {
                            self.option_scroll = 0.0;
                            self.adding = true;
                        }
                        Some(Hit::Weather(id)) => {
                            let definition = &weather[id as usize];
                            entries.push(WeatherEntry::for_duration(
                                id,
                                definition.duration,
                                random,
                            ));
                            self.adding = false;
                            self.rebuild(entries);
                            return true;
                        }
                        Some(Hit::Delete(index)) => {
                            entries.remove(index);
                            self.rebuild(entries);
                            return true;
                        }
                        Some(Hit::Always(index)) => {
                            entries[index].always = !entries[index].always;
                            return true;
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } if self.adding => {
                self.option_scroll += amount * 40.0 * self.scale;
            }
            UiInput::Scroll { amount } => self.scroll += amount * 40.0 * self.scale,
            _ => {}
        }
        self.input_text(&event, entries, metrics, commands)
    }
    fn title(&self, list: &mut DrawList, text: &str, styles: &Styles) {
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
            text,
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
    }
    fn button_state(&self, hit: Hit, bounds: Bounds) -> &'static str {
        if !bounds.contains(self.pointer[0], self.pointer[1]) {
            "up"
        } else if self.pressed == Some(hit) {
            "down"
        } else {
            "over"
        }
    }
    pub(super) fn draw(
        &mut self,
        list: &mut DrawList,
        entries: &[WeatherEntry],
        weather: &[Weather],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.title(list, bundle.resolve("@rules.weather"), styles);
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
                let editor = self.editors.get_mut(&(index, field)).unwrap();
                editor.draw(list, metrics, 1.0);
                let b = editor.bounds;
                list.color = WHITE;
                if field as usize % 2 == 0 {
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
                    let right = if field == Field::MinDuration {
                        Field::MaxDuration
                    } else {
                        Field::MaxFrequency
                    };
                    let x = (b.x + b.width + self.editors[&(index, right)].bounds.x) / 2.0;
                    list.text(
                        bundle.resolve("@waves.to"),
                        [x, b.y + 20.0 * self.scale],
                        self.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                } else {
                    list.text(
                        bundle.resolve("@unit.minutes"),
                        [b.x + b.width + 6.0 * self.scale, b.y + 20.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
            let b = self.always(index);
            let over = !self.adding && self.pane().contains(self.pointer[0], self.pointer[1])
                && b.contains(self.pointer[0], self.pointer[1]);
            styles
                .get("defaultCheck")
                .drawable(match (entry.always, over) {
                    (true, true) => "checkboxOnOver",
                    (false, true) => "checkboxOver",
                    (true, false) => "checkboxOn",
                    (false, false) => "checkboxOff",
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
            self.title(list, bundle.resolve("@add"), styles);
            let visible: Vec<_> = weather.iter().filter(|w| !w.hidden).collect();
            let pane = self.option_pane(visible.len());
            list.color = WHITE;
            list.nine_patch("button", pane.rect(), self.scale);
            list.push_clip(pane.rect());
            for (index, weather) in visible.iter().enumerate() {
                let b = self.option(index, pane);
                styles
                    .get("flatt")
                    .drawable(self.button_state(Hit::Weather(weather.id()), b))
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
            list.pop_clip();
        }
        for (b, hit, icon, label) in [
            (self.back(), Hit::Back, "left", "@back"),
            (self.add(), Hit::Add, "add", "@add"),
        ] {
            if self.adding && hit == Hit::Add {
                continue;
            }
            styles
                .get("defaultt")
                .drawable(self.button_state(hit, b))
                .unwrap()
                .draw(list, b, self.scale, 1.0);
            list.color = WHITE;
            let text = bundle.resolve(label);
            let width = metrics.width(text, FontKind::Default, self.scale);
            let x = b.x + b.width / 2.0;
            let y = b.y + b.height / 2.0;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [x - width / 2.0 - 2.0 * self.scale, y],
            );
            list.text(
                text,
                [x + 18.0 * self.scale, y],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
