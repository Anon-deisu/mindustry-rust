// Source: core/src/mindustry/ui/dialogs/DatabaseDialog.java
//! Ordered database presentation. Block and Unit rows retain their original content references.
use super::{database_context::DatabaseContext, network_widgets::DialogFrame};
use crate::{
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, PaneRect, ScrollPane},
        text_field::{TextField, TextFieldCommand, TextFieldStyle},
    },
    ctype::{ContentValue, UnlockableContent},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code, icon_font},
        menu_builder::MenuAssetSource,
    },
};
use std::{
    collections::{HashMap, HashSet},
    io,
    time::Instant,
};

// Arc GestureDetector tracks the last ten drag deltas for a fling.
struct ListDrag {
    start: [f32; 2],
    last: Instant,
    samples: [(f32, u128); 10],
    count: usize,
}

impl ListDrag {
    fn sample(&mut self, dy: f32, now: Instant) {
        self.samples[self.count % 10] = (dy, now.duration_since(self.last).as_nanos());
        self.last = now;
        self.count += 1;
    }

    fn release(mut self, scroll: &mut ScrollPane) {
        let now = Instant::now();
        if now.duration_since(self.last).as_secs_f32() < 0.15 {
            self.sample(0.0, now);
            let count = self.count.min(10);
            let samples = &self.samples[..count];
            let nanos = samples.iter().map(|s| s.1).sum::<u128>() / count as u128;
            if nanos != 0 {
                let dy = samples.iter().map(|s| s.0).sum::<f32>() / count as f32;
                scroll.fling_gesture(0.0, dy / (nanos as f32 / 1_000_000_000.0));
            }
        }
    }
}

struct Category {
    name: String,
    tags: Vec<(String, Vec<ContentValue>)>,
}
// DatabaseDialog.rebuild creates the image, overlays and listeners together.
struct Entry {
    value: ContentValue,
    unlocked: bool,
    banned: bool,
    patched: bool,
}
#[derive(Clone, PartialEq)]
enum Hit {
    Close,
    Tab(ContentValue),
    Content(ContentValue),
}
enum Row {
    Category(String),
    Tag(String),
    Contents(Vec<Entry>),
    CategoryPadding,
}

