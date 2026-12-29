// Source: core/src/mindustry/ui/dialogs/FileChooserDialog.java
// Source: Arc/arc-core/src/arc/files/Fi.java (list, parent)
//! In-game chooser for legacy Android storage and DesktopLauncher native-dialog failures.
use super::network_widgets::{DialogFields, DialogFrame};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, ellipsis},
    file_chooser::FileChooserRequest,
    fonts::{Cursor, icon_code},
    menu_builder::MenuAssetSource,
};
use crate::{
    arc::{
        scene::ui::scroll_pane::ScrollPane,
        settings::{SettingValue, Settings},
    },
    graphics::draw::{DrawList, FontKind, align},
};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub struct FileHistory {
    history: Vec<PathBuf>,
    index: usize,
}
impl FileHistory {
    pub fn push(&mut self, file: PathBuf) {
        if self.index != self.history.len() {
            self.history.truncate(self.index);
        }
        self.history.push(file);
        self.index += 1;
    }
    pub fn can_back(&self) -> bool {
        self.index != 1 && self.index > 0
    }
    pub fn can_forward(&self) -> bool {
        self.index < self.history.len()
    }
    pub fn back(&mut self) -> Option<&Path> {
        if !self.can_back() {
            return None;
        }
        self.index -= 1;
        Some(&self.history[self.index - 1])
    }
    pub fn forward(&mut self) -> Option<&Path> {
        if !self.can_forward() {
            return None;
        }
        let index = self.index;
        self.index += 1;
        Some(&self.history[index])
    }
}
struct Entry {
    name: String,
    directory: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Home,
    Back,
    Forward,
    Up,
    Parent,
    Entry(usize),
    FileName,
    Cancel,
    Accept,
}
const NAV: [(Hit, &str); 4] = [
    (Hit::Home, "home"),
    (Hit::Back, "left"),
    (Hit::Forward, "right"),
    (Hit::Up, "upOpen"),
];

pub struct FileChooserDialog {
    pub shown: bool,
    pub directory: PathBuf,
    pub file_name: String,
    pub request: FileChooserRequest,
    home: PathBuf,
    history: FileHistory,
    entries: Vec<Entry>,
    frame: DialogFrame,
    pane: ScrollPane,
    rows: Bounds,
    pressed: Option<Hit>,
    field: DialogFields<1>,
}

