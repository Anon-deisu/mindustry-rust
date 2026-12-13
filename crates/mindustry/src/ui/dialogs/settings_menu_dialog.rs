// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: Arc/arc-core/src/arc/scene/ui/ProgressBar.java (setValue)
// Source: Arc/arc-core/src/arc/scene/ui/Slider.java (touchUp)
//! Settings categories, all built-in preferences, pointer-driven controls, and Arc persistence.
//! The data archive methods preserve the original layout; their file chooser and campaign reset UI
//! use the shared Arc TextField/TextArea and native command routing.

use crate::{
    arc::{
        scene::ui::{
            scroll_pane::ScrollPane,
            text_area::TextArea,
            text_field::{
                TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldStyle, next_focus,
            },
        },
        settings::{SettingValue, Settings},
        util::floating_decimal::float_to_java_string,
    },
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs,
    io::{self, Cursor},
    path::Path,
    rc::Rc,
    string::FromUtf16Error,
};
use zip::{ZipArchive, ZipWriter, write::SimpleFileOptions};

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsChange {
    pub name: String,
    /// None removes the stored override and exposes the registered default.
    pub value: Option<SettingValue>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsCommand {
    Language,
    Controls,
    GameData,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SettingsPlatform {
    pub mobile: bool,
    pub ios: bool,
    pub steam: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum ValueFormat {
    Integer,
    Percent,
    Seconds,
    Pixels,
    QuarterMultiplier,
    BloomPercent,
    Multiplier,
    Fps,
}

impl ValueFormat {
    pub fn format(self, value: i32, bundle: &Bundle) -> String {
        match self {
            Self::Integer => value.to_string(),
            Self::Percent => format!("{value}%"),
            Self::Seconds => bundle.format("setting.seconds", &[&value.to_string()]),
            Self::Pixels => format!("{value}px"),
            Self::QuarterMultiplier => format!("{}x", float_to_java_string(value as f32 / 4.0)),
            Self::BloomPercent => format!("{}%", value * 25),
            Self::Multiplier => format!("{value}x"),
            Self::Fps if value > 240 => bundle.resolve("@setting.fpscap.none").to_owned(),
            Self::Fps => bundle.format("setting.fpscap.text", &[&value.to_string()]),
        }
    }
}

fn slider_value(value: f32, min: i32, max: i32, step: i32) -> i32 {
    let step = step as f32;
    let rounded = ((value / step) as f64 + 0.5).floor() as i32;
    (rounded as f32 * step).clamp(min as f32, max as f32) as i32
}

#[derive(Clone, Debug)]
pub enum SettingKind {
    Check,
    Slider {
        min: i32,
        max: i32,
        step: i32,
        format: ValueFormat,
    },
    Text {
        multiline: bool,
    },
}

pub type SettingCallback = Rc<RefCell<dyn FnMut(SettingValue)>>;
pub type CategoryBuilder = Rc<RefCell<dyn FnMut(&mut SettingsTable)>>;

#[derive(Clone)]
pub struct Setting {
    pub name: String,
    pub default: SettingValue,
    pub kind: SettingKind,
    pub changed: Option<SettingCallback>,
}

impl std::fmt::Debug for Setting {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Setting")
            .field("name", &self.name)
            .field("default", &self.default)
            .field("kind", &self.kind)
            .field("has_changed_callback", &self.changed.is_some())
            .finish()
    }
}

impl Setting {
    pub fn title<'a>(&'a self, bundle: &'a Bundle) -> &'a str {
        // User-requested developer feature; not part of the upstream bundle.
        if self.name == "process-performance-stats" {
            return if bundle.locale().starts_with("zh") {
                "进程性能统计"
            } else {
                "Process performance statistics"
            };
        }
        let windows = format!("setting.{}.name.windows", self.name);
        if cfg!(target_os = "windows") {
            if let Some(title) = bundle.get(&windows) {
                return title;
            }
        }
        bundle
            .get(&format!("setting.{}.name", self.name))
            .unwrap_or(&self.name)
    }
    pub fn description<'a>(&self, bundle: &'a Bundle) -> Option<&'a str> {
        if self.name == "process-performance-stats" {
            return Some(if bundle.locale().starts_with("zh") {
                "每秒独立采样当前游戏进程的 CPU、内存、线程数和进程 I/O；不依赖游戏帧率，暂停时仍可统计。同时显示实时渲染 FPS；拖动标题移动，滚轮或 − / + 调整大小。关闭后停止采样。"
            } else {
                "Independently samples this game process once per second: CPU, memory, threads and process I/O. Sampling continues while paused, without relying on game FPS. Also shows live render FPS; drag the title to move, and use the wheel or − / + to resize. Disabling stops sampling."
            });
        }
        bundle.get(&format!("setting.{}.description", self.name))
    }
}

#[derive(Clone, Debug, Default)]
pub struct SettingsTable {
    pub settings: Vec<Setting>,
}

