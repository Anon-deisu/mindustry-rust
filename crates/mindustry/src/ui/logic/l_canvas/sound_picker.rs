// Source: core/src/mindustry/logic/LStatements.java (PlaySoundStatement)
use super::{LCanvas, StatementId};
use crate::{
    audio::SoundId,
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
        fonts::icon_code,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SoundAction {
    Open(StatementId),
    Preview(SoundId),
    Stop(SoundId),
}

pub struct SoundChoice {
    category: String,
    name: String,
    sound: SoundId,
}

impl SoundChoice {
    pub fn new(entry_name: &str, sound: SoundId) -> Self {
        let path = entry_name.replace('\\', "/");
        let mut parts = path.rsplit('/');
        let file = parts.next().unwrap();
        let name = file.rsplit_once('.').map_or(file, |(name, _)| name).into();
        Self {
            category: parts.next().unwrap_or("data patch").into(),
            name,
            sound,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    Tab(usize),
    Preview(usize),
    Select(usize),
    Outside,
}

pub(super) struct SoundPicker {
    statement: StatementId,
    choices: Vec<SoundChoice>,
    categories: Vec<String>,
    selected: usize,
    current: String,
    visible: Vec<usize>,
    last_preview: Option<SoundId>,
    playing: bool,
    scroll: f32,
    pressed: Option<Target>,
}

impl LCanvas {
    pub fn show_sounds(&mut self, id: StatementId, mut choices: Vec<SoundChoice>) {
        if choices.is_empty() {
            return;
        }
        choices.sort_by(|a, b| {
            a.category
                .cmp(&b.category)
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut categories: Vec<_> = choices
            .iter()
            .map(|choice| choice.category.clone())
            .collect();
        categories.dedup();
        categories.insert(0, "all".into());
        let value = &self.statement(id).statement.fields[1];
        let current = value.strip_prefix("@sfx-").unwrap_or(value).to_owned();
        let selected = choices
            .iter()
            .find(|choice| choice.name == current)
            .and_then(|choice| {
                categories
                    .iter()
                    .position(|category| category == &choice.category)
            })
            .unwrap_or(0);
        let mut picker = SoundPicker {
            statement: id,
            choices,
            categories,
            current,
            selected,
            visible: Vec::new(),
            last_preview: None,
            playing: false,
            scroll: 0.0,
            pressed: None,
        };
        picker.select_category(selected);
        self.sounds = Some(picker);
    }

    pub fn update_sound_preview(&mut self, is_playing: impl FnOnce(SoundId) -> bool) {
        if let Some(picker) = &mut self.sounds {
            picker.playing = picker.last_preview.is_some_and(is_playing);
        }
    }

    pub fn preview_sound(&mut self, play: impl FnOnce(Option<SoundId>) -> SoundId) {
        let picker = self.sounds.as_mut().unwrap();
        picker.last_preview = Some(play(picker.last_preview));
    }

    pub(super) fn sound_input(&mut self, event: UiInput) -> Option<SoundAction> {
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
            return None;
        }
        let picker = self.sounds.as_ref().unwrap();
        let pane = picker.pane(self);
        let hit = picker.hit(pane, self.pointer, self.scale);
        let picker = self.sounds.as_mut().unwrap();
        let action = match event {
            UiInput::PointerDown => {
                picker.pressed = hit;
                return None;
            }
            UiInput::PointerUp if picker.pressed.take() == hit => hit?,
            UiInput::KeyEscape => Target::Outside,
            UiInput::Scroll { amount } => {
                let height = picker.content_height(self.scale);
                picker.scroll = (picker.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (height - pane.height).max(0.0));
                return None;
            }
            _ => return None,
        };
        match action {
            Target::Tab(index) => {
                picker.select_category(index);
                return None;
            }
            Target::Preview(index) => {
                return Some(SoundAction::Preview(picker.choices[index].sound));
            }
            Target::Select(index) => {
                let value = format!("@sfx-{}", picker.choices[index].name);
                let id = picker.statement;
                self.choose(id, 1, &value);
            }
            Target::Outside => {}
        }
        self.sounds
            .take()
            .unwrap()
            .last_preview
            .map(SoundAction::Stop)
    }
}

impl SoundPicker {
    fn select_category(&mut self, index: usize) {
        self.selected = index;
        self.visible = self
            .choices
            .iter()
            .enumerate()
            .filter(|(_, choice)| index == 0 || choice.category == self.categories[index])
            .map(|(index, _)| index)
            .collect();
        self.scroll = 0.0;
    }

    fn content_height(&self, scale: f32) -> f32 {
        let tabs = self.categories.len() as f32 * 34.0;
        let rows = self.visible.len() as f32 * 45.0;
        (8.0 + tabs.max(rows)) * scale
    }

    fn pane(&self, canvas: &LCanvas) -> Bounds {
        let [x, y] = canvas.field_center(self.statement, 1);
        let [width, height] = canvas.screen;
        let s = canvas.scale;
        let list = (width * 0.9).min(450.0 * s);
        let w = (168.0 * s + list).min(width);
        let h = self.content_height(s).min(height);
        Bounds::new(
            (x - w / 2.0).clamp(0.0, width - w),
            (y - h / 2.0).clamp(0.0, height - h),
            w,
            h,
        )
    }

    fn tab_bounds(&self, pane: Bounds, index: usize, scale: f32) -> Bounds {
        Bounds::new(
            pane.x + 4.0 * scale,
            pane.y + pane.height + self.scroll - (38.0 + index as f32 * 34.0) * scale,
            160.0 * scale,
            34.0 * scale,
        )
    }

    fn row_bounds(&self, pane: Bounds, index: usize, scale: f32) -> (Bounds, Bounds) {
        let y = pane.y + pane.height + self.scroll - (46.0 + index as f32 * 45.0) * scale;
        let play = Bounds::new(pane.x + 166.0 * scale, y, 40.0 * scale, 40.0 * scale);
        let label = Bounds::new(
            pane.x + 212.0 * scale,
            y,
            pane.width - 222.0 * scale,
            40.0 * scale,
        );
        (play, label)
    }

    fn hit(&self, pane: Bounds, [x, y]: [f32; 2], scale: f32) -> Option<Target> {
        if !pane.contains(x, y) {
            return Some(Target::Outside);
        }
        for index in 0..self.categories.len() {
            if self.tab_bounds(pane, index, scale).contains(x, y) {
                return Some(Target::Tab(index));
            }
        }
        for (row, &index) in self.visible.iter().enumerate() {
            let (play, label) = self.row_bounds(pane, row, scale);
            if play.contains(x, y) {
                return Some(Target::Preview(index));
            }
            if label.contains(x, y) {
                return Some(Target::Select(index));
            }
        }
        None
    }

    pub(super) fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        canvas: &LCanvas,
    ) {
        let s = canvas.scale;
        let pane = self.pane(canvas);
        let hover = self.hit(pane, canvas.pointer, s);
        let state = |target, checked| {
            if self.pressed == Some(target) {
                "down"
            } else if checked {
                "checked"
            } else if hover == Some(target) {
                "over"
            } else {
                "up"
            }
        };
        let category = |name: &str| -> String {
            if canvas.localized {
                bundle
                    .get(&format!("name.token.{name}"))
                    .unwrap_or(name)
                    .into()
            } else {
                name.into()
            }
        };
        let button = styles.get("logicTogglet");
        list.color = WHITE;
        list.nine_patch("pane-solid", pane.rect(), s);
        list.push_clip(pane.rect());
        for (index, name) in self.categories.iter().enumerate() {
            let b = self.tab_bounds(pane, index, s);
            button
                .drawable(state(Target::Tab(index), index == self.selected))
                .unwrap()
                .draw(list, b, s, 1.0);
            list.color = WHITE;
            list.text(
                category(name),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Outline,
            );
        }
        for (row, &index) in self.visible.iter().enumerate() {
            let choice = &self.choices[index];
            let (play, label) = self.row_bounds(pane, row, s);
            styles
                .get("cleari")
                .drawable(state(Target::Preview(index), false))
                .unwrap()
                .draw(list, play, s, 1.0);
            let icon = if self.playing && self.last_preview == Some(choice.sound) {
                "pause"
            } else {
                "play"
            };
            list.color = WHITE;
            list.glyph_region_fit(
                icon_code(icon).unwrap(),
                FontKind::Icon,
                [play.x + 6.0 * s, play.y + 6.0 * s, 28.0 * s, 28.0 * s],
            );
            button
                .drawable(state(Target::Select(index), self.current == choice.name))
                .unwrap()
                .draw(list, label, s, 1.0);
            let text = if self.selected == 0 {
                format!("{}/{}", category(&choice.category), choice.name)
            } else {
                choice.name.clone()
            };
            list.color = WHITE;
            list.push_clip(label.rect());
            list.text(
                text,
                [label.x + 10.0 * s, label.y + label.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            list.pop_clip();
        }
        list.pop_clip();
    }
}
