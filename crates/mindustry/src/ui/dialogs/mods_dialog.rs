// Source: core/src/mindustry/ui/dialogs/ModsDialog.java
mod content_errors;

use super::{
    network_widgets::{DialogFields, DialogFrame},
    settings_menu_dialog::SettingsScroll,
};
use crate::{
    arc::{
        settings::Settings,
        util::strings::{check_newer_semver, strip_colors},
    },
    core::Version,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    modding::{LoadedMod, ModListing, ModState, Mods},
    ui::{
        Bundle, Styles, UiAction, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModsCommand {
    ImportFiles,
    SetEnabled { name: String, enabled: bool },
    Remove { name: String },
    RestoreFailed,
    OpenFolder(PathBuf),
    OpenUri(String),
    Browse,
    ImportGithub(String),
    Reinstall { repo: String, is_java: bool },
    ViewContent(String),
    Reload,
    ViewWorkshop(String),
    Publish(String),
    Update(ModUpdate),
    UpdateAll(Vec<ModUpdate>),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModUpdate {
    pub repo: String,
    pub is_java: bool,
    pub release: Option<String>,
    pub version: String,
}
#[derive(Default)]
pub struct ModsCapabilities {
    pub github: bool,
    pub browser: bool,
    pub workshop: bool,
    pub reload: bool,
    pub view_content: bool,
}
/// Presentation of a LoadedMod. All changes run against the application's Mods.
struct ModRow {
    loaded: LoadedMod,
    repo: Option<String>,
    supported: bool,
    failed: bool,
}
enum Popup {
    Import,
    Github(String),
    Details(String),
    Remove(String),
    Reload,
}
pub struct ModsDialog {
    pub shown: bool,
    pub mobile: bool,
    pub steam: bool,
    pub capabilities: ModsCapabilities,
    pub requires_reload: bool,
    pub busy: bool,
    pub error: Option<String>,
    pub progress: Option<f32>,
    frame: DialogFrame,
    directory: PathBuf,
    rows: Vec<ModRow>,
    updates: BTreeMap<String, ModUpdate>,
    icons: BTreeMap<String, TextureRegion>,
    content_counts: BTreeMap<String, usize>,
    search: String,
    fields: DialogFields<2>,
    scroll: SettingsScroll,
    detail_scroll: SettingsScroll,
    detail_height: f32,
    content_errors: Option<content_errors::ContentErrors>,
    popup: Option<Popup>,
    last_repo: String,
}
impl Default for ModsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            steam: false,
            capabilities: ModsCapabilities::default(),
            requires_reload: false,
            busy: false,
            error: None,
            progress: None,
            frame: DialogFrame::default(),
            directory: PathBuf::new(),
            rows: Vec::new(),
            updates: BTreeMap::new(),
            icons: BTreeMap::new(),
            content_counts: BTreeMap::new(),
            search: String::new(),
            fields: DialogFields::new([0, 64]),
            scroll: SettingsScroll::default(),
            detail_scroll: SettingsScroll::default(),
            detail_height: 0.0,
            content_errors: None,
            popup: None,
            last_repo: String::new(),
        }
    }
}
impl ModsDialog {
    pub(crate) fn child_dialog_shown(&self) -> bool {
        matches!(self.popup, Some(Popup::Import | Popup::Details(_)))
    }