impl SettingsTable {
    pub fn pref(&mut self, setting: Setting) {
        self.settings.push(setting);
    }
    pub fn check_pref(&mut self, name: &str, default: bool) {
        self.pref(Setting {
            name: name.into(),
            default: SettingValue::Bool(default),
            kind: SettingKind::Check,
            changed: None,
        });
    }
    pub fn slider_pref(
        &mut self,
        name: &str,
        default: i32,
        min: i32,
        max: i32,
        step: i32,
        format: ValueFormat,
    ) {
        self.pref(Setting {
            name: name.into(),
            default: SettingValue::Int(default),
            kind: SettingKind::Slider {
                min,
                max,
                step,
                format,
            },
            changed: None,
        });
    }
    pub fn text_pref(&mut self, name: &str, default: &str) {
        self.text(name, default, false);
    }
    pub fn area_text_pref(&mut self, name: &str, default: &str) {
        self.text(name, default, true);
    }
    fn text(&mut self, name: &str, default: &str, multiline: bool) {
        self.pref(Setting {
            name: name.into(),
            default: SettingValue::String(default.into()),
            kind: SettingKind::Text { multiline },
            changed: None,
        });
    }
    fn install_defaults(&self, settings: &mut Settings) {
        for item in &self.settings {
            settings.defaults(&item.name, item.default.clone());
        }
    }
    pub fn check_pref_changed(
        &mut self,
        name: &str,
        default: bool,
        mut changed: impl FnMut(bool) + 'static,
    ) {
        self.check_pref(name, default);
        self.settings.last_mut().unwrap().changed = Some(Rc::new(RefCell::new(move |value| {
            let SettingValue::Bool(value) = value else {
                panic!("CheckSetting requires a boolean")
            };
            changed(value);
        })));
    }
    pub fn slider_pref_changed(
        &mut self,
        name: &str,
        default: i32,
        min: i32,
        max: i32,
        step: i32,
        format: ValueFormat,
        mut changed: impl FnMut(i32) + 'static,
    ) {
        self.slider_pref(name, default, min, max, step, format);
        self.settings.last_mut().unwrap().changed = Some(Rc::new(RefCell::new(move |value| {
            let SettingValue::Int(value) = value else {
                panic!("SliderSetting requires an integer")
            };
            changed(value);
        })));
    }
    pub fn text_pref_changed(
        &mut self,
        name: &str,
        default: &str,
        multiline: bool,
        mut changed: impl FnMut(String) + 'static,
    ) {
        self.text(name, default, multiline);
        self.settings.last_mut().unwrap().changed = Some(Rc::new(RefCell::new(move |value| {
            let SettingValue::String(value) = value else {
                panic!("TextSetting requires a string")
            };
            changed(value);
        })));
    }
}

#[derive(Clone)]
pub struct SettingsCategory {
    pub name: String,
    pub icon: Option<String>,
    pub table: SettingsTable,
    pub builder: CategoryBuilder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Menu,
    Category(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Back,
    Menu(usize),
    Setting(usize),
    Reset,
}

enum SettingTextWidget {
    Field(TextField),
    Area(TextArea),
}
impl SettingTextWidget {
    fn field(&self) -> &TextField {
        match self {
            Self::Field(field) => field,
            Self::Area(area) => area,
        }
    }
    fn field_mut(&mut self) -> &mut TextField {
        match self {
            Self::Field(field) => field,
            Self::Area(area) => area,
        }
    }
}

struct SettingRow {
    bottom: f32,
    height: f32,
    slider_label: Option<(String, f32)>,
}

pub struct SettingsMenuDialog {
    pub shown: bool,
    pub settings: Settings,
    pub game: SettingsTable,
    pub graphics: SettingsTable,
    pub sound: SettingsTable,
    pub dev: SettingsTable,
    pub main: SettingsTable,
    pub categories: Vec<SettingsCategory>,
    pub platform: SettingsPlatform,
    page: Page,
    width: f32,
    height: f32,
    scale: f32,
    scroll: ScrollPane,
    rows: Vec<SettingRow>,
    pub(in crate::ui) pointer: [f32; 2],
    pressed: Option<Hit>,
    dragging: Option<usize>,
    focused_text: Option<usize>,
    text_widgets: BTreeMap<usize, SettingTextWidget>,
    last_ui_scale: i32,
}

impl SettingsMenuDialog {
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for widget in self.text_widgets.values_mut() { widget.field_mut().cancel_native_repeat(field_id); }
    }

