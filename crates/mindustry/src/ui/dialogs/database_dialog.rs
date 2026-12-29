// Source: core/src/mindustry/ui/dialogs/DatabaseDialog.java
//! Ordered database presentation. Block rows retain their original content references.
use super::{
    database_context::DatabaseContext, network_widgets::{ContentTooltips, DialogFrame},
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
    arc::scene::ui::tooltip::TooltipTarget,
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
};

struct Category {
    name: String,
    tags: Vec<(String, Vec<ContentValue>)>,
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
    Contents(Vec<ContentValue>),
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
    pub(super) scroll: SettingsScroll,
    pressed: Option<Hit>,
    brightness: HashMap<ContentValue, f32>,
    tooltips: ContentTooltips,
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
            scroll: SettingsScroll::default(),
            pressed: None,
            brightness: HashMap::new(),
            tooltips: ContentTooltips::default(),
            rebuild_pending: false,
        }
    }
}
impl DatabaseDialog {
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.tooltips.targets
    }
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
            tabs.sort_by_key(|value| value.key().id);
            tabs.insert(0, ContentValue::Other(context.sun()));
            self.all_tabs = Some(tabs);
            self.tab = Some(ContentValue::Other(context.sun()));
        }
    }
    pub fn show(&mut self, context: &DatabaseContext<'_>) {
        self.search.mobile = self.mobile;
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
        if let Some(planet) = context.active_planet() {
            let planet = ContentValue::Other(planet);
            if self.all_tabs.as_ref().unwrap().contains(&planet) {
                self.tab = Some(planet);
            }
        }
        self.shown = true;
        self.rebuild(context);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.search.scale = scale;
        self.rebuild_pending = true;
    }
    fn rebuild(&mut self, context: &DatabaseContext<'_>) {
        self.rebuild_pending = false;
        self.pressed = None;
        self.rows.clear();
        self.brightness.clear();
        self.tooltips = ContentTooltips::default();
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
                    .cloned()
                    .collect();
                if selected.is_empty() {
                    continue;
                }
                if context.is_game() {
                    selected.sort_by_key(|value| {
                        (context.banned_value(value), context.content_value(value).id)
                    });
                }
                if tag != "default" {
                    rows.push(Row::Tag(format!("database-tag.{tag}")));
                }
                for value in &selected {
                    self.brightness
                        .insert(value.clone(), if self.mobile { 1.0 } else { 0.75 });
                }
                rows.push(Row::Contents(selected));
            }
            if !rows.is_empty() {
                self.rows.push(Row::Category(format!(
                    "database-category.{}",
                    category.name
                )));
                self.rows.extend(rows);
            }
        }
        self.scroll.resize(self.pane(), self.content_height());
    }
    fn cols(&self) -> usize {
        ((self.frame.width - 30.0 * self.frame.scale) / (44.0 * self.frame.scale)).clamp(1.0, 22.0)
            as usize
    }
    fn pane(&self) -> Bounds {
        let height = self.frame.height - 194.0 * self.frame.scale;
        let bar = if self.content_height() > height { SettingsScroll::WIDTH } else { 0.0 };
        let width = ((self.cols() as f32 * 38.0 + 50.0 + bar) * self.frame.scale).min(self.frame.width);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            82.0 * self.frame.scale,
            width,
            height,
        )
    }
    fn viewport(&self) -> Bounds {
        let pane = self.pane();
        Bounds {
            width: SettingsScroll::content_width(pane, self.content_height(), self.frame.scale),
            ..pane
        }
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
            Row::Contents(keys) => keys.len().div_ceil(self.cols()) as f32 * 38.0 + 10.0,
        }) * self.frame.scale
    }
    fn content_height(&self) -> f32 {
        self.tabs_height()
            + self
                .rows
                .iter()
                .map(|row| self.row_height(row))
                .sum::<f32>()
            + 20.0 * self.frame.scale
    }
    fn tab_bounds(&self, pane: Bounds, index: usize, top: f32) -> Bounds {
        let count = self.all_tabs.as_ref().unwrap().len();
        let cols = count.min(10);
        Bounds::new(
            pane.x
                + (pane.width - cols as f32 * 50.0 * self.frame.scale) / 2.0
                + (index % 10) as f32 * 50.0 * self.frame.scale,
            top - (index / 10 + 1) as f32 * 50.0 * self.frame.scale,
            50.0 * self.frame.scale,
            50.0 * self.frame.scale,
        )
    }
    fn content_bounds(&self, pane: Bounds, index: usize, top: f32) -> Bounds {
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
        if self.frame.close_button().contains(x, y) {
            return Some(Hit::Close);
        }
        let pane = self.viewport();
        if !pane.contains(x, y) {
            return None;
        }
        let mut top = pane.y + pane.height + self.scroll.offset(pane, self.content_height());
        for (index, value) in self.all_tabs.as_ref().unwrap().iter().enumerate() {
            if self.tab_bounds(pane, index, top).contains(x, y) {
                return Some(Hit::Tab(value.clone()));
            }
        }
        top -= self.tabs_height();
        for row in &self.rows {
            if let Row::Contents(keys) = row {
                for (index, value) in keys.iter().enumerate() {
                    if self.content_bounds(pane, index, top).contains(x, y) {
                        return Some(Hit::Content(value.clone()));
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
    pub fn hand_cursor_at(&self, context: &DatabaseContext<'_>, pointer: [f32; 2]) -> bool {
        self.shown
            && !self.mobile
            && matches!(self.hit_at(pointer), Some(Hit::Content(value)) if context.unlocked_value(&value))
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
        let content = self.content_height();
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.scroll.drag(self.frame.pointer, [x, y], pane, content, self.frame.scale) {
                    self.pressed = None;
                }
                self.frame.pointer = [x, y];
            }
            UiInput::KeyEscape => {
                self.scroll.release();
                self.shown = false;
                self.search.set_focused(false);
            }
            UiInput::Scroll { amount } => self.scroll.wheel(amount, pane, content),
            UiInput::PointerDown => {
                self.pressed = if self.scroll.press(self.frame.pointer, pane, content, self.frame.scale) {
                    None
                } else {
                    self.hit()
                };
                if !self
                    .search_bounds()
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
                {
                    self.search.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Close) => {
                            self.shown = false;
                            self.search.set_focused(false);
                        }
                        Some(Hit::Tab(key)) => {
                            self.tab = Some(key);
                            self.rebuild(context);
                        }
                        Some(Hit::Content(value)) if context.unlocked_value(&value) => {
                            if let Some(character) = icons
                                .unicode(&context.content_value(&value).name)
                                .filter(|_| shift_left)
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
        self.frame.background(list, bundle, styles, "@database");
        self.frame.text_button(
            list,
            bundle,
            styles,
            0,
            self.frame.close_button(),
            "@back",
            Some("left"),
            true,
        );
        self.search.scale = self.frame.scale;
        self.search.message_text = Some(bundle.resolve("@players.search").to_owned());
        self.search.style =
            TextFieldStyle::from_style(styles.get("defaultField"), assets, self.frame.scale);
        self.search.set_bounds(self.search_bounds(), metrics);
        self.search.prepare(metrics);
        self.search.draw(list, metrics, 1.0);
        let s = self.frame.scale;
        let field = self.search_bounds();
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [field.x - 24.0 * s, field.y + field.height / 2.0],
        );
        let pane = self.viewport();
        let content = self.content_height();
        let mut top = pane.y + pane.height + self.scroll.offset(pane, content);
        list.push_clip(pane.rect());
        self.tooltips.targets.clear();
        for (index, value) in self.all_tabs.as_ref().unwrap().iter().enumerate() {
            let b = self.tab_bounds(pane, index, top);
            let [x, y] = self.frame.pointer;
            let over = pane.contains(x, y) && b.contains(x, y);
            let state = if matches!(&self.pressed, Some(Hit::Tab(key)) if key == value) {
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
                ContentValue::Block(_) => None,
            };
            if value == &ContentValue::Other(context.sun()) {
                list.color = WHITE;
                crate::ui::icon_draw::centered_font(
                    list,
                    icon_code("eyeSmall").unwrap(),
                    icon_font("eyeSmall"),
                    center,
                );
            } else if let Some((icon, color)) = planet_icon {
                list.color = color;
                // Icon.icons.get(p.icon, Icon.commandRally) selects the whole
                // drawable, including the font used by its generated glyph.
                let (glyph, font) = match icon_code(icon) {
                    Some(glyph) => (glyph, icon_font(icon)),
                    None => (
                        icon_code("commandRally").unwrap(),
                        icon_font("commandRally"),
                    ),
                };
                crate::ui::icon_draw::centered_font(list, glyph, font, center);
            } else {
                list.color = WHITE;
                Self::draw_unlockable_icon(list, &context.content_value(value), b);
            }
            if value == &ContentValue::Other(context.sun()) {
                self.tooltips.add(pane, index, b, bundle.resolve("@all"), false);
            } else {
                self.tooltips.add(pane, index, b, &context.content_value(value).localized_name, false);
            }
        }
        top -= self.tabs_height();
        let hovered = self.hit();
        let mut listener = self.all_tabs.as_ref().unwrap().len();
        for row in &self.rows {
            match row {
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
                Row::Contents(keys) => {
                    for (index, value) in keys.iter().enumerate() {
                        let b = self.content_bounds(pane, index, top);
                        let unlocked = context.unlocked_value(value);
                        let over =
                            matches!(&hovered, Some(Hit::Content(hovered)) if hovered == value);
                        if unlocked {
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
                        if context.is_game() {
                            if context.patched_value(value) {
                                list.color = rgba(0xffffff80);
                                crate::ui::icon_draw::centered_font(
                                    list,
                                    icon_code("fileSmall").unwrap(),
                                    icon_font("fileSmall"),
                                    [b.x + b.width - 6.0 * s, b.y + 6.0 * s],
                                );
                            }
                            if context.banned_value(value) {
                                list.color = rgba(0xff341c99);
                                crate::ui::icon_draw::centered(
                                    list,
                                    icon_code("cancel").unwrap(),
                                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                                );
                            }
                        }
                        if unlocked {
                            let c = context.content_value(value);
                            let text = if console {
                                format!("{}\n[gray]{}", c.localized_name, c.name)
                            } else {
                                c.localized_name.clone()
                            };
                            self.tooltips.add(pane, listener, b, &text, true);
                        }
                        listener += 1;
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
        self.scroll.draw(list, styles, self.pane(), content, s);
        list.reset();
    }
    fn draw_content_icon(
        list: &mut DrawList,
        context: &DatabaseContext<'_>,
        value: &ContentValue,
        b: Bounds,
    ) {
        Self::draw_unlockable_icon(list, &context.content_value(value), b);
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
