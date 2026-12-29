// Source: core/src/mindustry/editor/MapLocalesDialog.java
mod display_names;
mod draw;
mod layout;

use super::map_locale_icons::MapLocaleIcons;
use super::map_locales_model::{MapLocalesModel, PropertyStatus};
use crate::{
    arc::scene::ui::{
        text_area::TextArea,
        text_field::{
            TextField, TextFieldCommand, TextFieldFilter, TextFieldFocusTarget, next_focus,
        },
        tooltip::TooltipTarget,
    },
    type_::MapLocales,
    ui::{
        UiInput,
        dialogs::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll},
        element::{Bounds, TextMetrics},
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
    SearchByValue(bool),
    Toggle(PropertyStatus),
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
    PickIcon(usize),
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
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    IconSearch,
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
    pub icons: MapLocaleIcons,
    icon_search: TextField,
    pub mobile: bool,
    focused: Option<Field>,
    pressed: Option<Hit>,
    scroll: SettingsScroll,
    lang_scroll: SettingsScroll,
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
            icons: MapLocaleIcons::default(),
            icon_search: TextField::default(),
            mobile: false,
            focused: None,
            pressed: None,
            scroll: SettingsScroll::default(),
            lang_scroll: SettingsScroll::default(),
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
    pub(crate) fn act_scroll(&mut self, delta: f32) {
        self.scroll.act(delta);
        self.lang_scroll.act(delta);
    }

    pub(crate) fn child_dialog_depth(&self) -> usize {
        if !self.shown {
            return 0;
        }
        match self.page {
            Page::Main | Page::ConfirmClose => 0,
            Page::Filter if self.filter_return != Page::Main => 2,
            Page::Icons(..) => 2,
            _ => 1,
        }
    }

    pub fn active(&self) -> bool {
        self.shown || self.page == Page::ConfirmClose
    }
    fn clip_for_hit(&self, hit: &Hit) -> Option<Bounds> {
        match hit {
            Hit::Remove(_)
            | Hit::More(_)
            | Hit::Expand(_)
            | Hit::Missing(..)
            | Hit::PickIcon(_) => Some(self.pane()),
            Hit::Locale(_) | Hit::LocaleEdit(_) | Hit::DeleteLocale(_) => Some(self.lang_pane()),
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
        self.scroll.release();
        self.lang_scroll.release();
        self.rebuild = true;
    }
    pub fn display_names(locale: &str, names: &[String]) -> Vec<(String, String)> {
        display_names::localized(locale, names)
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
        self.scroll = SettingsScroll::default();
        self.lang_scroll = SettingsScroll::default();
        self.focus(None);
        self.pressed = None;
    }
    pub fn set_configured_locale(&mut self, locale: String) {
        self.configured_locale = locale;
    }
    pub fn choosing_icon(&self) -> bool {
        self.shown && matches!(self.page, Page::Icons(..))
    }

    pub fn icon_tooltip_targets(&self) -> Vec<TooltipTarget> {
        self.icons
            .tooltip_targets(self.pane(), &self.scroll, self.frame.scale)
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
        tags.insert(
            "locales".into(),
            crate::io::json_io::write_value(&serde_json::to_value(data)?),
        );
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
            Field::IconSearch => &self.icon_search,
            Field::NewName => &self.new_name,
            Field::NewValue => &self.new_value,
            Field::Name(i) => &self.cards[*i].name,
            Field::Value(i) => &self.cards[*i].value,
        }
    }
    fn field_mut(&mut self, f: &Field) -> &mut TextField {
        match f {
            Field::Search => &mut self.search,
            Field::IconSearch => &mut self.icon_search,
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
        self.icon_search.cancel_native_repeat(id);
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
    fn rebuild_cards(&mut self, metrics: &impl TextMetrics) {
        if !matches!(
            self.focused,
            Some(Field::Search | Field::IconSearch | Field::NewName | Field::NewValue)
        ) {
            self.focus(None);
        }
        self.cards.clear();
        self.scroll = SettingsScroll::default();
        if self.choosing_icon() {
            self.icons.rebuild(
                &self.icon_search.text().unwrap(),
                self.frame.width,
                self.frame.scale,
            );
        }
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
        self.scroll = SettingsScroll::default();
    }
    fn scroll_input(&mut self, event: &UiInput) -> bool {
        let s = self.frame.scale;
        let pane = self.pane();
        let content = self.content_height();
        let language = self.lang_pane();
        let lang_height = if self.page == Page::Main {
            self.lang_height()
        } else {
            0.0
        };
        let [x, y] = self.frame.pointer;
        match event {
            UiInput::Scroll { amount } => {
                if self.page == Page::Main && language.contains(x, y) {
                    self.lang_scroll.wheel(*amount, language, lang_height);
                } else if pane.contains(x, y) {
                    self.scroll.wheel(*amount, pane, content);
                }
                true
            }
            UiInput::PointerDown => {
                (self.page == Page::Main
                    && self.lang_scroll.press([x, y], language, lang_height, s))
                    || self.scroll.press([x, y], pane, content, s)
            }
            UiInput::PointerMoved { x: px, y: py } => {
                self.frame.pointer = [*px, *py];
                self.lang_scroll
                    .drag([x, y], self.frame.pointer, language, lang_height, s)
                    || self
                        .scroll
                        .drag([x, y], self.frame.pointer, pane, content, s)
            }
            UiInput::PointerUp => {
                self.lang_scroll.release();
                self.scroll.release();
                false
            }
            _ => false,
        }
    }

    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<MapLocalesCommand>> {
        if self.rebuild {
            self.rebuild_cards(metrics)
        }
        if self.scroll_input(&event) {
            self.pressed = None;
            if matches!(event, UiInput::PointerMoved { .. }) {
                self.focus(None);
            }
            return Ok(Vec::new());
        }
        let fields = self.fields();
        for (f, b) in &fields {
            self.field_mut(f).set_bounds(*b, metrics);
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
            if let Some(field) = next {
                let [x, y] = self.frame.pointer;
                self.field_mut(&field)
                    .input(&UiInput::PointerMoved { x, y }, metrics);
            }
        }
        let mut commands = Vec::new();
        if let Some(f) = self.focused.clone() {
            let response = self.field_mut(&f).input(&event, metrics);
            for c in response.commands {
                match c {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { backwards } => {
                        let targets: Vec<_> = fields
                            .iter()
                            .map(|(id, b)| {
                                let field = self.field(id);
                                TextFieldFocusTarget {
                                    id: *id,
                                    position: [b.x, b.y],
                                    visible: true,
                                    disabled: field.disabled,
                                    focus_traversal: field.focus_traversal,
                                }
                            })
                            .collect();
                        let b = self.field(&f).bounds;
                        if let Some(next) = next_focus(f, [b.x, b.y], &targets, backwards) {
                            self.focus(Some(next));
                            self.field_mut(&next).select_all();
                        } else {
                            commands.push(MapLocalesCommand::Text(
                                TextFieldCommand::OnscreenKeyboard(false),
                            ));
                        }
                    }
                    c => commands.push(MapLocalesCommand::Text(c)),
                }
            }
            if response.changed {
                let text = self.field(&f).text().map_err(io::Error::other)?;
                match f {
                    Field::Search => {
                        self.model.search = text;
                        self.rebuild = true;
                    }
                    Field::IconSearch => self.rebuild = true,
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
                if self.choosing_icon() {
                    self.icon_search.set_text("", metrics);
                } else {
                    self.search.set_text("", metrics);
                    self.model.search.clear();
                }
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
                self.scroll = SettingsScroll::default();
            }
            Hit::ChooseLocale(l) => {
                self.model.add_locale(&l);
                self.page = Page::Main;
                self.rebuild = true;
            }
            Hit::SearchByValue(by_value) => self.model.search_by_value = by_value,
            Hit::Toggle(status) => match status {
                PropertyStatus::Correct => self.model.show_correct = !self.model.show_correct,
                PropertyStatus::Missing => self.model.show_missing = !self.model.show_missing,
                PropertyStatus::Same => self.model.show_same = !self.model.show_same,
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
                self.icon_search.set_text("", metrics);
                self.rebuild = true;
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
                let card = self.cards.iter_mut().find(|card| card.locale == l).unwrap();
                card.value.set_text(&self.model.locales[&l][&k], metrics);
            }
            Hit::PickIcon(index) => {
                let Page::Icons(k, v) = &self.page else {
                    unreachable!()
                };
                self.model.append_icon(k, v, self.icons.value(index));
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
            Hit::Cancel => self.back(),
        }
        if self.page != previous_page {
            self.focus(None);
            if matches!(self.page, Page::Main | Page::View(_)) {
                self.rebuild = true;
            }
        }
        Ok(())
    }
}