    pub fn new(_bundle: &Bundle) -> Self {
        let mut result = Self {
            shown: false,
            settings: Settings::new(),
            game: SettingsTable::default(),
            graphics: SettingsTable::default(),
            sound: SettingsTable::default(),
            dev: SettingsTable::default(),
            main: SettingsTable::default(),
            categories: Vec::new(),
            platform: SettingsPlatform::default(),
            page: Page::Menu,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: ScrollPane::default(),
            rows: Vec::new(),
            pointer: [0.0, 0.0],
            pressed: None,
            dragging: None,
            focused_text: None,
            text_widgets: BTreeMap::new(),
            last_ui_scale: 100,
        };
        result.add_settings();
        result
    }
    pub fn configure_platform(&mut self, platform: SettingsPlatform) {
        self.platform = platform;
        self.add_settings();
    }
    fn add_settings(&mut self) {
        use ValueFormat::*;
        self.game = SettingsTable::default();
        self.graphics = SettingsTable::default();
        self.sound = SettingsTable::default();
        self.dev = SettingsTable::default();
        self.sound.check_pref("alwaysmusic", false);
        for name in ["musicvol", "sfxvol", "ambientvol"] {
            self.sound.slider_pref(name, 100, 0, 100, 1, Percent);
        }
        self.game
            .slider_pref("saveinterval", 60, 10, 600, 10, Seconds);
        if self.platform.mobile {
            self.game.check_pref("autotarget", true);
            self.game.check_pref("keyboard", false);
        }
        for name in [
            "communityservers",
            "savecreate",
            "blockreplace",
            "conveyorpathfinding",
            "hints",
        ] {
            self.game.check_pref(name, true);
        }
        if !self.platform.mobile {
            self.game.check_pref("backgroundpause", true);
            self.game.check_pref("buildautopause", false);
            self.game.check_pref("distinctcontrolgroups", true);
        }
        self.game.check_pref("doubletapmine", false);
        self.game.check_pref("commandmodehold", true);
        if self.platform.steam {
            self.game.slider_pref("playerlimit", 16, 2, 32, 1, Integer);
        }
        self.graphics
            .slider_pref("uiEdgePadding", 0, 0, 100, 1, Pixels);
        self.graphics
            .slider_pref("uiscale", 100, 25, 300, 5, Percent);
        self.graphics
            .slider_pref("screenshake", 4, 0, 8, 1, QuarterMultiplier);
        self.graphics
            .slider_pref("bloomintensity", 6, 0, 16, 1, BloomPercent);
        self.graphics
            .slider_pref("bloomblur", 2, 1, 16, 1, Multiplier);
        self.graphics.slider_pref("fpscap", 240, 10, 245, 5, Fps);
        for name in [
            "chatopacity",
            "lasersopacity",
            "unitlaseropacity",
            "bridgeopacity",
        ] {
            self.graphics.slider_pref(name, 100, 0, 100, 5, Percent);
        }
        self.graphics.slider_pref(
            "maxmagnificationmultiplierpercent",
            100,
            100,
            200,
            25,
            Percent,
        );
        self.graphics.slider_pref(
            "minmagnificationmultiplierpercent",
            100,
            100,
            300,
            25,
            Percent,
        );
        if !self.platform.mobile {
            self.graphics.check_pref("vsync", true);
            self.graphics.check_pref("fullscreen", false);
        } else if !self.platform.ios {
            self.graphics.check_pref("landscape", false);
        }
        for (name, default) in [
            ("effects", true),
            ("atmosphere", true),
            ("drawlight", true),
            ("destroyedblocks", true),
            ("blockstatus", false),
            ("playerchat", true),
        ] {
            self.graphics.check_pref(name, default);
        }
        if !self.platform.mobile {
            self.graphics.check_pref("coreitems", true);
        }
        self.graphics.check_pref("minimap", !self.platform.mobile);
        self.graphics.check_pref("smoothcamera", true);
        if !self.platform.mobile {
            self.graphics.check_pref("detach-camera", false);
        }
        self.graphics.check_pref("position", false);
        if !self.platform.mobile {
            self.graphics.check_pref("mouseposition", false);
        }
        self.graphics.check_pref("fps", false);
        for name in [
            "playerindicators",
            "showpings",
            "showotherbuildplans",
            "indicators",
            "showweather",
            "animatedwater",
            "bloom",
        ] {
            self.graphics.check_pref(name, true);
        }
        self.graphics.check_pref("pixelate", false);
        self.graphics.check_pref("linear", !self.platform.mobile);
        self.graphics.check_pref("skipcoreanimation", false);
        self.graphics.check_pref("hidedisplays", false);
        self.graphics.check_pref("logiclocalization", true);
        if cfg!(target_os = "macos") {
            self.graphics.check_pref("macnotch", false);
        }
        for name in ["console", "drawhitboxes", "showperformance"] {
            self.dev.check_pref(name, false);
        }
        // User-requested OS-level statistics, independent of game performance counters.
        self.dev.check_pref("process-performance-stats", false);
        if !self.platform.ios {
            self.dev.check_pref("modcrashdisable", true);
        }
        for table in [&self.game, &self.graphics, &self.sound, &self.dev] {
            table.install_defaults(&mut self.settings);
        }
    }