    pub fn sync(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.directory = mods.directory.clone();
        self.requires_reload = mods.requires_reload();
        self.last_repo = settings.get_string_or("lastmod", "").into();
        self.rows = mods
            .mods
            .iter()
            .map(|loaded| ModRow {
                loaded: loaded.clone(),
                repo: loaded.repo(settings).map(str::to_owned),
                supported: loaded.is_supported(version, false)
                    && loaded.state != ModState::Unsupported,
                failed: loaded.failed(settings),
            })
            .collect();
        self.updates
            .retain(|name, _| self.rows.iter().any(|row| &row.loaded.name == name));
    }
    /// ModsDialog.refreshModUpdates compares the compatible catalog release (if
    /// any), otherwise the listing version, against each installed mod version.
    pub fn set_updates(&mut self, listings: &[ModListing], version: &Version) {
        self.updates.clear();
        for row in &self.rows {
            if row.loaded.workshop_id.is_some() {
                continue;
            }
            let Some(repo) = row.repo.as_deref() else {
                continue;
            };
            let Some(listing) = listings
                .iter()
                .find(|listing| listing.repo.as_deref() == Some(repo))
            else {
                continue;
            };
            let release = listing.matching_game_release(version);
            let update_version = release
                .map(|release| release.version.as_str())
                .or(listing.version.as_deref());
            if check_newer_semver(update_version, row.loaded.meta.version.as_deref()) {
                self.updates.insert(
                    row.loaded.name.clone(),
                    ModUpdate {
                        repo: repo.to_owned(),
                        is_java: row.loaded.is_java(),
                        // ModsDialog's update callback passes null to githubImportMod;
                        // the catalog release chooses the displayed version only.
                        release: None,
                        version: update_version.unwrap().to_owned(),
                    },
                );
            }
        }
    }
    fn has_update(&self, name: &str) -> bool {
        self.updates.contains_key(name)
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.search.clear();
        self.fields = DialogFields::new([0, 64]);
        self.error = None;
    }
    pub fn show_content_errors(&mut self, mods: &Mods) {
        self.shown = true;
        self.frame.pressed = None;
        self.content_errors = Some(content_errors::ContentErrors::new(mods));
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        if !self.search_visible() {
            self.search.clear();
            self.fields.fields[0].set_focused(false);
        }
        self.scroll.release();
        self.detail_scroll.release();
    }
    pub fn set_icon(&mut self, name: String, region: TextureRegion) {
        self.icons.insert(name, region);
    }
    pub fn clear_icon(&mut self, name: &str) -> bool {
        self.icons.remove(name).is_some()
    }
    pub fn set_content_counts(&mut self, counts: BTreeMap<String, usize>) {
        self.content_counts = counts;
    }
    pub fn operation_completed(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.busy = false;
        self.progress = None;
        self.popup = None;
        self.error = None;
        self.sync(mods, settings, version);
    }
    pub fn update_completed(
        &mut self,
        repo: &str,
        mods: &Mods,
        settings: &Settings,
        version: &Version,
    ) {
        self.operation_completed(mods, settings, version);
        self.updates.retain(|_, update| update.repo != repo);
    }
    pub fn operation_failed(&mut self, message: String) {
        self.busy = false;
        self.progress = None;
        self.error = Some(message);
    }
    pub fn reload_completed(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.operation_completed(mods, settings, version);
        self.shown = false;
    }
    /// This path calls Mods.importMod; opening a chooser is not an import success.
    pub fn import_file(
        &mut self,
        file: &Path,
        force_enable: bool,
        mods: &mut Mods,
        settings: &mut Settings,
        version: &Version,
    ) -> Result<String, String> {
        match mods.import_mod(file, force_enable, settings) {
            Ok(name) => {
                self.operation_completed(mods, settings, version);
                Ok(name)
            }
            Err(message) => {
                self.operation_failed(message.clone());
                Err(message)
            }
        }
    }
    pub fn set_enabled(
        &mut self,
        name: &str,
        enabled: bool,
        mods: &mut Mods,
        settings: &mut Settings,
        version: &Version,
    ) -> Result<(), String> {
        match mods.set_enabled(name, enabled, settings) {
            Ok(()) => {
                self.operation_completed(mods, settings, version);
                Ok(())
            }
            Err(message) => {
                self.operation_failed(message.clone());
                Err(message)
            }
        }
    }
    pub fn remove_mod(
        &mut self,
        name: &str,
        mods: &mut Mods,
        settings: &Settings,
        version: &Version,
    ) -> Result<(), String> {
        match mods.remove_mod(name) {
            Ok(()) => {
                self.operation_completed(mods, settings, version);
                Ok(())
            }
            Err(message) => {
                self.operation_failed(message.clone());
                Err(message)
            }
        }
    }
    fn row_by_name(&self, name: &str) -> &ModRow {
        self.rows
            .iter()
            .find(|row| row.loaded.name == name)
            .unwrap()
    }
    fn visible(&self) -> Vec<usize> {
        let query = self.search.to_lowercase();
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                query.is_empty() || row.loaded.meta.display_name.as_ref()
                    .is_some_and(|name| name.to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let w = (556.0 * s).min(self.frame.width - 24.0 * s);
        let update_row = if self.updates.len() > 1 {
            72.0 * s
        } else {
            0.0
        };
        let reserved = if self.search_visible() { 340.0 } else { 284.0 };
        Bounds::new(
            (self.frame.width - w) / 2.0,
            102.0 * s + update_row,
            w,
            self.frame.height - reserved * s - update_row,
        )
    }
    fn detail_pane(&self) -> Bounds {
        self.frame.center(600.0, self.frame.height / self.frame.scale - 180.0)
    }
    fn search_visible(&self) -> bool {
        !self.rows.is_empty() && (!self.mobile || self.frame.height > self.frame.width)
    }
    fn update_all_bounds(&self) -> Bounds {
        let pane = self.pane();
        let s = self.frame.scale;
        Bounds::new(pane.x, 78.0 * s, pane.width, 60.0 * s)
    }
    fn top_button(&self, index: usize) -> Bounds {
        let p = self.pane();
        let s = self.frame.scale;
        Bounds::new(
            p.x + index as f32 * (p.width / 2.0),
            self.frame.height - 154.0 * s,
            p.width / 2.0 - 4.0 * s,
            60.0 * s,
        )
    }
    fn search_bounds(&self) -> Bounds {
        let p = self.pane();
        let offset = 40.0 * self.frame.scale;
        Bounds::new(
            p.x + offset,
            p.y + p.height + 8.0 * self.frame.scale,
            p.width - offset,
            48.0 * self.frame.scale,
        )
    }
    fn content_height(&self, visible: &[usize]) -> f32 {
        visible
            .iter()
            .map(|&index| {
                122.0
                    + if self.has_update(&self.rows[index].loaded.name) {
                        48.0
                    } else {
                        0.0
                    }
            })
            .sum::<f32>() * self.frame.scale
    }
    fn card(&self, position: usize, visible: &[usize], height: f32) -> Bounds {
        let p = self.pane();
        let s = self.frame.scale;
        let prior_height = self.content_height(&visible[..position]);
        Bounds::new(
            p.x,
            p.y + p.height + self.scroll.offset(p, height) - prior_height - 122.0 * s,
            SettingsScroll::content_width(p, height, s),
            110.0 * s,
        )
    }
    fn update_bounds(&self, card: Bounds) -> Bounds {
        Bounds::new(
            card.x,
            card.y - 48.0 * self.frame.scale,
            card.width,
            48.0 * self.frame.scale,
        )
    }
    fn import_button(&self, index: usize) -> Bounds {
        let p = self.frame.center(324.0, 176.0);
        let s = self.frame.scale;
        Bounds::new(
            p.x + 12.0 * s,
            p.y + p.height - (index + 1) as f32 * 82.0 * s,
            p.width - 24.0 * s,
            70.0 * s,
        )
    }
    fn detail_buttons(&self, row: &ModRow) -> Vec<(usize, &'static str, bool)> {
        let mut buttons = vec![(20, "@back", true)];
        if !self.mobile {
            buttons.push((30, "@mods.openfolder", true));
        }
        if row.repo.is_some() {
            buttons.push((31, "@mods.github.open", true));
            if row.loaded.workshop_id.is_none() {
                buttons.push((32, "@mods.browser.reinstall", self.capabilities.github));
            }
        }
        if self
            .content_counts
            .get(&row.loaded.name)
            .is_some_and(|count| *count > 0)
        {
            buttons.push((33, "@mods.viewcontent", self.capabilities.view_content));
        }
        buttons
    }
    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        if let Some(popup) = &self.popup {
            return match popup {
                Popup::Import => vec![
                    (20, self.frame.footer(0, 1), true),
                    (21, self.import_button(0), !self.busy),
                    (
                        22,
                        self.import_button(1),
                        self.capabilities.github && !self.busy,
                    ),
                ],
                Popup::Github(repo) => vec![
                    (20, self.frame.footer(0, 2), true),
                    (23, self.frame.footer(1, 2), !repo.is_empty() && !self.busy),
                    (24, self.frame.center(400.0, 50.0), !self.busy),
                ],
                Popup::Remove(_) => vec![
                    (20, self.frame.footer(0, 2), !self.busy),
                    (25, self.frame.footer(1, 2), !self.busy),
                ],
                Popup::Reload => vec![
                    (20, self.frame.footer(0, 2), !self.busy),
                    (
                        26,
                        self.frame.footer(1, 2),
                        self.capabilities.reload && !self.busy,
                    ),
                ],
                Popup::Details(name) => {
                    let values = self.detail_buttons(self.row_by_name(name));
                    let count = values.len();
                    values
                        .into_iter()
                        .enumerate()
                        .map(|(index, (id, _, enabled))| {
                            (id, self.frame.footer(index, count), enabled && !self.busy)
                        })
                        .collect()
                }
            };
        }
        let count = if self.mobile { 2 } else { 3 };
        let mut buttons = vec![
            (0, self.frame.footer(0, count), !self.busy),
            (1, self.top_button(0), !self.busy),
            (
                2,
                self.top_button(1),
                self.capabilities.browser && !self.busy,
            ),
            (3, self.search_bounds(), self.search_visible() && !self.busy),
            (4, self.frame.footer(1, count), !self.busy),
        ];
        if !self.mobile {
            buttons.push((5, self.frame.footer(2, count), true));
        }
        let p = self.pane();
        let s = self.frame.scale;
        let visible = self.visible();
        let height = self.content_height(&visible);
        for (position, &index) in visible.iter().enumerate() {
            let b = self.card(position, &visible, height);
            let row = &self.rows[index];
            let lower = if self.has_update(&row.loaded.name) {
                self.update_bounds(b).y
            } else {
                b.y
            };
            if b.y + b.height <= p.y || lower >= p.y + p.height {
                continue;
            }
            let clip = |b: Bounds| {
                Bounds::new(
                    b.x,
                    b.y.max(p.y),
                    b.width,
                    (b.y + b.height).min(p.y + p.height) - b.y.max(p.y),
                )
            };
            buttons.push((1000 + index * 4, clip(b), !self.busy));
            buttons.push((
                1001 + index * 4,
                clip(Bounds::new(
                    b.x + b.width - 104.0 * s,
                    b.y + b.height - 50.0 * s,
                    50.0 * s,
                    50.0 * s,
                )),
                row.supported && !self.busy,
            ));
            buttons.push((
                1002 + index * 4,
                clip(Bounds::new(
                    b.x + b.width - 54.0 * s,
                    b.y + b.height - 50.0 * s,
                    50.0 * s,
                    50.0 * s,
                )),
                !self.busy && (row.loaded.workshop_id.is_none() || self.capabilities.workshop),
            ));
            if self.has_update(&row.loaded.name) {
                buttons.push((2000 + index, clip(self.update_bounds(b)), !self.busy));
            }
            if self.steam && row.loaded.workshop_id.is_none() {
                buttons.push((
                    1003 + index * 4,
                    clip(Bounds::new(
                        b.x + b.width - 54.0 * s,
                        b.y + 8.0 * s,
                        50.0 * s,
                        50.0 * s,
                    )),
                    self.capabilities.workshop && !self.busy,
                ));
            }
        }
        if self.updates.len() > 1 {
            buttons.push((6, self.update_all_bounds(), !self.busy));
        }
        buttons.reverse();
        buttons
    }
    fn close(&mut self) -> Vec<ModsCommand> {
        if self.requires_reload {
            if self.capabilities.reload {
                self.shown = false;
                self.busy = true;
                return vec![ModsCommand::Reload];
            }
            self.popup = Some(Popup::Reload);
        } else {
            self.shown = false;
        }
        Vec::new()
    }
    fn activate(&mut self, id: usize) -> Vec<ModsCommand> {
        match id {
            0 => return self.close(),
            1 => self.popup = Some(Popup::Import),
            2 => return vec![ModsCommand::Browse],
            3 => {}
            4 => {
                if self.rows.iter().any(|row| row.failed) {
                    self.busy = true;
                    return vec![ModsCommand::RestoreFailed];
                }
                return vec![ModsCommand::OpenUri(
                    "https://mindustrygame.github.io/wiki/modding/1-modding/".into(),
                )];
            }
            5 => return vec![ModsCommand::OpenFolder(self.directory.clone())],
            6 => {
                self.busy = true;
                return vec![ModsCommand::UpdateAll(
                    self.updates.values().cloned().collect(),
                )];
            }
            2000..3000 => {
                let row = &self.rows[id - 2000];
                let update = self.updates.get(&row.loaded.name).unwrap();
                self.busy = true;
                return vec![ModsCommand::Update(update.clone())];
            }
            20 => self.popup = None,
            21 => {
                self.popup = None;
                return vec![ModsCommand::ImportFiles];
            }
            22 => {
                self.popup = Some(Popup::Github(self.last_repo.clone()));
                self.fields.fields[1].set_focused(true);
            }
            23 => {
                let Some(Popup::Github(value)) = self.popup.take() else {
                    unreachable!()
                };
                let text = value.trim().replace(' ', "");
                let repo = text
                    .strip_prefix("https://github.com/")
                    .unwrap_or(&text)
                    .to_owned();
                self.busy = true;
                return vec![ModsCommand::ImportGithub(repo)];
            }
            24 => {}
            25 => {
                let Some(Popup::Remove(name)) = self.popup.take() else {
                    unreachable!()
                };
                self.busy = true;
                return vec![ModsCommand::Remove { name }];
            }
            26 => {
                self.busy = true;
                return vec![ModsCommand::Reload];
            }
            30..=33 => {
                let Some(Popup::Details(name)) = &self.popup else {
                    unreachable!()
                };
                let row = self.row_by_name(name);
                return vec![match id {
                    30 => ModsCommand::OpenFolder(row.loaded.file.clone()),
                    31 => ModsCommand::OpenUri(format!(
                        "https://github.com/{}",
                        row.repo.as_ref().unwrap()
                    )),
                    32 => ModsCommand::Reinstall {
                        repo: row.repo.clone().unwrap(),
                        is_java: row.loaded.is_java(),
                    },
                    33 => ModsCommand::ViewContent(name.clone()),
                    _ => unreachable!(),
                }];
            }
            1000.. => {
                let row = &self.rows[(id - 1000) / 4];
                match (id - 1000) % 4 {
                    0 => {
                        self.detail_scroll = SettingsScroll::default();
                        self.popup = Some(Popup::Details(row.loaded.name.clone()));
                    }
                    1 => {
                        let command = ModsCommand::SetEnabled {
                            name: row.loaded.name.clone(),
                            enabled: !row.loaded.enabled(),
                        };
                        self.busy = true;
                        return vec![command];
                    }
                    2 => {
                        if let Some(workshop) = &row.loaded.workshop_id {
                            return vec![ModsCommand::ViewWorkshop(workshop.clone())];
                        }
                        self.popup = Some(Popup::Remove(row.loaded.name.clone()));
                    }
                    3 => return vec![ModsCommand::Publish(row.loaded.name.clone())],
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    fn active_fields(&self) -> &'static [usize] {
        if !self.shown || self.content_errors.is_some() || self.busy {
            return &[];
        }
        match self.popup {
            Some(Popup::Github(_)) => &[1],
            None if self.search_visible() => &[0],
            _ => &[],
        }
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.fields.cancel_native_repeat(field_id);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        self.fields.focus_id(self.active_fields())
    }
    fn prepare_fields(&mut self, metrics: &impl TextMetrics) {
        let s = self.frame.scale;
        if let Some(Popup::Github(repo)) = &self.popup {
            let bounds = self.frame.center(400.0, 50.0);
            self.fields.prepare(1, repo, bounds, s, self.mobile, metrics);
        } else if self.popup.is_none() && self.search_visible() {
            let bounds = self.search_bounds();
            self.fields.prepare(0, &self.search, bounds, s, self.mobile, metrics);
        }
    }
    pub fn input_with_metrics(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> std::io::Result<Vec<UiAction>> {
        if self.content_errors.is_some() {
            return Ok(self.input(event, bundle).into_iter().map(UiAction::ModsCommand).collect());
        }
        self.prepare_fields(metrics);
        let active = self.active_fields();
        let target = active.iter().copied().find(|&index| {
            self.fields.fields[index].bounds.contains(self.frame.pointer[0], self.frame.pointer[1])
        });
        let response = self.fields.input(active, target, self.frame.pointer, &event, metrics)?;
        let mut actions = response.actions;
        if let Some((index, value)) = response.changed {
            if index == 0 {
                self.search = value;
                self.scroll.resize(self.pane(), self.content_height(&self.visible()));
            } else if let Some(Popup::Github(repo)) = &mut self.popup {
                *repo = value;
            }
        }
        let github = matches!(self.popup, Some(Popup::Github(_)));
        let event = if response.enter == Some(1) { UiInput::KeyEnter } else { event };
        actions.extend(self.input(event, bundle).into_iter().map(UiAction::ModsCommand));
        if !github && matches!(self.popup, Some(Popup::Github(_))) {
            self.prepare_fields(metrics);
            let field = &mut self.fields.fields[1];
            field.set_cursor_position(field.text_utf16().len());
        }
        Ok(actions)
    }
    fn active_scroll(&mut self) -> Option<(&mut SettingsScroll, Bounds, f32)> {
        match self.popup {
            Some(Popup::Details(_)) => {
                let pane = self.detail_pane();
                Some((&mut self.detail_scroll, pane, self.detail_height))
            }
            None => {
                let pane = self.pane();
                let content = self.content_height(&self.visible());
                Some((&mut self.scroll, pane, content))
            }
            _ => None,
        }
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<ModsCommand> {
        if let Some(errors) = &mut self.content_errors {
            if errors.input(event, &mut self.frame) {
                self.content_errors = None;
                self.shown = false;
            }
            return Vec::new();
        }
        let pointer = self.frame.pointer;
        let scale = self.frame.scale;
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if let Some((scroll, pane, content)) = self.active_scroll() {
                    if scroll.drag(pointer, [x, y], pane, content, scale) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.buttons());
                if let Some((scroll, pane, content)) = self.active_scroll() {
                    if scroll.press(pointer, pane, content, scale) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerUp => {
                self.scroll.release();
                self.detail_scroll.release();
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|id| Some(*id) == pressed)
                {
                    return self.activate(id);
                }
            }
            UiInput::KeyEscape if !self.busy => {
                if self.popup.take().is_none() {
                    return self.close();
                }
            }
            UiInput::KeyEnter if !self.busy => {
                if matches!(&self.popup,Some(Popup::Github(text)) if !text.is_empty()) {
                    return self.activate(23);
                }
                if matches!(self.popup, Some(Popup::Remove(_))) {
                    return self.activate(25);
                }
            }
            UiInput::Scroll { amount } => {
                if let Some((scroll, pane, content)) = self.active_scroll() {
                    scroll.wheel(amount, pane, content);
                }
            }
            _ => {}
        }
        Vec::new()
    }
    fn state_text(row: &ModRow) -> Option<&'static str> {
        let loaded = &row.loaded;
        if loaded.is_outdated() {
            Some("@mod.incompatiblemod")
        } else if loaded.meta.is_blacklisted() {
            Some("@mod.blacklisted")
        } else if !row.supported {
            Some("@mod.incompatiblegame")
        } else if loaded.state == ModState::CircularDependencies {
            Some("@mod.circulardependencies")
        } else if loaded.state == ModState::IncompleteDependencies {
            Some("@mod.incompletedependencies")
        } else if loaded.has_unmet_dependencies() {
            Some("@mod.unmetdependencies")
        } else if loaded.has_content_errors() {
            Some("@mod.erroredcontent")
        } else if loaded.meta.hidden {
            Some("@mod.multiplayer.compatible")
        } else {
            None
        }
    }
    fn state_details(row: &ModRow, bundle: &Bundle) -> String {
        let loaded = &row.loaded;
        if loaded.is_outdated() {
            bundle.resolve("@mod.incompatiblemod.details").into()
        } else if loaded.meta.is_blacklisted() {
            bundle.resolve("@mod.blacklisted.details").into()
        } else if !row.supported {
            if loaded.state == ModState::Unsupported && loaded.is_java() {
                "Java bytecode mod: JVM mod provider is not connected.".into()
            } else {
                bundle.format(
                    "mod.requiresversion.details",
                    &[loaded.meta.min_game_version.as_deref().unwrap_or("0")],
                )
            }
        } else if loaded.state == ModState::CircularDependencies {
            bundle.resolve("@mod.circulardependencies.details").into()
        } else if loaded.state == ModState::IncompleteDependencies {
            bundle.format(
                "mod.incompletedependencies.details",
                &[&loaded.missing_dependencies.join(", ")],
            )
        } else if loaded.has_unmet_dependencies() {
            bundle.format(
                "mod.missingdependencies.details",
                &[&loaded.missing_dependencies.join(", ")],
            )
        } else if loaded.has_content_errors() {
            format!(
                "{}\n{}",
                bundle.resolve("@mod.erroredcontent.details"),
                loaded
                    .errored_content
                    .iter()
                    .map(|error| format!("{}: {}", error.file.display(), error.message))
                    .collect::<Vec<_>>()
                    .join("\n")
            )
        } else {
            String::new()
        }
    }
    fn draw_popup(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        popup: &Popup,
        metrics: &impl TextMetrics,
    ) -> f32 {
        let mut detail_height = 0.0;
        match popup {
            Popup::Import => {
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    21,
                    self.import_button(0),
                    "@mod.import.file",
                    !self.busy,
                );
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    22,
                    self.import_button(1),
                    "@mod.import.github",
                    self.capabilities.github && !self.busy,
                );
                if !self.capabilities.github {
                    let b = self.import_button(1);
                    self.frame.label(
                        list,
                        bundle,
                        "GitHub import: awaiting backend connection",
                        Bounds::new(
                            b.x,
                            b.y - 44.0 * self.frame.scale,
                            b.width,
                            40.0 * self.frame.scale,
                        ),
                    );
                }
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    20,
                    self.frame.footer(0, 1),
                    "@back",
                    true,
                );
            }
            Popup::Github(repo) => {
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    20,
                    self.frame.footer(0, 2),
                    "@cancel",
                    true,
                );
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    23,
                    self.frame.footer(1, 2),
                    "@ok",
                    !repo.is_empty() && !self.busy,
                );
            }
            Popup::Remove(_) | Popup::Reload => {
                let reload = matches!(popup, Popup::Reload);
                self.frame.label(
                    list,
                    bundle,
                    if reload {
                        "Mod reload: awaiting runtime connection; changes remain pending."
                    } else {
                        "@mod.remove.confirm"
                    },
                    self.frame.center(440.0, 140.0),
                );
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    20,
                    self.frame.footer(0, 2),
                    "@back",
                    !self.busy,
                );
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    if reload { 26 } else { 25 },
                    self.frame.footer(1, 2),
                    "@ok",
                    !self.busy && (!reload || self.capabilities.reload),
                );
            }
            Popup::Details(name) => {
                let row = self.row_by_name(name);
                let loaded = &row.loaded;
                let mut text = format!(
                    "[gray]{}\n[]{}",
                    bundle.resolve("@editor.name"),
                    loaded.meta.display_name.as_ref().unwrap()
                );
                for (key, value) in [
                    ("@editor.author", &loaded.meta.author),
                    ("@mod.version", &loaded.meta.version),
                    ("@editor.description", &loaded.meta.description),
                ] {
                    if let Some(value) = value {
                        text.push_str(&format!("\n\n[gray]{}\n[]{value}", bundle.resolve(key)));
                    }
                }
                let details = Self::state_details(row, bundle);
                if !details.is_empty() {
                    text.push_str(&format!(
                        "\n\n[accent]{}\n[]{details}",
                        bundle.resolve("@mod.disabled")
                    ));
                }
                if row.repo.is_some() && !self.capabilities.github {
                    text.push_str("\n\nReinstall: awaiting GitHub download backend connection.");
                }
                let p = self.detail_pane();
                let scale = self.frame.scale;
                detail_height = metrics.wrapped_height(&text, FontKind::Default, scale, p.width);
                let width = SettingsScroll::content_width(p, detail_height, scale);
                if width != p.width {
                    detail_height = metrics.wrapped_height(&text, FontKind::Default, scale, width);
                }
                list.push_clip(p.rect());
                self.frame.label(
                    list,
                    bundle,
                    &text,
                    Bounds::new(p.x, p.y + self.detail_scroll.offset(p, detail_height), width, p.height),
                );
                list.pop_clip();
                self.detail_scroll.draw(list, styles, p, detail_height, scale);
                let buttons = self.detail_buttons(row);
                let count = buttons.len();
                for (index, (id, label, enabled)) in buttons.into_iter().enumerate() {
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        id,
                        self.frame.footer(index, count),
                        label,
                        enabled && !self.busy,
                    );
                }
            }
        }
        detail_height
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if let Some(errors) = &mut self.content_errors {
            errors.draw(&self.frame, list, bundle, styles, metrics);
            return;
        }
        self.prepare_fields(metrics);
        let title = match self.popup {
            Some(Popup::Github(_)) => "@mod.import.github",
            Some(Popup::Import) => "@mod.import",
            _ => "@mods",
        };
        self.frame.background(list, bundle, styles, title);
        if let Some(popup) = &self.popup {
            self.detail_height = self.draw_popup(list, bundle, styles, popup, metrics);
            if matches!(popup, Popup::Github(_)) {
                self.fields.draw(1, list, styles, metrics, assets);
            }
        } else {
            let p = self.pane();
            let s = self.frame.scale;
            if self.requires_reload {
                self.frame.label(
                    list,
                    bundle,
                    "@mod.reloadrequired",
                    Bounds::new(p.x, self.frame.height - 86.0 * s, p.width, 28.0 * s),
                );
            }
            self.frame.button(
                list,
                bundle,
                styles,
                1,
                self.top_button(0),
                "@mod.import",
                !self.busy,
            );
            self.frame.button(
                list,
                bundle,
                styles,
                2,
                self.top_button(1),
                "@mods.browser",
                self.capabilities.browser && !self.busy,
            );
            if self.search_visible() {
                let search = self.search_bounds();
                list.color = WHITE;
                crate::ui::icon_draw::centered(
                    list,
                    crate::ui::fonts::icon_code("zoom").unwrap(),
                    [search.x - 24.0 * s, search.y + search.height / 2.0],
                );
                self.fields.draw(0, list, styles, metrics, assets);
            }
            list.push_clip(p.rect());
            let visible = self.visible();
            let height = self.content_height(&visible);
            let mut disabled = false;
            if visible.is_empty() {
                self.frame.label(
                    list,
                    bundle,
                    if self.rows.is_empty() {
                        "@mods.none"
                    } else {
                        "@none.found"
                    },
                    p,
                );
            }
            for (position, &index) in visible.iter().enumerate() {
                let row = &self.rows[index];
                let loaded = &row.loaded;
                let b = self.card(position, &visible, height);
                if !loaded.enabled() && !disabled {
                    disabled = true;
                    list.color = rgba(0x707070ff);
                    list.rect(b.x, b.y + b.height + 5.0 * s, b.width, 4.0 * s);
                }
                list.color = rgba(0x454545ff);
                list.nine_patch("button", b.rect(), s);
                list.color = rgba(0xffd37fff);
                list.rect(b.x + 4.0 * s, b.y + 10.0 * s, 94.0 * s, 94.0 * s);
                list.color = WHITE;
                let icon = self
                    .icons
                    .get(&loaded.name)
                    .map(|icon| icon.name.as_str())
                    .unwrap_or("nomap");
                list.sprite(
                    icon,
                    b.x + 51.0 * s,
                    b.y + 57.0 * s,
                    90.0 * s,
                    90.0 * s,
                    0.0,
                );
                let hide_disabled = !row.supported
                    || loaded.has_unmet_dependencies()
                    || loaded.has_content_errors();
                let description = if loaded.enabled() || hide_disabled {
                    loaded.meta.short_description()
                } else {
                    bundle
                        .resolve(if row.failed {
                            "@mod.failed"
                        } else {
                            "@mod.disabled"
                        })
                        .into()
                };
                let state = Self::state_text(row)
                    .map(|key| bundle.resolve(key))
                    .unwrap_or("");
                let text = format!(
                    "[accent]{}\n[lightgray]{}\n[scarlet]{}",
                    strip_colors(loaded.meta.display_name.as_deref().unwrap()),
                    description,
                    state
                );
                list.push_clip(b.rect());
                self.frame.label(
                    list,
                    bundle,
                    &text,
                    Bounds::new(
                        b.x + 108.0 * s,
                        b.y + 12.0 * s,
                        b.width - 220.0 * s,
                        b.height - 24.0 * s,
                    ),
                );
                list.pop_clip();
                self.frame.icon_button(
                    list,
                    styles,
                    1001 + index * 4,
                    Bounds::new(
                        b.x + b.width - 104.0 * s,
                        b.y + b.height - 50.0 * s,
                        50.0 * s,
                        50.0 * s,
                    ),
                    if loaded.enabled() {
                        "downOpen"
                    } else {
                        "upOpen"
                    },
                    "clearNonei",
                    row.supported && !self.busy,
                    false,
                );
                self.frame.icon_button(
                    list,
                    styles,
                    1002 + index * 4,
                    Bounds::new(
                        b.x + b.width - 54.0 * s,
                        b.y + b.height - 50.0 * s,
                        50.0 * s,
                        50.0 * s,
                    ),
                    if loaded.workshop_id.is_some() {
                        "link"
                    } else {
                        "trash"
                    },
                    "clearNonei",
                    !self.busy && (loaded.workshop_id.is_none() || self.capabilities.workshop),
                    false,
                );
                if self.steam && loaded.workshop_id.is_none() {
                    self.frame.icon_button(
                        list,
                        styles,
                        1003 + index * 4,
                        Bounds::new(b.x + b.width - 54.0 * s, b.y + 8.0 * s, 50.0 * s, 50.0 * s),
                        "export",
                        "clearNonei",
                        self.capabilities.workshop && !self.busy,
                        false,
                    );
                }
                if let Some(update) = self.updates.get(&loaded.name) {
                    let update_bounds = self.update_bounds(b);
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        2000 + index,
                        update_bounds,
                        "",
                        !self.busy,
                    );
                    list.color = WHITE;
                    crate::ui::icon_draw::centered_font(
                        list,
                        crate::ui::fonts::icon_code("download").unwrap(),
                        crate::ui::fonts::icon_font("download"),
                        [
                            update_bounds.x + 28.0 * s,
                            update_bounds.y + update_bounds.height / 2.0,
                        ],
                    );
                    let text = bundle.format("mods.update.available", &[&update.version]);
                    list.text(
                        text,
                        [
                            update_bounds.x + 48.0 * s,
                            update_bounds.y + update_bounds.height / 2.0,
                        ],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                }
            }
            list.pop_clip();
            self.scroll.draw(list, styles, p, height, s);
            if self.updates.len() > 1 {
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    6,
                    self.update_all_bounds(),
                    "@mods.update.all",
                    !self.busy,
                );
            }
            if !self.capabilities.browser {
                self.frame.label(
                    list,
                    bundle,
                    "Mod browser: awaiting catalog backend connection",
                    Bounds::new(p.x, 80.0 * s, p.width, 22.0 * s),
                );
            }
            let count = if self.mobile { 2 } else { 3 };
            self.frame.button(
                list,
                bundle,
                styles,
                0,
                self.frame.footer(0, count),
                "@back",
                !self.busy,
            );
            self.frame.button(
                list,
                bundle,
                styles,
                4,
                self.frame.footer(1, count),
                if self.rows.iter().any(|row| row.failed) {
                    "@mods.restore"
                } else {
                    "@mods.guide"
                },
                !self.busy,
            );
            if !self.mobile {
                self.frame.button(
                    list,
                    bundle,
                    styles,
                    5,
                    self.frame.footer(2, count),
                    "@mods.openfolder",
                    true,
                );
            }
        }
        if self.busy {
            list.color = WHITE;
            let text = match self.progress {
                Some(progress) => {
                    format!("{} {:.0}%", bundle.resolve("@loading"), progress * 100.0)
                }
                None => bundle.resolve("@loading").into(),
            };
            list.text(
                text,
                [self.frame.width / 2.0, 84.0 * self.frame.scale],
                self.frame.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        if let Some(error) = &self.error {
            self.frame
                .label(list, bundle, error, self.frame.center(500.0, 80.0));
        }
        list.reset();
    }
}

