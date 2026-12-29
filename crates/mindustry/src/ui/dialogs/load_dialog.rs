// Source: core/src/mindustry/ui/dialogs/LoadDialog.java
// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
// Source: core/src/mindustry/ui/BorderImage.java (fitted preview border)
// Source: Arc/arc-core/src/arc/scene/ui/layout/Collapser.java (missing asset list)
//! Slot selection borrows the single Saves store. Runtime load/save and native file chooser commands
//! must be executed by the application's real SaveBackend before operation completion is reported.
use super::{
    network_widgets::{DialogFields, DialogTooltips},
    settings_menu_dialog::SettingsScroll,
};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE},
    fonts::icon_code,
    fragments::menu_fragment::MenuPlatform,
    menu_builder::MenuAssetSource,
    menus::{MenuCommand, Menus},
    notifications::{MessageDialogs, MessageKind},
};
use crate::{
    arc::scene::ui::tooltip::TooltipTarget,
    arc::settings::Settings,
    arc::util::strings::strip_colors,
    game::{Gamemode, SaveSlot, Saves},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
};

/// The slot list closes before loading. This BaseDialog lives on the modal
/// stack instead, so the world is already playing while the warning is open.
#[derive(Default)]
pub(in crate::ui) struct MissingAssets {
    rows: Vec<String>,
    pub button: Bounds,
    pub expanded: bool,
    animation: f32,
    pane: Bounds,
    content_height: f32,
    max_x: f32,
    offset_x: f32,
    pan_x: Option<f32>,
    scale: f32,
    scroll: SettingsScroll,
}

impl MissingAssets {
    pub fn new(rows: Vec<String>) -> Self {
        Self {
            rows,
            ..Self::default()
        }
    }

    pub fn update(&mut self, delta_seconds: f32) {
        // Arc Collapser advances linearly, including when reversed mid-transition.
        let step = delta_seconds / 0.4;
        self.animation = if self.expanded {
            (self.animation + step).min(1.0)
        } else {
            (self.animation - step).max(0.0)
        };
    }