    /// Call after Settings::load; startup consumers receive the same effective values as the controls.
    pub fn loaded(&mut self) -> Vec<SettingsChange> {
        self.last_ui_scale = self.settings.get_int("uiscale");
        let items: Vec<_> = [&self.game, &self.graphics, &self.sound, &self.dev]
            .iter()
            .flat_map(|table| table.settings.iter().cloned())
            .collect();
        let mut changes = Vec::new();
        for item in items {
            let value = self.settings.get(&item.name).unwrap().clone();
            if let SettingKind::Slider { min, max, step, .. } = item.kind {
                let SettingValue::Int(value) = value else {
                    panic!("SliderSetting requires an integer")
                };
                let value = slider_value(value as f32, min, max, step);
                changes.extend(self.change(&item.name, SettingValue::Int(value)));
            } else {
                changes.push(SettingsChange {
                    name: item.name,
                    value: Some(value),
                });
            }
        }
        if !self.platform.mobile {
            changes.push(self.put("swapdiagonal", SettingValue::Bool(false)));
        }
        changes
    }
    pub fn add_category(
        &mut self,
        name: impl Into<String>,
        icon: Option<String>,
        mut builder: impl FnMut(&mut SettingsTable) + 'static,
    ) {
        let mut table = SettingsTable::default();
        builder(&mut table);
        table.install_defaults(&mut self.settings);
        self.categories.push(SettingsCategory {
            name: name.into(),
            icon,
            table,
            builder: Rc::new(RefCell::new(builder)),
        });
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.back_to_menu();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    pub(in crate::ui) fn act(&mut self, delta: f32) {
        if self.shown {
            self.scroll.act(delta);
        }
    }
    fn back_to_menu(&mut self) {
        self.page = Page::Menu;
        self.pressed = None;
        self.dragging = None;
        self.focused_text = None;
        self.text_widgets.clear();
    }
    fn back(&mut self) {
        if self.page == Page::Menu {
            self.shown = false;
        } else {
            self.back_to_menu();
        }
    }
    fn table(&self, index: usize) -> &SettingsTable {
        match index {
            0 => &self.game,
            1 => &self.graphics,
            2 => &self.sound,
            3 => &self.dev,
            index => &self.categories[index - 4].table,
        }
    }
    fn menu_entries(&self) -> Vec<(&str, Option<&str>, Option<usize>, Option<SettingsCommand>)> {
        let mut entries = vec![
            ("@settings.game", Some("settings"), Some(0), None),
            ("@settings.graphics", Some("image"), Some(1), None),
            ("@settings.sound", Some("volumeUp"), Some(2), None),
            (
                "@settings.language",
                Some("chat"),
                None,
                Some(SettingsCommand::Language),
            ),
        ];
        if !self.platform.mobile || self.settings.get_bool("keyboard") {
            entries.push((
                "@settings.controls",
                Some("move"),
                None,
                Some(SettingsCommand::Controls),
            ));
        }
        entries.push((
            "@settings.data",
            Some("save"),
            None,
            Some(SettingsCommand::GameData),
        ));
        entries.push(("@settings.dev", Some("fileCode"), Some(3), None));
        for (index, category) in self.categories.iter().enumerate() {
            entries.push((
                &category.name,
                category.icon.as_deref(),
                Some(index + 4),
                None,
            ));
        }
        entries
    }
    fn pane(&self) -> Bounds {
        let width = (self.width / 1.2).min(500.0 * self.scale);
        Bounds::new(
            (self.width - width) / 2.0,
            82.0 * self.scale,
            width,
            self.height - 154.0 * self.scale,
        )
    }
    fn back_bounds(&self) -> Bounds {
        Bounds::new(
            (self.width - 210.0 * self.scale) / 2.0,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    // SliderSetting stacks the slider and its wrapped outline label. Both
    // input and draw need the new cell sizes before locating any following row.
    fn layout(
        &mut self, bundle: &Bundle, metrics: &impl TextMetrics, assets: &impl MenuAssetSource,
    ) {
        let pane = self.pane();
        let s = self.scale;
        let height = match self.page {
            Page::Menu => self.menu_entries().len() as f32 * 60.0 * s,
            Page::Category(category) => {
                let slider_height = assets.region("slider-knob").height
                    .max(assets.region("slider-back").height) * s;
                let mut bottom = 0.0;
                let settings = &self.table(category).settings;
                let mut rows = Vec::with_capacity(settings.len());
                for setting in settings {
                    let mut slider_label = None;
                    let height = match setting.kind {
                        SettingKind::Check => {
                            bottom += 7.0 * s;
                            45.0 * s
                        }
                        SettingKind::Text { multiline: false } => 76.0 * s,
                        SettingKind::Text { multiline: true } => 160.0 * s,
                        SettingKind::Slider { format, .. } => {
                            bottom += 4.0 * s;
                            let value = format.format(self.settings.get_int(&setting.name), bundle);
                            let font = FontKind::Outline;
                            let width = (pane.width - (33.0 * 2.0 + 10.0) * s
                                - metrics.width(&value, font, s)).max(0.0);
                            let title_height = metrics.wrapped_height(setting.title(bundle), font, s, width);
                            slider_label = Some((value, width));
                            slider_height.max(title_height + 6.0 * s)
                        }
                    };
                    bottom += height;
                    rows.push(SettingRow { bottom, height, slider_label });
                }
                self.rows = rows;
                bottom + 66.0 * s
            }
        };
        // prefs.margin(14) surrounds both the menu and the selected table.
        self.scroll.layout(pane.width, pane.height, [pane.width, height + 28.0 * s]);
        self.prepare_text(metrics);
    }
    fn content_top(&self) -> f32 {
        self.pane().y + self.scroll.widget_position()[1] + self.scroll.widget_size[1]
            - 14.0 * self.scale
    }
    fn row_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane();
        match self.page {
            Page::Menu => Bounds::new(
                (self.width - 300.0 * self.scale) / 2.0,
                self.content_top() - (index + 1) as f32 * 60.0 * self.scale,
                300.0 * self.scale,
                60.0 * self.scale,
            ),
            Page::Category(_) => {
                let row = &self.rows[index];
                Bounds::new(pane.x, self.content_top() - row.bottom, pane.width, row.height)
            }
        }
    }
    fn reset_bounds(&self) -> Bounds {
        let bottom = self.rows.last().map_or(0.0, |row| row.bottom);
        Bounds::new(
            self.pane().x + 6.0 * self.scale,
            self.content_top() - bottom - 60.0 * self.scale,
            240.0 * self.scale,
            54.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.back_bounds().contains(x, y) {
            return Some(Hit::Back);
        }
        if !self.pane().contains(x, y) {
            return None;
        }
        match self.page {
            Page::Menu => (0..self.menu_entries().len())
                .find(|&index| self.row_bounds(index).contains(x, y))
                .map(Hit::Menu),
            Page::Category(index) => {
                if self.reset_bounds().contains(x, y) {
                    return Some(Hit::Reset);
                }
                (0..self.table(index).settings.len())
                    .find(|&index| self.row_bounds(index).contains(x, y))
                    .map(Hit::Setting)
            }
        }
    }
    fn put(&mut self, name: &str, value: SettingValue) -> SettingsChange {
        self.settings.put(name, value.clone());
        SettingsChange {
            name: name.into(),
            value: Some(value),
        }
    }
    pub fn change(&mut self, name: &str, value: SettingValue) -> Vec<SettingsChange> {
        let changed_value = value.clone();
        let mut changes = vec![self.put(name, value.clone())];
        if let SettingValue::Int(value) = value {
            let derived = match name {
                "uiscale" => Some((
                    "uiscalechanged",
                    SettingValue::Bool(value != self.last_ui_scale),
                )),
                "lasersopacity" => Some(("preferredlaseropacity", SettingValue::Int(value))),
                "maxmagnificationmultiplierpercent" => Some((
                    "maxzoomingamemultiplier",
                    SettingValue::Float(value as f32 / 100.0),
                )),
                "minmagnificationmultiplierpercent" => Some((
                    "minzoomingamemultiplier",
                    SettingValue::Float(value as f32 / 100.0),
                )),
                _ => None,
            };
            if let Some((name, value)) = derived {
                changes.push(self.put(name, value));
            }
        }
        let callback = [&self.game, &self.graphics, &self.sound, &self.dev]
            .into_iter()
            .chain(self.categories.iter().map(|category| &category.table))
            .flat_map(|table| &table.settings)
            .find(|setting| setting.name == name)
            .and_then(|setting| setting.changed.clone());
        if let Some(callback) = callback {
            callback.borrow_mut()(changed_value);
        }
        changes
    }
    fn actions(changes: Vec<SettingsChange>) -> Vec<UiAction> {
        changes.into_iter().map(UiAction::SettingsChanged).collect()
    }
    fn slide(
        &mut self, index: usize, fire_unchanged: bool, assets: &impl MenuAssetSource,
    ) -> Vec<UiAction> {
        let Page::Category(category) = self.page else {
            return Vec::new();
        };
        let setting = self.table(category).settings[index].clone();
        let SettingKind::Slider { min, max, step, .. } = setting.kind else {
            return Vec::new();
        };
        let bounds = self.row_bounds(index);
        let [left, right, _, _] = assets.drawable_padding("slider-back");
        let knob = assets.region("slider-knob").width;
        let position = ((self.pointer[0] - bounds.x - (left + knob / 2.0) * self.scale)
            / (bounds.width - (left + right + knob) * self.scale))
            .clamp(0.0, 1.0);
        let raw = min as f32 + position * (max - min) as f32;
        let value = slider_value(raw, min, max, step);
        if !fire_unchanged && value == self.settings.get_int(&setting.name) {
            return Vec::new();
        }
        Self::actions(self.change(&setting.name, SettingValue::Int(value)))
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !matches!(self.page, Page::Category(_)) { return None; }
        self.shown
            .then_some(self.focused_text)
            .flatten()
            .and_then(|index| self.text_widgets.get(&index))
            .filter(|widget| widget.field().focused())
            .map(|widget| widget.field().instance_id())
    }
    fn text_bounds(&self, index: usize) -> Bounds {
        let row = self.row_bounds(index);
        Bounds::new(
            row.x,
            row.y + 5.0 * self.scale,
            row.width,
            row.height - 30.0 * self.scale,
        )
    }
    fn prepare_text(&mut self, metrics: &impl TextMetrics) {
        let Page::Category(category) = self.page else {
            return;
        };
        let entries: Vec<_> = self
            .table(category)
            .settings
            .iter()
            .enumerate()
            .filter_map(|(index, setting)| match setting.kind {
                SettingKind::Text { multiline } => Some((
                    index,
                    multiline,
                    self.settings.get_string(&setting.name).unwrap().to_owned(),
                )),
                _ => None,
            })
            .collect();
        for (index, multiline, value) in entries {
            let bounds = self.text_bounds(index);
            let widget = self.text_widgets.entry(index).or_insert_with(|| {
                if multiline {
                    let mut area = TextArea::default();
                    area.set_pref_rows(5.0);
                    SettingTextWidget::Area(area)
                } else {
                    SettingTextWidget::Field(TextField::default())
                }
            });
            let field = widget.field_mut();
            field.scale = self.scale;
            // Both original setting widgets read the preference in their update callback.
            field.set_text(&value, metrics);
            field.set_bounds(bounds, metrics);
        }
    }
    fn input_text(
        &mut self,
        event: &UiInput,
        metrics: &impl TextMetrics,
    ) -> Result<Option<Vec<UiAction>>, FromUtf16Error> {
        let Page::Category(category) = self.page else {
            return Ok(None);
        };
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [*x, *y];
        }
        if matches!(event, UiInput::PointerDown) {
            let target = self.text_widgets.iter().find_map(|(&index, widget)| {
                (self.pane().contains(self.pointer[0], self.pointer[1])
                    && widget
                        .field()
                        .bounds
                        .contains(self.pointer[0], self.pointer[1]))
                .then_some(index)
            });
            for (&index, widget) in &mut self.text_widgets {
                widget.field_mut().set_focused(target == Some(index));
            }
            self.focused_text = target;
            if target.is_some() {
                self.pressed = None;
            }
        }
        if matches!(event, UiInput::PointerMoved { .. }) {
            for (&index, widget) in &mut self.text_widgets {
                if Some(index) != self.focused_text {
                    widget.field_mut().input(event, metrics);
                }
            }
        }
        let Some(index) = self.focused_text else {
            return Ok(None);
        };
        let field = self.text_widgets.get_mut(&index).unwrap().field_mut();
        if matches!(event, UiInput::PointerDown) {
            field.input(
                &UiInput::PointerMoved {
                    x: self.pointer[0],
                    y: self.pointer[1],
                },
                metrics,
            );
        }
        let response = field.input(event, metrics);
        let value = if response.changed {
            Some(field.text()?)
        } else {
            None
        };
        let mut actions = Vec::new();
        if let Some(value) = value {
            let name = self.table(category).settings[index].name.clone();
            actions.extend(Self::actions(
                self.change(&name, SettingValue::String(value)),
            ));
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { backwards } => {
                    let fields: Vec<_> = self
                        .text_widgets
                        .iter()
                        .map(|(&id, widget)| {
                            let field = widget.field();
                            TextFieldFocusTarget {
                                id,
                                position: [field.bounds.x, field.bounds.y],
                                visible: true,
                                disabled: field.disabled,
                                focus_traversal: field.focus_traversal,
                            }
                        })
                        .collect();
                    let current = self.text_widgets[&index].field().bounds;
                    if let Some(next) =
                        next_focus(index, [current.x, current.y], &fields, backwards)
                    {
                        self.text_widgets
                            .get_mut(&index)
                            .unwrap()
                            .field_mut()
                            .set_focused(false);
                        let field = self.text_widgets.get_mut(&next).unwrap().field_mut();
                        field.set_focused(true);
                        self.focused_text = Some(next);
                    } else {
                        actions.push(UiAction::TextFieldCommand(
                            TextFieldCommand::OnscreenKeyboard(false),
                        ));
                    }
                }
                command => actions.push(UiAction::TextFieldCommand(command)),
            }
        }
        Ok(response.handled.then_some(actions))
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        clicked: &mut bool,
    ) -> Result<Vec<UiAction>, FromUtf16Error> {
        self.layout(bundle, metrics, assets);
        if let Some(actions) = self.input_text(&event, metrics)? {
            return Ok(actions);
        }
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(index) = self.dragging {
                    return Ok(self.slide(index, false, assets));
                }
            }
            UiInput::KeyEscape => self.back(),
            UiInput::KeyEnter
            | UiInput::KeyShiftEnter
            | UiInput::KeyUp
            | UiInput::KeyDown
            | UiInput::KeyLeft
            | UiInput::KeyRight
            | UiInput::KeyHome
            | UiInput::KeyEnd
            | UiInput::KeyDelete
            | UiInput::SelectAll
            | UiInput::KeyBindingEvent(_)
            | UiInput::KeyTab
            | UiInput::KeyF5
            | UiInput::PointerRightDown
            | UiInput::PointerRightUp
            | UiInput::PointerMiddleDown
            | UiInput::PointerMiddleUp => {}
            // Focused text events were consumed by the shared widget above.
            UiInput::Text(_) | UiInput::KeyBackspace | UiInput::TextField(_) => {}
            UiInput::Scroll { amount } => {
                self.scroll.wheel(0.0, amount);
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.focused_text = None;
                if let (Page::Category(category), Some(Hit::Setting(index))) =
                    (self.page, self.pressed)
                {
                    if matches!(
                        self.table(category).settings[index].kind,
                        SettingKind::Slider { .. }
                    ) {
                        self.dragging = Some(index);
                        return Ok(self.slide(index, false, assets));
                    }
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if let Some(index) = self.dragging.take() {
                    return Ok(self.slide(index, true, assets));
                }
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => {
                            *clicked = true;
                            self.back();
                        }
                        Some(Hit::Menu(index)) => {
                            *clicked = true;
                            let (_, _, category, command) = self.menu_entries()[index];
                            if let Some(category) = category {
                                self.page = Page::Category(category);
                                self.text_widgets.clear();
                            }
                            if let Some(command) = command {
                                return Ok(vec![UiAction::SettingsCommand(command)]);
                            }
                        }
                        Some(Hit::Setting(index)) => {
                            let Page::Category(category) = self.page else {
                                unreachable!()
                            };
                            let setting = self.table(category).settings[index].clone();
                            if matches!(setting.kind, SettingKind::Check) {
                                *clicked = true;
                                return Ok(Self::actions(self.change(
                                    &setting.name,
                                    SettingValue::Bool(!self.settings.get_bool(&setting.name)),
                                )));
                            }
                        }
                        Some(Hit::Reset) => {
                            *clicked = true;
                            let Page::Category(category) = self.page else {
                                unreachable!()
                            };
                            let items = self.table(category).settings.clone();
                            let mut changes = Vec::new();
                            for item in &items {
                                self.settings.remove(&item.name);
                                changes.push(SettingsChange {
                                    name: item.name.clone(),
                                    value: None,
                                });
                            }
                            for item in items {
                                if let SettingKind::Slider { min, max, step, .. } = item.kind {
                                    let value = slider_value(
                                        self.settings.get_int(&item.name) as f32,
                                        min,
                                        max,
                                        step,
                                    );
                                    changes
                                        .extend(self.change(&item.name, SettingValue::Int(value)));
                                }
                            }
                            return Ok(Self::actions(changes));
                        }
                        None => {}
                    }
                }
            }
        }
        Ok(Vec::new())
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.layout(bundle, metrics, assets);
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
            bundle.resolve("@settings"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let pane = self.pane();
        list.rect(
            pane.x,
            self.height - 54.0 * self.scale,
            pane.width,
            3.0 * self.scale,
        );
        list.push_clip(pane.rect());
        match self.page {
            Page::Menu => {
                for (index, (text, icon, _, _)) in self.menu_entries().iter().enumerate() {
                    self.button(
                        list,
                        bundle,
                        styles,
                        self.row_bounds(index),
                        text,
                        *icon,
                        Hit::Menu(index),
                        "flatt",
                    );
                }
            }
            Page::Category(category) => {
                let settings = self.table(category).settings.clone();
                for (index, setting) in settings.iter().enumerate() {
                    let bounds = self.row_bounds(index);
                    let hover = pane.contains(self.pointer[0], self.pointer[1])
                        && bounds.contains(self.pointer[0], self.pointer[1]);
                    match setting.kind {
                        // Source: core/src/mindustry/ui/Elems.java
                        SettingKind::Check => {
                            let background = if self.pressed == Some(Hit::Setting(index)) {
                                "down"
                            } else if hover {
                                "over"
                            } else {
                                "up"
                            };
                            styles.get("grayt").drawable(background).unwrap().draw(
                                list, bounds, self.scale, 1.0,
                            );
                            let checked = self.settings.get_bool(&setting.name);
                            let state = match (checked, hover) {
                                (true, true) => "checkboxOnOver",
                                (true, false) => "checkboxOn",
                                (false, true) => "checkboxOver",
                                (false, false) => "checkboxOff",
                            };
                            // Elems.check uses margin(10), padLeft(-4) and padRight(8).
                            let icon_x = bounds.x + (10.0 - 4.0) * self.scale;
                            styles.get("defaultCheck").drawable(state).unwrap().draw(
                                list,
                                Bounds::new(
                                    icon_x,
                                    bounds.y + (bounds.height - 32.0 * self.scale) / 2.0,
                                    32.0 * self.scale,
                                    32.0 * self.scale,
                                ),
                                self.scale,
                                1.0,
                            );
                            list.color = WHITE;
                            list.text(
                                setting.title(bundle),
                                [icon_x + (32.0 + 8.0) * self.scale, bounds.y + bounds.height / 2.0],
                                self.scale,
                                0.0,
                                align::LEFT,
                                FontKind::Default,
                            );
                        }
                        SettingKind::Slider { min, max, .. } => {
                            let style = styles.get("defaultSlider");
                            style.drawable("background").unwrap().draw(list, bounds, self.scale, 1.0);
                            let value = self.settings.get_int(&setting.name);
                            let progress = (value - min) as f32 / (max - min) as f32;
                            let center_y = bounds.y + bounds.height / 2.0;
                            let state = if self.dragging == Some(index) {
                                "knobDown"
                            } else if hover {
                                "knobOver"
                            } else {
                                "knob"
                            };
                            let knob = assets.region("slider-knob");
                            let width = knob.width * self.scale;
                            let height = knob.height * self.scale;
                            style.drawable(state).unwrap().draw(
                                list,
                                Bounds::new(
                                    bounds.x + progress * (bounds.width - width),
                                    center_y - height / 2.0,
                                    width,
                                    height,
                                ),
                                self.scale,
                                1.0,
                            );
                            let (value, title_width) = self.rows[index].slider_label.as_ref().unwrap();
                            list.color = WHITE;
                            list.text_wrapped(
                                setting.title(bundle),
                                [bounds.x + 33.0 * self.scale, center_y],
                                *title_width,
                                self.scale,
                                align::LEFT,
                                FontKind::Outline,
                            );
                            list.text(
                                value.as_str(),
                                [bounds.x + bounds.width - 33.0 * self.scale, center_y],
                                self.scale,
                                0.0,
                                align::RIGHT,
                                FontKind::Outline,
                            );
                        }
                        SettingKind::Text { .. } => {
                            list.color = WHITE;
                            list.text(
                                setting.title(bundle),
                                [bounds.x, bounds.y + bounds.height - 15.0 * self.scale],
                                self.scale,
                                0.0,
                                align::LEFT,
                                FontKind::Default,
                            );
                            let field = self.text_widgets.get_mut(&index).unwrap().field_mut();
                            let style =
                                if matches!(setting.kind, SettingKind::Text { multiline: true }) {
                                    "areaField"
                                } else {
                                    "defaultField"
                                };
                            field.style =
                                TextFieldStyle::from_style(styles.get(style), assets, self.scale);
                            field.prepare(metrics);
                            field.draw(list, metrics, 1.0);
                        }
                    }
                }
                self.button(
                    list,
                    bundle,
                    styles,
                    self.reset_bounds(),
                    "@settings.reset",
                    None,
                    Hit::Reset,
                    "defaultt",
                );
            }
        }
        list.pop_clip();
        self.button(
            list,
            bundle,
            styles,
            self.back_bounds(),
            "@back",
            Some("left"),
            Hit::Back,
            "defaultt",
        );
        if let (Page::Category(category), Some(Hit::Setting(index))) = (self.page, self.hit()) {
            if self.dragging.is_none() {
                if let Some(description) = self.table(category).settings[index].description(bundle)
                {
                    let width = (420.0 * self.scale).min(self.width - 20.0 * self.scale);
                    let x = (self.pointer[0] + 18.0 * self.scale)
                        .min(self.width - width - 10.0 * self.scale);
                    let y =
                        (self.pointer[1] + 64.0 * self.scale).min(self.height - 65.0 * self.scale);
                    list.color = rgba(0x111111ee);
                    list.rect(x, y - 48.0 * self.scale, width, 70.0 * self.scale);
                    list.color = WHITE;
                    list.text_wrapped(
                        description,
                        [x + 8.0 * self.scale, y + 8.0 * self.scale],
                        width - 16.0 * self.scale,
                        self.scale,
                        align::LEFT | align::TOP,
                        FontKind::Default,
                    );
                }
            }
        }
        list.reset();
    }
    fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bounds: Bounds,
        text: &str,
        icon: Option<&str>,
        hit: Hit,
        style: &str,
    ) {
        let state = if self.pressed == Some(hit) {
            "down"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get(style)
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.scale, 1.0);
        list.color = WHITE;
        if let Some(icon) = icon {
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 32.0 * self.scale, bounds.y + bounds.height / 2.0],
            );
        }
        list.text(
            bundle.resolve(text),
            [
                bounds.x
                    + bounds.width / 2.0
                    + if icon.is_some() {
                        12.0 * self.scale
                    } else {
                        0.0
                    },
                bounds.y + bounds.height / 2.0,
            ],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
}

