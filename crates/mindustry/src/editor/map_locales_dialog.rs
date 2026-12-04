// Source: core/src/mindustry/editor/MapLocalesDialog.java
use super::map_locales_model::{MapLocalesModel, PropertyStatus};
use crate::{
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::MapLocales,
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
};
use std::{collections::HashMap, io, rc::Rc};

pub enum MapLocalesCommand {
    Copy(String),
    Paste,
    Info(String),
    Text(TextFieldCommand),
}
#[derive(Clone, PartialEq)]
enum Page {
    Main,
    AddLocale,
    Filter,
    Edit,
    Locale(String),
    Property(String, String),
    View(String),
    Icons(String, String),
    ConfirmDelete(String),
    ConfirmClose,
}
#[derive(Clone, PartialEq)]
enum Hit {
    Back,
    Apply,
    Edit,
    Help,
    Collapse,
    Filter,
    Clear,
    ApplyAll,
    Add,
    Locale(String),
    LocaleEdit(String),
    DeleteLocale(String),
    AddLocale,
    ChooseLocale(String),
    Toggle(usize),
    Remove(String),
    More(String),
    Expand(String),
    Copy,
    Paste,
    Revert,
    Other,
    View,
    Icon,
    RevertProperty,
    Missing(String, String),
    PickIcon(String),
    Confirm,
    Cancel,
}
struct Card {
    key: String,
    locale: String,
    name: TextField,
    value: TextArea,
    expanded: bool,
    duplicate: bool,
}
#[derive(Clone, PartialEq)]
enum Field {
    Search,
    NewName,
    NewValue,
    Name(usize),
    Value(usize),
}
pub struct MapLocalesDialog {
    pub shown: bool,
    pub model: MapLocalesModel,
    frame: DialogFrame,
    page: Page,
    filter_return: Page,
    locale_names: Vec<(String, String)>,
    configured_locale: String,
    cards: Vec<Card>,
    search: TextField,
    new_name: TextField,
    new_value: TextArea,
    icons: Vec<(String, String)>,
    icon_search: String,
    icon_regions: HashMap<String, crate::graphics::draw::TextureRegion>,
    focused: Option<Field>,
    pressed: Option<Hit>,
    scroll: f32,
    lang_scroll: f32,
    rebuild: bool,
    init_fields: bool,
    initialized_selection: bool,
    pub clipboard_available: bool,
    commit_pending: bool,
    commit_apply: bool,
    bound: bool,
    displaced: Option<MapLocales>,
}
impl Default for MapLocalesDialog {
    fn default() -> Self {
        Self {
            shown: false,
            model: MapLocalesModel::new("en".into()),
            frame: DialogFrame::default(),
            page: Page::Main,
            filter_return: Page::Main,
            locale_names: Vec::new(),
            configured_locale: "en".into(),
            cards: Vec::new(),
            search: TextField::default(),
            new_name: TextField::default(),
            new_value: TextArea::default(),
            icons: Vec::new(),
            icon_search: String::new(),
            icon_regions: HashMap::new(),
            focused: None,
            pressed: None,
            scroll: 0.,
            lang_scroll: 0.,
            rebuild: true,
            init_fields: true,
            initialized_selection: false,
            clipboard_available: false,
            commit_pending: false,
            commit_apply: false,
            bound: false,
            displaced: None,
        }
    }
}
impl MapLocalesDialog {
    pub fn active(&self) -> bool {
        self.shown || self.page == Page::ConfirmClose
    }
    fn clip_for_hit(&self, hit: &Hit) -> Option<Bounds> {
        let s = self.frame.scale;
        match hit {
            Hit::Remove(_)
            | Hit::More(_)
            | Hit::Expand(_)
            | Hit::Missing(..)
            | Hit::PickIcon(_) => Some(self.pane()),
            Hit::Locale(_) | Hit::LocaleEdit(_) | Hit::DeleteLocale(_) => Some(Bounds::new(
                0.,
                140. * s,
                300. * s,
                self.frame.height - 210. * s,
            )),
            Hit::ChooseLocale(_) => Some(self.pane()),
            _ => None,
        }
    }
    fn hit_at_pointer(&self) -> Option<Hit> {
        self.buttons()
            .into_iter()
            .find(|(h, r, _, e)| {
                *e && r.contains(self.frame.pointer[0], self.frame.pointer[1])
                    && self.clip_for_hit(h).is_none_or(|clip| {
                        clip.contains(self.frame.pointer[0], self.frame.pointer[1])
                    })
            })
            .map(|(h, _, _, _)| h)
    }
    pub fn resize(&mut self, w: f32, h: f32, s: f32) {
        self.frame.resize(w, h, s);
        self.rebuild = true;
    }
    pub fn show(&mut self, locales: MapLocales, selected: String, names: Vec<(String, String)>) {
        if !self.initialized_selection {
            self.model.selected_locale = selected.clone();
            self.initialized_selection = true;
        }
        self.configured_locale = selected;
        self.model.show(locales);
        self.locale_names = names;
        self.shown = true;
        self.page = Page::Main;
        self.bound = false;
        self.commit_pending = false;
        self.displaced = None;
        self.rebuild = true;
        self.init_fields = true;
        self.scroll = 0.;
        self.focused = None;
    }
    pub fn set_configured_locale(&mut self, locale: String) {
        self.configured_locale = locale;
    }
    pub fn set_icon_regions(
        &mut self,
        regions: HashMap<String, crate::graphics::draw::TextureRegion>,
    ) {
        self.icon_regions = regions;
    }
    pub fn set_icons(&mut self, icons: Vec<(String, String)>) {
        self.icons = icons;
    }
    // The dialog and GameState alias the applied Java MapLocales. Move its unique
    // Rust owner into the editing scope and return it without copying its contents.
    pub fn with_applied_state<R>(
        &mut self,
        state: &mut MapLocales,
        f: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let was = self.bound;
        if was {
            std::mem::swap(&mut self.model.locales, state);
        }
        let result = f(self);
        if was {
            if self.bound {
                std::mem::swap(&mut self.model.locales, state);
            } else {
                *state = self.displaced.take().unwrap();
            }
        }
        result
    }
    fn detach_applied(&mut self) {
        if self.bound {
            self.displaced = Some(std::mem::take(&mut self.model.locales));
            self.bound = false;
        }
    }
    pub fn commit_to(
        &mut self,
        tags: &mut HashMap<String, String>,
        state: &mut MapLocales,
    ) -> io::Result<bool> {
        if !self.commit_pending {
            return Ok(false);
        }
        self.commit_pending = false;
        let data = if self.bound {
            &*state
        } else {
            &self.model.locales
        };
        tags.insert("locales".into(), serde_json::to_string(data)?);
        if self.commit_apply {
            self.model.last_saved = data.copy();
            self.model.saved = true;
        }
        if !self.bound {
            *state = std::mem::take(&mut self.model.locales);
            self.bound = true;
        }
        Ok(true)
    }
    pub fn receive_clipboard(&mut self, text: String) -> io::Result<()> {
        match self.page.clone() {
            Page::Edit => {
                self.detach_applied();
                self.model.import_bundles(&text);
            }
            Page::Locale(locale) => self.model.import_locale(&locale, &text),
            _ => unreachable!(),
        }
        self.page = Page::Main;
        self.rebuild = true;
        Ok(())
    }
    fn field(&self, f: &Field) -> &TextField {
        match f {
            Field::Search => &self.search,
            Field::NewName => &self.new_name,
            Field::NewValue => &self.new_value,
            Field::Name(i) => &self.cards[*i].name,
            Field::Value(i) => &self.cards[*i].value,
        }
    }
    fn field_mut(&mut self, f: &Field) -> &mut TextField {
        match f {
            Field::Search => &mut self.search,
            Field::NewName => &mut self.new_name,
            Field::NewValue => &mut self.new_value,
            Field::Name(i) => &mut self.cards[*i].name,
            Field::Value(i) => &mut self.cards[*i].value,
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown {
            return None;
        }
        self.focused
            .as_ref()
            .filter(|f| self.field(f).focused())
            .map(|f| self.field(f).instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.search.cancel_native_repeat(id);
        self.new_name.cancel_native_repeat(id);
        self.new_value.cancel_native_repeat(id);
        for c in &mut self.cards {
            c.name.cancel_native_repeat(id);
            c.value.cancel_native_repeat(id);
        }
    }
    fn focus(&mut self, next: Option<Field>) {
        if let Some(old) = self.focused.take() {
            self.field_mut(&old).set_focused(false)
        }
        if let Some(f) = &next {
            self.field_mut(f).set_focused(true)
        }
        self.focused = next;
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        match self.page {
            Page::Main => Bounds::new(
                310. * s,
                90. * s,
                self.frame.width - 730. * s,
                self.frame.height - 235. * s,
            ),
            _ => Bounds::new(
                35. * s,
                90. * s,
                self.frame.width - 70. * s,
                self.frame.height - 200. * s,
            ),
        }
    }
    fn search_bounds(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            if self.page == Page::Main {
                400. * s
            } else {
                self.frame.width / 2. - 125. * s
            },
            self.frame.height - 110. * s,
            250. * s,
            40. * s,
        )
    }
    fn cols(&self) -> usize {
        let width = self.frame.width / self.frame.scale;
        match self.page {
            Page::Main => (((width - 410.) / 400.) as i32 - 1).max(1) as usize,
            _ => ((width - 100.) / 400.) as usize,
        }
        .max(1)
    }
    fn card_bounds(&self, i: usize) -> Bounds {
        let p = self.pane();
        let cols = self.cols();
        let s = self.frame.scale;
        let height = |index: usize| {
            if matches!(self.page, Page::Main) && !self.cards[index].expanded {
                55.
            } else {
                205.
            }
        };
        let above: f32 = (i % cols..i)
            .step_by(cols)
            .map(|index| height(index) + 10.)
            .sum();
        let h = height(i);
        Bounds::new(
            p.x + (i % cols) as f32 * 410. * s,
            p.y + p.height + self.scroll - (above + h + 10.) * s,
            400. * s,
            h * s,
        )
    }

    fn rebuild_cards(&mut self, metrics: &impl TextMetrics) {
        if !matches!(
            self.focused,
            Some(Field::Search | Field::NewName | Field::NewValue)
        ) {
            self.focus(None);
        }
        self.cards.clear();
        let specs: Vec<(String, String)> = match &self.page {
            Page::Main => self
                .model
                .visible_keys()
                .into_iter()
                .map(|k| (self.model.selected_locale.clone(), k))
                .collect(),
            Page::View(key) => self
                .model
                .visible_property_locales(key, &self.locale_names)
                .into_iter()
                .map(|l| (l, key.clone()))
                .collect(),
            _ => Vec::new(),
        };
        for (locale, key) in specs {
            let mut name = TextField::new(&key, metrics);
            name.max_length = 64;
            name.filter = Some(TextFieldFilter::Custom(Rc::new(|_, c| {
                c != b'=' as u16 && c != b':' as u16
            })));
            let mut value = TextArea::new(
                self.model.locales[&locale]
                    .get(&key)
                    .map(String::as_str)
                    .unwrap_or(""),
                metrics,
            );
            value.max_length = 1000;
            self.cards.push(Card {
                key,
                locale,
                name,
                value,
                expanded: !self.model.collapsed || matches!(self.page, Page::View(_)),
                duplicate: false,
            });
        }
        self.rebuild = false;
    }
    fn fields(&self) -> Vec<(Field, Bounds)> {
        let mut out = Vec::new();
        let s = self.frame.scale;
        if matches!(self.page, Page::Main | Page::View(_) | Page::Icons(..)) {
            out.push((Field::Search, self.search_bounds()));
        }
        if self.page == Page::Main {
            out.push((
                Field::NewName,
                Bounds::new(
                    self.frame.width - 405. * s,
                    self.frame.height - 130. * s,
                    395. * s,
                    40. * s,
                ),
            ));
            out.push((
                Field::NewValue,
                Bounds::new(
                    self.frame.width - 405. * s,
                    self.frame.height - 280. * s,
                    395. * s,
                    140. * s,
                ),
            ));
        }
        for (i, c) in self
            .cards
            .iter()
            .enumerate()
            .filter(|_| matches!(self.page, Page::Main | Page::View(_)))
        {
            let b = self.card_bounds(i);
            if self.page == Page::Main {
                out.push((
                    Field::Name(i),
                    Bounds::new(b.x + 35. * s, b.y + b.height - 45. * s, 275. * s, 40. * s),
                ));
            }
            if c.expanded && self.model.locales[&c.locale].contains_key(&c.key) {
                out.push((
                    Field::Value(i),
                    Bounds::new(b.x + 5. * s, b.y + 5. * s, b.width - 10. * s, 140. * s),
                ));
            }
        }
        out
    }
    fn buttons(&self) -> Vec<(Hit, Bounds, String, bool)> {
        let s = self.frame.scale;
        let mut b = Vec::new();
        let mut push = |h, r, t: &str, e| b.push((h, r, t.to_owned(), e));
        let center = |i: usize| {
            Bounds::new(
                self.frame.width / 2. - 225. * s,
                self.frame.height / 2. + 150. * s - i as f32 * 65. * s,
                450. * s,
                60. * s,
            )
        };
        match &self.page {
            Page::Main => {
                push(Hit::Back, self.frame.footer(0, 4), "@back", true);
                push(
                    Hit::Apply,
                    self.frame.footer(1, 4),
                    "@editor.apply",
                    !self.model.saved,
                );
                push(Hit::Edit, self.frame.footer(2, 4), "@edit", true);
                push(Hit::Help, self.frame.footer(3, 4), "?", true);
                push(
                    Hit::Collapse,
                    Bounds::new(310. * s, self.frame.height - 110. * s, 35. * s, 35. * s),
                    if self.model.collapsed { "+" } else { "-" },
                    true,
                );
                push(
                    Hit::Filter,
                    Bounds::new(355. * s, self.frame.height - 110. * s, 35. * s, 35. * s),
                    "≡",
                    true,
                );
                push(
                    Hit::Clear,
                    Bounds::new(660. * s, self.frame.height - 110. * s, 35. * s, 35. * s),
                    "×",
                    true,
                );
                push(
                    Hit::ApplyAll,
                    Bounds::new(310. * s, self.frame.height - 155. * s, 390. * s, 40. * s),
                    if self.model.apply_to_all {
                        "[x] @locales.applytoall"
                    } else {
                        "[ ] @locales.applytoall"
                    },
                    true,
                );
                push(
                    Hit::Add,
                    Bounds::new(
                        self.frame.width - 405. * s,
                        self.frame.height - 340. * s,
                        395. * s,
                        50. * s,
                    ),
                    "@add",
                    true,
                );
                let mut i = 0;
                for (code, name) in &self.locale_names {
                    if self.model.locales.contains_key(code) {
                        let y =
                            self.frame.height - 125. * s - i as f32 * 55. * s + self.lang_scroll;
                        push(
                            Hit::Locale(code.clone()),
                            Bounds::new(5. * s, y, 200. * s, 50. * s),
                            name,
                            true,
                        );
                        push(
                            Hit::LocaleEdit(code.clone()),
                            Bounds::new(205. * s, y, 45. * s, 50. * s),
                            "…",
                            true,
                        );
                        push(
                            Hit::DeleteLocale(code.clone()),
                            Bounds::new(250. * s, y, 45. * s, 50. * s),
                            "×",
                            true,
                        );
                        i += 1;
                    }
                }
                push(
                    Hit::AddLocale,
                    Bounds::new(10. * s, 85. * s, 280. * s, 50. * s),
                    "@add",
                    true,
                );
                for (i, c) in self.cards.iter().enumerate() {
                    let r = self.card_bounds(i);
                    push(
                        Hit::Expand(c.key.clone()),
                        Bounds::new(r.x, r.y + r.height - 45. * s, 35. * s, 40. * s),
                        if c.expanded { "-" } else { "+" },
                        true,
                    );
                    push(
                        Hit::Remove(c.key.clone()),
                        Bounds::new(r.x + 310. * s, r.y + r.height - 45. * s, 40. * s, 40. * s),
                        "×",
                        true,
                    );
                    push(
                        Hit::More(c.key.clone()),
                        Bounds::new(r.x + 350. * s, r.y + r.height - 45. * s, 45. * s, 40. * s),
                        "…",
                        true,
                    );
                }
            }
            Page::AddLocale => {
                for (i, (code, name)) in self
                    .locale_names
                    .iter()
                    .filter(|(c, _)| !self.model.locales.contains_key(c))
                    .enumerate()
                {
                    let mut r = center(i);
                    r.y += self.scroll;
                    push(Hit::ChooseLocale(code.clone()), r, name, true);
                }
            }
            Page::Filter => {
                for (i, (label, value)) in [
                    ("@locales.byvalue", self.model.search_by_value),
                    ("@locales.showcorrect", self.model.show_correct),
                    ("@locales.showmissing", self.model.show_missing),
                    ("@locales.showsame", self.model.show_same),
                ]
                .into_iter()
                .enumerate()
                {
                    push(
                        Hit::Toggle(i),
                        center(i),
                        &format!("{} {}", if value { "[x]" } else { "[ ]" }, label),
                        true,
                    );
                }
            }
            Page::Edit | Page::Locale(_) => {
                push(Hit::Copy, center(0), "@copy.clipboard", true);
                push(
                    Hit::Paste,
                    center(1),
                    "@load.clipboard",
                    self.clipboard_available,
                );
                if self.page == Page::Edit {
                    push(
                        Hit::Revert,
                        center(2),
                        "@locales.rollback",
                        !self.model.saved,
                    );
                }
            }
            Page::Property(key, _) => {
                push(Hit::Other, center(0), "@locales.addtoother", true);
                push(Hit::View, center(1), "@locales.viewproperty", true);
                push(Hit::Icon, center(2), "@locales.addicon", true);
                push(
                    Hit::RevertProperty,
                    center(3),
                    "@locales.rollback",
                    self.model.can_rollback_property(key),
                );
            }
            Page::View(_) => {
                push(
                    Hit::Filter,
                    Bounds::new(
                        self.search_bounds().x - 45. * s,
                        self.search_bounds().y,
                        35. * s,
                        35. * s,
                    ),
                    "≡",
                    true,
                );
                push(
                    Hit::Clear,
                    Bounds::new(
                        self.search_bounds().x + 260. * s,
                        self.search_bounds().y,
                        35. * s,
                        35. * s,
                    ),
                    "×",
                    true,
                );
                for (i, c) in self.cards.iter().enumerate() {
                    if !self.model.locales[&c.locale].contains_key(&c.key) {
                        let r = self.card_bounds(i);
                        push(
                            Hit::Missing(c.locale.clone(), c.key.clone()),
                            Bounds::new(r.x + 100. * s, r.y + 40. * s, 160. * s, 50. * s),
                            "@add",
                            true,
                        );
                    }
                }
            }
            Page::Icons(..) => {
                let p = self.pane();
                let cols = ((self.frame.width / (52. * s)).min(20.)) as usize;
                let q = self.icon_search.replace(' ', "").to_lowercase();
                for (i, (_, value)) in self
                    .icons
                    .iter()
                    .filter(|(n, _)| n.replace(' ', "").to_lowercase().contains(&q))
                    .enumerate()
                {
                    push(
                        Hit::PickIcon(value.clone()),
                        Bounds::new(
                            p.x + (i % cols) as f32 * 52. * s,
                            p.y + p.height + self.scroll - (i / cols + 1) as f32 * 52. * s,
                            48. * s,
                            48. * s,
                        ),
                        value,
                        true,
                    );
                }
            }
            Page::ConfirmDelete(_) | Page::ConfirmClose => {
                push(Hit::Confirm, center(1), "@ok", true);
                push(Hit::Cancel, center(2), "@cancel", true);
            }
        }
        if self.page != Page::Main
            && !matches!(self.page, Page::ConfirmClose | Page::ConfirmDelete(_))
        {
            push(Hit::Back, self.frame.footer(0, 1), "@back", true);
        }
        b
    }
    fn back(&mut self) {
        if self.page == Page::Main {
            if self.model.saved {
                self.shown = false
            } else {
                self.page = Page::ConfirmClose;
                self.shown = false;
            }
        } else if matches!(self.page, Page::ConfirmClose) {
            self.shown = false;
            self.page = Page::Main;
        } else if self.page == Page::Filter {
            self.page = self.filter_return.clone();
        } else {
            self.page = Page::Main;
        }
        self.focus(None);
        self.rebuild = true;
        self.scroll = 0.;
    }
    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<MapLocalesCommand>> {
        if self.rebuild {
            self.rebuild_cards(metrics)
        }
        let fields = self.fields();
        for (f, b) in &fields {
            self.field_mut(f).set_bounds(*b, metrics);
        }
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
            for (field, _) in &fields {
                self.field_mut(field).input(&event, metrics);
            }
        }
        if matches!(event, UiInput::PointerDown) {
            let next = fields
                .iter()
                .find(|(f, b)| {
                    b.contains(self.frame.pointer[0], self.frame.pointer[1])
                        && (!matches!(f, Field::Name(_) | Field::Value(_))
                            || self
                                .pane()
                                .contains(self.frame.pointer[0], self.frame.pointer[1]))
                })
                .map(|(f, _)| f.clone());
            self.focus(next);
        }
        let mut commands = Vec::new();
        if let Some(f) = self.focused.clone() {
            let response = self.field_mut(&f).input(&event, metrics);
            for c in response.commands {
                match c {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => commands.push(
                        MapLocalesCommand::Text(TextFieldCommand::OnscreenKeyboard(false)),
                    ),
                    c => commands.push(MapLocalesCommand::Text(c)),
                }
            }
            if response.changed {
                let text = self.field(&f).text().map_err(io::Error::other)?;
                match f {
                    Field::Search => {
                        if matches!(self.page, Page::Icons(..)) {
                            self.icon_search = text;
                        } else {
                            self.model.search = text;
                            self.rebuild = true;
                        }
                    }
                    Field::Name(i) => {
                        let c = &self.cards[i];
                        let old = c.key.clone();
                        let value = self.model.locales[&c.locale][&old].clone();
                        let ok = self.model.rename_property(&old, &value, text.clone());
                        self.cards[i].duplicate = !ok;
                        if ok {
                            self.cards[i].key = text;
                        }
                    }
                    Field::Value(i) => {
                        let c = &self.cards[i];
                        self.model.set_value(&c.locale, &c.key, text);
                    }
                    _ => {}
                }
            }
        }
        match event {
            UiInput::KeyEscape => self.back(),
            UiInput::Scroll { amount } => {
                if self.frame.pointer[0] < 300. * self.frame.scale && self.page == Page::Main {
                    self.lang_scroll = (self.lang_scroll + amount * 40. * self.frame.scale).max(0.);
                } else {
                    self.scroll = (self.scroll + amount * 40. * self.frame.scale).max(0.);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit_at_pointer();
            }
            UiInput::PointerUp => {
                let hit = self.hit_at_pointer();
                if self.pressed.take() == hit {
                    if let Some(h) = hit {
                        self.activate(h, metrics, &mut commands)?;
                    }
                }
            }
            _ => {}
        }
        Ok(commands)
    }
    fn activate(
        &mut self,
        h: Hit,
        metrics: &impl TextMetrics,
        out: &mut Vec<MapLocalesCommand>,
    ) -> io::Result<()> {
        let previous_page = self.page.clone();
        let text = |f: &TextField| f.text().map_err(io::Error::other);
        match h {
            Hit::Back => self.back(),
            Hit::Apply => {
                self.commit_pending = true;
                self.commit_apply = true;
            }
            Hit::Edit => self.page = Page::Edit,
            Hit::Help => out.push(MapLocalesCommand::Info("@locales.info".into())),
            Hit::Collapse => {
                self.model.collapsed = !self.model.collapsed;
                self.rebuild = true;
            }
            Hit::Filter => {
                self.filter_return = self.page.clone();
                self.page = Page::Filter;
            }
            Hit::Clear => {
                self.search.set_text("", metrics);
                self.model.search.clear();
                self.rebuild = true;
            }
            Hit::ApplyAll => self.model.apply_to_all = !self.model.apply_to_all,
            Hit::Add => {
                self.model
                    .add_property(text(&self.new_name)?, text(&self.new_value)?);
                self.rebuild = true;
            }
            Hit::Locale(l) => {
                self.model.select_locale(&l);
                self.rebuild = true;
            }
            Hit::LocaleEdit(l) => self.page = Page::Locale(l),
            Hit::DeleteLocale(l) => self.page = Page::ConfirmDelete(l),
            Hit::AddLocale => {
                self.page = Page::AddLocale;
                self.scroll = 0.;
            }
            Hit::ChooseLocale(l) => {
                self.model.add_locale(&l);
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::Toggle(i) => match i {
                0 => self.model.search_by_value = !self.model.search_by_value,
                1 => self.model.show_correct = !self.model.show_correct,
                2 => self.model.show_missing = !self.model.show_missing,
                3 => self.model.show_same = !self.model.show_same,
                _ => unreachable!(),
            },
            Hit::Remove(k) => {
                self.model.remove_property(&k);
                self.rebuild = true;
            }
            Hit::More(k) => {
                self.page = Page::Property(
                    k.clone(),
                    self.model.locales[&self.model.selected_locale][&k].clone(),
                )
            }
            Hit::Expand(k) => {
                let c = self.cards.iter_mut().find(|c| c.key == k).unwrap();
                c.expanded = !c.expanded;
            }
            Hit::Copy => {
                out.push(MapLocalesCommand::Copy(match &self.page {
                    Page::Locale(l) => self.model.write_locale(l),
                    Page::Edit => self.model.write_bundles(),
                    _ => unreachable!(),
                }));
                self.page = Page::Main;
            }
            Hit::Paste => out.push(MapLocalesCommand::Paste),
            Hit::Revert => {
                self.detach_applied();
                self.model.rollback_all();
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::Other => {
                let Page::Property(k, v) = &self.page else {
                    unreachable!()
                };
                self.model.add_to_other(k, v);
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::View => {
                let Page::Property(k, _) = &self.page else {
                    unreachable!()
                };
                self.page = Page::View(k.clone());
                self.rebuild = true;
            }
            Hit::Icon => {
                let Page::Property(k, v) = &self.page else {
                    unreachable!()
                };
                self.page = Page::Icons(k.clone(), v.clone());
                self.search.set_text("", metrics);
                self.icon_search.clear();
                self.cards.clear();
            }
            Hit::RevertProperty => {
                let Page::Property(k, _) = &self.page else {
                    unreachable!()
                };
                self.model.rollback_property(k);
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::Missing(l, k) => {
                self.model.add_missing_view_property(&l, &k);
                self.rebuild = true;
            }
            Hit::PickIcon(value) => {
                let Page::Icons(k, v) = &self.page else {
                    unreachable!()
                };
                self.model.append_icon(k, v, &value);
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::Confirm => match self.page.clone() {
                Page::ConfirmClose => {
                    self.commit_pending = true;
                    self.commit_apply = false;
                    self.shown = false;
                    self.page = Page::Main;
                }
                Page::ConfirmDelete(l) => {
                    self.model.delete_locale(&l, &self.configured_locale);
                    self.page = Page::Main;
                    self.rebuild = true;
                }
                _ => unreachable!(),
            },
            Hit::Cancel => {
                if self.page == Page::ConfirmClose {
                    self.shown = false
                } else {
                    self.page = Page::Main;
                    self.rebuild = true;
                }
            }
        }
        if self.page != previous_page {
            if matches!(previous_page, Page::Icons(..)) {
                self.search.set_text(&self.model.search, metrics);
            }
            self.focus(None);
            if matches!(self.page, Page::Main | Page::View(_)) {
                self.rebuild = true;
            }
        }
        Ok(())
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if self.init_fields {
            self.new_name
                .set_text(bundle.resolve("@locales.property.name"), metrics);
            self.new_value
                .set_text(bundle.resolve("@locales.property.text"), metrics);
            self.new_name.max_length = 64;
            self.new_value.max_length = 1000;
            self.search.max_length = 64;
            self.search.set_text(&self.model.search, metrics);
            self.init_fields = false;
        }
        if self.rebuild {
            self.rebuild_cards(metrics)
        }
        self.frame
            .background(list, bundle, styles, "@editor.locales");
        let s = self.frame.scale;
        list.push_clip(self.pane().rect());
        for (i, c) in self
            .cards
            .iter()
            .enumerate()
            .filter(|_| matches!(self.page, Page::Main | Page::View(_)))
        {
            let b = self.card_bounds(i);
            let status = self.model.property_status(
                &c.key,
                self.model.locales[&c.locale]
                    .get(&c.key)
                    .map(String::as_str),
                &c.locale,
                matches!(self.page, Page::View(_)),
            );
            list.color = if c.duplicate {
                rgba(0xf25555ff)
            } else {
                match status {
                    PropertyStatus::Missing => Pal::ACCENT,
                    PropertyStatus::Same => Pal::TECH_BLUE,
                    PropertyStatus::Correct => Pal::GRAY,
                }
            };
            list.rect(b.x, b.y, b.width, b.height);
            if matches!(self.page, Page::View(_)) {
                list.color = WHITE;
                let title = self
                    .locale_names
                    .iter()
                    .find(|(l, _)| l == &c.locale)
                    .unwrap()
                    .1
                    .clone();
                list.text(
                    title,
                    [b.x + 10. * s, b.y + b.height - 25. * s],
                    s,
                    0.,
                    align::LEFT,
                    FontKind::Default,
                );
            }
        }
        list.pop_clip();
        if matches!(self.page, Page::ConfirmClose | Page::ConfirmDelete(_)) {
            list.color = WHITE;
            list.text(
                bundle.resolve(if self.page == Page::ConfirmClose {
                    "@editor.savechanges"
                } else {
                    "@locales.deletelocale"
                }),
                [self.frame.width / 2., self.frame.height / 2. + 200. * s],
                s,
                0.,
                align::CENTER,
                FontKind::Default,
            );
        }
        let fields = self.fields();
        for (f, b) in fields {
            let clipped = matches!(f, Field::Name(_) | Field::Value(_));
            if clipped {
                list.push_clip(self.pane().rect());
            }
            let field = self.field_mut(&f);
            field.scale = s;
            field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            field.set_bounds(b, metrics);
            field.prepare(metrics);
            field.draw(list, metrics, 1.);
            if clipped {
                list.pop_clip();
            }
        }
        for (i, (hit, r, label, enabled)) in self.buttons().into_iter().enumerate() {
            let label = if let Some(k) = label.strip_prefix("[x] ") {
                format!("[x] {}", bundle.resolve(k))
            } else if let Some(k) = label.strip_prefix("[ ] ") {
                format!("[ ] {}", bundle.resolve(k))
            } else {
                label
            };
            let clip = self.clip_for_hit(&hit);
            if let Some(clip) = clip {
                list.push_clip(clip.rect());
            }
            if let Hit::PickIcon(ref value) = hit {
                self.frame.button(list, bundle, styles, i, r, "", enabled);
                list.color = WHITE;
                if let Some(region) = self.icon_regions.get(value) {
                    let fit = (32. * s / region.width).min(32. * s / region.height);
                    list.sprite(
                        &region.name,
                        r.x + r.width / 2.,
                        r.y + r.height / 2.,
                        region.width * fit,
                        region.height * fit,
                        0.,
                    );
                } else {
                    crate::ui::icon_draw::centered(
                        list,
                        value.chars().next().unwrap(),
                        [r.x + r.width / 2., r.y + r.height / 2.],
                    );
                }
            } else {
                self.frame
                    .button(list, bundle, styles, i, r, &label, enabled);
            }
            if clip.is_some() {
                list.pop_clip();
            }
        }
    }
}
