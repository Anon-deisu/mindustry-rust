// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
//! Slot selection borrows the single Saves store. Runtime load/save and native file chooser commands
//! must be executed by the application's real SaveBackend before operation completion is reported.
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::MenuAssetSource,
    fonts::icon_code,
};
use crate::{
    arc::settings::Settings,
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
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
    Accept,
    Cancel,
}
enum Popup {
    Confirm {
        title: String,
        message: String,
        command: SaveDialogCommand,
    },
    Name {
        slot: Option<i32>,
        field: Box<TextField>,
    },
    Info(String),
}

impl Popup {
    fn name(slot: Option<i32>, initial: &str, metrics: &impl TextMetrics) -> Self {
        // UI.showTextInput sets the limit after constructing the field with its default text.
        let mut field = TextField::new(initial, metrics);
        field.max_length = if slot.is_some() { 32 } else { 30 };
        field.set_cursor_position(field.text_utf16().len());
        field.set_focused(true);
        Self::Name { slot, field: Box::new(field) }
    }

    fn can_accept(&self) -> bool {
        match self {
            // A native IME preedit is the field's temporary selection, not an accepted name.
            Self::Name { field, .. } => {
                field.composition.is_none() && !field.text_utf16().is_empty()
            }
            _ => true,
        }
    }
}

