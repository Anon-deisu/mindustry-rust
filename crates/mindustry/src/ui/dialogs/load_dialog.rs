// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
//! Slot selection borrows the single Saves store. Runtime load/save and native file chooser commands
//! must be executed by the application's real SaveBackend before operation completion is reported.
use crate::ui::{
    Bundle, Styles, UiInput,
    border_image::BorderImage,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::{MenuAssetSource, PaneGesture, pane_bounds},
    fonts::icon_code,
};
use crate::{
    arc::settings::Settings,
    arc::scene::ui::{
        scroll_pane::{DrawableMetrics, ScrollPane},
        text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
        tooltip::{Tooltip, TooltipTarget},
    },
    arc::util::strings::strip_colors,
    game::{Gamemode, SaveSlot, Saves},
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
};
use std::{cell::OnceCell, time::{Duration, Instant}};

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
    AssetsList,
    Mode(Gamemode),
    Accept,
    Cancel,
}
struct SlotCard {
    id: i32,
    bounds: Bounds,
    heading: f32,
    metadata: [(String, f32); 5],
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
    MissingAssets {
        assets: Vec<String>,
        collapsed: bool,
        openness: f32,
        scroll: ScrollPane,
    },
}

impl Popup {
    fn labels(&self) -> (&str, &str) {
        match self {
            Self::Confirm { title, message, .. } => (title, message),
            Self::Name { slot: Some(_), .. } => ("@save.rename", "@save.rename.text"),
            Self::Name { slot: None, .. } => ("@save", "@save.newslot"),
            Self::Info(message) => ("", message),
            Self::MissingAssets { .. } => ("@save.assets.missing", "@save.assets.missing.info"),
        }
    }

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
    pane: Bounds,
    scroll: ScrollPane,
    gesture: Option<(PaneGesture, UiInput)>,
    cards: Vec<SlotCard>,
    mode_tips: OnceCell<Vec<Tooltip>>,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    search_editor: TextField,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
    popup: Option<Popup>,
    import_warning: bool,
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
            pane: Bounds::default(),
            scroll: ScrollPane { disable: [true, false], ..ScrollPane::default() },
            gesture: None,
            cards: Vec::new(),
            mode_tips: OnceCell::new(),
            pointer: [0.0, 0.0],
            pressed: None,
            search_editor: TextField::default(),
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
            popup: None,
            import_warning: false,
            delayed: None,
            busy: None,
        }
    }
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * self.scale,
                min_height: region.height * self.scale,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
            scroll.style.v_scroll = Some(metric("scroll"));
            scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        }
    }
    pub fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }
    pub fn tooltip_targets(&self, bundle: &Bundle) -> Vec<TooltipTarget> {
        if !self.shown || self.is_busy() || self.popup.is_some() {
            return Vec::new();
        }
        let tips = self.mode_tips.get_or_init(|| {
            self.modes().into_iter().map(|(mode, _)| {
                Tooltip::new(bundle.get(&mode.name_key()).unwrap())
            }).collect()
        });
        tips.iter().enumerate().map(|(i, tip)| TooltipTarget {
            tooltip: tip.clone(),
            bounds: self.mode_button(i),
        }).collect()
    }
    pub(in crate::ui) fn act(&mut self, delta_seconds: f32) {
        if self.shown {
            self.scroll.act(delta_seconds);
            if let Some(Popup::MissingAssets { collapsed, openness, scroll, .. }) = &mut self.popup {
                scroll.act(delta_seconds);
                *openness = (*openness
                    + if *collapsed { -delta_seconds / 0.3 } else { delta_seconds / 0.3 })
                    .clamp(0.0, 1.0);
            }
        }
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
        let name_bounds = self.popup.as_ref().map(|popup| {
            let panel = self.popup_panel(popup, bundle, metrics);
            Bounds::new(
                self.width / 2.0 - 200.0 * self.scale,
                panel.y + 70.0 * self.scale,
                400.0 * self.scale, 50.0 * self.scale,
            )
        });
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
            prepare(field, name_bounds.unwrap());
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
            self.pressed = None;
            self.cards.clear();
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
        self.import_warning = false;
        self.popup = None;
        self.search_string.clear();
        self.setup();
        self.search_editor.set_focused(!self.mobile);
    }
    pub(super) fn setup(&mut self) {
        // setup() replaces the widget, including after Add. Only show() clears
        // the filter and gives the new search field desktop keyboard focus.
        self.search_editor = TextField::default();
        self.hidden.clear();
        self.pressed = None;
        self.gesture = None;
        self.cards.clear();
        self.mode_tips.take();
        self.scroll = ScrollPane {
            disable: [true, false],
            style: self.scroll.style,
            ..ScrollPane::default()
        };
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
    fn columns(&self) -> usize {
        ((self.width / (470.0 * self.scale)) as usize).max(1)
    }
    fn layout_slots(
        &mut self,
        saves: &Saves,
        settings: &Settings,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        date: &mut impl FnMut(i64) -> String,
    ) {
        let s = self.scale;
        let columns = self.columns();
        let current = saves.get_current().map(|slot| slot.id);
        self.cards.clear();
        for id in self.visible_slots(saves, settings) {
            let slot = saves.slot(id);
            let unknown = bundle.resolve("@unknown");
            let map = slot.map().map_or(unknown, |map| map.tag("name", unknown));
            let autosave = bundle.get(if slot.is_autosave(settings) { "on" } else { "off" }).unwrap();
            let metadata = [
                bundle.format("save.map", &[&format!("[lightgray]{map}")]),
                format!(
                    "{} /[lightgray] {}",
                    bundle.get(&slot.mode().name_key()).unwrap(),
                    bundle.format("save.wave", &[&format!("[lightgray]{}", slot.wave())])
                ),
                bundle.format("save.autosave", &[&format!("[lightgray]{autosave}")]),
                bundle.format(
                    "save.playtime",
                    &[&format!("[lightgray]{}", slot.play_time(current, saves.get_total_playtime()))],
                ),
                format!("[lightgray]{}", date(slot.timestamp())),
            ].map(|text| {
                let height = metrics.wrapped_height(&text, FontKind::Default, s, 280.0 * s);
                (text, height - 2.0 * s)
            });
            let heading = metrics.wrapped_height(slot.name(settings), FontKind::Default, s, 230.0 * s)
                .max(40.0 * s);
            let body = metadata.iter().map(|(_, height)| height).sum::<f32>().max(160.0 * s);
            self.cards.push(SlotCard {
                id,
                bounds: Bounds::new(0.0, 0.0, 446.0 * s, 20.0 * s + heading + body),
                heading,
                metadata,
            });
        }
        // Table gives each row its tallest preferred height. Both the four
        // child buttons and the main click target use the resulting bounds.
        let mut height = 0.0;
        for row in self.cards.chunks_mut(columns) {
            let tallest = row.iter().map(|card| card.bounds.height).fold(0.0, f32::max);
            for (column, card) in row.iter_mut().enumerate() {
                card.bounds.x = column as f32 * 458.0 * s;
                card.bounds.y = -height - 4.0 * s - (tallest + card.bounds.height) / 2.0;
            }
            height += tallest + 8.0 * s;
        }
        let width = if self.cards.is_empty() {
            metrics.width(bundle.resolve("@save.none"), FontKind::Default, s)
        } else {
            columns.min(self.cards.len()) as f32 * 458.0 * s
        };
        let pane_height = (self.height - 212.0 * s).max(0.0);
        let bar_width = if height > pane_height {
            self.scroll.style.v_scroll.unwrap().min_width.max(self.scroll.style.v_knob.unwrap().min_width)
        } else {
            0.0
        };
        let pane_width = (width + 44.0 * s + bar_width).min(self.width - 12.0 * s);
        self.pane = Bounds::new((self.width - pane_width) / 2.0, 82.0 * s, pane_width, pane_height);
        let previous_max = self.scroll.max[1];
        self.scroll.layout(pane_width, pane_height, [width + 44.0 * s, height]);
        if self.scroll.max[1] < previous_max {
            let limit = self.scroll.max[1];
            self.scroll.amount[1] = self.scroll.amount[1].min(limit);
            self.scroll.visual_amount[1] = self.scroll.visual_amount[1].min(limit);
        }
        self.scroll.prepare_draw();
        let [dx, dy] = self.scroll.widget_position();
        let x = self.pane.x + dx + (self.scroll.widget_size[0] - width) / 2.0 + 2.0 * s;
        let top = self.pane.y + dy + (self.scroll.widget_size[1] + height) / 2.0;
        for card in &mut self.cards {
            card.bounds.x += x;
            card.bounds.y += top;
        }
    }
    fn child_button(&self, card: &SlotCard, index: usize) -> Bounds {
        Bounds::new(
            card.bounds.x + card.bounds.width - (4 - index) as f32 * 40.0 * self.scale,
            card.bounds.y + card.bounds.height - card.heading / 2.0 - 30.0 * self.scale,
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
    fn missing_assets_list_height(&self, assets: &[String], openness: f32) -> f32 {
        (assets.len() as f32 * 24.0 + 28.0).min(300.0) * openness * self.scale
    }
    fn missing_assets_list_bounds(&self, panel: Bounds, assets: &[String], openness: f32) -> Bounds {
        let height = self.missing_assets_list_height(assets, openness);
        Bounds::new(
            panel.x + 12.0 * self.scale,
            panel.y + 74.0 * self.scale,
            panel.width - 24.0 * self.scale,
            height,
        )
    }
    fn popup_panel(&self, popup: &Popup, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let s = self.scale;
        let (width, padding, rows) = match popup {
            Popup::Confirm { .. } => (self.confirm_width(), 20.0, 126.0),
            Popup::Name { .. } => (400.0 * s, 20.0, 178.0),
            Popup::Info(_) => (400.0 * s, 30.0, 94.0),
            Popup::MissingAssets { assets, openness, .. } => (
                500.0 * s,
                20.0,
                210.0 + (assets.len() as f32 * 24.0 + 28.0).min(300.0) * *openness,
            ),
        };
        let message = bundle.resolve(popup.labels().1);
        let height = rows * s + metrics.wrapped_height(message, FontKind::Default, s, width);
        let panel_width = width + padding * s;
        Bounds::new(
            (self.width - panel_width) / 2.0,
            (self.height - height) / 2.0,
            panel_width,
            height,
        )
    }
    fn popup_button(&self, accept: bool, panel: Bounds) -> Bounds {
        if matches!(self.popup, Some(Popup::MissingAssets { .. })) {
            return Bounds::new(
                if accept { panel.x + panel.width - 122.0 * self.scale } else { panel.x + 12.0 * self.scale },
                panel.y + 8.0 * self.scale,
                if accept { 110.0 } else { 180.0 } * self.scale,
                50.0 * self.scale,
            );
        }
        let (offset, width, height) = match self.popup.as_ref().unwrap() {
            Popup::Confirm { .. } => (if accept { 2.0 } else { -202.0 }, 200.0, 54.0),
            Popup::Name { .. } => (if accept { 4.0 } else { -124.0 }, 120.0, 54.0),
            Popup::Info(_) => (-55.0, 110.0, 50.0),
            Popup::MissingAssets { .. } => unreachable!(),
        };
        Bounds::new(
            self.width / 2.0 + offset * self.scale,
            panel.y + 8.0 * self.scale,
            width * self.scale,
            height * self.scale,
        )
    }
    fn hit(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Option<Hit> {
        if self.is_busy() {
            return None;
        }
        if let Some(popup) = &self.popup {
            let panel = self.popup_panel(popup, bundle, metrics);
            if matches!(popup, Popup::MissingAssets { .. }) {
                if self.popup_button(false, panel).contains(self.pointer[0], self.pointer[1]) {
                    return Some(Hit::AssetsList);
                }
            }
            if !matches!(popup, Popup::Info(_))
                && self
                    .popup_button(false, panel)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Cancel);
            }
            if popup.can_accept()
                && self
                    .popup_button(true, panel)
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
        if let Some(index) = hits.next_back() {
            return Some(Hit::Mode(modes[index].0));
        }
        let viewport = pane_bounds(self.pane, self.scroll.widget_area);
        if viewport.contains(self.pointer[0], self.pointer[1]) {
            for card in &self.cards {
                if !card.bounds.contains(self.pointer[0], self.pointer[1]) {
                    continue;
                }
                for (i, hit) in Self::slot_actions(card.id).into_iter().enumerate() {
                    if self.child_button(card, i).contains(self.pointer[0], self.pointer[1]) {
                        return Some(hit);
                    }
                }
                return Some(Hit::Slot(card.id));
            }
        }
        None
    }
    fn slot_actions(id: i32) -> [Hit; 4] {
        [Hit::Autosave(id), Hit::Delete(id), Hit::Rename(id), Hit::Export(id)]
    }
    /// LoadDialog.runLoadSave: file imports and slot clicks share cautiousLoad
    /// and the existing UI.loadAnd application timer. The slot stays in Saves.
    pub fn run_load_save(
        &mut self,
        id: i32,
        saves: &Saves,
        bundle: &Bundle,
    ) -> Vec<SaveDialogCommand> {
        let missing = saves.slot(id).missing_mods(&self.installed_mods);
        if missing.is_empty() {
            return self.begin(SaveDialogCommand::Load(id));
        }
        // ClientLauncher.handleFileImport can request cautiousLoad without
        // opening the slot browser. Only its missing-mod warning is modal.
        self.import_warning = !self.shown;
        self.shown = true;
        self.popup = Some(Popup::Confirm {
            title: "@warning".into(),
            message: bundle.format("mod.missing", &[&missing.join("\n")]),
            command: SaveDialogCommand::Load(id),
        });
        Vec::new()
    }
    pub fn show_missing_assets(&mut self, assets: Vec<String>) {
        self.shown = true;
        self.import_warning = false;
        self.pressed = None;
        self.gesture = None;
        self.popup = Some(Popup::MissingAssets {
            assets,
            collapsed: true,
            openness: 0.0,
            scroll: ScrollPane { disable: [true, false], ..ScrollPane::default() },
        });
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
    fn close_popup(&mut self) -> Option<Popup> {
        self.pressed = None;
        if std::mem::take(&mut self.import_warning) {
            self.shown = false;
        }
        self.popup.take()
    }
    fn confirm(&mut self, saves: &Saves, settings: &mut Settings) -> Vec<SaveDialogCommand> {
        match self.close_popup().unwrap() {
            Popup::Confirm { command, .. } => self.begin(command),
            Popup::Name { slot, field } => {
                let name = field.text().unwrap();
                if let Some(id) = slot {
                    saves.slot(id).set_name(name, settings);
                    self.cards.clear();
                    vec![SaveDialogCommand::PersistSettings]
                } else {
                    self.begin(SaveDialogCommand::Add(name))
                }
            }
            Popup::Info(_) => Vec::new(),
            Popup::MissingAssets { .. } => Vec::new(),
        }
    }
    /// Called for the native Enter key while the original text/confirm dialog has keyboard focus.
    pub fn enter(&mut self, saves: &Saves, settings: &mut Settings) -> Vec<SaveDialogCommand> {
        match &self.popup {
            Some(popup) if popup.can_accept() => self.confirm(saves, settings),
            _ => Vec::new(),
        }
    }
    pub(in crate::ui) fn confirming(&self) -> bool {
        // An external-file warning already occupies the single shown dialog.
        !self.import_warning && matches!(self.popup, Some(Popup::Confirm { .. }))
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
            self.pressed = self.hit(bundle, metrics);
        } else if matches!(&event, UiInput::TextField(TextFieldInput::NativeFocusLost)) {
            self.pressed = None;
            self.gesture = None;
            self.scroll.cancel();
            self.scroll.panning = false;
        }
        if self.input_text(&event, metrics) {
            if matches!(event, UiInput::PointerDown) {
                self.pressed = None;
            }
            return Vec::new();
        }
        if matches!(self.popup, Some(Popup::MissingAssets { .. })) {
            let panel = self.popup_panel(self.popup.as_ref().unwrap(), bundle, metrics);
            let list = if let Some(Popup::MissingAssets { assets, openness, .. }) = &self.popup {
                self.missing_assets_list_bounds(panel, assets, *openness)
            } else {
                unreachable!()
            };
            match event {
                UiInput::PointerDown if list.contains(self.pointer[0], self.pointer[1]) => {
                    if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
                        if scroll.pointer_down(self.pointer[0] - list.x, self.pointer[1] - list.y, 0, true) {
                            self.pressed = None;
                        } else if scroll.scroll[1] {
                            scroll.gesture_touch_down();
                            self.gesture = Some((PaneGesture::new(0, self.pointer, 0, Instant::now()), UiInput::PointerUp));
                        }
                    }
                }
                UiInput::PointerMoved { .. } if self.gesture.is_some() => {
                    if let Some((gesture, release)) = &mut self.gesture {
                        if *release == UiInput::PointerUp {
                            if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
                                if let Some([dx, dy]) = gesture.dragged(
                                    self.pointer, 0, Instant::now(), scroll.half_tap_square_size,
                                ) {
                                    scroll.panning = true;
                                    if scroll.pan(dx, dy) { self.pressed = None; }
                                }
                            }
                        }
                    }
                }
                UiInput::Scroll { amount } if list.contains(self.pointer[0], self.pointer[1]) => {
                    if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
                        scroll.wheel(0.0, amount);
                    }
                }
                UiInput::PointerUp if self.pressed == Some(Hit::AssetsList) => {
                    if self.hit(bundle, metrics) == Some(Hit::AssetsList) {
                        if let Some(Popup::MissingAssets { collapsed, .. }) = &mut self.popup {
                            *collapsed = !*collapsed;
                        }
                    }
                    self.pressed = None;
                }
                UiInput::PointerUp if self.gesture.is_some() => {
                    if let Some((mut gesture, _)) = self.gesture.take() {
                        if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
                            if gesture.up(self.pointer, 0, Instant::now(), scroll) {
                                self.pressed = None;
                            }
                            scroll.pointer_up(0);
                        }
                    }
                }
                UiInput::PointerUp if self.pressed == Some(Hit::Accept) => {
                    if self.hit(bundle, metrics) == Some(Hit::Accept) {
                        self.close_popup();
                    }
                    self.pressed = None;
                }
                _ => {}
            }
            return Vec::new();
        }
        let pane = self.pane;
        if self.gesture.as_ref().is_some_and(|(_, release)| release == &event) {
            let (mut gesture, _) = self.gesture.take().unwrap();
            if gesture.up(self.pointer, 0, Instant::now(), &mut self.scroll) {
                self.pressed = None;
            }
        }
        match event {
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                if self.popup.is_none() =>
            {
                let [x, y] = self.pointer;
                if pane.contains(x, y) {
                    // The knob capture listener is left-only. The pane's
                    // ElementGestureListener accepts every mouse button.
                    let left = matches!(event, UiInput::PointerDown);
                    if self.scroll.pointer_down(x - pane.x, y - pane.y, 0, left) {
                        self.pressed = None;
                    } else if self.scroll.scroll[1] && !self.scroll.is_dragging() {
                        let release = match event {
                            UiInput::PointerRightDown => UiInput::PointerRightUp,
                            UiInput::PointerMiddleDown => UiInput::PointerMiddleUp,
                            _ => UiInput::PointerUp,
                        };
                        self.scroll.gesture_touch_down();
                        self.gesture = Some((PaneGesture::new(0, self.pointer, 0, Instant::now()), release));
                    }
                }
            }
            UiInput::PointerMoved { x, y } if self.popup.is_none() => {
                if let Some((gesture, _)) = &mut self.gesture {
                    if let Some([dx, dy]) = gesture.dragged(
                        self.pointer, 0, Instant::now(), self.scroll.half_tap_square_size,
                    ) {
                        self.scroll.panning = true;
                        if self.scroll.pan(dx, dy) {
                            self.pressed = None;
                        }
                    }
                } else {
                    self.scroll.pointer_dragged(x - pane.x, y - pane.y, 0);
                }
            }
            UiInput::KeyEscape => {
                if self.close_popup().is_none() {
                    self.shown = false;
                }
            }
            UiInput::PointerUp => {
                self.scroll.pointer_up(0);
                let pressed = self.pressed.take();
                if pressed == self.hit(bundle, metrics) {
                    *clicked |= pressed.is_some();
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Cancel) => { self.close_popup(); }
                        Some(Hit::Accept) => return self.confirm(saves, settings),
                        Some(Hit::Extra) => {
                            if self.kind == SaveDialogKind::Save {
                                self.popup = Some(Popup::name(None, "", metrics));
                            } else {
                                return vec![SaveDialogCommand::Import];
                            }
                        }
                        Some(Hit::Mode(mode)) => {
                            self.cards.clear();
                            if let Some(index) =
                                self.hidden.iter().position(|hidden| *hidden == mode)
                            {
                                self.hidden.remove(index);
                            } else {
                                self.hidden.push(mode);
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
                self.scroll.wheel(0.0, amount);
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn update(&mut self, _is_menu: bool) -> Vec<SaveDialogCommand> {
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
        if matches!(command, SaveDialogCommand::Delete(_) | SaveDialogCommand::Import) {
            self.cards.clear();
            self.pressed = None;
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
        } else if self.pressed == Some(hit) && bounds.contains(self.pointer[0], self.pointer[1]) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1])
            && (self.popup.is_none() || matches!(hit, Hit::Cancel | Hit::Accept))
        {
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
        let icon = match hit {
            Hit::Back => Some("left"),
            Hit::Extra => Some("add"),
            Hit::Accept if matches!(self.popup, Some(Popup::Confirm { .. })) => Some("ok"),
            Hit::Cancel if matches!(self.popup, Some(Popup::Confirm { .. })) => Some("cancel"),
            _ => None,
        };
        if let Some(icon) = icon {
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
        if self.import_warning {
            self.draw_popup(list, bundle, styles, metrics);
            list.reset();
            return;
        }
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
            let color = if self.pressed == Some(Hit::Mode(mode)) && bounds.contains(self.pointer[0], self.pointer[1]) {
                "imageDownColor"
            } else if self.hidden.contains(&mode) {
                "imageUpColor"
            } else {
                "imageCheckedColor"
            };
            list.color = styles.get("emptyTogglei").color(color).unwrap();
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 30.0 * self.scale, bounds.y + 30.0 * self.scale],
            );
        }
        self.layout_slots(saves, settings, bundle, metrics, &mut date);
        let pane = self.pane;
        let viewport = pane_bounds(pane, self.scroll.widget_area);
        let hover = self.hit(bundle, metrics);
        let over_pane = self.popup.is_none() && !self.is_busy()
            && viewport.contains(self.pointer[0], self.pointer[1]);
        list.push_clip(viewport.rect());
        for entry in &self.cards {
            let card = entry.bounds;
            let slot = saves.slot(entry.id);
            let over = over_pane && card.contains(self.pointer[0], self.pointer[1]);
            let state = if over && self.pressed == Some(Hit::Slot(entry.id)) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles.get("grayt").drawable(state).unwrap().draw(list, card, self.scale, 1.0);
            let top = card.y + card.height - 10.0 * self.scale;
            list.color = rgba(0xffd37fff);
            list.text_wrapped(
                slot.name(settings),
                [card.x + 10.0 * self.scale, top - entry.heading / 2.0],
                230.0 * self.scale,
                self.scale,
                align::LEFT,
                FontKind::Default,
            );
            for (i, hit) in Self::slot_actions(entry.id).into_iter().enumerate() {
                let bounds = self.child_button(entry, i);
                let (icon, checked) = match hit {
                    Hit::Autosave(_) => ("save", Some(slot.is_autosave(settings))),
                    Hit::Delete(_) => ("trash", None),
                    Hit::Rename(_) => ("pencil", None),
                    Hit::Export(_) => ("export", None),
                    _ => unreachable!(),
                };
                let style = styles.get(if checked.is_some() { "emptyTogglei" } else { "emptyi" });
                let state = if hover == Some(hit) && self.pressed == Some(hit) {
                    "imageDownColor"
                } else if checked == Some(true) {
                    "imageCheckedColor"
                } else if checked.is_none() && hover == Some(hit) {
                    "imageOverColor"
                } else {
                    "imageUpColor"
                };
                list.color = style.color(state).unwrap();
                crate::ui::icon_draw::centered(
                    list, icon_code(icon).unwrap(),
                    [bounds.x + 20.0 * self.scale, bounds.y + 20.0 * self.scale],
                );
            }
            let mut text_y = top - entry.heading;
            let image = Bounds::new(
                card.x + 10.0 * self.scale,
                (text_y + card.y + 10.0 * self.scale) / 2.0 - 80.0 * self.scale,
                160.0 * self.scale,
                160.0 * self.scale,
            );
            let region = preview(slot);
            let (name, width, height) = region
                .as_ref()
                .map(|region| (region.name.as_str(), region.width, region.height))
                .unwrap_or(("nomap", 1.0, 1.0));
            BorderImage::fit(image, width, height, 4.0 * self.scale).draw(list, name);
            list.color = WHITE;
            for (text, height) in &entry.metadata {
                list.text_wrapped(
                    text.as_str(),
                    [card.x + 176.0 * self.scale, text_y],
                    280.0 * self.scale,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
                text_y -= height;
            }
        }
        if self.cards.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@save.none"),
                [viewport.x + viewport.width / 2.0, viewport.y + viewport.height / 2.0],
                self.scale,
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
                    list, pane_bounds(pane, rect), self.scale, self.scroll.draw_alpha(),
                );
            }
        }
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
        self.draw_popup(list, bundle, styles, metrics);
        list.reset();
    }
    fn draw_popup(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        if let Some(Popup::MissingAssets { assets, collapsed, openness, .. }) = &self.popup {
            let panel = self.popup_panel(self.popup.as_ref().unwrap(), bundle, metrics);
            let list_bounds = self.missing_assets_list_bounds(panel, assets, *openness);
            let toggle = self.popup_button(false, panel);
            let ok = self.popup_button(true, panel);
            let assets = assets.clone();
            let collapsed = *collapsed;
            let s = self.scale;
            let style = styles.get("defaultDialog");
            style.drawable("stageBackground").unwrap().draw(
                list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0,
            );
            style.drawable("background").unwrap().draw(list, panel, s, 1.0);
            let top = panel.y + panel.height;
            let center = self.width / 2.0;
            list.color = style.color("titleFontColor").unwrap();
            list.text(bundle.resolve("@save.assets.missing"), [center, top - 24.0 * s], s, 0.0,
                align::CENTER, FontKind::Default);
            list.rect(panel.x + 4.0 * s, top - 48.0 * s, panel.width - 8.0 * s, 3.0 * s);
            list.color = WHITE;
            list.text_wrapped(bundle.resolve("@save.assets.missing.info"), [center, top - 54.0 * s],
                500.0 * s, s, align::CENTER | align::TOP, FontKind::Default);
            self.draw_button(list, styles, bundle, toggle, "@save.assets.missing.list", Hit::AssetsList, true);
            self.draw_button(list, styles, bundle, ok, "@ok", Hit::Accept, true);
            if let Some(Popup::MissingAssets { scroll, .. }) = &mut self.popup {
                scroll.layout(list_bounds.width, list_bounds.height,
                    [list_bounds.width, assets.len() as f32 * 24.0 * s + 28.0 * s]);
                scroll.prepare_draw();
                if list_bounds.height > 0.0 {
                    list.push_clip(list_bounds.rect());
                    let [dx, dy] = scroll.widget_position();
                    for (index, asset) in assets.iter().enumerate() {
                        list.color = WHITE;
                        list.text_wrapped(asset, [list_bounds.x + 14.0 * s + dx,
                            list_bounds.y + list_bounds.height - (18.0 + index as f32 * 24.0) * s + dy],
                            list_bounds.width - 28.0 * s, s, align::LEFT, FontKind::Default);
                    }
                    list.pop_clip();
                }
                if scroll.scroll[1] {
                    let style = styles.get("defaultPane");
                    for (key, rect) in [("vScroll", scroll.v_scroll_bounds), ("vScrollKnob", scroll.v_knob_bounds)] {
                        style.drawable(key).unwrap().draw(list,
                            Bounds::new(list_bounds.x + rect.x, list_bounds.y + rect.y, rect.width, rect.height),
                            s, scroll.draw_alpha());
                    }
                }
            }
            let toggle_state = if collapsed { "checked" } else { "up" };
            styles.get("togglet").drawable(toggle_state).unwrap().draw(list, toggle, s, 1.0);
            list.color = WHITE;
            list.text(bundle.resolve("@save.assets.missing.list"),
                [toggle.x + toggle.width / 2.0, toggle.y + toggle.height / 2.0],
                s, 0.0, align::CENTER, FontKind::Default);
            list.reset();
            return;
        }
        if let Some(popup) = &self.popup {
            let panel = self.popup_panel(popup, bundle, metrics);
            let (title, message) = popup.labels();
            let s = self.scale;
            let style = styles.get("defaultDialog");
            style.drawable("stageBackground").unwrap().draw(
                list, Bounds::new(0.0, 0.0, self.width, self.height), s, 1.0,
            );
            style.drawable("background").unwrap().draw(list, panel, s, 1.0);
            let top = panel.y + panel.height;
            let center = self.width / 2.0;
            list.color = style.color("titleFontColor").unwrap();
            let (text_y, width) = match popup {
                Popup::Confirm { .. } => {
                    list.text(bundle.resolve(title), [center, top - 24.0 * s], s, 0.0,
                        align::CENTER, FontKind::Default);
                    list.rect(panel.x + 4.0 * s, top - 48.0 * s, panel.width - 8.0 * s, 3.0 * s);
                    (top - 54.0 * s, self.confirm_width())
                }
                Popup::Name { .. } => {
                    list.text(bundle.resolve(title), [panel.x + 10.0 * s, top - 22.0 * s], s, 0.0,
                        align::LEFT, FontKind::Default);
                    list.rect(center - 200.0 * s, top - 44.0 * s, 400.0 * s, 4.0 * s);
                    (top - 50.0 * s, 400.0 * s)
                }
                Popup::Info(_) => (top - 18.0 * s, 400.0 * s),
                Popup::MissingAssets { .. } => unreachable!(),
            };
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(message),
                [center, text_y],
                width,
                s,
                align::CENTER | align::TOP,
                FontKind::Default,
            );
            if !matches!(popup, Popup::Info(_)) {
                self.draw_button(
                    list,
                    styles,
                    bundle,
                    self.popup_button(false, panel),
                    "@cancel",
                    Hit::Cancel,
                    true,
                );
            }
            self.draw_button(
                list,
                styles,
                bundle,
                self.popup_button(true, panel),
                "@ok",
                Hit::Accept,
                popup.can_accept(),
            );
            if let Some(Popup::Name { field, .. }) = &mut self.popup {
                field.draw(list, metrics, 1.0);
            }
        }
    }
}