impl SettingsMenuDialog {
    /// SettingsMenuDialog.getLogs: crash files followed by last_log.txt.
    pub fn get_logs(&self) -> io::Result<String> {
        let directory = self.settings.get_data_directory();
        let mut output = String::new();
        let crashes = directory.join("crashes");
        if crashes.exists() {
            for entry in fs::read_dir(crashes)? {
                let path = entry?.path();
                output.push_str(path.file_name().unwrap().to_str().unwrap());
                output.push_str("\n\n");
                output.push_str(&fs::read_to_string(path)?);
                output.push('\n');
            }
        }
        let log = directory.join("last_log.txt");
        if log.exists() {
            output.push_str("\nlast log:\n");
            output.push_str(&fs::read_to_string(log)?);
        }
        Ok(output)
    }

    /// Writes the exact root settings/map/save/mod/schematic/cache selection used by the Java method.
    pub fn export_data(&self, destination: &Path) -> io::Result<()> {
        let base = self.settings.get_data_directory();
        let mut files = vec![self.settings.get_settings_file()];
        for name in ["maps", "saves", "mods", "schematics", "assetCache"] {
            let folder = base.join(name);
            if folder.exists() {
                files.extend(
                    fs::read_dir(folder)?
                        .map(|entry| entry.map(|entry| entry.path()))
                        .collect::<io::Result<Vec<_>>>()?,
                );
            }
        }
        for file in files.clone() {
            let parent = file.parent().unwrap();
            if parent != base && !files.iter().any(|file| file == parent) {
                files.push(parent.to_path_buf());
            }
        }
        let mut archive = ZipWriter::new(fs::File::create(destination)?);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        for path in files {
            let name = path
                .strip_prefix(&base)
                .unwrap()
                .to_str()
                .unwrap()
                .replace('\\', "/");
            if path.is_dir() {
                archive
                    .add_directory(format!("{name}/"), options)
                    .map_err(io::Error::other)?;
            } else {
                archive
                    .start_file(name, options)
                    .map_err(io::Error::other)?;
                io::copy(&mut fs::File::open(path)?, &mut archive)?;
            }
        }
        archive.finish().map_err(io::Error::other)?;
        Ok(())
    }

