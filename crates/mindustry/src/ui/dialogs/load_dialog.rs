// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
//! Slot selection borrows the single Saves store. Runtime load/save and native file chooser commands
//! must be executed by the application's real SaveBackend before operation completion is reported.
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    arc::settings::Settings,
    arc::util::strings::strip_colors,
    game::{Gamemode, SaveSlot, Saves},
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
};
use std::time::{Duration, Instant};

/// Time.runTask -> Timer.schedule: float seconds become truncated milliseconds.
/// Application tasks continue while gameplay is paused and survive a world reset.
fn timer_deadline(delay_ticks: f32) -> Instant {
    Instant::now() + Duration::from_millis((delay_ticks / 60.0 * 1000.0) as u64)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveDialogCommand {
    Load(i32),
    Save(i32),
    Add(String),
    Delete(i32),
    Import,
    Export(i32),
    PersistSettings,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveDialogKind {
    Load,
    Save,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Back,
    Extra,
    Slot(i32),
    Autosave(i32),
    Delete(i32),
    Rename(i32),
    Export(i32),
    Mode(Gamemode),
    Search,
    Accept,
    Cancel,
    Name,
}
enum Popup {
    Confirm {
        title: String,
        message: String,
        command: SaveDialogCommand,
    },
    Name {
        slot: Option<i32>,
        value: String,
        max_length: usize,
    },
    Info(String),
}

pub struct LoadDialog {
    pub shown: bool,
    pub kind: SaveDialogKind,
    pub search_string: String,
    pub hidden: Vec<Gamemode>,
    pub installed_mods: Vec<String>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    focused: bool,
    popup: Option<Popup>,
    delayed: Option<(Instant, SaveDialogCommand)>,
    busy: Option<SaveDialogCommand>,
}
impl Default for LoadDialog {
    fn default() -> Self {
        Self::new(SaveDialogKind::Load)
    }
}
impl LoadDialog {
    pub fn new(kind: SaveDialogKind) -> Self {
        Self {
            shown: false,
            kind,
            search_string: String::new(),
            hidden: Vec::new(),
            installed_mods: Vec::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            focused: true,
            popup: None,
            delayed: None,
            busy: None,
        }
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.search_string.clear();
        self.setup();
    }
    fn setup(&mut self) {
        self.hidden.clear();
        self.scroll = 0.0;
        self.focused = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.setup();
    }
    pub fn title(&self) -> &'static str {
        if self.kind == SaveDialogKind::Save {
            "@savegame"
        } else {
            "@loadgame"
        }
    }
    pub fn is_busy(&self) -> bool {
        self.busy.is_some() || self.delayed.is_some()
    }
    pub fn visible_slots(&self, saves: &Saves, settings: &Settings) -> Vec<i32> {
        let mut slots: Vec<_> = saves
            .get_save_slots()
            .iter()
            .filter(|slot| {
                !slot.is_hidden()
                    && (self.search_string.is_empty()
                        || strip_colors(slot.name(settings))
                            .to_lowercase()
                            .contains(&self.search_string.to_lowercase()))
                    && !self.hidden.contains(&slot.mode())
            })
            .collect();
        slots.sort_by(|a, b| b.timestamp().cmp(&a.timestamp()));
        slots.into_iter().map(|slot| slot.id).collect()
    }
    fn columns(&self) -> usize {
        ((self.width / (470.0 * self.scale)) as usize).max(1)
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            20.0 * self.scale,
            82.0 * self.scale,
            self.width - 44.0 * self.scale,
            self.height - 212.0 * self.scale,
        )
    }
    fn card(&self, index: usize) -> Bounds {
        let pane = self.pane();
        let columns = self.columns();
        let stride = 470.0 * self.scale;
        Bounds::new(
            pane.x
                + (pane.width - columns as f32 * stride) / 2.0
                + (index % columns) as f32 * stride,
            pane.y + pane.height + self.scroll - (index / columns + 1) as f32 * 236.0 * self.scale,
            450.0 * self.scale,
            224.0 * self.scale,
        )
    }
    fn child_button(&self, card: Bounds, index: usize) -> Bounds {
        Bounds::new(
            card.x + card.width - (4 - index) as f32 * 40.0 * self.scale,
            card.y + card.height - 46.0 * self.scale,
            40.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn modes(&self) -> Vec<(Gamemode, &'static str)> {
        Gamemode::ALL
            .into_iter()
            .filter_map(|mode| {
                let icon = match mode {
                    Gamemode::Survival => "modeSurvival",
                    Gamemode::Sandbox => "terrain",
                    Gamemode::Attack => "modeAttack",
                    Gamemode::Pvp => "modePvp",
                    Gamemode::Editor => "modeEditor",
                };
                (mode == Gamemode::Sandbox || icon_code(icon).is_some()).then_some((mode, icon))
            })
            .collect()
    }
    fn search(&self) -> Bounds {
        Bounds::new(
            60.0 * self.scale,
            self.height - 119.0 * self.scale,
            self.width - 100.0 * self.scale - self.modes().len() as f32 * 48.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn mode_button(&self, index: usize) -> Bounds {
        let search = self.search();
        Bounds::new(
            search.x + search.width + index as f32 * 48.0 * self.scale,
            search.y - 5.0 * self.scale,
            60.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 215.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn extra(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 + 5.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn popup_button(&self, accept: bool) -> Bounds {
        let offset = if accept && matches!(self.popup, Some(Popup::Info(_))) {
            -60.0
        } else if accept {
            4.0
        } else {
            -124.0
        };
        Bounds::new(
            self.width / 2.0 + offset * self.scale,
            self.height / 2.0 - 90.0 * self.scale,
            120.0 * self.scale,
            54.0 * self.scale,
        )
    }
    fn name_field(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 200.0 * self.scale,
            self.height / 2.0 - 20.0 * self.scale,
            400.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn hit(&self, saves: &Saves, settings: &Settings) -> Option<Hit> {
        if self.is_busy() {
            return None;
        }
        if let Some(popup) = &self.popup {
            if !matches!(popup, Popup::Info(_))
                && self
                    .popup_button(false)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Cancel);
            }
            let allow_accept = !matches!(popup,Popup::Name{value,..}if value.is_empty());
            if allow_accept
                && self
                    .popup_button(true)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Accept);
            }
            if matches!(popup, Popup::Name { .. })
                && self.name_field().contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Name);
            }
            return None;
        }
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Back);
        }
        if self.extra().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Extra);
        }
        if self.search().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Search);
        }
        for (index, (mode, _)) in self.modes().into_iter().enumerate() {
            if self
                .mode_button(index)
                .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Mode(mode));
            }
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            for (index, id) in self.visible_slots(saves, settings).into_iter().enumerate() {
                let card = self.card(index);
                if !card.contains(self.pointer[0], self.pointer[1]) {
                    continue;
                }
                for i in 0..4 {
                    if self
                        .child_button(card, i)
                        .contains(self.pointer[0], self.pointer[1])
                    {
                        return Some(match i {
                            0 => Hit::Autosave(id),
                            1 => Hit::Delete(id),
                            2 => Hit::Rename(id),
                            3 => Hit::Export(id),
                            _ => unreachable!(),
                        });
                    }
                }
                return Some(Hit::Slot(id));
            }
        }
        None
    }
    fn begin(&mut self, command: SaveDialogCommand) -> Vec<SaveDialogCommand> {
        if matches!(command, SaveDialogCommand::Save(_)) {
            self.delayed = Some((timer_deadline(5.0), command));
            Vec::new()
        } else if matches!(
            command,
            SaveDialogCommand::Load(_) | SaveDialogCommand::Add(_)
        ) {
            self.delayed = Some((timer_deadline(7.0), command));
            Vec::new()
        } else {
            vec![command]
        }
    }
    pub fn loading_label(&self) -> Option<&'static str> {
        self.busy
            .as_ref()
            .or_else(|| self.delayed.as_ref().map(|(_, command)| command))
            .map(|command| {
                if matches!(
                    command,
                    SaveDialogCommand::Save(_) | SaveDialogCommand::Add(_)
                ) {
                    "@saving"
                } else {
                    "@loading"
                }
            })
    }
    fn confirm(&mut self, saves: &Saves, settings: &mut Settings) -> Vec<SaveDialogCommand> {
        let Some(popup) = self.popup.take() else {
            return Vec::new();
        };
        match popup {
            Popup::Confirm { command, .. } => self.begin(command),
            Popup::Name {
                slot: Some(id),
                value,
                ..
            } => {
                saves.slot(id).set_name(value, settings);
                vec![SaveDialogCommand::PersistSettings]
            }
            Popup::Name {
                slot: None, value, ..
            } => self.begin(SaveDialogCommand::Add(value)),
            Popup::Info(_) => Vec::new(),
        }
    }
    /// Called for the native Enter key while the original text/confirm dialog has keyboard focus.
    pub fn enter(&mut self, saves: &Saves, settings: &mut Settings) -> Vec<SaveDialogCommand> {
        if matches!(&self.popup, Some(Popup::Confirm { .. }))
            || matches!(&self.popup,Some(Popup::Name{value,..})if !value.is_empty())
        {
            self.confirm(saves, settings)
        } else {
            Vec::new()
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        saves: &Saves,
        settings: &mut Settings,
        bundle: &Bundle,
    ) -> Vec<SaveDialogCommand> {
        match event {
            UiInput::KeyEnter => return self.enter(saves, settings),
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                if self.popup.is_some() {
                    self.popup = None;
                } else {
                    self.shown = false;
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit(saves, settings);
                self.focused = matches!(self.pressed, Some(Hit::Search | Hit::Name));
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(saves, settings) {
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Cancel) => self.popup = None,
                        Some(Hit::Accept) => return self.confirm(saves, settings),
                        Some(Hit::Extra) => {
                            if self.kind == SaveDialogKind::Save {
                                self.popup = Some(Popup::Name {
                                    slot: None,
                                    value: String::new(),
                                    max_length: 30,
                                });
                                self.focused = true;
                            } else {
                                return vec![SaveDialogCommand::Import];
                            }
                        }
                        Some(Hit::Mode(mode)) => {
                            if let Some(index) =
                                self.hidden.iter().position(|hidden| *hidden == mode)
                            {
                                self.hidden.remove(index);
                            } else {
                                self.hidden.push(mode);
                            }
                            self.scroll = 0.0;
                        }
                        Some(Hit::Autosave(id)) => {
                            let slot = saves.slot(id);
                            slot.set_autosave(!slot.is_autosave(settings), settings);
                            return vec![SaveDialogCommand::PersistSettings];
                        }
                        Some(Hit::Rename(id)) => {
                            self.popup = Some(Popup::Name {
                                slot: Some(id),
                                value: saves.slot(id).name(settings).to_owned(),
                                max_length: 32,
                            });
                            self.focused = true;
                        }
                        Some(Hit::Delete(id)) => {
                            self.popup = Some(Popup::Confirm {
                                title: "@confirm".into(),
                                message: "@save.delete.confirm".into(),
                                command: SaveDialogCommand::Delete(id),
                            })
                        }
                        Some(Hit::Export(id)) => {
                            let slot = saves.slot(id);
                            if slot.has_external_assets()
                                && saves.get_current().is_none_or(|current| current.id != id)
                            {
                                self.popup = Some(Popup::Info("@save.export.needsload".into()));
                            } else {
                                return vec![SaveDialogCommand::Export(id)];
                            }
                        }
                        Some(Hit::Slot(id)) => {
                            if self.kind == SaveDialogKind::Save {
                                self.popup = Some(Popup::Confirm {
                                    title: "@overwrite".into(),
                                    message: "@save.overwrite".into(),
                                    command: SaveDialogCommand::Save(id),
                                });
                            } else {
                                let missing = saves.slot(id).missing_mods(&self.installed_mods);
                                if missing.is_empty() {
                                    return self.begin(SaveDialogCommand::Load(id));
                                }
                                self.popup = Some(Popup::Confirm {
                                    title: "@warning".into(),
                                    message: bundle.format("mod.missing", &[&missing.join("\n")]),
                                    command: SaveDialogCommand::Load(id),
                                });
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } if self.popup.is_none() => {
                let height = self
                    .visible_slots(saves, settings)
                    .len()
                    .div_ceil(self.columns()) as f32
                    * 236.0
                    * self.scale;
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (height - self.pane().height).max(0.0));
            }
            UiInput::Text(text) if self.focused => {
                if let Some(Popup::Name {
                    value, max_length, ..
                }) = &mut self.popup
                {
                    append_text(value, &text, *max_length);
                } else if self.popup.is_none() {
                    append_text(&mut self.search_string, &text, 50);
                    self.scroll = 0.0;
                }
            }
            UiInput::KeyBackspace if self.focused => {
                if let Some(Popup::Name { value, .. }) = &mut self.popup {
                    value.pop();
                } else if self.popup.is_none() {
                    self.search_string.pop();
                    self.scroll = 0.0;
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn update(&mut self, is_menu: bool) -> Vec<SaveDialogCommand> {
        if self.kind == SaveDialogKind::Save && is_menu {
            self.shown = false;
        }
        if let Some((deadline, _)) = &self.delayed {
            if Instant::now() >= *deadline {
                let (_, command) = self.delayed.take().unwrap();
                self.busy = Some(command.clone());
                return vec![command];
            }
        }
        Vec::new()
    }
    /// Original loadAnd/Time task hides the dialog before invoking the backend, even on failure.
    pub fn started(&mut self, command: &SaveDialogCommand) {
        if matches!(
            command,
            SaveDialogCommand::Load(_) | SaveDialogCommand::Save(_)
        ) {
            self.shown = false;
        }
    }
    /// The application calls this only after its real backend returned success.
    pub fn completed(&mut self, command: &SaveDialogCommand) {
        self.busy = None;
        if matches!(command, SaveDialogCommand::Add(_)) {
            self.setup();
        }
    }
    /// No failure is consumed here; the caller displays the original exception/error dialog.
    pub fn failed(&mut self) {
        self.busy = None;
        self.delayed = None;
    }
    fn draw_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bundle: &Bundle,
        bounds: Bounds,
        text: &str,
        hit: Hit,
        enabled: bool,
    ) {
        let state = if !enabled {
            "disabled"
        } else if self.pressed == Some(hit) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = if enabled {
            WHITE
        } else {
            crate::arc::graphics::Color::GRAY
        };
        list.text(
            bundle.resolve(text),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        saves: &Saves,
        settings: &Settings,
        bundle: &Bundle,
        styles: &Styles,
        mut preview: impl FnMut(&SaveSlot) -> Option<TextureRegion>,
        mut date: impl FnMut(i64) -> String,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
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
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve(self.title()),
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
        let search = self.search();
        styles
            .get("defaultField")
            .drawable("background")
            .unwrap()
            .draw(list, search, self.scale, 1.0);
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 25.0 * self.scale, search.y + 25.0 * self.scale],
        );
        list.color = if self.search_string.is_empty() {
            crate::arc::graphics::Color::GRAY
        } else {
            WHITE
        };
        list.text(
            if self.search_string.is_empty() {
                bundle.resolve("@save.search")
            } else {
                &self.search_string
            },
            [search.x + 4.0 * self.scale, search.y + 25.0 * self.scale],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        for (index, (mode, icon)) in self.modes().into_iter().enumerate() {
            let bounds = self.mode_button(index);
            list.color = if self.hidden.contains(&mode) {
                crate::arc::graphics::Color::GRAY
            } else {
                WHITE
            };
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 30.0 * self.scale, bounds.y + 30.0 * self.scale],
            );
        }
        list.push_clip(self.pane().rect());
        let slots = self.visible_slots(saves, settings);
        for (index, id) in slots.iter().copied().enumerate() {
            let slot = saves.slot(id);
            let card = self.card(index);
            let state = if self.pressed == Some(Hit::Slot(id)) {
                "down"
            } else if card.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, card, self.scale, 1.0);
            list.color = rgba(0xffd37fff);
            list.text_wrapped(
                slot.name(settings),
                [
                    card.x + 10.0 * self.scale,
                    card.y + card.height - 8.0 * self.scale,
                ],
                230.0 * self.scale,
                self.scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            for (i, icon) in ["save", "trash", "pencil", "export"]
                .into_iter()
                .enumerate()
            {
                let bounds = self.child_button(card, i);
                list.color = if i == 0 && !slot.is_autosave(settings) {
                    crate::arc::graphics::Color::GRAY
                } else {
                    WHITE
                };
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).unwrap(),
                    [bounds.x + 20.0 * self.scale, bounds.y + 20.0 * self.scale],
                );
            }
            let image = Bounds::new(
                card.x + 10.0 * self.scale,
                card.y + 12.0 * self.scale,
                160.0 * self.scale,
                160.0 * self.scale,
            );
            let region = preview(slot);
            let (name, width, height) = region
                .as_ref()
                .map(|region| (region.name.as_str(), region.width, region.height))
                .unwrap_or(("nomap", 1.0, 1.0));
            let fit = (image.width / width).min(image.height / height);
            list.color = WHITE;
            list.sprite(
                name,
                image.x + image.width / 2.0,
                image.y + image.height / 2.0,
                width * fit,
                height * fit,
                0.0,
            );
            list.color = rgba(0x454545ff);
            list.push(crate::graphics::draw::Primitive::Polyline {
                points: vec![
                    [image.x, image.y],
                    [image.x + image.width, image.y],
                    [image.x + image.width, image.y + image.height],
                    [image.x, image.y + image.height],
                ],
                stroke: 4.0 * self.scale,
                closed: true,
            });
            let map = slot
                .map()
                .map_or_else(|| bundle.get("unknown").unwrap(), |map| map.name());
            let current = saves.get_current().map(|slot| slot.id);
            let lines = [
                bundle.format("save.map", &[&format!("[lightgray]{map}")]),
                format!(
                    "{} /[lightgray] {}",
                    bundle.get(&slot.mode().name_key()).unwrap(),
                    bundle.format("save.wave", &[&format!("[lightgray]{}", slot.wave())])
                ),
                bundle.format(
                    "save.autosave",
                    &[&format!(
                        "[lightgray]{}",
                        bundle
                            .get(if slot.is_autosave(settings) {
                                "on"
                            } else {
                                "off"
                            })
                            .unwrap()
                    )],
                ),
                bundle.format(
                    "save.playtime",
                    &[&format!(
                        "[lightgray]{}",
                        slot.play_time(current, saves.get_total_playtime())
                    )],
                ),
                format!("[lightgray]{}", date(slot.timestamp())),
            ];
            list.color = WHITE;
            for (line, text) in lines.into_iter().enumerate() {
                list.text_wrapped(
                    text,
                    [
                        card.x + 176.0 * self.scale,
                        card.y + 168.0 * self.scale - line as f32 * 28.0 * self.scale,
                    ],
                    260.0 * self.scale,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
            }
        }
        if slots.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@save.none"),
                [self.width / 2.0, self.height / 2.0],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.draw_button(list, styles, bundle, self.back(), "@back", Hit::Back, true);
        self.draw_button(
            list,
            styles,
            bundle,
            self.extra(),
            if self.kind == SaveDialogKind::Save {
                "@save.new"
            } else {
                "@save.import"
            },
            Hit::Extra,
            true,
        );
        if let Some(popup) = &self.popup {
            list.color = rgba(0x000000e6);
            list.rect(0.0, 0.0, self.width, self.height);
            let (title, message) = match popup {
                Popup::Confirm { title, message, .. } => (title.as_str(), message.as_str()),
                Popup::Name { slot, .. } => {
                    if slot.is_some() {
                        ("@save.rename", "@save.rename.text")
                    } else {
                        ("@save", "@save.newslot")
                    }
                }
                Popup::Info(message) => ("", message.as_str()),
            };
            list.color = rgba(0xffd37fff);
            list.text(
                bundle.resolve(title),
                [self.width / 2.0, self.height / 2.0 + 104.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                self.width / 2.0 - 200.0 * self.scale,
                self.height / 2.0 + 78.0 * self.scale,
                400.0 * self.scale,
                4.0 * self.scale,
            );
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(message),
                [self.width / 2.0, self.height / 2.0 + 57.0 * self.scale],
                400.0 * self.scale,
                self.scale,
                align::CENTER | align::TOP,
                FontKind::Default,
            );
            if let Popup::Name { value, .. } = popup {
                let field = self.name_field();
                styles
                    .get("defaultField")
                    .drawable("background")
                    .unwrap()
                    .draw(list, field, self.scale, 1.0);
                list.color = WHITE;
                list.text(
                    value,
                    [field.x + 4.0 * self.scale, field.y + 25.0 * self.scale],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            if !matches!(popup, Popup::Info(_)) {
                self.draw_button(
                    list,
                    styles,
                    bundle,
                    self.popup_button(false),
                    "@cancel",
                    Hit::Cancel,
                    true,
                );
            }
            self.draw_button(
                list,
                styles,
                bundle,
                self.popup_button(true),
                "@ok",
                Hit::Accept,
                !matches!(popup,Popup::Name{value,..}if value.is_empty()),
            );
        }
        list.reset();
    }
}
fn append_text(value: &mut String, text: &str, max_length: usize) {
    for character in text.chars().filter(|character| !character.is_control()) {
        if value.encode_utf16().count() + character.len_utf16() > max_length {
            break;
        }
        value.push(character);
    }
}