#[cfg(test)]
mod update_tests {
    use super::ModsDialog;
    use crate::{
        arc::settings::Settings,
        core::Version,
        modding::{LoadedMod, ModListing, ModMeta, ModState, Mods},
    };
    use std::path::PathBuf;

    fn installed(name: &str, repo: &str, current: &str, workshop_id: Option<&str>) -> LoadedMod {
        let mut meta = ModMeta::default();
        meta.name = Some(name.into());
        meta.internal_name = Some(name.into());
        meta.display_name = Some(name.into());
        meta.repo = Some(repo.into());
        meta.version = Some(current.into());
        LoadedMod {
            file: PathBuf::from(format!("{name}.zip")),
            root: PathBuf::from(name),
            name: name.into(),
            meta,
            state: ModState::Enabled,
            dependencies: Vec::new(),
            soft_dependencies: Vec::new(),
            missing_dependencies: Vec::new(),
            missing_soft_dependencies: Vec::new(),
            errored_content: Vec::new(),
            java_entrypoint: None,
            workshop_id: workshop_id.map(str::to_owned),
        }
    }

    #[test]
    fn update_discovery_uses_catalog_version_and_skips_workshop_mods() {
        let mut mods = Mods::new(PathBuf::new(), PathBuf::new());
        mods.mods = vec![
            installed("older", "owner/older", "1.9", None),
            installed("current", "owner/current", "2.0", None),
            installed("workshop", "owner/workshop", "1.0", Some("44")),
        ];
        let mut dialog = ModsDialog::default();
        dialog.sync(&mods, &Settings::new(), &Version::custom());

        let mut newer = ModListing::default();
        newer.repo = Some("owner/older".into());
        newer.version = Some("1.10".into());
        let mut equal = ModListing::default();
        equal.repo = Some("owner/current".into());
        equal.version = Some("2.0".into());
        let mut workshop = ModListing::default();
        workshop.repo = Some("owner/workshop".into());
        workshop.version = Some("9.0".into());

        dialog.set_updates(&[newer, equal, workshop], &Version::custom());
        assert_eq!(dialog.updates.len(), 1);
        assert_eq!(dialog.updates["older"].version, "1.10");
        assert_eq!(dialog.updates["older"].release, None);
    }
}