impl FileChooserDialog {
    pub fn new(request: FileChooserRequest, home: PathBuf, settings: &Settings) -> Self {
        Self {
            shown: false,
            directory: Self::last_directory(settings, &home),
            file_name: String::new(),
            request,
            home,
            history: FileHistory::default(),
            entries: Vec::new(),
            frame: DialogFrame::default(),
            pane: ScrollPane::default(),
            rows: Bounds::default(),
            pressed: None,
            field: DialogFields::new([0]),
        }
    }
    pub fn last_directory(settings: &Settings, home: &Path) -> PathBuf {
        let last = settings
            .get_string("lastDirectory")
            .map(PathBuf::from)
            .unwrap_or_else(|| home.to_owned());
        if last.exists() { last } else { home.to_owned() }
    }
    pub fn set_last_directory(settings: &mut Settings, directory: &Path) {
        settings.put(
            "lastDirectory",
            SettingValue::String(directory.to_string_lossy().into_owned()),
        );
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.setup_widgets();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if self.shown {
            self.setup_widgets();
        }
    }
    fn setup_widgets(&mut self) {
        self.file_name.clear();
        self.field = DialogFields::new([0]);
        self.field.fields[0].only_font_chars = false;
        self.field.fields[0].disabled = self.request.open;
        self.pressed = None;
        self.pane = ScrollPane::default();
        self.pane.set_overscroll(false, false);
        self.update_files(true);
    }
    fn update_files(&mut self, push: bool) {
        if push {
            self.history.push(self.directory.clone());
        }
        self.entries.clear();
        // Fi.list(FileFilter) returns an empty array if File.list() is null.
        if let Ok(entries) = fs::read_dir(&self.directory) {
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                let path = entry.path();
                let directory = path.is_dir();
                if directory
                    || self.request.extensions.iter().any(|extension| {
                        path.extension()
                            .and_then(|value| value.to_str())
                            .is_some_and(|value| extension.eq_ignore_ascii_case(value))
                    })
                {
                    self.entries.push(Entry { name, directory });
                }
            }
        }
        self.entries.sort_by(|a, b| {
            b.directory.cmp(&a.directory).then_with(|| {
                a.name
                    .to_lowercase()
                    .encode_utf16()
                    .cmp(b.name.to_lowercase().encode_utf16())
            })
        });
        self.pane.set_scroll_y(0.0);
        if self.request.open {
            self.file_name.clear();
        }
    }
    fn change_directory(&mut self, directory: PathBuf, push: bool, settings: &mut Settings) {
        self.directory = directory;
        Self::set_last_directory(settings, &self.directory);
        self.update_files(push);
    }
    fn nav_button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let width = (self.frame.width - 20.0 * s) / 4.0;
        Bounds::new(
            10.0 * s + index as f32 * width,
            self.frame.height - 124.0 * s,
            width,
            60.0 * s,
        )
    }
    fn entry_bounds(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let offset = if index == 0 { 2.0 } else { 4.0 };
        Bounds::new(
            self.rows.x + 5.0 * s,
            self.rows.y + self.rows.height - ((index + 1) as f32 * 50.0 + offset) * s,
            self.rows.width - 17.0 * s,
            50.0 * s,
        )
    }
    fn bottom(&self, accept: bool) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            if accept {
                self.frame.width * 0.5
            } else {
                10.0 * s
            },
            8.0 * s,
            self.frame.width * 0.5 - 10.0 * s,
            60.0 * s,
        )
    }
    fn enabled(&self, hit: Hit) -> bool {
        match hit {
            Hit::Back => self.history.can_back(),
            Hit::Forward => self.history.can_forward(),
            Hit::Accept if self.request.open => {
                let file = self.directory.join(&self.file_name);
                file.exists() && !file.is_dir()
            }
            Hit::Accept => self.file_name.chars().any(|c| c != ' '),
            _ => true,
        }
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if self.bottom(false).contains(x, y) {
            return Some(Hit::Cancel);
        }
        if self.bottom(true).contains(x, y) && self.enabled(Hit::Accept) {
            return Some(Hit::Accept);
        }
        if !self.request.open && self.field.fields[0].bounds.contains(x, y) {
            return Some(Hit::FileName);
        }
        for (index, (hit, _)) in NAV.into_iter().enumerate() {
            if self.enabled(hit) && self.nav_button(index).contains(x, y) {
                return Some(hit);
            }
        }
        if self.pane.area.contains(x, y) {
            if self.entry_bounds(0).contains(x, y) {
                return Some(Hit::Parent);
            }
            for index in 0..self.entries.len() {
                if self.entry_bounds(index + 1).contains(x, y) {
                    return Some(Hit::Entry(index));
                }
            }
        }
        None
    }
    pub fn enter(&mut self) -> Option<PathBuf> {
        if !self.enabled(Hit::Accept) {
            return None;
        }
        self.shown = false;
        let mut path = self.directory.join(&self.file_name);
        if !self.request.open {
            crate::ui::file_chooser::replace_extension(&mut path, &self.request.extensions[0]);
        }
        Some(path)
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.field.focus_id(&[0])
    }
    pub fn cancel_native_repeat(&mut self, field: u64) {
        self.field.cancel_native_repeat(field);
    }
    pub fn act(&mut self, delta: f32) {
        self.pane.act(delta);
    }
    pub fn input(
        &mut self,
        event: UiInput,
        settings: &mut Settings,
        metrics: &impl TextMetrics,
        scroll_x: f32,
    ) -> io::Result<(Vec<UiAction>, Option<PathBuf>)> {
        let target = (self.hit() == Some(Hit::FileName)).then_some(0);
        let changes = self
            .field
            .input(&[0], target, self.frame.pointer, &event, metrics)?;
        if let Some((_, text)) = changes.changed {
            self.file_name = text;
        }
        if changes.enter.is_some() || matches!(event, UiInput::KeyEnter) {
            return Ok((changes.actions, self.enter()));
        }
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.pane.drag([x, y]) {
                    self.pressed = None;
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::PointerDown => {
                self.pressed = if self.pane.press(self.frame.pointer, true) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if !self.pane.release(self.frame.pointer) && pressed == self.hit() {
                    match pressed {
                        Some(Hit::Cancel) => self.shown = false,
                        Some(Hit::Accept) => return Ok((changes.actions, self.enter())),
                        Some(Hit::Home) => self.change_directory(self.home.clone(), true, settings),
                        Some(Hit::Up | Hit::Parent) => {
                            self.directory.pop();
                            // The toolbar up button does not persist lastDirectory.
                            if pressed == Some(Hit::Parent) {
                                Self::set_last_directory(settings, &self.directory);
                            }
                            self.update_files(true);
                        }
                        Some(Hit::Back) => {
                            let directory = self.history.back().unwrap().to_owned();
                            self.change_directory(directory, false, settings);
                        }
                        Some(Hit::Forward) => {
                            let directory = self.history.forward().unwrap().to_owned();
                            self.change_directory(directory, false, settings);
                        }
                        Some(Hit::Entry(index)) => {
                            let entry = &self.entries[index];
                            if entry.directory {
                                self.change_directory(
                                    self.directory.join(&entry.name),
                                    true,
                                    settings,
                                );
                            } else {
                                self.file_name.clone_from(&entry.name);
                                self.field.fields[0].set_text(&self.file_name, metrics);
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } => self.pane.wheel(scroll_x, amount),
            _ => {}
        }
        Ok((changes.actions, None))
    }
    fn state(&self, list: &mut DrawList, hit: Hit, bounds: Bounds, checked: bool) -> &'static str {
        if !self.enabled(hit) {
            return "disabled";
        }
        list.cursor_hit(bounds.rect(), Cursor::Hand);
        if self.pressed == Some(hit) {
            "down"
        } else if checked {
            "checked"
        } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        mobile: bool,
    ) {
        let s = self.frame.scale;
        self.frame
            .background(list, bundle, styles, &self.request.title);
        for (index, (hit, icon)) in NAV.into_iter().enumerate() {
            let bounds = self.nav_button(index);
            let state = self.state(list, hit, bounds, false);
            styles
                .get("defaulti")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = if self.enabled(hit) {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + bounds.width / 2.0, bounds.y + 30.0 * s],
            );
        }

        let bottom = if self.request.open { 68.0 } else { 110.0 } * s;
        let pane = Bounds::new(
            10.0 * s,
            bottom,
            self.frame.width - 20.0 * s,
            self.nav_button(0).y - bottom,
        );
        let up = format!("..{}", self.directory.display());
        let row_width = metrics.width(&up, FontKind::Default, s) + 60.0 * s;
        let content_height = ((self.entries.len() + 1) as f32 * 50.0 + 4.0) * s;
        let style = styles.get("defaultPane");
        self.pane.set_style(style, assets, s);
        self.rows = self.pane.layout(pane, [row_width, content_height]);
        list.push_clip(self.pane.area.rect());
        for index in 0..=self.entries.len() {
            let bounds = self.entry_bounds(index);
            if bounds.y + bounds.height <= self.pane.area.y
                || bounds.y >= self.pane.area.y + self.pane.area.height
            {
                continue;
            }
            let (hit, name, icon, selected) = if index == 0 {
                (Hit::Parent, up.clone(), "upOpen", false)
            } else {
                let entry = &self.entries[index - 1];
                let name = ellipsis(
                    &entry.name.replace('[', "[["),
                    bounds.width - 43.0 * s,
                    FontKind::Default,
                    metrics,
                    s,
                );
                (
                    Hit::Entry(index - 1),
                    name,
                    if entry.directory {
                        "folder"
                    } else {
                        "fileText"
                    },
                    entry.name == self.file_name,
                )
            };
            let state = self.state(list, hit, bounds, selected);
            styles
                .get("flatTogglet")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 20.0 * s, bounds.y + 25.0 * s],
            );
            list.text(
                name,
                [bounds.x + 43.0 * s, bounds.y + 25.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.pane.draw_bars(list, style, s, WHITE);
        if !self.request.open {
            let label = bundle.resolve("@filename");
            let x = 20.0 * s + metrics.width(label, FontKind::Default, s);
            let bounds = Bounds::new(x, 70.0 * s, self.frame.width - 10.0 * s - x, 40.0 * s);
            list.color = WHITE;
            list.text(
                label,
                [10.0 * s, bounds.y + 20.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            self.field
                .prepare(0, &self.file_name, bounds, s, mobile, metrics);
            self.field.draw(0, list, styles, metrics, assets);
        }
        for hit in [Hit::Cancel, Hit::Accept] {
            let bounds = self.bottom(hit == Hit::Accept);
            let state = self.state(list, hit, bounds, false);
            styles
                .get("defaultt")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = if self.enabled(hit) {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            let text = if hit == Hit::Cancel {
                "@cancel"
            } else if self.request.open {
                "@load"
            } else {
                "@save"
            };
            list.text(
                bundle.resolve(text),
                [bounds.x + bounds.width / 2.0, bounds.y + 30.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
