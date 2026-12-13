// Source: core/src/mindustry/logic/LStatements.java (SensorStatement, SetPropStatement)
// Source: core/src/mindustry/logic/LStatement.java (showSelectTable)
use crate::{
    arc::scene::ui::tooltip::{Tooltip, TooltipStyle, TooltipTarget},
    content::StatusEffects,
    ctype::{ContentKey, ContentType},
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    logic::LAccess,
    ui::{
        Bundle, Styles, UiInput,
        dialogs::database_context::DatabaseContext,
        element::{Bounds, WHITE, alpha},
        fonts::{icon_code, icon_font},
        icon_draw,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ContentPickerKind {
    Sensor,
    SetProp,
}

enum PickerIcon {
    Region(TextureRegion),
    Glyph(&'static str),
}

struct Entry {
    symbol: String,
    label: String,
    icon: Option<PickerIcon>,
    tooltip_text: Option<String>,
    tooltip: Option<Tooltip>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Outside,
    Tab(usize),
    Entry(usize),
    Pane,
}

pub struct ContentPicker {
    pub shown: bool,
    kind: ContentPickerKind,
    entries: [Vec<Entry>; 4],
    selected: usize,
    anchor: Bounds,
    screen: [f32; 2],
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    opacity: f32,
    animation_start: f32,
    animation_time: f32,
}

impl Default for ContentPicker {
    fn default() -> Self {
        Self {
            shown: false,
            kind: ContentPickerKind::Sensor,
            entries: std::array::from_fn(|_| Vec::new()),
            selected: 0,
            anchor: Bounds::default(),
            screen: [0.0; 2],
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0; 2],
            pressed: None,
            opacity: 0.0,
            animation_start: 0.0,
            animation_time: 0.0,
        }
    }
}

impl ContentPicker {
    pub fn show(
        &mut self,
        kind: ContentPickerKind,
        selected: usize,
        anchor: Bounds,
        context: &DatabaseContext<'_>,
        bundle: &Bundle,
        localized: bool,
        privileged: bool,
    ) {
        self.detach_tooltips();
        self.entries = std::array::from_fn(|_| Vec::new());
        self.kind = kind;
        self.selected = selected;
        self.anchor = anchor;
        self.pointer = [
            anchor.x + anchor.width / 2.0,
            anchor.y + anchor.height / 2.0,
        ];
        self.scroll = 0.0;
        self.pressed = None;

        let rules = context.logic.state.rules.borrow();
        for (tab, types) in [
            (0, &[ContentType::Item][..]),
            (1, &[ContentType::Liquid][..]),
            (
                2,
                if kind == ContentPickerKind::Sensor {
                    &[ContentType::Unit, ContentType::Block][..]
                } else {
                    &[ContentType::Status][..]
                },
            ),
        ] {
            for &content_type in types {
                for id in 0..context.registry.count(content_type) {
                    let key = ContentKey {
                        content_type,
                        id: id as crate::ContentId,
                    };
                    let content = context.content(key);
                    let unlocked = content.unlocked_now_rules(
                        context.logic.state.is_campaign(),
                        context.logic.network_client,
                        &rules.researched,
                    );
                    let visible = match (kind, content_type) {
                        (ContentPickerKind::SetProp, ContentType::Item) => !context.hidden(key),
                        (ContentPickerKind::SetProp, ContentType::Status) => {
                            unlocked
                                && context.logic.units.status_effects[id].show
                                && key.id != StatusEffects::NONE
                        }
                        _ => unlocked && !context.hidden(key),
                    };
                    if !visible {
                        continue;
                    }
                    let region = content.ui_icon.as_ref().unwrap();
                    let icon = if content_type == ContentType::Status && region.name == "error" {
                        PickerIcon::Glyph("effect")
                    } else {
                        PickerIcon::Region(region.clone())
                    };
                    self.entries[tab].push(Entry {
                        symbol: if content_type == ContentType::Status {
                            format!("@status-{}", content.name)
                        } else {
                            format!("@{}", content.name)
                        },
                        label: if content_type == ContentType::Status {
                            content.localized_name.clone()
                        } else {
                            String::new()
                        },
                        icon: Some(icon),
                        tooltip_text: None,
                        tooltip: None,
                    });
                }
            }
        }
        let properties: Vec<_> = match kind {
            ContentPickerKind::Sensor => LAccess::senseable(privileged).collect(),
            ContentPickerKind::SetProp => LAccess::SETTABLE.to_vec(),
        };
        for property in properties {
            let name = property.name();
            let label_key = format!("laccess.label.{}", name.to_lowercase());
            let label = if localized {
                bundle.get(&label_key).unwrap_or(name)
            } else {
                name
            };
            let description =
                crate::ui::logic::statement_editor::enum_type_tooltip_key("LAccess", name, bundle)
                    .map(|key| format!("[lightgray]{}", bundle.get(&key).unwrap()));
            self.entries[3].push(Entry {
                symbol: format!("@{name}"),
                label: label.to_owned(),
                icon: None,
                tooltip_text: description,
                tooltip: None,
            });
        }
        self.shown = true;
        self.opacity = 0.0;
        self.animation_start = 0.0;
        self.animation_time = 0.0;
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn visible(&self) -> bool {
        self.shown || self.opacity > 0.0
    }

    pub(super) fn covers(&self, pointer: [f32; 2]) -> bool {
        self.visible() && self.frame().contains(pointer[0], pointer[1])
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.screen = [width, height];
        self.scale = scale;
        self.clamp_scroll();
    }

    /// The parent publishes the current pencil actor bounds after a re-layout.
    pub fn set_anchor(&mut self, anchor: Bounds) {
        self.anchor = anchor;
    }

    pub fn update(&mut self, delta_ticks: f32) {
        self.animation_time = (self.animation_time + delta_ticks / 60.0).min(0.3);
        let t = self.animation_time / 0.3;
        let fade = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let target = if self.shown { 1.0 } else { 0.0 };
        self.opacity = self.animation_start + (target - self.animation_start) * fade;
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.pressed = None;
        self.animation_start = self.opacity;
        self.animation_time = 0.0;
        self.detach_tooltips();
    }

    pub fn cancel(&mut self) {
        self.hide();
    }

    fn detach_tooltips(&self) {
        for entry in self.entries.iter().flatten() {
            if let Some(tooltip) = &entry.tooltip {
                tooltip.set_attached(false);
            }
        }
    }

    fn is_grid(&self) -> bool {
        self.selected < 2 || (self.selected == 2 && self.kind == ContentPickerKind::Sensor)
    }

    fn content_height(&self) -> f32 {
        let count = self.entries[self.selected].len();
        let rows = if self.is_grid() {
            count.div_ceil(6)
        } else {
            count
        };
        (50.0 + rows as f32 * 40.0) * self.scale
    }

    fn frame(&self) -> Bounds {
        let width = (248.0 * self.scale).min(self.screen[0]);
        let height = (self.content_height() + 8.0 * self.scale).min(self.screen[1]);
        Bounds::new(
            (self.anchor.x + self.anchor.width / 2.0 - width / 2.0)
                .clamp(0.0, self.screen[0] - width),
            (self.anchor.y + self.anchor.height / 2.0 - height / 2.0)
                .clamp(0.0, self.screen[1] - height),
            width,
            height,
        )
    }

    fn pane(&self) -> Bounds {
        let frame = self.frame();
        Bounds::new(
            frame.x + 4.0 * self.scale,
            frame.y + 4.0 * self.scale,
            (frame.width - 8.0 * self.scale).max(0.0),
            (frame.height - 8.0 * self.scale).max(0.0),
        )
    }

    fn tab_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + index as f32 * 60.0 * self.scale,
            pane.y + pane.height + self.scroll - 50.0 * self.scale,
            60.0 * self.scale,
            50.0 * self.scale,
        )
    }

    fn entry_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane();
        let columns = if self.is_grid() { 6 } else { 1 };
        let width = if self.is_grid() { 40.0 } else { 240.0 } * self.scale;
        Bounds::new(
            pane.x + (index % columns) as f32 * width,
            pane.y + pane.height + self.scroll
                - (50.0 + (index / columns + 1) as f32 * 40.0) * self.scale,
            width,
            40.0 * self.scale,
        )
    }

    fn clamp_scroll(&mut self) {
        self.scroll = self
            .scroll
            .clamp(0.0, (self.content_height() - self.pane().height).max(0.0));
    }

    fn hit(&self) -> Hit {
        if !self.frame().contains(self.pointer[0], self.pointer[1]) {
            return Hit::Outside;
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            for index in 0..4 {
                if self
                    .tab_bounds(index)
                    .contains(self.pointer[0], self.pointer[1])
                {
                    return Hit::Tab(index);
                }
            }
            for index in 0..self.entries[self.selected].len() {
                if self
                    .entry_bounds(index)
                    .contains(self.pointer[0], self.pointer[1])
                {
                    return Hit::Entry(index);
                }
            }
        }
        Hit::Pane
    }

    pub fn input(&mut self, event: UiInput) -> Option<String> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                // Element.tapped on LStatement's full-screen hitter fires on touchDown.
                let hit = self.hit();
                if hit == Hit::Outside {
                    self.hide();
                } else if matches!(event, UiInput::PointerDown) {
                    self.pressed = Some(hit);
                }
            }
            UiInput::PointerUp => {
                let hit = self.hit();
                if self.pressed.take() == Some(hit) {
                    match hit {
                        Hit::Tab(index) => {
                            self.detach_tooltips();
                            self.selected = index;
                            self.clamp_scroll();
                        }
                        Hit::Entry(index) => {
                            let value = self.entries[self.selected][index].symbol.clone();
                            self.hide();
                            return Some(value);
                        }
                        Hit::Pane | Hit::Outside => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                self.scroll += amount * 40.0 * self.scale;
                self.clamp_scroll();
            }
            UiInput::KeyEscape => self.hide(),
            UiInput::TextField(crate::arc::scene::ui::text_field::TextFieldInput::NativeFocusLost) => {
                self.pressed = None;
            }
            _ => {}
        }
        None
    }

    pub fn draw(&self, list: &mut DrawList, _bundle: &Bundle, styles: &Styles) {
        if !self.visible() {
            return;
        }
        let frame = self.frame();
        list.color = alpha(WHITE, self.opacity);
        list.nine_patch("pane-solid", frame.rect(), self.scale);
        list.push_clip(self.pane().rect());
        let icons = [
            "box",
            "liquid",
            if self.kind == ContentPickerKind::Sensor {
                "units"
            } else {
                "effect"
            },
            "tree",
        ];
        for (index, icon) in icons.into_iter().enumerate() {
            let bounds = self.tab_bounds(index);
            let state = if self.pressed == Some(Hit::Tab(index)) {
                "down"
            } else if self.selected == index {
                "checked"
            } else if self.hit() == Hit::Tab(index) {
                "over"
            } else {
                "up"
            };
            styles.get("squareTogglei").drawable(state).unwrap().draw(
                list,
                bounds,
                self.scale,
                self.opacity,
            );
            list.color = alpha(WHITE, self.opacity);
            icon_draw::centered_font(
                list,
                icon_code(icon).unwrap(),
                icon_font(icon),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
            );
        }
        for (index, entry) in self.entries[self.selected].iter().enumerate() {
            let bounds = self.entry_bounds(index);
            let state = if self.pressed == Some(Hit::Entry(index)) {
                "down"
            } else if self.hit() == Hit::Entry(index) {
                "over"
            } else {
                "up"
            };
            styles
                .get(if self.is_grid() { "flati" } else { "flatt" })
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, self.opacity);
            list.color = alpha(WHITE, self.opacity);
            if let Some(icon) = &entry.icon {
                let center = if self.is_grid() {
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ]
                } else {
                    [bounds.x + 17.0 * self.scale, bounds.y + bounds.height / 2.0]
                };
                match icon {
                    PickerIcon::Region(region) => {
                        let fit = (24.0 * self.scale / region.width)
                            .min(24.0 * self.scale / region.height);
                        let width = region.width * fit;
                        let height = region.height * fit;
                        crate::ui::unlock_notification::draw_content_icon(
                            list,
                            region,
                            [
                                center[0] - width / 2.0,
                                center[1] - height / 2.0,
                                width,
                                height,
                            ],
                        );
                    }
                    PickerIcon::Glyph(name) => icon_draw::centered_font(
                        list,
                        icon_code(name).unwrap(),
                        icon_font(name),
                        center,
                    ),
                }
            }
            if !self.is_grid() {
                list.color = alpha(WHITE, self.opacity);
                list.text(
                    &entry.label,
                    if entry.icon.is_some() {
                        [bounds.x + 34.0 * self.scale, bounds.y + bounds.height / 2.0]
                    } else {
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height / 2.0,
                        ]
                    },
                    self.scale,
                    0.0,
                    if entry.icon.is_some() {
                        align::LEFT
                    } else {
                        align::CENTER
                    },
                    FontKind::Default,
                );
            }
        }
        list.pop_clip();
        list.reset();
    }

    pub fn tooltip_targets(&mut self, _bundle: &Bundle, styles: &Styles) -> Vec<TooltipTarget> {
        if !self.shown {
            return Vec::new();
        }
        let pane = self.pane();
        let bounds: Vec<_> = (0..self.entries[self.selected].len())
            .map(|index| self.entry_bounds(index))
            .collect();
        let mut targets = Vec::new();
        for (entry, bounds) in self.entries[self.selected].iter_mut().zip(bounds) {
            let Some(text) = &entry.tooltip_text else {
                continue;
            };
            let tooltip = entry.tooltip.get_or_insert_with(|| {
                Tooltip::styled(
                    text.clone(),
                    TooltipStyle {
                        background: styles.drawables["black8"].clone(),
                        font: FontKind::Outline,
                        margin: 4.0,
                    },
                )
            });
            let left = bounds.x.max(pane.x);
            let bottom = bounds.y.max(pane.y);
            let right = (bounds.x + bounds.width).min(pane.x + pane.width);
            let top = (bounds.y + bounds.height).min(pane.y + pane.height);
            let visible = right > left && top > bottom;
            tooltip.set_attached(visible);
            if visible {
                targets.push(TooltipTarget {
                    tooltip: tooltip.clone(),
                    bounds: Bounds::new(left, bottom, right - left, top - bottom),
                });
            }
        }
        targets
    }
}