    pub fn input(&mut self, event: &UiInput, pointer: [f32; 2]) {
        if !self.expanded {
            return;
        }
        let pane = self.pane;
        let height = self.content_height;
        match *event {
            UiInput::PointerDown => {
                let bar = self.scroll.press(pointer, pane, height, self.scale);
                self.pan_x = (!bar && pane.contains(pointer[0], pointer[1])).then_some(pointer[0]);
            }
            UiInput::PointerMoved { x, y } => {
                let dragging = self.scroll.drag(pointer, [x, y], pane, height, self.scale);
                if let Some(start) = self.pan_x {
                    if dragging || (x - start).abs() >= 20.0 {
                        self.offset_x = (self.offset_x + pointer[0] - x).clamp(0.0, self.max_x);
                    }
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                self.pan_x = None;
            }
            UiInput::Scroll { amount } if pane.contains(pointer[0], pointer[1]) => {
                self.scroll.wheel(amount, pane, height);
            }
            _ => {}
        }
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        content: Bounds,
        s: f32,
        info: &str,
    ) -> Bounds {
        self.scale = s;
        let font = FontKind::Default;
        let line = metrics.line_height(font, s);
        let cx = content.x + content.width / 2.0;
        let top = content.y + content.height;
        list.color = Pal::ACCENT;
        list.text(
            bundle.resolve("@save.assets.missing"),
            [cx, top - line / 2.0],
            s,
            0.0,
            align::CENTER,
            font,
        );
        list.rect(
            content.x + 4.0 * s,
            top - line - 7.0 * s,
            content.width - 8.0 * s,
            3.0 * s,
        );
        let width = content.width - 12.0 * s;
        let info_height = metrics.wrapped_height(info, font, s, width);
        let body_height = content.height - line - 11.0 * s;
        let fixed = info_height + 66.0 * s;
        let mut pane_width = 0.0;
        let mut visible = 0.0;
        if self.animation > 0.0 {
            self.content_height = line * self.rows.len() as f32 + 28.0 * s;
            visible = (self.content_height * self.animation).min((body_height - fixed).max(0.0));
            let bar = if visible < self.content_height {
                SettingsScroll::WIDTH * s
            } else {
                0.0
            };
            let preferred = self
                .rows
                .iter()
                .map(|row| metrics.width(row, font, s))
                .fold(0.0, f32::max)
                + 28.0 * s
                + bar;
            pane_width = preferred.min(width);
            self.max_x = preferred - pane_width;
            self.offset_x = self.offset_x.min(self.max_x);
        }
        let bottom = content.y + (body_height - fixed - visible) / 2.0;
        let button_y = bottom + visible + 7.0 * s;
        list.color = WHITE;
        list.text_wrapped(
            info,
            [cx, button_y + 56.0 * s + info_height / 2.0],
            width,
            s,
            align::CENTER,
            font,
        );
        self.button = Bounds::new(cx - 183.0 * s, button_y, 180.0 * s, 50.0 * s);
        self.pane = Bounds::new(cx - pane_width / 2.0, bottom + 2.0 * s, pane_width, visible);
        if visible > 1.0 {
            let pane = self.pane;
            let viewport = Bounds {
                width: SettingsScroll::content_width(pane, self.content_height, s),
                ..pane
            };
            list.push_clip(viewport.rect());
            let mut y = pane.y + visible - 14.0 * s + self.scroll.offset(pane, self.content_height);
            for row in &self.rows {
                list.text(
                    row,
                    [pane.x + 14.0 * s - self.offset_x, y],
                    s,
                    0.0,
                    align::LEFT | align::TOP,
                    font,
                );
                y -= line;
            }
            list.pop_clip();
            self.scroll.draw(list, styles, pane, self.content_height, s);
        }
        Bounds::new(cx + 3.0 * s, button_y, 110.0 * s, 50.0 * s)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveDialogCommand {
    CautiousLoad(i32),
    Load(i32),
    Save(i32),
    Add(String),
    Delete(i32),
    Import,
    Export(i32),
    Rename(i32, String),
}
impl SaveDialogCommand {
    /// SaveDialog.save uses its own five-tick delay; loadAnd uses seven.
    pub fn delay_ticks(&self) -> Option<f32> {
        match self {
            Self::Save(_) => Some(5.0),
            Self::Load(_) | Self::Add(_) => Some(7.0),
            _ => None,
        }
    }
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
}

pub struct LoadDialog {
    pub shown: bool,
    pub kind: SaveDialogKind,
    pub search_string: String,
    pub hidden: Vec<Gamemode>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: SettingsScroll,
    content: Bounds,
    pane: Bounds,
    content_height: f32,
    cards: Vec<(i32, Bounds, f32)>,
    field: DialogFields<1>,
    tooltips: DialogTooltips,
    pointer: [f32; 2],
    pressed: Option<Hit>,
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
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: SettingsScroll::default(),
            content: Bounds::default(),
            pane: Bounds::default(),
            content_height: 0.0,
            cards: Vec::new(),
            field: DialogFields::new([50]),
            tooltips: DialogTooltips::default(),
            pointer: [0.0, 0.0],
            pressed: None,
            busy: None,
        }
    }
    pub fn show(&mut self, mobile: bool) {
        self.shown = true;
        self.search_string.clear();
        self.setup();
        self.field.fields[0].set_focused(!mobile);
    }
    pub fn setup(&mut self) {
        self.hidden.clear();
        self.scroll = SettingsScroll::default();
        self.field = DialogFields::new([50]);
        self.cards.clear();
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        if self.shown {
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
        self.busy.is_some()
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
                            .contains(&self.search_string))
                    && !self.hidden.contains(&slot.mode())
            })
            .collect();
        slots.sort_by(|a, b| b.timestamp().cmp(&a.timestamp()));
        slots.into_iter().map(|slot| slot.id).collect()
    }
    fn columns(&self) -> usize {
        ((self.width / (470.0 * self.scale)) as usize).max(1)
    }
    fn child_button(&self, card: Bounds, index: usize, title_height: f32) -> Bounds {
        Bounds::new(
            card.x + card.width - (4 - index) as f32 * 40.0 * self.scale,
            card.y + card.height - 30.0 * self.scale - title_height / 2.0,
            40.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn modes() -> impl DoubleEndedIterator<Item = (Gamemode, &'static str)> {
        Gamemode::ALL.into_iter().filter_map(|mode| {
            let icon = match mode {
                Gamemode::Survival => "modeSurvival",
                Gamemode::Sandbox => "terrain",
                Gamemode::Attack => "modeAttack",
                Gamemode::Pvp => "modePvp",
                Gamemode::Editor => "modeEditor",
            };
            (mode == Gamemode::Sandbox || icon_code(icon).is_some()).then_some((mode, icon))
        })
    }
    fn mode_button(&self, index: usize) -> Bounds {
        let search = self.field.fields[0].bounds;
        Bounds::new(
            search.x + search.width + (index as f32 * 48.0 - 12.0) * self.scale,
            search.y - 5.0 * self.scale,
            60.0 * self.scale,
            60.0 * self.scale,
        )
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        Self::modes()
            .enumerate()
            .map(|(index, (mode, _))| {
                let bounds = self.mode_button(index);
                self.tooltips
                    .target(index, bounds, bundle.get(&mode.name_key()).unwrap())
            })
            .collect()
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.field.focus_id(if self.shown { &[0] } else { &[] })
    }
    pub fn cancel_native_repeat(&mut self, field: u64) {
        self.field.cancel_native_repeat(field);
    }
    fn footer(&self, extra: bool) -> Bounds {
        let width = (210.0 * self.scale).min((self.width - 18.0 * self.scale) / 2.0);
        let left = self.content.x
            + self.content.width / 2.0
            + if extra {
                3.0 * self.scale
            } else {
                -width - 3.0 * self.scale
            };
        Bounds::new(
            left,
            self.content.y + 6.0 * self.scale,
            width,
            64.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.footer(false).contains(x, y) {
            return Some(Hit::Back);
        }
        if self.footer(true).contains(x, y) {
            return Some(Hit::Extra);
        }
        let mut mode_hit = None;
        for (index, (mode, _)) in Self::modes().enumerate() {
            if self.mode_button(index).contains(x, y) {
                mode_hit = Some(Hit::Mode(mode));
            }
        }
        if mode_hit.is_some() {
            return mode_hit;
        }
        if self.field.fields[0].bounds.contains(x, y) {
            return Some(Hit::Search);
        }
        if self.viewport().contains(x, y) {
            for &(id, card, title_height) in &self.cards {
                if !card.contains(x, y) {
                    continue;
                }
                let buttons = [
                    Hit::Autosave(id),
                    Hit::Delete(id),
                    Hit::Rename(id),
                    Hit::Export(id),
                ];
                for (i, hit) in buttons.into_iter().enumerate() {
                    if self.child_button(card, i, title_height).contains(x, y) {
                        return Some(hit);
                    }
                }
                return Some(Hit::Slot(id));
            }
        }
        None
    }
    fn viewport(&self) -> Bounds {
        Bounds {
            width: SettingsScroll::content_width(self.pane, self.content_height, self.scale),
            ..self.pane
        }
    }
    pub fn begin(&mut self, command: &SaveDialogCommand) {
        self.busy = Some(command.clone());
    }
    pub fn input(
        &mut self,
        event: UiInput,
        saves: &Saves,
        settings: &mut Settings,
        menus: &mut Menus,
        messages: &mut MessageDialogs,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<(Vec<UiAction>, Option<SaveDialogCommand>)> {
        let target = (self.hit() == Some(Hit::Search)).then_some(0);
        let changes = self
            .field
            .input(&[0], target, self.pointer, &event, metrics)?;
        if let Some((_, text)) = changes.changed {
            self.search_string = text.to_lowercase();
            self.pressed = None;
        }
        let mut command = None;
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.scroll.drag(
                    self.pointer,
                    [x, y],
                    self.pane,
                    self.content_height,
                    self.scale,
                ) {
                    self.pressed = None;
                }
                self.pointer = [x, y];
            }
            UiInput::KeyEscape => {
                self.scroll.release();
                self.shown = false;
            }
            UiInput::Scroll { amount } => self.scroll.wheel(amount, self.pane, self.content_height),
            UiInput::PointerDown => {
                self.pressed =
                    if self
                        .scroll
                        .press(self.pointer, self.pane, self.content_height, self.scale)
                    {
                        None
                    } else {
                        self.hit()
                    };
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => self.shown = false,
                        Some(Hit::Extra) if self.kind == SaveDialogKind::Save => {
                            menus.save_name(self.kind, None, String::new());
                        }
                        Some(Hit::Extra) => command = Some(SaveDialogCommand::Import),
                        Some(Hit::Mode(mode)) => {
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
                        }
                        Some(Hit::Rename(id)) => {
                            menus.save_name(
                                self.kind,
                                Some(id),
                                saves.slot(id).name(settings).to_owned(),
                            );
                        }
                        Some(Hit::Delete(id)) => menus.confirm(
                            "@confirm",
                            "@save.delete.confirm",
                            MenuCommand::SaveDialog(self.kind, SaveDialogCommand::Delete(id)),
                        ),
                        Some(Hit::Export(id)) => {
                            if saves.slot(id).has_external_assets()
                                && saves.get_current().is_none_or(|current| current.id != id)
                            {
                                messages.show("@save.export.needsload".into(), MessageKind::Info);
                            } else {
                                command = Some(SaveDialogCommand::Export(id));
                            }
                        }
                        Some(Hit::Slot(id)) if self.kind == SaveDialogKind::Save => menus.confirm(
                            "@overwrite",
                            "@save.overwrite",
                            MenuCommand::SaveDialog(self.kind, SaveDialogCommand::Save(id)),
                        ),
                        Some(Hit::Slot(id)) => command = Some(SaveDialogCommand::CautiousLoad(id)),
                        Some(Hit::Search) | None => {}
                    }
                }
            }
            _ => {}
        }
        Ok((changes.actions, command))
    }
    pub fn update(&mut self, is_menu: bool) {
        if self.kind == SaveDialogKind::Save && is_menu {
            self.shown = false;
        }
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
    pub fn completed(&mut self) {
        self.busy = None;
        self.cards.clear();
    }
    /// No failure is consumed here; the caller displays the original exception/error dialog.
    pub fn failed(&mut self) {
        self.busy = None;
    }
    fn draw_footer(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        extra: bool,
    ) {
        let (hit, icon, key) = if extra {
            let key = if self.kind == SaveDialogKind::Save {
                "@save.new"
            } else {
                "@save.import"
            };
            (Hit::Extra, "add", key)
        } else {
            (Hit::Back, "left", "@back")
        };
        let bounds = self.footer(extra);
        let over = bounds.contains(self.pointer[0], self.pointer[1]);
        let state = if over && self.pressed == Some(hit) {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        let label = bundle.resolve(key);
        let glyph = icon_code(icon).unwrap();
        let x = bounds.x + bounds.width / 2.0;
        let y = bounds.y + bounds.height / 2.0;
        let width = metrics.width(label, FontKind::Default, self.scale);
        let icon_width = assets.glyph_min_size(glyph, FontKind::Icon);
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, glyph, [x - width / 2.0 - 2.0 * self.scale, y]);
        list.text(
            label,
            [x + icon_width / 2.0 + 2.0 * self.scale, y],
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
        assets: &impl MenuAssetSource,
        platform: MenuPlatform,
        mut preview: impl FnMut(&SaveSlot) -> Option<TextureRegion>,
        mut date: impl FnMut(i64) -> String,
    ) {
        let s = self.scale;
        let font = FontKind::Default;
        let screen = Bounds::new(0.0, 0.0, self.width, self.height);
        let scene = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            self.width - platform.margin_left - platform.margin_right,
            self.height - platform.margin_top - platform.margin_bottom,
        );
        list.z = crate::graphics::Layer::MAX + 1.0;
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, screen, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, scene, s, 1.0);
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|pad| pad * s);
        self.content = Bounds::new(
            scene.x + left,
            scene.y + bottom,
            scene.width - left - right,
            scene.height - top - bottom,
        );
        let content = self.content;
        let cx = content.x + content.width / 2.0;
        let top = content.y + content.height;
        let title_line = metrics.line_height(font, s);
        list.color = Pal::ACCENT;
        list.text(
            bundle.resolve(self.title()),
            [cx, top - title_line / 2.0],
            s,
            0.0,
            align::CENTER,
            font,
        );
        list.rect(
            content.x + 4.0 * s,
            top - title_line - 7.0 * s,
            content.width - 8.0 * s,
            3.0 * s,
        );

        // Table.rows() packs a row to its tallest card. Titles and metadata can wrap
        // independently; retain those same bounds for the next pointer dispatch.
        let slots = self.visible_slots(saves, settings);
        let columns = self.columns();
        let mut heights = vec![0.0f32; slots.len().div_ceil(columns)];
        let mut cards = Vec::with_capacity(slots.len());
        for (index, &id) in slots.iter().enumerate() {
            let slot = saves.slot(id);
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
            let title_height = metrics
                .wrapped_height(slot.name(settings), font, s, 230.0 * s)
                .max(40.0 * s);
            let line_heights = lines
                .each_ref()
                .map(|text| metrics.wrapped_height(text, font, s, 280.0 * s) - 2.0 * s);
            let body_height = line_heights.iter().sum::<f32>().max(160.0 * s);
            let height = title_height + body_height + 20.0 * s;
            let row = &mut heights[index / columns];
            *row = (*row).max(height);
            cards.push((id, title_height, body_height, lines, line_heights));
        }
        let occupied = slots.len().min(columns);
        let search_y = top - title_line - 47.0 * s;
        let bottom = content.y + 82.0 * s;
        let pane_height = (search_y - 36.0 * s - bottom).max(0.0);
        self.content_height = heights.iter().sum::<f32>() + (heights.len() + 1) as f32 * 4.0 * s;
        let bar = if self.content_height > pane_height {
            SettingsScroll::WIDTH * s
        } else {
            0.0
        };
        // The slot table has 20 / 24 side margins; each 446-wide button has 4 / 8 cell padding.
        let table_width = if slots.is_empty() {
            metrics.width(bundle.resolve("@save.none"), font, s) + 44.0 * s
        } else {
            (occupied as f32 * 454.0 + 48.0) * s
        };
        let pane_width = (table_width + bar).min(content.width - 12.0 * s);
        self.pane = Bounds::new(cx - pane_width / 2.0, bottom, pane_width, pane_height);
        let viewport = self.viewport();

        let zoom = icon_code("zoom").unwrap();
        let zoom_width = assets.glyph_min_size(zoom, FontKind::Icon);
        let modes_width = Self::modes().count() as f32 * 48.0 * s;
        let search_width = pane_width
            .max(zoom_width + 150.0 * s + modes_width)
            .min(content.width - 12.0 * s);
        let search_bounds = Bounds::new(
            cx - search_width / 2.0 + zoom_width,
            search_y - 25.0 * s,
            search_width - zoom_width - modes_width,
            50.0 * s,
        );
        {
            let field = &mut self.field.fields[0];
            field.scale = s;
            field.mobile = platform.mobile;
            field.message_text = Some(bundle.resolve("@save.search").to_owned());
            field.set_bounds(search_bounds, metrics);
        }
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, zoom, [search_bounds.x - zoom_width / 2.0, search_y]);
        self.field.draw(0, list, styles, metrics, assets);
        for (index, (mode, icon)) in Self::modes().enumerate() {
            let bounds = self.mode_button(index);
            let property = if self.pressed == Some(Hit::Mode(mode)) {
                "imageDownColor"
            } else if self.hidden.contains(&mode) {
                "imageUpColor"
            } else {
                "imageCheckedColor"
            };
            list.color = styles.get("emptyTogglei").color(property).unwrap();
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 30.0 * s, search_y],
            );
        }
        self.cards.clear();
        list.push_clip(viewport.rect());
        let mut row_top = viewport.y + viewport.height
            - (viewport.height - self.content_height).max(0.0) / 2.0
            + self.scroll.offset(self.pane, self.content_height)
            - 4.0 * s;
        for (index, (id, title_height, body_height, lines, line_heights)) in
            cards.into_iter().enumerate()
        {
            let row_index = index / columns;
            if index > 0 && index % columns == 0 {
                row_top -= heights[row_index - 1] + 4.0 * s;
            }
            let slot = saves.slot(id);
            let height = title_height + body_height + 20.0 * s;
            let card = Bounds::new(
                viewport.x
                    + (viewport.width - occupied as f32 * 454.0 * s) / 2.0
                    + (index % columns) as f32 * 454.0 * s,
                row_top - (heights[row_index] + height) / 2.0,
                446.0 * s,
                height,
            );
            self.cards.push((id, card, title_height));
            let over = viewport.contains(self.pointer[0], self.pointer[1])
                && card.contains(self.pointer[0], self.pointer[1]);
            let state = if over && self.pressed == Some(Hit::Slot(id)) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, card, s, 1.0);
            list.color = Pal::ACCENT;
            list.text_wrapped(
                slot.name(settings),
                [
                    card.x + 10.0 * s,
                    card.y + card.height - 10.0 * s - title_height / 2.0,
                ],
                230.0 * s,
                s,
                align::LEFT,
                font,
            );
            let buttons = [
                ("save", Hit::Autosave(id)),
                ("trash", Hit::Delete(id)),
                ("pencil", Hit::Rename(id)),
                ("export", Hit::Export(id)),
            ];
            for (i, (icon, hit)) in buttons.into_iter().enumerate() {
                let bounds = self.child_button(card, i, title_height);
                let property = if self.pressed == Some(hit) {
                    "imageDownColor"
                } else if i == 0 && slot.is_autosave(settings) {
                    "imageCheckedColor"
                } else if i != 0 && over && bounds.contains(self.pointer[0], self.pointer[1]) {
                    "imageOverColor"
                } else {
                    "imageUpColor"
                };
                let style = if i == 0 { "emptyTogglei" } else { "emptyi" };
                list.color = styles.get(style).color(property).unwrap();
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(icon).unwrap(),
                    [bounds.x + 20.0 * s, bounds.y + 20.0 * s],
                );
            }
            // BorderImage.draw follows the scaled image rather than its square allocation.
            let region = preview(slot).unwrap_or_else(|| assets.region("nomap"));
            let fit = 160.0 * s / region.width.max(region.height);
            let center = [card.x + 90.0 * s, card.y + 10.0 * s + body_height / 2.0];
            let w = region.width * fit;
            let h = region.height * fit;
            list.color = WHITE;
            list.sprite(region.name, center[0], center[1], w, h, 0.0);
            list.color = Pal::GRAY;
            let x = center[0] - w / 2.0;
            let y = center[1] - h / 2.0;
            list.push(crate::graphics::draw::Primitive::Polyline {
                points: vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
                stroke: 4.0 * s,
                closed: true,
            });
            list.color = WHITE;
            let mut y = card.y + 10.0 * s + (body_height + line_heights.iter().sum::<f32>()) / 2.0;
            for (text, height) in lines.into_iter().zip(line_heights) {
                list.text_wrapped(
                    text,
                    [card.x + 176.0 * s, y],
                    280.0 * s,
                    s,
                    align::LEFT | align::TOP,
                    font,
                );
                y -= height;
            }
        }
        if slots.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@save.none"),
                [cx, viewport.y + viewport.height / 2.0],
                s,
                0.0,
                align::CENTER,
                font,
            );
        }
        list.pop_clip();
        self.scroll
            .draw(list, styles, self.pane, self.content_height, s);
        self.draw_footer(list, styles, bundle, metrics, assets, false);
        self.draw_footer(list, styles, bundle, metrics, assets, true);
        list.reset();
    }
}