pub struct DatabaseDialog {
    pub shown: bool,
    pub mobile: bool,
    frame: DialogFrame,
    search: TextField,
    search_text: String,
    all_tabs: Option<Vec<ContentValue>>,
    tab: Option<ContentValue>,
    sorted_contents: Vec<Category>,
    rows: Vec<Row>,
    scroll: ScrollPane,
    drag: Option<ListDrag>,
    pressed: Option<Hit>,
    brightness: HashMap<ContentValue, f32>,
    rebuild_pending: bool,
}
impl Default for DatabaseDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            frame: DialogFrame::default(),
            search: TextField::default(),
            search_text: String::new(),
            all_tabs: None,
            tab: None,
            sorted_contents: Vec::new(),
            rows: Vec::new(),
            scroll: ScrollPane {
                disable: [true, false],
                ..ScrollPane::default()
            },
            drag: None,
            pressed: None,
            brightness: HashMap::new(),
            rebuild_pending: false,
        }
    }
}
impl DatabaseDialog {
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search.cancel_native_repeat(field_id);
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown && self.search.focused()).then(|| self.search.instance_id())
    }

    fn check_tabs(&mut self, context: &DatabaseContext<'_>) {
        if self.all_tabs.is_none() {
            let mut tabs = Vec::new();
            let mut seen = HashSet::new();
            for key in context.keys() {
                for tab in &context.content(key).database_tabs {
                    if seen.insert(tab.clone()) {
                        tabs.push(tab.clone());
                    }
                }
            }
            // Content.compareTo compares only IDs, not ContentType ordinals.
            tabs.sort_by_key(|value| value.public_key().id);
            tabs.insert(0, ContentValue::Other(context.sun()));
            self.all_tabs = Some(tabs);
            self.tab = Some(ContentValue::Other(context.sun()));
        }
    }
    pub fn show(&mut self, context: &DatabaseContext<'_>) {
        self.check_tabs(context);
        self.sorted_contents.clear();
        for key in context.keys() {
            let value = context.bind(key);
            let content = context.content_value(&value);
            // These null defaults are explicitly part of DatabaseDialog.sortContents.
            let category = content
                .database_category
                .clone()
                .unwrap_or_else(|| key.content_type.to_string());
            let tag = content.database_tag.as_deref().unwrap_or("default");
            let index = match self
                .sorted_contents
                .iter()
                .position(|entry| entry.name == category)
            {
                Some(index) => index,
                None => {
                    self.sorted_contents.push(Category {
                        name: category,
                        tags: Vec::new(),
                    });
                    self.sorted_contents.len() - 1
                }
            };
            let tags = &mut self.sorted_contents[index].tags;
            let index = match tags.iter().position(|entry| entry.0 == tag) {
                Some(index) => index,
                None => {
                    tags.push((tag.to_owned(), Vec::new()));
                    tags.len() - 1
                }
            };
            tags[index].1.push(value);
        }
        if let Some(tab) = context.active_tab(self.all_tabs.as_ref().unwrap()) {
            self.tab = Some(tab);
        }
        self.shown = true;
        self.rebuild(context);
    }
    fn hide(&mut self) {
        self.shown = false;
        self.search.set_focused(false);
        self.pressed = None;
        self.drag = None;
        self.scroll.panning = false;
        self.scroll.cancel();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.search.scale = scale;
        self.rebuild_pending = true;
    }
    pub(in crate::ui) fn act(&mut self, delta: f32) {
        if self.shown {
            self.scroll.act(delta);
        }
    }
    fn rebuild(&mut self, context: &DatabaseContext<'_>) {
        self.rebuild_pending = false;
        if matches!(self.pressed, Some(Hit::Tab(_) | Hit::Content(_))) {
            self.pressed = None;
        }
        self.rows.clear();
        self.brightness.clear();
        let text = self.search_text.to_lowercase();
        let tab = self.tab.as_ref().unwrap();
        for category in &self.sorted_contents {
            let mut rows = Vec::new();
            for (tag, keys) in &category.tags {
                let mut selected: Vec<_> = keys
                    .iter()
                    .filter(|value| {
                        let content = context.content_value(value);
                        !context.hidden_value(value)
                            && !content.hide_database
                            && (tab == &ContentValue::Other(context.sun())
                                || content.all_database_tabs
                                || content.database_tabs.contains(tab))
                            && (text.is_empty()
                                || content.localized_name.to_lowercase().contains(&text))
                    })
                    .map(|value| Entry {
                        value: value.clone(),
                        unlocked: context.unlocked_value(value),
                        banned: context.is_game() && context.banned_value(value),
                        patched: context.patched_value(value),
                    })
                    .collect();
                if selected.is_empty() {
                    continue;
                }
                if context.is_game() {
                    selected.sort_by_key(|entry| {
                        (entry.banned, context.content_value(&entry.value).id())
                    });
                }
                if tag != "default" {
                    rows.push(Row::Tag(format!("database-tag.{tag}")));
                }
                for entry in selected.iter().filter(|entry| entry.unlocked) {
                    self.brightness
                        .insert(entry.value.clone(), if self.mobile { 1.0 } else { 0.75 });
                }
                rows.push(Row::Contents(selected));
            }
            if !rows.is_empty() {
                self.rows.push(Row::Category(format!(
                    "database-category.{}",
                    category.name
                )));
                self.rows.extend(rows);
                self.rows.push(Row::CategoryPadding);
            }
        }
        self.layout_scroll();
    }
    fn layout_scroll(&mut self) {
        // Rebuild changes the table inside the existing vertical pane.
        let tabs = self.all_tabs.as_ref().unwrap().len().min(10) as f32 * 50.0;
        let grid = ((self.cols() as f32 * 38.0).max(tabs) + 50.0) * self.frame.scale;
        let content_height = self.content_height();
        let height = self.frame.height - 194.0 * self.frame.scale;
        let mut width = grid;
        if content_height > height {
            let style = &self.scroll.style;
            width += style.v_scroll.map_or(0.0, |d| d.min_width)
                .max(style.v_knob.map_or(0.0, |d| d.min_width));
        }
        self.scroll.layout(width.min(self.frame.width), height, [grid, content_height]);
    }
    fn cols(&self) -> usize {
        ((self.frame.width - 30.0 * self.frame.scale) / (44.0 * self.frame.scale)).clamp(1.0, 22.0)
            as usize
    }
    fn pane(&self) -> Bounds {
        let width = self.scroll.area[0] + self.scroll.scroll_bar_width();
        Bounds::new(
            (self.frame.width - width) / 2.0,
            82.0 * self.frame.scale,
            width,
            self.scroll.area[1],
        )
    }
    fn pane_bounds(&self, rect: PaneRect) -> Bounds {
        let pane = self.pane();
        Bounds::new(pane.x + rect.x, pane.y + rect.y, rect.width, rect.height)
    }
    fn search_bounds(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + 40.0 * self.frame.scale,
            self.frame.height - 104.0 * self.frame.scale,
            pane.width - 40.0 * self.frame.scale,
            40.0 * self.frame.scale,
        )
    }
    fn tabs_height(&self) -> f32 {
        self.all_tabs.as_ref().unwrap().len().div_ceil(10) as f32 * 50.0 * self.frame.scale
    }
    fn row_height(&self, row: &Row) -> f32 {
        (match row {
            Row::Category(_) => 43.0,
            Row::Tag(_) => 34.0,
            Row::Contents(keys) => keys.len().div_ceil(self.cols()) as f32 * 38.0,
            Row::CategoryPadding => 10.0,
        }) * self.frame.scale
    }
    fn content_height(&self) -> f32 {
        let rows = if self.rows.is_empty() {
            50.0 * self.frame.scale // @none.found
        } else {
            self.rows.iter().map(|row| self.row_height(row)).sum::<f32>()
        };
        self.tabs_height() + rows + 20.0 * self.frame.scale
    }
    fn content_top(&self) -> f32 {
        self.pane().y + self.scroll.widget_position()[1] + self.scroll.widget_size[1]
    }
    fn tab_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane_bounds(self.scroll.widget_area);
        let count = self.all_tabs.as_ref().unwrap().len();
        let cols = count.min(10);
        Bounds::new(
            pane.x
                + (pane.width - (cols as f32 * 50.0 + 10.0) * self.frame.scale) / 2.0
                + (index % 10) as f32 * 50.0 * self.frame.scale,
            self.content_top() - (index / 10 + 1) as f32 * 50.0 * self.frame.scale,
            50.0 * self.frame.scale,
            50.0 * self.frame.scale,
        )
    }
    fn content_bounds(&self, index: usize, top: f32) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x
                + 20.0 * self.frame.scale
                + (index % self.cols()) as f32 * 38.0 * self.frame.scale
                + 3.0 * self.frame.scale,
            top - (index / self.cols() + 1) as f32 * 38.0 * self.frame.scale
                + 3.0 * self.frame.scale,
            32.0 * self.frame.scale,
            32.0 * self.frame.scale,
        )
    }
    fn hit(&self) -> Option<Hit> {
        self.hit_at(self.frame.pointer)
    }
    fn hit_at(&self, [x, y]: [f32; 2]) -> Option<Hit> {
        if self.frame.footer(0, 1).contains(x, y) {
            return Some(Hit::Close);
        }
        if !self.pane_bounds(self.scroll.widget_area).contains(x, y) {
            return None;
        }
        for (index, value) in self.all_tabs.as_ref().unwrap().iter().enumerate() {
            if self.tab_bounds(index).contains(x, y) {
                return Some(Hit::Tab(value.clone()));
            }
        }
        let mut top = self.content_top() - self.tabs_height();
        for row in &self.rows {
            if let Row::Contents(entries) = row {
                for (index, entry) in entries.iter().enumerate() {
                    if entry.unlocked && self.content_bounds(index, top).contains(x, y) {
                        return Some(Hit::Content(entry.value.clone()));
                    }
                }
            }
            top -= self.row_height(row);
        }
        None
    }
    pub fn hand_cursor(&self, context: &DatabaseContext<'_>) -> bool {
        self.hand_cursor_at(context, self.frame.pointer)
    }
    pub fn resume_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }
    pub fn hand_cursor_at(&self, _context: &DatabaseContext<'_>, pointer: [f32; 2]) -> bool {
        self.shown && !self.mobile && self.hit_at(pointer).is_some()
    }
    pub fn input(
        &mut self,
        event: UiInput,
        context: &DatabaseContext<'_>,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        shift_left: bool,
    ) -> io::Result<Vec<UiAction>> {
        if self.rebuild_pending {
            self.rebuild(context);
        }
        self.search.set_bounds(self.search_bounds(), metrics);
        if let UiInput::PointerDown = &event {
            // Returning from the detail dialog may move the pointer without a move event here.
            let [x, y] = self.frame.pointer;
            self.search.input(&UiInput::PointerMoved { x, y }, metrics);
        }
        let response = self.search.input(&event, metrics);
        let mut actions: Vec<_> = response
            .commands
            .into_iter()
            .filter_map(|command| match command {
                TextFieldCommand::Typed(_) => None,
                TextFieldCommand::TraverseFocus { .. } => Some(UiAction::TextFieldCommand(
                    TextFieldCommand::OnscreenKeyboard(false),
                )),
                command => Some(UiAction::TextFieldCommand(command)),
            })
            .collect();
        if response.changed {
            self.search_text = self
                .search
                .text()
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
            self.rebuild(context);
        }
        let pane = self.pane();
        let [px, py] = self.frame.pointer;
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.scroll.pointer_dragged(x - pane.x, y - pane.y, 0) {
                    return Ok(actions);
                }
                if let Some(drag) = &mut self.drag {
                    drag.sample(y - py, Instant::now());
                    let half = self.scroll.half_tap_square_size;
                    if self.scroll.panning || (x - drag.start[0]).abs() >= half
                        || (y - drag.start[1]).abs() >= half
                    {
                        self.scroll.panning = true;
                        if self.scroll.pan(x - px, y - py) {
                            self.pressed = None;
                        }
                    }
                }
            }
            UiInput::KeyEscape | UiInput::KeyBindingEvent(crate::input::Key::Back) => self.hide(),
            UiInput::Scroll { amount } => {
                self.scroll.wheel(0.0, amount);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if pane.contains(px, py) && self.scroll.scroll[1] {
                    if self.scroll.pointer_down(px - pane.x, py - pane.y, 0, true) {
                        self.pressed = None;
                    } else {
                        self.scroll.gesture_touch_down();
                        self.drag = Some(ListDrag {
                            start: [px, py],
                            last: Instant::now(),
                            samples: [(0.0, 0); 10],
                            count: 0,
                        });
                    }
                }
                if !self.search_bounds().contains(px, py) {
                    self.search.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                self.scroll.pointer_up(0);
                if let Some(drag) = self.drag.take() {
                    if self.scroll.panning {
                        self.scroll.panning = false;
                        drag.release(&mut self.scroll);
                    }
                }
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Close) => self.hide(),
                        Some(Hit::Tab(key)) => {
                            self.tab = Some(key);
                            self.rebuild(context);
                        }
                        Some(Hit::Content(value)) => {
                            if let Some(character) = icons
                                .unicode(&context.content_value(&value).name)
                                .filter(|&character| shift_left && character != '\0')
                            {
                                actions.push(UiAction::CopyToClipboard(character.to_string()));
                            } else {
                                actions.push(UiAction::ShowContentInfo(value));
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(actions)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        context: &DatabaseContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        console: bool,
        delta_ticks: f32,
    ) {
        if self.rebuild_pending {
            self.rebuild(context);
        }
        let s = self.frame.scale;
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * s,
                min_height: region.height * s,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        self.layout_scroll();
        self.scroll.prepare_draw();
        self.frame.background(list, bundle, styles, "@database");
        let hovered = self.hit();
        self.frame.pressed = (self.pressed == Some(Hit::Close) && hovered == self.pressed)
            .then_some(0);
        let back = self.frame.footer(0, 1);
        let state = if self.frame.pressed.is_some() {
            "down"
        } else if hovered == Some(Hit::Close) {
            "over"
        } else {
            "up"
        };
        styles.get("defaultt").drawable(state).unwrap().draw(list, back, s, 1.0);
        let label = bundle.resolve("@back");
        let left = icon_code("left").unwrap();
        let icon_width = assets.glyph_min_size(left, FontKind::Icon);
        let label_width = metrics.width(label, FontKind::Default, s);
        let x = back.x + (back.width - icon_width - 8.0 * s - label_width) / 2.0;
        let y = back.y + back.height / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, left, [x + icon_width / 2.0, y]);
        list.text(label, [x + icon_width + 8.0 * s, y], s, 0.0, align::LEFT, FontKind::Default);
        self.search.scale = self.frame.scale;
        self.search.message_text = Some(bundle.resolve("@players.search").to_owned());
        self.search.style =
            TextFieldStyle::from_style(styles.get("defaultField"), assets, self.frame.scale);
        self.search.set_bounds(self.search_bounds(), metrics);
        self.search.prepare(metrics);
        self.search.draw(list, metrics, 1.0);
        let field = self.search_bounds();
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [field.x - 24.0 * s, field.y + field.height / 2.0],
        );
        let pane = self.pane_bounds(self.scroll.widget_area);
        list.push_clip(pane.rect());
        let mut tooltip = None;
        for (index, value) in self.all_tabs.as_ref().unwrap().iter().enumerate() {
            let b = self.tab_bounds(index);
            let over = matches!(&hovered, Some(Hit::Tab(tab)) if tab == value);
            let state = if over && self.pressed == hovered {
                "down"
            } else if self.tab.as_ref() == Some(value) {
                "checked"
            } else if over {
                "over"
            } else {
                "up"
            };
            if let Some(background) = styles.get("clearNoneTogglei").drawable(state) {
                background.draw(list, b, s, 1.0);
            }
            let center = [b.x + b.width / 2.0, b.y + b.height / 2.0];
            let planet_icon = match value {
                ContentValue::Other(key) => context.planet_icon(*key),
                ContentValue::Item(_) | ContentValue::Liquid(_) | ContentValue::Status(_) | ContentValue::Block(_) | ContentValue::Unit(_) | ContentValue::Weather(_) | ContentValue::TeamEntry(_) => None,
            };
            if let Some((icon, color)) = planet_icon {
                list.color = color;
                let icon = if value == &ContentValue::Other(context.sun()) {
                    "eyeSmall"
                } else {
                    icon
                };
                // Icon.icons.get(p.icon, Icon.commandRally) selects the whole
                // drawable, including the font used by its generated glyph.
                let (glyph, font) = match icon_code(icon) {
                    Some(glyph) => (glyph, icon_font(icon)),
                    None => (icon_code("commandRally").unwrap(), icon_font("commandRally")),
                };
                crate::ui::icon_draw::centered_font(list, glyph, font, center);
            } else {
                list.color = WHITE;
                let icon = Bounds::new(center[0] - 16.0 * s, center[1] - 16.0 * s, 32.0 * s, 32.0 * s);
                Self::draw_unlockable_icon(list, context.content_value(value), icon);
            }
            if over {
                tooltip = Some(if value == &ContentValue::Other(context.sun()) {
                    bundle.resolve("@all").to_owned()
                } else {
                    context.content_value(value).localized_name.clone()
                });
            }
        }
        let mut top = self.content_top() - self.tabs_height();
        for row in &self.rows {
            match row {
                Row::CategoryPadding => {}
                Row::Category(key) => {
                    list.color = Pal::ACCENT;
                    list.text(
                        bundle.resolve(&format!("@{key}")),
                        [pane.x + 20.0 * s, top - 15.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.rect(
                        pane.x + 20.0 * s,
                        top - 35.0 * s,
                        pane.width - 50.0 * s,
                        3.0 * s,
                    );
                }
                Row::Tag(key) => {
                    list.color = Pal::GRAY;
                    let localized_key = format!("@{key}");
                    let text = bundle.resolve(&localized_key);
                    let width = metrics.width(text, FontKind::Default, s);
                    list.text(
                        text,
                        [pane.x + 28.0 * s, top - 17.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.rect(
                        pane.x + 38.0 * s + width,
                        top - 18.0 * s,
                        pane.width - 76.0 * s - width,
                        3.0 * s,
                    );
                }
                Row::Contents(entries) => {
                    for (index, entry) in entries.iter().enumerate() {
                        let value = &entry.value;
                        let b = self.content_bounds(index, top);
                        let over = matches!(&hovered, Some(Hit::Content(hovered)) if hovered == value);
                        if entry.unlocked {
                            let brightness = self.brightness.get_mut(value).unwrap();
                            if !self.mobile {
                                *brightness += ((if over { 1.0 } else { 0.75 }) - *brightness)
                                    * (0.4 * delta_ticks).clamp(0.0, 1.0);
                            }
                            list.color = crate::arc::graphics::Color::new(
                                *brightness,
                                *brightness,
                                *brightness,
                                1.0,
                            );
                            Self::draw_content_icon(list, context, value, b);
                        } else {
                            list.color = Pal::GRAY;
                            crate::ui::icon_draw::centered(
                                list,
                                icon_code("lock").unwrap(),
                                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                            );
                        }
                        if entry.patched {
                            list.color = rgba(0xffffff80);
                            crate::ui::icon_draw::centered_font(
                                list,
                                icon_code("fileSmall").unwrap(),
                                icon_font("fileSmall"),
                                [b.x + b.width - 6.0 * s, b.y + 6.0 * s],
                            );
                        }
                        if entry.banned {
                            list.color = rgba(0xff341c99);
                            crate::ui::icon_draw::centered(
                                list,
                                icon_code("cancel").unwrap(),
                                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                            );
                        }
                        if over {
                            let c = context.content_value(value);
                            tooltip = Some(if console {
                                format!("{}\n[gray]{}", c.localized_name, c.name)
                            } else {
                                c.localized_name.clone()
                            });
                        }
                    }
                }
            }
            top -= self.row_height(row);
        }
        if self.rows.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@none.found"),
                [pane.x + pane.width / 2.0, top - 25.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if self.scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, self.pane_bounds(rect), s, self.scroll.draw_alpha(),
                );
            }
        }
        if let Some(text) = tooltip {
            let width = metrics.width(&text, FontKind::Default, s) + 20.0 * s;
            let height = metrics.wrapped_height(&text, FontKind::Default, s, width) + 12.0 * s;
            let x = (self.frame.pointer[0] + 12.0 * s).min(self.frame.width - width);
            let y = (self.frame.pointer[1] + 20.0 * s).min(self.frame.height - height);
            let b = Bounds::new(x, y, width, height);
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, b, s, 1.0);
            list.color = WHITE;
            list.text(
                text,
                [x + 10.0 * s, y + height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.reset();
    }
    fn draw_content_icon(
        list: &mut DrawList,
        context: &DatabaseContext<'_>,
        value: &ContentValue,
        b: Bounds,
    ) {
        Self::draw_unlockable_icon(list, context.content_value(value), b);
    }

    fn draw_unlockable_icon(list: &mut DrawList, content: &UnlockableContent, b: Bounds) {
        let icon = content.ui_icon.as_ref().unwrap();
        let fit = (b.width / icon.width).min(b.height / icon.height);
        list.sprite(
            &icon.name,
            b.x + b.width / 2.0,
            b.y + b.height / 2.0,
            icon.width * fit,
            icon.height * fit,
            0.0,
        );
    }
}
