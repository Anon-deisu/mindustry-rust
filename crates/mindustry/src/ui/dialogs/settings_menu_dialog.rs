// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: core/src/mindustry/core/Control.java (init: UI scale confirmation)
// Source: core/src/mindustry/Vars.java (legacy UI scale)
// Source: core/src/mindustry/ui/Elems.java (check)
// Source: core/src/mindustry/core/UI.java (addDescTooltip)
// Source: Arc/arc-core/src/arc/scene/ui/ScrollPane.java (vertical scrolling)
// Source: Arc/arc-core/src/arc/scene/ui/ProgressBar.java (setValue)
// Source: Arc/arc-core/src/arc/scene/ui/Slider.java (touchUp)
//! Settings categories, all built-in preferences, pointer-driven controls, and Arc persistence.
//! The data archive methods preserve the original layout; their file chooser and campaign reset UI
//! use the shared Arc TextField/TextArea and native command routing.

use super::network_widgets::{DialogFrame, DialogTooltips};
use crate::{
    arc::{
        scene::ui::{
            scroll_pane::ScrollPane,
            text_area::TextArea,
            text_field::{
                TextField, TextFieldCommand, TextFieldFocusTarget, TextFieldStyle, next_focus,
            },
            tooltip::TooltipTarget,
        },
        settings::{SettingValue, Settings},
        util::floating_decimal::float_to_java_string,
    },
    graphics::draw::{DrawList, FontKind, align},
    modding::data::DataAsset,
    ui::{
        Bundle, Styles, UiAction, UiInput,
        bundle::FormatArgument,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{Cursor as UiCursor, icon_code},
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

#[derive(Clone, Debug)]
pub enum ValueFormat {
    Integer,
    Percent,
    Seconds,
    Pixels,
    QuarterMultiplier,
    BloomPercent,
    Multiplier,
    Fps,
    Custom(Rc<RefCell<String>>),
}

impl ValueFormat {
    pub fn format(&self, value: i32, bundle: &Bundle) -> String {
        match self {
            Self::Integer => value.to_string(),
            Self::Percent => format!("{value}%"),
            Self::Seconds => bundle.format_values("setting.seconds", &[FormatArgument::Integer(value.into())]),
            Self::Pixels => format!("{value}px"),
            Self::QuarterMultiplier => format!("{}x", float_to_java_string(value as f32 / 4.0)),
            Self::BloomPercent => format!("{}%", value * 25),
            Self::Multiplier => format!("{value}x"),
            Self::Fps if value > 240 => bundle.resolve("@setting.fpscap.none").to_owned(),
            Self::Fps => bundle.format_values("setting.fpscap.text", &[FormatArgument::Integer(value.into())]),
            Self::Custom(label) => label.borrow().clone(),
        }
    }
}

pub(crate) fn slider_value(value: f32, min: i32, max: i32, step: i32) -> i32 {
    let step = step as f32;
    let rounded = ((value / step) as f64 + 0.5).floor() as i32;
    (rounded as f32 * step).clamp(min as f32, max as f32) as i32
}

pub(crate) fn slider_derived(
    name: &str,
    value: i32,
    last_ui_scale: i32,
    ui_ready: bool,
) -> Option<(&'static str, SettingValue)> {
    match name {
        "uiscale" => Some(("uiscalechanged", SettingValue::Bool(value != last_ui_scale))),
        // These three callbacks run only once ui.settings is installed.
        "lasersopacity" if ui_ready => Some(("preferredlaseropacity", SettingValue::Int(value))),
        "maxmagnificationmultiplierpercent" if ui_ready => Some((
            "maxzoomingamemultiplier",
            SettingValue::Float(value as f32 / 100.0),
        )),
        "minmagnificationmultiplierpercent" if ui_ready => Some((
            "minzoomingamemultiplier",
            SettingValue::Float(value as f32 / 100.0),
        )),
        _ => None,
    }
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
    /// Script Setting.title and Setting.description are public, mutable fields.
    pub(crate) display: Option<(String, Option<String>)>,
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
        if let Some((title, _)) = &self.display {
            return title;
        }
        Self::title_for(&self.name, bundle)
    }
    pub(crate) fn title_for<'a>(name: &'a str, bundle: &'a Bundle) -> &'a str {
        // User-requested developer feature; not part of the upstream bundle.
        if name == "process-performance-stats" {
            return if bundle.locale().starts_with("zh") {
                "进程性能统计"
            } else {
                "Process performance statistics"
            };
        }
        let windows = format!("setting.{name}.name.windows");
        if cfg!(target_os = "windows") {
            if let Some(title) = bundle.get(&windows) {
                return title;
            }
        }
        bundle.get(&format!("setting.{name}.name")).unwrap_or(name)
    }
    pub fn description<'a>(&'a self, bundle: &'a Bundle) -> Option<&'a str> {
        if let Some((_, description)) = &self.display {
            return description.as_deref();
        }
        Self::description_for(&self.name, bundle)
    }
    pub(crate) fn description_for<'a>(name: &str, bundle: &'a Bundle) -> Option<&'a str> {
        if name == "process-performance-stats" {
            return Some(if bundle.locale().starts_with("zh") {
                "每秒独立采样进程，暂停时仍统计渲染 FPS。最近 10 秒内满 100 帧后，按最慢 1% 帧的平均耗时计算 1% Low。拖动标题移动，滚轮或 − / + 缩放。关闭后停止采样。"
            } else {
                "Samples the process at 1 Hz and tracks render FPS even while paused. After 100 frames, 1% Low uses the mean time of the slowest 1% in the last 10 s. Drag the title to move; scroll or use − / + to resize. Disabling stops sampling."
            });
        }
        bundle.get(&format!("setting.{name}.description"))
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
            display: None,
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
            display: None,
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
            display: None,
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
    pub icon: Option<CategoryIcon>,
    pub table: SettingsTable,
    pub builder: CategoryBuilder,
    pub(crate) script_table: Option<i32>,
}

