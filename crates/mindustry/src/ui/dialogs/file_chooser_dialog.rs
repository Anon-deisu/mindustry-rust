// Source: core/src/mindustry/ui/dialogs/FileChooserDialog.java
//! Original in-game file chooser used only by the platform's documented native-dialog failure path.
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, WHITE},
    file_chooser::FileChooserRequest,
    fonts::icon_code,
};
use crate::{
    arc::settings::{SettingValue, Settings},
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
    path: PathBuf,
    directory: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Home,
    Back,
    Forward,
    Up,
    Entry(usize),
    FileName,
    Cancel,
    Accept,
}

pub struct FileChooserDialog {
    pub shown: bool,
    pub directory: PathBuf,
    pub file_name: String,
    pub request: FileChooserRequest,
    home: PathBuf,
    history: FileHistory,
    entries: Vec<Entry>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
    field_focus: bool,
}
impl FileChooserDialog {
    pub fn new(
        request: FileChooserRequest,
        home: PathBuf,
        settings: &Settings,
    ) -> io::Result<Self> {
        let directory = Self::last_directory(settings, &home);
        let mut result = Self {
            shown: false,
            directory,
            file_name: String::new(),
            request,
            home,
            history: FileHistory::default(),
            entries: Vec::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            field_focus: false,
        };
        result.update_files(true)?;
        Ok(result)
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
    pub fn show(&mut self) -> io::Result<()> {
        self.shown = true;
        self.file_name.clear();
        self.update_files(true)
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) -> io::Result<()> {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.file_name.clear();
        self.update_files(true)
    }
    fn update_files(&mut self, push: bool) -> io::Result<()> {
        if push {
            self.history.push(self.directory.clone());
        }
        self.entries.clear();
        for entry in fs::read_dir(&self.directory)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().starts_with('.') {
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
                self.entries.push(Entry { path, directory });
            }
        }
        self.entries.sort_by(|a, b| {
            b.directory.cmp(&a.directory).then_with(|| {
                a.path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .to_lowercase()
                    .encode_utf16()
                    .cmp(
                        b.path
                            .file_name()
                            .unwrap()
                            .to_string_lossy()
                            .to_lowercase()
                            .encode_utf16(),
                    )
            })
        });
        self.scroll = 0.0;
        if self.request.open {
            self.file_name.clear();
        }
        Ok(())
    }
    fn change_directory(
        &mut self,
        directory: PathBuf,
        push: bool,
        settings: &mut Settings,
    ) -> io::Result<()> {
        self.directory = directory;
        Self::set_last_directory(settings, &self.directory);
        self.update_files(push)
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            13.0 * self.scale,
            if self.request.open {
                76.0 * self.scale
            } else {
                122.0 * self.scale
            },
            self.width - 36.0 * self.scale,
            self.height
                - if self.request.open {
                    250.0 * self.scale
                } else {
                    296.0 * self.scale
                },
        )
    }
    fn nav_button(&self, index: usize) -> Bounds {
        Bounds::new(
            10.0 * self.scale + index as f32 * (self.width - 20.0 * self.scale) / 4.0,
            self.height - 124.0 * self.scale,
            (self.width - 20.0 * self.scale) / 4.0,
            60.0 * self.scale,
        )
    }
    fn entry_bounds(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x,
            pane.y + pane.height + self.scroll - (index + 1) as f32 * 50.0 * self.scale,
            pane.width,
            50.0 * self.scale,
        )
    }
    fn bottom(&self, accept: bool) -> Bounds {
        Bounds::new(
            if accept {
                self.width / 2.0
            } else {
                10.0 * self.scale
            },
            8.0 * self.scale,
            self.width / 2.0 - 10.0 * self.scale,
            60.0 * self.scale,
        )
    }
    fn file_field(&self) -> Bounds {
        Bounds::new(
            120.0 * self.scale,
            76.0 * self.scale,
            self.width - 140.0 * self.scale,
            40.0 * self.scale,
        )
    }
    fn can_accept(&self) -> bool {
        if self.request.open {
            let file = self.directory.join(&self.file_name);
            file.exists() && !file.is_dir()
        } else {
            !self.file_name.replace(' ', "").is_empty()
        }
    }
    fn hit(&self) -> Option<Hit> {
        if self
            .bottom(false)
            .contains(self.pointer[0], self.pointer[1])
        {
            return Some(Hit::Cancel);
        }
        if self.can_accept() && self.bottom(true).contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::Accept);
        }
        if !self.request.open && self.file_field().contains(self.pointer[0], self.pointer[1]) {
            return Some(Hit::FileName);
        }
        for (index, hit) in [Hit::Home, Hit::Back, Hit::Forward, Hit::Up]
            .into_iter()
            .enumerate()
        {
            if (hit != Hit::Back || self.history.can_back())
                && (hit != Hit::Forward || self.history.can_forward())
                && self
                    .nav_button(index)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(hit);
            }
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            for index in 0..=self.entries.len() {
                if self
                    .entry_bounds(index)
                    .contains(self.pointer[0], self.pointer[1])
                {
                    return Some(if index == 0 {
                        Hit::Up
                    } else {
                        Hit::Entry(index - 1)
                    });
                }
            }
        }
        None
    }
    pub fn enter(&mut self) -> Option<PathBuf> {
        if !self.can_accept() {
            return None;
        }
        self.shown = false;
        let mut path = self.directory.join(&self.file_name);
        if !self.request.open {
            crate::ui::file_chooser::replace_extension(&mut path, &self.request.extensions[0]);
        }
        Some(path)
    }
    pub fn input(
        &mut self,
        event: UiInput,
        settings: &mut Settings,
    ) -> io::Result<Option<PathBuf>> {
        match event {
            UiInput::KeyEnter => return Ok(self.enter()),
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.shown = false,
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.field_focus = self.pressed == Some(Hit::FileName);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Cancel) => self.shown = false,
                        Some(Hit::Accept) => return Ok(self.enter()),
                        Some(Hit::Home) => {
                            self.change_directory(self.home.clone(), true, settings)?
                        }
                        Some(Hit::Up) => {
                            let parent = self
                                .directory
                                .parent()
                                .unwrap_or(&self.directory)
                                .to_owned();
                            self.change_directory(parent, true, settings)?;
                        }
                        Some(Hit::Back) => {
                            let directory = self.history.back().unwrap().to_owned();
                            self.change_directory(directory, false, settings)?;
                        }
                        Some(Hit::Forward) => {
                            let directory = self.history.forward().unwrap().to_owned();
                            self.change_directory(directory, false, settings)?;
                        }
                        Some(Hit::Entry(index)) => {
                            let entry = &self.entries[index];
                            if entry.directory {
                                let path = entry.path.clone();
                                self.change_directory(path, true, settings)?;
                            } else {
                                self.file_name = entry
                                    .path
                                    .file_name()
                                    .unwrap()
                                    .to_string_lossy()
                                    .into_owned();
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Scroll { amount } => {
                let content = (self.entries.len() + 1) as f32 * 50.0 * self.scale;
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (content - self.pane().height).max(0.0));
            }
            UiInput::Text(text) if self.field_focus && !self.request.open => self
                .file_name
                .extend(text.chars().filter(|character| !character.is_control())),
            UiInput::KeyBackspace if self.field_focus && !self.request.open => {
                self.file_name.pop();
            }
            _ => {}
        }
        Ok(None)
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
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
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            &self.request.title,
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            10.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 20.0 * self.scale,
            3.0 * self.scale,
        );
        for (index, icon) in ["home", "left", "right", "upOpen"].into_iter().enumerate() {
            let enabled = match index {
                1 => self.history.can_back(),
                2 => self.history.can_forward(),
                _ => true,
            };
            let bounds = self.nav_button(index);
            styles
                .get("defaulti")
                .drawable(if enabled { "up" } else { "disabled" })
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + bounds.width / 2.0, bounds.y + 30.0 * self.scale],
            );
        }
        list.color = WHITE;
        list.push_clip([
            10.0 * self.scale,
            self.height - 168.0 * self.scale,
            self.width - 20.0 * self.scale,
            40.0 * self.scale,
        ]);
        list.text(
            self.directory.to_string_lossy(),
            [13.0 * self.scale, self.height - 148.0 * self.scale],
            self.scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
        list.pop_clip();
        list.push_clip(self.pane().rect());
        for index in 0..=self.entries.len() {
            let bounds = self.entry_bounds(index);
            let (name, icon, selected) = if index == 0 {
                (format!("..{}", self.directory.display()), "upOpen", false)
            } else {
                let entry = &self.entries[index - 1];
                let name = entry
                    .path
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                let selected = name == self.file_name;
                (
                    name.replace('[', "[["),
                    if entry.directory {
                        "folder"
                    } else {
                        "fileText"
                    },
                    selected,
                )
            };
            let state = if selected {
                "checked"
            } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("flatTogglet")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered(
                list,
                icon_code(icon).unwrap(),
                [bounds.x + 20.0 * self.scale, bounds.y + 25.0 * self.scale],
            );
            list.text(
                name,
                [bounds.x + 43.0 * self.scale, bounds.y + 25.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        if !self.request.open {
            let field = self.file_field();
            list.color = WHITE;
            list.text(
                bundle.resolve("@filename"),
                [10.0 * self.scale, field.y + 20.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            styles
                .get("defaultField")
                .drawable("background")
                .unwrap()
                .draw(list, field, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                &self.file_name,
                [field.x + 4.0 * self.scale, field.y + 20.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        for accept in [false, true] {
            let bounds = self.bottom(accept);
            let enabled = !accept || self.can_accept();
            styles
                .get("defaultt")
                .drawable(if enabled { "up" } else { "disabled" })
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = if enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            list.text(
                bundle.resolve(if !accept {
                    "@cancel"
                } else if self.request.open {
                    "@load"
                } else {
                    "@save"
                }),
                [bounds.x + bounds.width / 2.0, bounds.y + 30.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