pub struct LoadDialog {
    pub shown: bool,
    pub kind: SaveDialogKind,
    pub search_string: String,
    pub hidden: Vec<Gamemode>,
    pub installed_mods: Vec<String>,
    pub(crate) mobile: bool,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    search_editor: TextField,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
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
            mobile: false,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            search_editor: TextField::default(),
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
            popup: None,
            delayed: None,
            busy: None,
        }
    }
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.is_busy() { return None; }
        let editor = match &self.popup {
            None => &self.search_editor,
            Some(Popup::Name { field, .. }) => field.as_ref(),
            _ => return None,
        };
        editor.focused().then(|| editor.instance_id())
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search_editor.cancel_native_repeat(field_id);
        if let Some(Popup::Name { field, .. }) = &mut self.popup {
            field.cancel_native_repeat(field_id);
        }
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    fn prepare_text(&mut self, metrics: &impl TextMetrics, bundle: &Bundle) {
        let search_bounds = self.search();
        let name_bounds = self.name_field();
        let enabled = self.shown && !self.is_busy();
        let pointer = UiInput::PointerMoved { x: self.pointer[0], y: self.pointer[1] };
        let prepare = |field: &mut TextField, bounds| {
            field.scale = self.scale;
            field.style = self.field_style.clone();
            field.disabled = !enabled;
            field.set_bounds(bounds, metrics);
            field.input(&pointer, metrics);
        };
        self.search_editor.max_length = 50;
        self.search_editor.message_text = Some(bundle.resolve("@save.search").into());
        prepare(&mut self.search_editor, search_bounds);
        if let Some(Popup::Name { field, .. }) = &mut self.popup {
            prepare(field, name_bounds);
        }
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        if !self.shown || self.is_busy() { return false; }
        let field = match &mut self.popup {
            None => &mut self.search_editor,
            Some(Popup::Name { field, .. }) => field.as_mut(),
            _ => return false,
        };
        let response = field.input(event, metrics);
        // UI.update clears keyboard focus on a left press outside the text field.
        if matches!(event, UiInput::PointerDown) && !response.handled && field.focused() {
            field.text_input(&TextFieldInput::NativeFocusLost, metrics);
            field.set_focused(false);
        }
        if response.changed && self.popup.is_none() {
            self.search_string = self.search_editor.text().unwrap();
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {},
                // Arc's onscreen keyboard is mobile-only. Tab stays on this
                // dialog's sole field; disabling desktop IME would strand it.
                TextFieldCommand::TraverseFocus { .. } => {
                    if self.mobile {
                        self.text_commands.push(TextFieldCommand::OnscreenKeyboard(false));
                    }
                }
                command => self.text_commands.push(command),
            }
        }
        response.handled
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.pressed = None;
        self.popup = None;
        self.search_string.clear();
        self.setup();
        self.search_editor.set_focused(!self.mobile);
    }
    fn setup(&mut self) {
        // setup() replaces the widget, including after Add. Only show() clears
        // the filter and gives the new search field desktop keyboard focus.
        self.search_editor = TextField::default();
        self.hidden.clear();
        self.scroll = 0.0;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        if self.shown && self.popup.is_none() {
            self.setup();
        }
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
    // LoadDialog.rebuild keeps the pane, but deleting a slot or renaming it
    // out of the search results can remove the last row.
    fn clamp_scroll(&mut self, slot_count: usize) {
        let height = slot_count.div_ceil(self.columns()) as f32 * 236.0 * self.scale;
        self.scroll = self.scroll.clamp(0.0, (height - self.pane().height).max(0.0));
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
    fn confirm_width(&self) -> f32 {
        self.scale * if self.mobile { 400.0 } else { 500.0 }
    }
    // Overwrite, delete and missing mods all use UI.showConfirm. Measure the
    // localized message for both the panel and its two 200 x 54 buttons.
    fn confirm_panel(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Option<Bounds> {
        let Popup::Confirm { message, .. } = self.popup.as_ref()? else {
            return None;
        };
        let s = self.scale;
        let width = self.confirm_width();
        let height = 126.0 * s
            + metrics.wrapped_height(bundle.resolve(message), FontKind::Default, s, width);
        let panel_width = width + 20.0 * s;
        Some(Bounds::new(
            (self.width - panel_width) / 2.0,
            (self.height - height) / 2.0,
            panel_width,
            height,
        ))
    }
    fn popup_button(&self, accept: bool, confirmation: Option<Bounds>) -> Bounds {
        if let Some(panel) = confirmation {
            let offset = if accept { 2.0 } else { -202.0 };
            return Bounds::new(
                self.width / 2.0 + offset * self.scale,
                panel.y + 8.0 * self.scale,
                200.0 * self.scale,
                54.0 * self.scale,
            );
        }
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
    fn hit(
        &mut self,
        saves: &Saves,
        settings: &Settings,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Option<Hit> {
        if self.is_busy() {
            return None;
        }
        if let Some(popup) = &self.popup {
            let confirmation = self.confirm_panel(bundle, metrics);
            if !matches!(popup, Popup::Info(_))
                && self
                    .popup_button(false, confirmation)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Cancel);
            }
            if popup.can_accept()
                && self
                    .popup_button(true, confirmation)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Accept);
            }
            return None;
        }
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Back);
        }
        if self.extra().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Extra);
        }
        let modes = self.modes();
        let mut hits = (0..modes.len()).filter(|&index| {
            self.mode_button(index).contains(self.pointer[0], self.pointer[1])
        });
        // Arc Group.hit checks the last drawn child first where mode buttons overlap.
        let mode_index = match self.kind {
            SaveDialogKind::Load => hits.next_back(),
            SaveDialogKind::Save => hits.next(),
        };
        if let Some(index) = mode_index {
            return Some(Hit::Mode(modes[index].0));
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            let slots = self.visible_slots(saves, settings);
            self.clamp_scroll(slots.len());
            for (index, id) in slots.into_iter().enumerate() {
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
    /// LoadDialog.runLoadSave: file imports and slot clicks share cautiousLoad
    /// and the existing UI.loadAnd application timer. The slot stays in Saves.
    pub fn run_load_save(
        &mut self,
        id: i32,
        saves: &Saves,
        bundle: &Bundle,
    ) -> Vec<SaveDialogCommand> {
        self.shown = true;
        let missing = saves.slot(id).missing_mods(&self.installed_mods);
        if missing.is_empty() {
            return self.begin(SaveDialogCommand::Load(id));
        }
        self.popup = Some(Popup::Confirm {
            title: "@warning".into(),
            message: bundle.format("mod.missing", &[&missing.join("\n")]),
            command: SaveDialogCommand::Load(id),
        });
        Vec::new()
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
        self.pressed = None;
        match self.popup.take().unwrap() {
            Popup::Confirm { command, .. } => self.begin(command),
            Popup::Name { slot, field } => {
                let name = field.text().unwrap();
                if let Some(id) = slot {
                    saves.slot(id).set_name(name, settings);
                    vec![SaveDialogCommand::PersistSettings]
                } else {
                    self.begin(SaveDialogCommand::Add(name))
                }
            }
            Popup::Info(_) => Vec::new(),
        }
    }
    /// Called for the native Enter key while the original text/confirm dialog has keyboard focus.
    pub fn enter(&mut self, saves: &Saves, settings: &mut Settings) -> Vec<SaveDialogCommand> {
        match &self.popup {
            Some(popup) if !matches!(popup, Popup::Info(_)) && popup.can_accept() => {
                self.confirm(saves, settings)
            }
            _ => Vec::new(),
        }
    }
    pub(in crate::ui) fn confirming(&self) -> bool {
        matches!(self.popup, Some(Popup::Confirm { .. }))
    }

    pub fn input(
        &mut self,
        event: UiInput,
        saves: &Saves,
        settings: &mut Settings,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        clicked: &mut bool,
    ) -> Vec<SaveDialogCommand> {
        if let UiInput::PointerMoved { x, y } = &event { self.pointer = [*x, *y]; }
        self.prepare_text(metrics, bundle);
        if matches!(&event, UiInput::KeyEnter | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
        {
            return self.enter(saves, settings);
        }
        if matches!(&event, UiInput::PointerDown) {
            // Hit-test before blur cancels a preedit and changes the OK state.
            self.pressed = self.hit(saves, settings, bundle, metrics);
        }
        if self.input_text(&event, metrics) {
            if matches!(event, UiInput::PointerDown) {
                self.pressed = None;
            }
            return Vec::new();
        }
        match event {
            UiInput::KeyEscape => {
                self.pressed = None;
                if self.popup.take().is_none() {
                    self.shown = false;
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit(saves, settings, bundle, metrics) {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Cancel) => self.popup = None,
                        Some(Hit::Accept) => return self.confirm(saves, settings),
                        Some(Hit::Extra) => {
                            if self.kind == SaveDialogKind::Save {
                                self.popup = Some(Popup::name(None, "", metrics));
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
                            if self.kind == SaveDialogKind::Save {
                                self.scroll = 0.0;
                            }
                        }
                        Some(Hit::Autosave(id)) => {
                            let slot = saves.slot(id);
                            slot.set_autosave(!slot.is_autosave(settings), settings);
                            return vec![SaveDialogCommand::PersistSettings];
                        }
                        Some(Hit::Rename(id)) => {
                            self.popup = Some(Popup::name(
                                Some(id), saves.slot(id).name(settings), metrics,
                            ));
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
                                return self.run_load_save(id, saves, bundle);
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } if self.popup.is_none() => {
                self.scroll += amount * 40.0 * self.scale;
                self.clamp_scroll(self.visible_slots(saves, settings).len());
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
        let mut x = bounds.x + bounds.width / 2.0;
        let y = bounds.y + bounds.height / 2.0;
        if matches!(hit, Hit::Accept | Hit::Cancel)
            && matches!(self.popup, Some(Popup::Confirm { .. }))
        {
            let icon = if hit == Hit::Accept { "ok" } else { "cancel" };
            crate::ui::icon_draw::centered(
                list, icon_code(icon).unwrap(), [bounds.x + 26.0 * self.scale, y],
            );
            x += 10.0 * self.scale;
        }
        list.text(
            bundle.resolve(text),
            [x, y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        saves: &Saves,
        settings: &Settings,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        mut preview: impl FnMut(&SaveSlot) -> Option<TextureRegion>,
        mut date: impl FnMut(i64) -> String,
    ) {
        self.prepare_text(metrics, bundle);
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
        self.search_editor.draw(list, metrics, 1.0);
        list.color = WHITE;
        crate::ui::icon_draw::centered(
            list,
            icon_code("zoom").unwrap(),
            [search.x - 25.0 * self.scale, search.y + 25.0 * self.scale],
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
        self.clamp_scroll(slots.len());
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
            let confirmation = self.confirm_panel(bundle, metrics);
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
            let s = self.scale;
            let (title_y, line, text_y, width) = if let Some(panel) = confirmation {
                let style = styles.get("defaultDialog");
                list.color = WHITE;
                style.drawable("stageBackground").unwrap().draw(
                    list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0,
                );
                style.drawable("background").unwrap().draw(list, panel, s, 1.0);
                let top = panel.y + panel.height;
                (
                    top - 24.0 * s,
                    Bounds::new(panel.x + 4.0 * s, top - 48.0 * s, panel.width - 8.0 * s, 3.0 * s),
                    top - 54.0 * s,
                    self.confirm_width(),
                )
            } else {
                list.color = rgba(0x000000e6);
                list.rect(0.0, 0.0, self.width, self.height);
                let center = self.height / 2.0;
                (
                    center + 104.0 * s,
                    Bounds::new(self.width / 2.0 - 200.0 * s, center + 78.0 * s, 400.0 * s, 4.0 * s),
                    center + 57.0 * s,
                    400.0 * s,
                )
            };
            list.color = rgba(0xffd37fff);
            list.text(
                bundle.resolve(title),
                [self.width / 2.0, title_y],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(line.x, line.y, line.width, line.height);
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(message),
                [self.width / 2.0, text_y],
                width,
                self.scale,
                align::CENTER | align::TOP,
                FontKind::Default,
            );
            if !matches!(popup, Popup::Info(_)) {
                self.draw_button(
                    list,
                    styles,
                    bundle,
                    self.popup_button(false, confirmation),
                    "@cancel",
                    Hit::Cancel,
                    true,
                );
            }
            self.draw_button(
                list,
                styles,
                bundle,
                self.popup_button(true, confirmation),
                "@ok",
                Hit::Accept,
                popup.can_accept(),
            );
            if let Some(Popup::Name { field, .. }) = &mut self.popup {
                field.draw(list, metrics, 1.0);
            }
        }
        list.reset();
    }
}