    /// Imports the original data ZIP layout. The caller resets the active save/state and exits,
    /// as the Java file-chooser callback does after this method returns.
    pub fn import_data(&mut self, source: &Path) -> io::Result<()> {
        // Reading the archive before removing saves also supports an archive located in saves/.
        let mut archive =
            ZipArchive::new(Cursor::new(fs::read(source)?)).map_err(io::Error::other)?;
        if archive.index_for_name("settings.bin").is_none() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Not valid save data.",
            ));
        }
        let base = self.settings.get_data_directory();
        for name in ["saves", "assetCache", "tmp"] {
            let directory = base.join(name);
            if directory.exists() {
                fs::remove_dir_all(directory)?;
            }
        }
        for index in 0..archive.len() {
            let mut entry = archive.by_index(index).map_err(io::Error::other)?;
            let name = entry.enclosed_name().ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Data archive entry leaves the game data directory",
                )
            })?;
            let destination = base.join(name);
            if entry.is_dir() {
                fs::create_dir_all(destination)?;
            } else {
                fs::create_dir_all(destination.parent().unwrap())?;
                io::copy(&mut entry, &mut fs::File::create(destination)?)?;
            }
        }
        self.settings.clear();
        self.settings.load()
    }

    /// SettingsMenuDialog's post-import cache cleanup, before the game state is reset.
    pub fn clear_map_previews(&self) -> io::Result<()> {
        let path = self.settings.get_data_directory().join("previews");
        if path.exists() {
            fs::remove_dir_all(path)?;
        }
        Ok(())
    }
}