#[derive(Clone)]
pub enum CategoryIcon {
    Region(String),
    Script(u64),
}

/// Image.draw runs in the script realm at this position in the menu batch.
#[derive(Clone, Copy)]
pub struct SettingsIconDraw {
    pub command: usize,
    pub z: f32,
    pub callback: u64,
    pub bounds: Bounds,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Menu,
    Category(usize),
}
#[derive(Clone, Copy)]
enum SettingsIcon<'a> {
    Glyph(&'static str),
    Category(&'a CategoryIcon),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Back,
    Menu(usize),
    Setting(usize),
    Reset,
}

/// Dialogs using the vertical defaultPane supply their child height during
/// layout. Input, fling, visual interpolation and the scrollbar belong to Arc.
#[derive(Default)]
pub(crate) struct SettingsScroll {
    pane: RefCell<ScrollPane>,
    pointer: [f32; 2],
}

impl SettingsScroll {
    // Dimensions of Tex.scrollKnobVerticalBlack before applying Scl.
    pub(crate) const WIDTH: f32 = 24.0;

    fn layout(scroll: &mut ScrollPane, bounds: Bounds, content: f32, scale: f32) {
        scroll.set_scrolling_disabled(true, false);
        scroll.set_vertical_knob_size(Self::WIDTH * scale, 40.0 * scale);
        scroll.layout(bounds, [0.0, content]);
    }

    pub(crate) fn act(&mut self, delta: f32) {
        self.pane.get_mut().act(delta);
    }

    pub(crate) fn resize(&mut self, pane: Bounds, content: f32) {
        let scroll = self.pane.get_mut();
        scroll.cancel();
        scroll.layout(pane, [0.0, content]);
    }

    pub(crate) fn offset(&self, pane: Bounds, content: f32) -> f32 {
        let max = content - pane.height;
        if max > 0.0 {
            max - (max - self.pane.borrow().visual_scroll_y()).trunc()
        } else {
            0.0
        }
    }

    pub(crate) fn content_width(pane: Bounds, content: f32, scale: f32) -> f32 {
        if content > pane.height {
            pane.width - Self::WIDTH * scale
        } else {
            pane.width
        }
    }

    pub(crate) fn wheel(&mut self, amount: f32, pane: Bounds, content: f32) {
        let scroll = self.pane.get_mut();
        scroll.layout(pane, [0.0, content]);
        scroll.wheel(0.0, amount);
    }

    pub(crate) fn press(&mut self, point: [f32; 2], pane: Bounds, content: f32, scale: f32) -> bool {
        self.pointer = point;
        let scroll = self.pane.get_mut();
        Self::layout(scroll, pane, content, scale);
        content > pane.height && scroll.press(point, true)
    }

    pub(crate) fn drag(
        &mut self,
        _previous: [f32; 2],
        point: [f32; 2],
        pane: Bounds,
        content: f32,
        scale: f32,
    ) -> bool {
        self.pointer = point;
        let scroll = self.pane.get_mut();
        Self::layout(scroll, pane, content, scale);
        scroll.drag(point)
    }

    pub(crate) fn release(&mut self) {
        self.pane.get_mut().release(self.pointer);
    }

    pub(crate) fn draw(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        pane: Bounds,
        content: f32,
        scale: f32,
    ) {
        let mut scroll = self.pane.borrow_mut();
        Self::layout(&mut scroll, pane, content, scale);
        scroll.draw_bars(list, styles.get("defaultPane"), scale, WHITE);
    }
}

impl crate::ui::Ui {
    pub(crate) fn update_settings_scrolls(&mut self, delta: f32) {
        self.controls.act(delta);
        self.language.act(delta, &mut self.settings.settings, self.bundle.default_locale());
        for (shown, scroll) in [
            (self.settings.shown, &mut self.settings.scroll),
            (self.game_data.shown, &mut self.game_data.scroll),
            (self.database.shown, &mut self.database.scroll),
            (self.mod_content.shown, &mut self.mod_content.scroll),
            (self.join.shown, &mut self.join.scroll),
            (self.admins.shown, &mut self.admins.scroll),
            (self.bans.shown, &mut self.bans.list.scroll),
        ] {
            if shown {
                scroll.act(delta);
            }
        }
        if self.content_info.shown {
            self.content_info.scroll.act(delta);
        }
        if self.traces.shown {
            for scroll in &mut self.traces.list_scroll {
                scroll.act(delta);
            }
        }
        if self.mods.shown {
            self.mods.act_scroll(delta);
        }
        if self.editor.info.shown {
            self.editor.info.act_scroll(delta);
        }
        if self.editor.locales.shown {
            self.editor.locales.act_scroll(delta);
        }
        if self.editor.sector_generate.shown {
            self.editor.sector_generate.act_scroll(delta);
        }
        for rules in [
            &mut self.editor.info_rules,
            &mut self.game_rules,
            &mut self.custom.play.custom_rules,
        ] {
            if rules.shown {
                for banned in [&mut rules.banned_blocks, &mut rules.banned_units] {
                    if banned.shown {
                        banned.act_scroll(delta);
                    }
                }
            }
        }
    }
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

struct ScaleConfirmation {
    frame: DialogFrame,
    ticks: f32,
}
impl ScaleConfirmation {
    fn button(&self, index: usize) -> Bounds {
        let frame = &self.frame;
        let width = (200.0 * frame.scale).min(frame.width / 2.0);
        Bounds::new(
            frame.width / 2.0 + (index as f32 - 1.0) * width,
            8.0 * frame.scale,
            width,
            60.0 * frame.scale,
        )
    }

    fn hit(&self) -> Option<usize> {
        self.frame.hits([(0, self.button(0), true), (1, self.button(1), true)])
    }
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
    icon_draws: Vec<SettingsIconDraw>,
    pub platform: SettingsPlatform,
    page: Page,
    width: f32,
    height: f32,
    last_rebuild_size: Option<[f32; 2]>,
    scale: f32,
    scroll: SettingsScroll,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    dragging: Option<usize>,
    focused_text: Option<usize>,
    text_widgets: BTreeMap<usize, SettingTextWidget>,
    descriptions: DialogTooltips,
    tooltip_targets: Vec<TooltipTarget>,
    pub(crate) last_ui_scale: i32,
    scale_confirmation: Option<ScaleConfirmation>,
}

impl SettingsMenuDialog {
    pub(super) fn resume_pointer(&mut self, pointer: [f32; 2]) {
        if let Some(dialog) = &mut self.scale_confirmation {
            dialog.frame.pointer = pointer;
        } else {
            self.pointer = pointer;
        }
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for widget in self.text_widgets.values_mut() {
            widget.field_mut().cancel_native_repeat(field_id);
        }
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
            icon_draws: Vec::new(),
            platform: SettingsPlatform::default(),
            page: Page::Menu,
            width: 0.0,
            height: 0.0,
            last_rebuild_size: None,
            scale: 1.0,
            scroll: SettingsScroll::default(),
            pointer: [0.0, 0.0],
            pressed: None,
            dragging: None,
            focused_text: None,
            text_widgets: BTreeMap::new(),
            descriptions: DialogTooltips::default(),
            tooltip_targets: Vec::new(),
            last_ui_scale: 100,
            scale_confirmation: None,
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
        if self.settings.get_int("uiscale") == 5 {
            self.settings.put("uiscale", SettingValue::Int(100));
        }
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
                changes.extend(self.apply_change(&item.name, SettingValue::Int(value), false, item.changed));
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
            icon: icon.map(CategoryIcon::Region),
            table,
            builder: Rc::new(RefCell::new(builder)),
            script_table: None,
        });
    }
    pub(crate) fn set_script_categories(&mut self, mut categories: Vec<SettingsCategory>) {
        let selected = match self.page {
            Page::Category(index) if index >= 4 => self.categories[index - 4].script_table,
            _ => None,
        };
        for category in &mut categories {
            // Updating the menu's Seq does not rebuild an existing SettingsTable.
            // Retain its live formatter labels and callback identities.
            if let Some(previous) = self.categories.iter().find(|old| old.script_table == category.script_table) {
                category.table.clone_from(&previous.table);
            }
        }
        self.categories.retain(|category| category.script_table.is_none());
        self.categories.extend(categories);
        if let Some(selected) = selected {
            match self.categories.iter().position(|category| category.script_table == Some(selected)) {
                Some(index) => self.page = Page::Category(index + 4),
                None => self.back_to_menu(),
            }
        }
        self.scroll.resize(self.pane(), self.content_height());
    }
    pub(crate) fn rebuild_table(&mut self, id: i32, rows: Vec<Setting>) {
        let mut visible = matches!(self.page, Page::Category(index) if index < 4 && index as i32 == id);
        match id {
            -1 => self.main.settings = rows,
            0 => self.game.settings = rows,
            1 => self.graphics.settings = rows,
            2 => self.sound.settings = rows,
            3 => self.dev.settings = rows,
            _ => {
                for (index, category) in self.categories.iter_mut().enumerate() {
                    if category.script_table == Some(id) {
                        category.table.settings.clone_from(&rows);
                        visible |= self.page == Page::Category(index + 4);
                    }
                }
            }
        }
        if visible {
            self.rebuild_widgets();
        }
    }
    fn rebuild_widgets(&mut self) {
        self.descriptions = DialogTooltips::default();
        self.tooltip_targets.clear();
        self.pressed = None;
        self.dragging = None;
        self.focused_text = None;
        self.text_widgets.clear();
        self.scroll.resize(self.pane(), self.content_height());
    }
    fn rebuild_sliders(&mut self, settings: &[Setting], changes: &mut Vec<SettingsChange>) {
        // SliderSetting.add installs the listener after setValue, then fires
        // change even when the stored value already equals the new value.
        for item in settings {
            if let SettingKind::Slider { min, max, step, .. } = item.kind {
                let value = slider_value(self.settings.get_int(&item.name) as f32, min, max, step);
                changes.extend(self.change_row(item, SettingValue::Int(value)));
            }
        }
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.back_to_menu();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.last_rebuild_size.get_or_insert([width, height]);
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.scroll.resize(self.pane(), self.content_height());
        if let Some(dialog) = &mut self.scale_confirmation {
            dialog.frame.resize(width, height, scale);
        }
    }

    pub(crate) fn on_resize(&mut self) -> Vec<UiAction> {
        let size = [self.width, self.height];
        if self.last_rebuild_size == Some(size) {
            return Vec::new();
        }
        self.last_rebuild_size = Some(size);
        let mut changes = Vec::new();
        // SettingsMenuDialog.onResize only recreates these four tables, in
        // this order. A mod's category keeps its actors and text focus.
        for index in [1, 2, 0, 3] {
            let rows = self.table(index).settings.clone();
            self.rebuild_sliders(&rows, &mut changes);
        }
        if matches!(self.page, Page::Category(0..=3)) {
            self.rebuild_widgets();
        }
        Self::actions(changes)
    }

    pub fn show_scale_confirmation(&mut self) {
        let mut frame = DialogFrame::default();
        frame.resize(self.width, self.height, self.scale);
        self.scale_confirmation = Some(ScaleConfirmation { frame, ticks: 60.0 * 11.0 });
    }

    pub fn confirming_scale(&self) -> bool {
        self.scale_confirmation.is_some()
    }

    fn reset_scale_and_quit(&mut self) -> UiAction {
        self.settings.put("uiscale", SettingValue::Int(100));
        self.settings.put("uiscalechanged", SettingValue::Bool(false));
        self.scale_confirmation = None;
        UiAction::Quit
    }

    pub fn update_scale_confirmation(&mut self, delta_ticks: f32) -> Option<UiAction> {
        let dialog = self.scale_confirmation.as_mut()?;
        if dialog.ticks <= 0.0 {
            return Some(self.reset_scale_and_quit());
        }
        dialog.ticks -= delta_ticks;
        None
    }

    pub fn scale_confirmation_input(&mut self, event: &UiInput) -> Vec<UiAction> {
        let dialog = self.scale_confirmation.as_mut().unwrap();
        match event {
            UiInput::PointerMoved { x, y } => dialog.frame.pointer = [*x, *y],
            UiInput::PointerDown => dialog.frame.pressed = dialog.hit(),
            UiInput::PointerUp => {
                let pressed = dialog.frame.pressed.take();
                if let Some(button) = dialog.hit().filter(|id| pressed == Some(*id)) {
                    if button == 0 {
                        return vec![self.reset_scale_and_quit()];
                    }
                    self.scale_confirmation = None;
                    return vec![UiAction::SettingsChanged(
                        self.put("uiscalechanged", SettingValue::Bool(false)),
                    )];
                }
            }
            _ => {}
        }
        Vec::new()
    }

    pub fn draw_scale_confirmation(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let Some(dialog) = &self.scale_confirmation else {
            return;
        };
        let frame = &dialog.frame;
        frame.background(list, bundle, styles, "@confirm");
        list.color = WHITE;
        let seconds = (dialog.ticks / 60.0) as i32;
        list.text_wrapped(
            bundle.format_values("uiscale.reset", &[FormatArgument::Integer(seconds.into())]),
            [frame.width / 2.0, frame.height / 2.0],
            frame.width - 20.0 * frame.scale,
            frame.scale,
            align::CENTER,
            FontKind::Default,
        );
        for (id, label) in ["@uiscale.cancel", "@ok"].into_iter().enumerate() {
            frame.button(list, bundle, styles, id, dialog.button(id), label, true);
        }
        list.reset();
    }
    fn back_to_menu(&mut self) {
        self.page = Page::Menu;
        self.descriptions = DialogTooltips::default();
        self.tooltip_targets.clear();
        self.scroll = SettingsScroll::default();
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
    fn menu_entries(&self) -> Vec<(&str, Option<SettingsIcon<'_>>, Option<usize>, Option<SettingsCommand>)> {
        use SettingsIcon::{Category, Glyph};
        let mut entries = vec![
            ("@settings.game", Some(Glyph("settings")), Some(0), None),
            ("@settings.graphics", Some(Glyph("image")), Some(1), None),
            ("@settings.sound", Some(Glyph("volumeUp")), Some(2), None),
            (
                "@settings.language",
                Some(Glyph("chat")),
                None,
                Some(SettingsCommand::Language),
            ),
        ];
        if !self.platform.mobile || self.settings.get_bool("keyboard") {
            entries.push((
                "@settings.controls",
                Some(Glyph("move")),
                None,
                Some(SettingsCommand::Controls),
            ));
        }
        entries.push((
            "@settings.data",
            Some(Glyph("save")),
            None,
            Some(SettingsCommand::GameData),
        ));
        entries.push(("@settings.dev", Some(Glyph("fileCode")), Some(3), None));
        for (index, category) in self.categories.iter().enumerate() {
            entries.push((
                &category.name,
                category.icon.as_ref().map(Category),
                Some(index + 4),
                None,
            ));
        }
        entries
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            0.0,
            82.0 * self.scale,
            self.width,
            self.height - 154.0 * self.scale,
        )
    }
    fn table_bounds(&self) -> Bounds {
        let pane = self.pane();
        let height = self.content_height();
        let available = SettingsScroll::content_width(pane, height, self.scale);
        let width = match self.page {
            Page::Menu => 300.0 * self.scale,
            Page::Category(_) => (self.width / 1.2).min(500.0 * self.scale),
        };
        let margin = match self.page {
            // prefs.margin(14), plus the Tex.button nine-patch insets around the menu.
            Page::Menu => 26.0,
            Page::Category(_) => 14.0,
        } * self.scale;
        Bounds::new(
            (available - width) / 2.0,
            pane.y + pane.height + self.scroll.offset(pane, height) - height + margin,
            width,
            height - 2.0 * margin,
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
    fn row_height(&self, setting: &Setting) -> f32 {
        (match setting.kind {
            SettingKind::Check => 52.0,
            SettingKind::Slider { .. } => 46.0,
            SettingKind::Text { multiline: false } => 48.0,
            SettingKind::Text { multiline: true } => 160.0,
        }) * self.scale
    }
    fn content_height(&self) -> f32 {
        match self.page {
            Page::Menu => (self.menu_entries().len() as f32 * 60.0 + 52.0) * self.scale,
            Page::Category(index) => {
                self.table(index)
                    .settings
                    .iter()
                    .map(|setting| self.row_height(setting))
                    .sum::<f32>()
                    + (28.0 + 66.0) * self.scale
            }
        }
    }
    fn row_bounds(&self, index: usize) -> Bounds {
        let bounds = self.table_bounds();
        let top = bounds.y + bounds.height;
        match self.page {
            Page::Menu => Bounds::new(
                bounds.x,
                top - (index + 1) as f32 * 60.0 * self.scale,
                bounds.width,
                60.0 * self.scale,
            ),
            Page::Category(category) => {
                let table = self.table(category);
                let offset: f32 = table.settings[..index]
                    .iter()
                    .map(|item| self.row_height(item))
                    .sum();
                let height = self.row_height(&table.settings[index]);
                let pad_top = match table.settings[index].kind {
                    SettingKind::Check => 7.0,
                    SettingKind::Slider { .. } => 4.0,
                    SettingKind::Text { .. } => 3.0,
                } * self.scale;
                Bounds::new(
                    bounds.x,
                    top - offset - height,
                    bounds.width,
                    height - pad_top,
                )
            }
        }
    }
    fn reset_bounds(&self) -> Bounds {
        let table = self.table_bounds();
        Bounds::new(
            table.x + (table.width - 240.0 * self.scale) / 2.0,
            table.y + 6.0 * self.scale,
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
        let callback = [&self.game, &self.graphics, &self.sound, &self.dev]
            .into_iter()
            .chain(self.categories.iter().map(|category| &category.table))
            .flat_map(|table| &table.settings)
            .find(|setting| setting.name == name)
            .and_then(|setting| setting.changed.clone());
        self.apply_change(name, value, true, callback)
    }
    fn change_row(&mut self, setting: &Setting, value: SettingValue) -> Vec<SettingsChange> {
        self.apply_change(&setting.name, value, true, setting.changed.clone())
    }
    fn apply_change(
        &mut self,
        name: &str,
        value: SettingValue,
        ui_ready: bool,
        callback: Option<SettingCallback>,
    ) -> Vec<SettingsChange> {
        let changed_value = value.clone();
        let mut changes = vec![self.put(name, value.clone())];
        if let SettingValue::Int(value) = value {
            let derived = slider_derived(name, value, self.last_ui_scale, ui_ready);
            if let Some((name, value)) = derived {
                changes.push(self.put(name, value));
            }
        }
        if let Some(callback) = callback {
            callback.borrow_mut()(changed_value);
        }
        changes
    }
    fn actions(changes: Vec<SettingsChange>) -> Vec<UiAction> {
        changes.into_iter().map(UiAction::SettingsChanged).collect()
    }
    fn slide(&mut self, index: usize, fire_unchanged: bool) -> Vec<UiAction> {
        let Page::Category(category) = self.page else {
            return Vec::new();
        };
        let setting = self.table(category).settings[index].clone();
        let SettingKind::Slider { min, max, step, .. } = setting.kind else {
            return Vec::new();
        };
        let bounds = self.row_bounds(index);
        // Slider.calculatePositionAndValue takes out both 4px background insets
        // as well as the 29px knob before mapping the pointer into the range.
        let inset = (4.0 + 29.0 / 2.0) * self.scale;
        let position = ((self.pointer[0] - bounds.x - inset) / (bounds.width - 2.0 * inset))
            .clamp(0.0, 1.0);
        let raw = min as f32 + position * (max - min) as f32;
        let value = slider_value(raw, min, max, step);
        if !fire_unchanged && value == self.settings.get_int(&setting.name) {
            return Vec::new();
        }
        Self::actions(self.change_row(&setting, SettingValue::Int(value)))
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !matches!(self.page, Page::Category(_)) {
            return None;
        }
        self.shown
            .then_some(self.focused_text)
            .flatten()
            .and_then(|index| self.text_widgets.get(&index))
            .filter(|widget| widget.field().focused())
            .map(|widget| widget.field().instance_id())
    }
    fn text_bounds(&self, index: usize) -> Bounds {
        let row = self.row_bounds(index);
        if let Page::Category(category) = self.page {
            if matches!(self.table(category).settings[index].kind, SettingKind::Text { multiline: false }) {
                return Bounds::new(row.x, row.y, 150.0_f32.min(row.width), row.height);
            }
        }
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
            field.mobile = self.platform.mobile;
            // Both original setting widgets read the preference in their update callback.
            if field.composition.is_none() {
                field.set_text(&value, metrics);
            }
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
            let setting = self.table(category).settings[index].clone();
            actions.extend(Self::actions(
                self.change_row(&setting, SettingValue::String(value)),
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
        metrics: &impl TextMetrics,
    ) -> Result<Vec<UiAction>, FromUtf16Error> {
        let previous = self.pointer;
        if let UiInput::PointerMoved { x, y } = &event {
            self.pointer = [*x, *y];
        }
        self.prepare_text(metrics);
        if let Some(actions) = self.input_text(&event, metrics)? {
            return Ok(actions);
        }
        let pane = self.pane();
        let content = self.content_height();
        match event {
            UiInput::PointerMoved { .. } => {
                if let Some(index) = self.dragging {
                    return Ok(self.slide(index, false));
                }
                if self.scroll.drag(previous, self.pointer, pane, content, self.scale) {
                    self.pressed = None;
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
            | UiInput::EditorKey { .. }
            | UiInput::KeyTab
            | UiInput::KeyF5
            | UiInput::PointerRightDown
            | UiInput::PointerRightUp
            | UiInput::PointerMiddleDown
            | UiInput::PointerMiddleUp => {}
            // Focused text events were consumed by the shared widget above.
            UiInput::Text(_) | UiInput::KeyBackspace | UiInput::TextField(_) => {}
            UiInput::Scroll { amount } => {
                self.scroll.wheel(amount, pane, content);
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
                        return Ok(self.slide(index, false));
                    }
                }
                if self.scroll.press(self.pointer, pane, content, self.scale) {
                    self.pressed = None;
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                let pressed = self.pressed.take();
                if let Some(index) = self.dragging.take() {
                    return Ok(self.slide(index, true));
                }
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => self.back(),
                        Some(Hit::Menu(index)) => {
                            let (_, _, category, command) = self.menu_entries()[index];
                            if let Some(category) = category {
                                self.page = Page::Category(category);
                                self.scroll = SettingsScroll::default();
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
                                let checked = !self.settings.get_bool(&setting.name);
                                let mut actions = Self::actions(
                                    self.change_row(&setting, SettingValue::Bool(checked)),
                                );
                                if setting.name == "pixelate" && checked {
                                    actions.push(UiAction::Trigger(
                                        crate::game::event_type::Trigger::EnablePixelation,
                                    ));
                                }
                                return Ok(actions);
                            }
                        }
                        Some(Hit::Reset) => {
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
                            self.rebuild_sliders(&items, &mut changes);
                            self.rebuild_widgets();
                            return Ok(Self::actions(changes));
                        }
                        None => {}
                    }
                }
            }
        }
        Ok(Vec::new())
    }
    pub fn tooltip_targets(&self) -> &[TooltipTarget] {
        &self.tooltip_targets
    }
    pub fn take_icon_draws(&mut self) -> Vec<SettingsIconDraw> {
        std::mem::take(&mut self.icon_draws)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.prepare_text(metrics);
        self.tooltip_targets.clear();
        self.icon_draws.clear();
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
            4.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 8.0 * self.scale,
            3.0 * self.scale,
        );
        list.push_clip(pane.rect());
        match self.page {
            Page::Menu => {
                let table = self.table_bounds();
                let inset = 12.0 * self.scale;
                list.color = WHITE;
                list.nine_patch(
                    "button",
                    [
                        table.x - inset,
                        table.y - inset,
                        table.width + 2.0 * inset,
                        table.height + 2.0 * inset,
                    ],
                    self.scale,
                );
                let mut icons = Vec::new();
                for (index, (text, icon, _, _)) in self.menu_entries().iter().enumerate() {
                    if let Some(draw) = self.button(
                        list,
                        bundle,
                        styles,
                        assets,
                        self.row_bounds(index),
                        text,
                        *icon,
                        Hit::Menu(index),
                        "flatt",
                    ) {
                        icons.push(draw);
                    }
                }
                self.icon_draws = icons;
            }
            Page::Category(category) => {
                let settings = self.table(category).settings.clone();
                for (index, setting) in settings.iter().enumerate() {
                    let bounds = self.row_bounds(index);
                    if let Some(description) = setting.description(bundle) {
                        let mut actor = bounds;
                        if let SettingKind::Text { multiline } = setting.kind {
                            let label_width = metrics.width(setting.title(bundle), FontKind::Default, self.scale);
                            if multiline {
                                actor.height = metrics.line_height(FontKind::Default, self.scale);
                                actor.y = bounds.y + bounds.height - actor.height;
                                actor.width = label_width;
                            } else {
                                actor.width = self.text_widgets[&index].field().bounds.width + label_width;
                            }
                        }
                        let bottom = actor.y.max(pane.y);
                        let top = (actor.y + actor.height).min(pane.y + pane.height);
                        if top > bottom {
                            let mut target = self.descriptions.description(index, actor, description);
                            target.bounds.y = bottom;
                            target.bounds.height = top - bottom;
                            self.tooltip_targets.push(target);
                        }
                    }
                    let hover = pane.contains(self.pointer[0], self.pointer[1])
                        && bounds.contains(self.pointer[0], self.pointer[1]);
                    match setting.kind {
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
                            styles.get("defaultCheck").drawable(state).unwrap().draw(
                                list,
                                Bounds::new(
                                    bounds.x + 6.0 * self.scale,
                                    bounds.y + (bounds.height - 32.0 * self.scale) / 2.0,
                                    32.0 * self.scale,
                                    32.0 * self.scale,
                                ),
                                self.scale,
                                1.0,
                            );
                            list.color = WHITE;
                            list.text_wrapped(
                                setting.title(bundle),
                                [bounds.x + 46.0 * self.scale, bounds.y + bounds.height / 2.0],
                                bounds.width - 56.0 * self.scale,
                                self.scale,
                                align::LEFT,
                                FontKind::Default,
                            );
                        }
                        SettingKind::Slider {
                            min, max, ref format, ..
                        } => {
                            let style = styles.get("defaultSlider");
                            style.drawable("background").unwrap().draw(list, bounds, self.scale, 1.0);
                            let value = self.settings.get_int(&setting.name);
                            let progress = (value - min) as f32 / (max - min) as f32;
                            let knob_width = 29.0 * self.scale;
                            let knob_x = bounds.x + progress * (bounds.width - knob_width);
                            let state = if self.dragging == Some(index) {
                                "knobDown"
                            } else if hover {
                                "knobOver"
                            } else {
                                "knob"
                            };
                            style.drawable(state).unwrap().draw(
                                list,
                                Bounds::new(
                                    knob_x.round(),
                                    bounds.y.round(),
                                    knob_width.round(),
                                    bounds.height.round(),
                                ),
                                self.scale,
                                1.0,
                            );
                            list.color = WHITE;
                            let label = format.format(value, bundle);
                            let value_width = metrics.width(&label, FontKind::Outline, self.scale);
                            list.text_wrapped(
                                setting.title(bundle),
                                [bounds.x + 33.0 * self.scale, bounds.y + bounds.height / 2.0],
                                bounds.width - 76.0 * self.scale - value_width,
                                self.scale,
                                align::LEFT,
                                FontKind::Outline,
                            );
                            list.text(
                                label,
                                [
                                    bounds.x + bounds.width - 33.0 * self.scale,
                                    bounds.y + bounds.height / 2.0,
                                ],
                                self.scale,
                                0.0,
                                align::RIGHT,
                                FontKind::Outline,
                            );
                        }
                        SettingKind::Text { multiline } => {
                            list.color = WHITE;
                            let field = self.text_widgets.get_mut(&index).unwrap().field_mut();
                            let label = if multiline {
                                [bounds.x, bounds.y + bounds.height - 15.0 * self.scale]
                            } else {
                                [field.bounds.x + field.bounds.width, bounds.y + bounds.height / 2.0]
                            };
                            list.text(
                                setting.title(bundle), label, self.scale, 0.0, align::LEFT, FontKind::Default,
                            );
                            let style = if multiline { "areaField" } else { "defaultField" };
                            field.style =
                                TextFieldStyle::from_style(styles.get(style), assets, self.scale);
                            field.prepare(metrics);
                            field.draw(list, metrics, 1.0);
                        }
                    }
                }
                let _ = self.button(
                    list,
                    bundle,
                    styles,
                    assets,
                    self.reset_bounds(),
                    "@settings.reset",
                    None,
                    Hit::Reset,
                    "defaultt",
                );
            }
        }
        list.pop_clip();
        self.scroll.draw(list, styles, pane, self.content_height(), self.scale);
        let _ = self.button(
            list,
            bundle,
            styles,
            assets,
            self.back_bounds(),
            "@back",
            Some(SettingsIcon::Glyph("left")),
            Hit::Back,
            "defaultt",
        );
        list.reset();
    }
    fn button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
        bounds: Bounds,
        text: &str,
        icon: Option<SettingsIcon<'_>>,
        hit: Hit,
        style: &str,
    ) -> Option<SettingsIconDraw> {
        list.cursor_hit(bounds.rect(), UiCursor::Hand);
        let mut script_draw = None;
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
            let x = bounds.x + 24.0 * self.scale;
            let y = bounds.y + bounds.height / 2.0;
            match icon {
                SettingsIcon::Category(CategoryIcon::Region(name)) => {
                    let region = assets.region(name);
                    let fit = 32.0 * self.scale / region.width.max(region.height);
                    list.sprite(&region.name, x, y, region.width * fit, region.height * fit, 0.0);
                }
                SettingsIcon::Category(CategoryIcon::Script(callback)) => {
                    let size = 32.0 * self.scale;
                    script_draw = Some(SettingsIconDraw {
                        command: list.commands.len(),
                        z: list.z,
                        callback: *callback,
                        bounds: Bounds::new(x - size / 2.0, y - size / 2.0, size, size),
                    });
                }
                SettingsIcon::Glyph(name) => {
                    crate::ui::icon_draw::centered(list, icon_code(name).unwrap(), [x, y]);
                }
            }
        }
        let left = if icon.is_some() { 40.0 * self.scale } else { 0.0 };
        list.text_wrapped(
            bundle.resolve(text),
            [
                bounds.x + (bounds.width + left) / 2.0,
                bounds.y + bounds.height / 2.0,
            ],
            bounds.width - left,
            self.scale,
            align::CENTER,
            FontKind::Default,
        );
        script_draw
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
        let mut archive = ZipArchive::new(Cursor::new(fs::read(source)?)).map_err(|error| {
            if matches!(error, zip::result::ZipError::InvalidArchive(_)) {
                io::Error::new(io::ErrorKind::InvalidData, error)
            } else {
                io::Error::other(error)
            }
        })?;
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
            // ZipFi.walk visits files only; invalid entries do not abort the restore.
            if entry.is_dir() || !DataAsset::valid_path(entry.name()) {
                continue;
            }
            let destination = base.join(entry.name().replace('\\', "/"));
            fs::create_dir_all(destination.parent().unwrap())?;
            if destination.is_file() {
                fs::remove_file(&destination)?;
            }
            io::copy(&mut entry, &mut fs::File::create(destination)?)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loading_graphics_sliders_preserves_hidden_power_lines_and_saved_zoom() {
        let mut dialog = SettingsMenuDialog::new(&Bundle::default());
        dialog.settings.put("lasersopacity", SettingValue::Int(0));
        dialog.settings.put("preferredlaseropacity", SettingValue::Int(65));
        dialog.settings.put("maxzoomingamemultiplier", SettingValue::Float(1.5));
        dialog.settings.put("minzoomingamemultiplier", SettingValue::Float(2.0));

        dialog.loaded();
        assert_eq!(dialog.settings.get_int("lasersopacity"), 0);
        assert_eq!(dialog.settings.get_int("preferredlaseropacity"), 65);
        assert_eq!(dialog.settings.get_float("maxzoomingamemultiplier"), 1.5);
        assert_eq!(dialog.settings.get_float("minzoomingamemultiplier"), 2.0);

        dialog.change("lasersopacity", SettingValue::Int(100));
        dialog.change("maxmagnificationmultiplierpercent", SettingValue::Int(100));
        dialog.change("minmagnificationmultiplierpercent", SettingValue::Int(100));
        assert_eq!(dialog.settings.get_int("preferredlaseropacity"), 100);
        assert_eq!(dialog.settings.get_float("maxzoomingamemultiplier"), 1.0);
        assert_eq!(dialog.settings.get_float("minzoomingamemultiplier"), 1.0);
    }
}
