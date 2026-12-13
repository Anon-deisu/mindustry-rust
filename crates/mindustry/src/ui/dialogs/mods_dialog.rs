// Source: core/src/mindustry/ui/dialogs/ModsDialog.java
use super::{
    database_context::DatabaseContext, mod_content_dialog::ModContentDialog,
    network_widgets::DialogFrame,
};
use crate::{
    arc::{
        settings::Settings,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle},
        scene::ui::tooltip::{Tooltip, TooltipTarget},
        util::strings::{check_newer_semver, strip_colors},
    },
    core::Version,
    ctype::ContentValue,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    modding::{LoadedMod, ModListing, ModState, Mods},
    ui::{
        Bundle, Styles, UiInput,
        border_image::BorderImage,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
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
    Update { repo: String, is_java: bool },
    UpdateAll(Vec<(String, bool)>),
    ShowDetails(usize),
    ViewContent { title: String, contents: Arc<[ContentValue]> },
    Reload,
    ViewWorkshop(String),
    Publish(String),
}
#[derive(Default)]
pub struct ModsCapabilities {
    pub github: bool,
    pub browser: bool,
    pub workshop: bool,
    pub reload: bool,
}
/// Presentation of a LoadedMod. All changes run against the application's Mods.
struct ModRow {
    loaded: LoadedMod,
    repo: Option<String>,
    supported: bool,
    failed: bool,
}
struct AvailableUpdate {
    repo: String,
    is_java: bool,
}

struct ModDetails {
    row: Arc<ModRow>,
    text: String,
    contents: Arc<[ContentValue]>,
}

impl ModDetails {
    fn title(&self) -> &str {
        self.row.loaded.meta.display_name.as_deref().unwrap()
    }
}

enum Popup {
    Import,
    Github(String),
    Details(ModDetails),
    Remove(String),
    Reload,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Search,
    Repo,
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
    rows: Vec<Arc<ModRow>>,
    state_tips: Vec<Option<Tooltip>>,
    icons: BTreeMap<String, TextureRegion>,
    refresh_candidates: BTreeMap<String, LoadedMod>,
    mod_to_listing: BTreeMap<String, ModListing>,
    with_updates: BTreeMap<String, AvailableUpdate>,
    search: String,
    focused: Option<Field>,
    search_editor: Option<TextField>,
    repo_editor: Option<TextField>,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
    scroll: f32,
    detail_scroll: f32,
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
            state_tips: Vec::new(),
            icons: BTreeMap::new(),
            refresh_candidates: BTreeMap::new(),
            mod_to_listing: BTreeMap::new(),
            with_updates: BTreeMap::new(),
            search: String::new(),
            focused: None,
            search_editor: None,
            repo_editor: None,
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
            scroll: 0.0,
            detail_scroll: 0.0,
            popup: None,
            last_repo: String::new(),
        }
    }
}
impl ModsDialog {
    pub(crate) fn base_dialog_visibility(&self) -> [bool; 3] {
        [self.shown, self.shown && matches!(self.popup, Some(Popup::Import)),
            self.shown && matches!(self.popup, Some(Popup::Details(_)))]
    }

    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.frame.scale);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.busy { return None; }
        let editor = match (&self.popup, self.focused) {
            (None, Some(Field::Search)) => self.search_editor.as_ref(),
            (Some(Popup::Github(_)), Some(Field::Repo)) => self.repo_editor.as_ref(),
            _ => None,
        };
        editor.filter(|editor| editor.focused()).map(TextField::instance_id)
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for editor in [&mut self.search_editor, &mut self.repo_editor].into_iter().flatten() {
            editor.cancel_native_repeat(field_id);
        }
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    fn prepare_text(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        let search_bounds = self.search_bounds();
        let repo_bounds = self.frame.center(400.0, 54.0);
        if self.popup.is_none() {
            let editor = self.search_editor.get_or_insert_with(|| TextField::new(&self.search, metrics));
            editor.message_text = Some(bundle.resolve("@search").into());
            editor.bounds = search_bounds;
        }
        if let Some(Popup::Github(repo)) = &self.popup {
            let editor = self.repo_editor.get_or_insert_with(|| {
                let mut editor = TextField::new(repo, metrics);
                editor.max_length = 64;
                editor.set_cursor_position(repo.encode_utf16().count());
                editor
            });
            editor.bounds = repo_bounds;
        } else {
            self.repo_editor = None;
        }
        let active = self.shown && !self.busy;
        for (field, editor) in [(Field::Search, &mut self.search_editor), (Field::Repo, &mut self.repo_editor)] {
            if let Some(editor) = editor {
                editor.style = self.field_style.clone();
                editor.scale = self.frame.scale;
                editor.disabled = self.busy;
                let visible = match field {
                    Field::Search => self.popup.is_none(),
                    Field::Repo => matches!(self.popup, Some(Popup::Github(_))),
                };
                editor.set_focused(active && visible && self.focused == Some(field));
                editor.prepare(metrics);
                editor.input(&UiInput::PointerMoved { x: self.frame.pointer[0], y: self.frame.pointer[1] }, metrics);
            }
        }
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        if self.busy { return false; }
        let (field, editor) = match self.popup {
            None => (Field::Search, self.search_editor.as_mut().unwrap()),
            Some(Popup::Github(_)) => (Field::Repo, self.repo_editor.as_mut().unwrap()),
            _ => return false,
        };
        if matches!(event, UiInput::PointerDown) {
            self.focused = editor.bounds.contains(self.frame.pointer[0], self.frame.pointer[1]).then_some(field);
            editor.set_focused(self.focused == Some(field));
        }
        let response = editor.input(event, metrics);
        if response.changed {
            let value = editor.text().unwrap();
            match field {
                Field::Search => {
                    self.search = value;
                    self.state_tips.clear();
                    self.scroll = 0.0;
                }
                Field::Repo => {
                    let Some(Popup::Github(repo)) = &mut self.popup else { unreachable!() };
                    *repo = value;
                }
            }
        }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {}
                TextFieldCommand::TraverseFocus { .. } => {
                    self.focused = None;
                    editor.set_focused(false);
                    self.text_commands.push(TextFieldCommand::OnscreenKeyboard(false));
                }
                command => self.text_commands.push(command),
            }
        }
        response.handled
    }
    pub fn sync(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.directory = mods.directory.clone();
        self.requires_reload = mods.requires_reload();
        self.last_repo = settings.get_string_or("lastmod", "").into();
        self.state_tips.clear();
        self.rows = mods
            .mods
            .iter()
            .map(|loaded| Arc::new(ModRow {
                loaded: loaded.clone(),
                repo: loaded.repo(settings).map(str::to_owned),
                supported: loaded.is_supported(version, false),
                failed: loaded.failed(settings),
            }))
            .collect();
        self.with_updates
            .retain(|name, _| self.rows.iter().any(|row| row.loaded.name == *name));
        self.clamp_scroll();
    }
    pub fn show(&mut self) {
        self.shown = true;
        self.search.clear();
        self.search_editor = None;
        self.repo_editor = None;
        self.focused = None;
        self.error = None;
        self.with_updates.clear();
        // refreshModUpdates captures its repository map when the request starts.
        self.refresh_candidates = self
            .rows
            .iter()
            .filter(|row| row.loaded.workshop_id.is_none())
            .filter_map(|row| {
                row.repo
                    .as_ref()
                    .map(|repo| (repo.clone(), row.loaded.clone()))
            })
            .collect();
        self.clamp_scroll();
    }
    pub fn refresh_mod_updates(&mut self, listings: &[ModListing], version: &Version) {
        self.with_updates.clear();
        for listing in listings {
            let Some(mod_entry) = listing
                .repo
                .as_ref()
                .and_then(|repo| self.refresh_candidates.get(repo))
            else {
                continue;
            };
            self.mod_to_listing
                .insert(mod_entry.name.clone(), listing.clone());
            let candidate = match listing.matching_game_release(version) {
                Some(release) => Some(release.version.as_str()),
                None => listing.version.as_deref(),
            };
            if check_newer_semver(candidate, mod_entry.meta.version.as_deref()) {
                self.with_updates.insert(
                    mod_entry.name.clone(),
                    AvailableUpdate {
                        repo: listing.repo.as_ref().unwrap().clone(),
                        is_java: mod_entry.is_java(),
                    },
                );
            }
        }
        self.clamp_scroll();
    }
    pub fn has_update(&self, name: &str) -> bool {
        self.with_updates.contains_key(name)
    }
    pub fn mod_downloaded(&mut self, repo: &str) {
        let name = self
            .with_updates
            .iter()
            .find(|(_, update)| update.repo == repo)
            .map(|(name, _)| name.clone());
        if let Some(name) = name {
            self.with_updates.remove(&name);
        }
        self.clamp_scroll();
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.clamp_scroll();
    }
    pub fn resume_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }
    pub fn clear_tooltips(&mut self) {
        self.state_tips.clear();
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        if self.popup.is_some() || self.busy {
            self.clear_tooltips();
            return Vec::new();
        }
        if self.state_tips.is_empty() {
            self.state_tips = self.rows.iter().map(|row| {
                let text = Self::state_details(row, bundle);
                (!text.is_empty()).then(|| Tooltip::wrapped(text, 400.0))
            }).collect();
        }
        let pane = self.pane();
        self.cards().into_iter().filter_map(|(index, card)| {
            let tooltip = self.state_tips[index].as_ref()?;
            let bottom = card.y.max(pane.y);
            let top = (card.y + card.height).min(pane.y + pane.height);
            tooltip.set_attached(top > bottom);
            (top > bottom).then(|| TooltipTarget {
                tooltip: tooltip.clone(),
                bounds: Bounds::new(card.x, bottom, card.width, top - bottom),
            })
        }).collect()
    }
    pub fn set_icon(&mut self, name: String, region: TextureRegion) {
        self.icons.insert(name, region);
    }
    /// The replacement is a new LoadedMod even when its internal name is unchanged.
    pub fn mod_imported(&mut self, name: &str) -> Option<TextureRegion> {
        self.refresh_candidates.retain(|_, loaded| loaded.name != name);
        self.with_updates.remove(name);
        self.mod_to_listing.remove(name);
        self.icons.remove(name)
    }
    pub fn operation_completed(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.busy = false;
        self.progress = None;
        self.popup = None;
        self.repo_editor = None;
        self.focused = None;
        self.error = None;
        self.sync(mods, settings, version);
    }
    pub fn imports_completed(&mut self, mods: &Mods, settings: &Settings, version: &Version) {
        self.search.clear();
        self.search_editor = None;
        self.operation_completed(mods, settings, version);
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
                self.mod_imported(&name);
                self.imports_completed(mods, settings, version);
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
    fn visible(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                let name =
                    strip_colors(row.loaded.meta.display_name.as_deref().unwrap()).to_lowercase();
                name.contains(&self.search.to_lowercase())
            })
            .map(|(index, _)| index)
            .collect()
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let w = (556.0 * s).min(self.frame.width - 24.0 * s);
        let updates = if self.with_updates.len() > 1 {
            72.0 * s
        } else {
            0.0
        };
        Bounds::new(
            (self.frame.width - w) / 2.0,
            102.0 * s + updates,
            w,
            self.frame.height - 340.0 * s - updates,
        )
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
        Bounds::new(
            p.x,
            p.y + p.height + 8.0 * self.frame.scale,
            p.width,
            48.0 * self.frame.scale,
        )
    }
    fn cards(&self) -> Vec<(usize, Bounds)> {
        let p = self.pane();
        let s = self.frame.scale;
        let mut y = p.y + p.height + self.scroll;
        self.visible()
            .into_iter()
            .map(|index| {
                y -= 122.0 * s;
                let card = Bounds::new(p.x, y, p.width, 110.0 * s);
                if self.has_update(&self.rows[index].loaded.name) {
                    y -= 48.0 * s;
                }
                (index, card)
            })
            .collect()
    }
    fn update_button(&self, card: Bounds) -> Bounds {
        Bounds::new(
            card.x,
            card.y - 48.0 * self.frame.scale,
            card.width,
            48.0 * self.frame.scale,
        )
    }
    fn update_all_button(&self) -> Bounds {
        let p = self.pane();
        Bounds::new(
            p.x,
            102.0 * self.frame.scale,
            p.width,
            60.0 * self.frame.scale,
        )
    }
    fn clamp_scroll(&mut self) {
        let height = self
            .visible()
            .into_iter()
            .map(|index| {
                122.0
                    + if self.has_update(&self.rows[index].loaded.name) {
                        48.0
                    } else {
                        0.0
                    }
            })
            .sum::<f32>()
            * self.frame.scale;
        self.scroll = self
            .scroll
            .clamp(0.0, (height - self.pane().height).max(0.0));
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
    pub fn show_details(&mut self, index: usize, context: &DatabaseContext<'_>, bundle: &Bundle) {
        let row = self.rows[index].clone();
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
        let details = Self::state_details(&row, bundle);
        if !details.is_empty() {
            text.push_str(&format!(
                "\n\n[accent]{}\n[]{details}",
                bundle.resolve("@mod.disabled")
            ));
        }
        if row.repo.is_some() && !self.capabilities.github {
            text.push_str("\n\nReinstall: awaiting GitHub download backend connection.");
        }
        let contents = ModContentDialog::loaded_content(loaded, context);
        self.detail_scroll = 0.0;
        self.popup = Some(Popup::Details(ModDetails { row, text, contents }));
    }

    // The book button is a separate row below the scroll pane, above the dialog footer.
    fn detail_layout(
        &self,
        details: &ModDetails,
        metrics: &impl TextMetrics,
    ) -> (Bounds, Option<Bounds>, f32) {
        let s = self.frame.scale;
        let width = self.frame.width.min(600.0 * s);
        let height = metrics.wrapped_height(&details.text, FontKind::Default, s, width);
        let button_row = if details.contents.is_empty() { 0.0 } else { 58.0 * s };
        let pane_height = height.min(self.frame.height - 146.0 * s - button_row);
        let bottom = 82.0 * s + (self.frame.height - 146.0 * s - pane_height - button_row) / 2.0;
        let pane = Bounds::new(
            (self.frame.width - width) / 2.0, bottom + button_row, width, pane_height,
        );
        let button = (!details.contents.is_empty()).then(|| {
            Bounds::new((self.frame.width - 300.0 * s) / 2.0, bottom + 4.0 * s, 300.0 * s, 50.0 * s)
        });
        (pane, button, height - pane_height)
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
        buttons
    }
    fn buttons(&self, metrics: &impl TextMetrics) -> Vec<(usize, Bounds, bool)> {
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
                    (24, self.frame.center(400.0, 54.0), true),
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
                Popup::Details(details) => {
                    let values = self.detail_buttons(&details.row);
                    let count = values.len();
                    let mut buttons: Vec<_> = values
                        .into_iter()
                        .enumerate()
                        .map(|(index, (id, _, enabled))| {
                            (id, self.frame.footer(index, count), enabled && !self.busy)
                        })
                        .collect();
                    if let Some(bounds) = self.detail_layout(details, metrics).1 {
                        buttons.push((33, bounds, !self.busy));
                    }
                    buttons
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
            (3, self.search_bounds(), true),
            (4, self.frame.footer(1, count), !self.busy),
        ];
        if !self.mobile {
            buttons.push((5, self.frame.footer(2, count), true));
        }
        if self.with_updates.len() > 1 {
            buttons.push((
                6,
                self.update_all_button(),
                self.capabilities.github && !self.busy,
            ));
        }
        let p = self.pane();
        let s = self.frame.scale;
        for (index, b) in self.cards() {
            let row = &self.rows[index];
            let clip = |b: Bounds| {
                Bounds::new(
                    b.x,
                    b.y.max(p.y),
                    b.width,
                    (b.y + b.height).min(p.y + p.height) - b.y.max(p.y),
                )
            };
            if self.has_update(&row.loaded.name) {
                let update = self.update_button(b);
                if update.y + update.height > p.y && update.y < p.y + p.height {
                    buttons.push((
                        1004 + index * 5,
                        clip(update),
                        self.capabilities.github && !self.busy,
                    ));
                }
            }
            if b.y + b.height <= p.y || b.y >= p.y + p.height {
                continue;
            }
            buttons.push((1000 + index * 5, clip(b), !self.busy));
            buttons.push((
                1001 + index * 5,
                clip(Bounds::new(
                    b.x + b.width - 104.0 * s,
                    b.y + b.height - 50.0 * s,
                    50.0 * s,
                    50.0 * s,
                )),
                row.supported && !self.busy,
            ));
            buttons.push((
                1002 + index * 5,
                clip(Bounds::new(
                    b.x + b.width - 54.0 * s,
                    b.y + b.height - 50.0 * s,
                    50.0 * s,
                    50.0 * s,
                )),
                !self.busy && (row.loaded.workshop_id.is_none() || self.capabilities.workshop),
            ));
            if self.steam && row.loaded.workshop_id.is_none() {
                buttons.push((
                    1003 + index * 5,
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
        buttons.reverse();
        buttons
    }
    fn close(&mut self) -> Vec<ModsCommand> {
        self.focused = None;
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
            1 => { self.popup = Some(Popup::Import); self.focused = None; }
            2 => return vec![ModsCommand::Browse],
            3 => self.focused = Some(Field::Search),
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
                return vec![ModsCommand::UpdateAll(
                    self.with_updates
                        .values()
                        .map(|update| (update.repo.clone(), update.is_java))
                        .collect(),
                )];
            }
            20 => { self.popup = None; self.repo_editor = None; self.focused = None; }
            21 => {
                self.popup = None;
                return vec![ModsCommand::ImportFiles];
            }
            22 => {
                self.popup = Some(Popup::Github(self.last_repo.clone()));
                self.repo_editor = None;
                self.focused = Some(Field::Repo);
            }
            23 => {
                let Some(Popup::Github(value)) = self.popup.take() else {
                    unreachable!()
                };
                self.repo_editor = None;
                self.focused = None;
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
                let Some(Popup::Details(details)) = &self.popup else {
                    unreachable!()
                };
                let row = &details.row;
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
                    33 => ModsCommand::ViewContent {
                        title: details.title().to_owned(),
                        contents: details.contents.clone(),
                    },
                    _ => unreachable!(),
                }];
            }
            1000.. => {
                let index = (id - 1000) / 5;
                let row = &self.rows[index];
                match (id - 1000) % 5 {
                    0 => return vec![ModsCommand::ShowDetails(index)],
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
                    4 => {
                        return vec![ModsCommand::Update {
                            repo: row.repo.as_ref().unwrap().clone(),
                            is_java: row.loaded.is_java(),
                        }];
                    }
                    _ => unreachable!(),
                }
            }
            _ => unreachable!(),
        }
        Vec::new()
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle, metrics: &impl TextMetrics) -> Vec<ModsCommand> {
        if let UiInput::PointerMoved { x, y } = &event { self.frame.pointer = [*x, *y]; }
        self.prepare_text(bundle, metrics);
        if !matches!(event, UiInput::KeyEscape | UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
            && self.input_text(&event, metrics)
        {
            self.frame.pressed = None;
            return Vec::new();
        }
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => self.frame.pressed = self.frame.hits(self.buttons(metrics)),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons(metrics))
                    .filter(|id| Some(*id) == pressed)
                {
                    return self.activate(id);
                }
            }
            UiInput::KeyEscape if !self.busy => {
                self.repo_editor = None;
                self.focused = None;
                if self.popup.take().is_none() {
                    return self.close();
                }
            }
            UiInput::KeyEnter | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }) if !self.busy => {
                if matches!(&self.popup,Some(Popup::Github(text)) if !text.is_empty()) {
                    return self.activate(23);
                }
                if matches!(self.popup, Some(Popup::Remove(_))) {
                    return self.activate(25);
                }
            }
            UiInput::Scroll { amount } => {
                if let Some(Popup::Details(details)) = &self.popup {
                    let (_, _, limit) = self.detail_layout(details, metrics);
                    self.detail_scroll =
                        (self.detail_scroll + amount * 40.0 * self.frame.scale).clamp(0.0, limit);
                } else if self.popup.is_none() {
                    self.scroll += amount * 40.0 * self.frame.scale;
                    self.clamp_scroll();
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
            bundle.format(
                "mod.requiresversion.details",
                &[loaded.meta.min_game_version.as_deref().unwrap_or("null")],
            )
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
            bundle.resolve("@mod.erroredcontent.details").into()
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
    ) {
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
            Popup::Details(details) => {
                let (pane, button, limit) = self.detail_layout(details, metrics);
                list.push_clip(pane.rect());
                self.frame.label(
                    list,
                    bundle,
                    &details.text,
                    Bounds { y: pane.y + self.detail_scroll.min(limit), ..pane },
                );
                list.pop_clip();
                if let Some(bounds) = button {
                    self.frame.button(list, bundle, styles, 33, bounds, "@mods.viewcontent", !self.busy);
                    crate::ui::icon_draw::centered(
                        list,
                        icon_code("book").unwrap(),
                        [bounds.x + 26.0 * self.frame.scale, bounds.y + bounds.height / 2.0],
                    );
                }
                let buttons = self.detail_buttons(&details.row);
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
    }
    fn draw_update_button(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        text: &str,
        all: bool,
    ) {
        let enabled = self.capabilities.github && !self.busy;
        let state = if !enabled {
            "disabled"
        } else if self.frame.pressed == Some(id) {
            "down"
        } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("grayt")
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.frame.scale, 1.0);
        list.color = if enabled {
            if all { WHITE } else { rgba(0xbfbfbfff) }
        } else {
            rgba(0x808080ff)
        };
        let s = self.frame.scale;
        let y = bounds.y + bounds.height / 2.0;
        crate::ui::icon_draw::centered(
            list,
            icon_code("download").unwrap(),
            [bounds.x + 22.0 * s, y],
        );
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        list.text(
            text,
            [
                if all {
                    bounds.x + bounds.width / 2.0
                } else {
                    bounds.x + 46.0 * s
                },
                y,
            ],
            s,
            0.0,
            if all { align::CENTER } else { align::LEFT },
            FontKind::Default,
        );
        if all {
            crate::ui::icon_draw::centered(
                list,
                icon_code("download").unwrap(),
                [bounds.x + bounds.width - 22.0 * s, y],
            );
        }
    }
    pub fn draw(&mut self, list: &mut DrawList, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        self.prepare_text(bundle, metrics);
        let title = match &self.popup {
            Some(Popup::Details(details)) => details.title(),
            _ => "@mods",
        };
        self.frame.background(list, bundle, styles, title);
        if let Some(popup) = &self.popup {
            self.draw_popup(list, bundle, styles, popup, metrics);
            if matches!(popup, Popup::Github(_)) {
                self.repo_editor.as_mut().unwrap().draw(list, metrics, 1.0);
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
            self.search_editor.as_mut().unwrap().draw(list, metrics, 1.0);
            list.push_clip(p.rect());
            let cards = self.cards();
            let mut disabled = false;
            if cards.is_empty() {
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
            for (index, b) in cards {
                let row = &self.rows[index];
                let loaded = &row.loaded;
                if self.has_update(&loaded.name) {
                    // Java Label formatting renders a null catalog version as "null".
                    let version = self.mod_to_listing[&loaded.name]
                        .version
                        .as_deref()
                        .unwrap_or("null");
                    self.draw_update_button(
                        list,
                        styles,
                        1004 + index * 5,
                        self.update_button(b),
                        &bundle.format("mods.update.available", &[version]),
                        false,
                    );
                }
                if !loaded.enabled() && !disabled {
                    disabled = true;
                    list.color = rgba(0x707070ff);
                    list.rect(b.x, b.y + b.height + 5.0 * s, b.width, 4.0 * s);
                }
                list.color = rgba(0x454545ff);
                list.nine_patch("button", b.rect(), s);
                let icon = self
                    .icons
                    .get(&loaded.name)
                    .map(|icon| icon.name.as_str())
                    .unwrap_or("nomap");
                // The 12-unit card margin and -8 top/left padding leave a 4-unit inset.
                let inset = 4.0 * s;
                let side = b.height - 8.0 * s;
                let text_left = inset + side + 8.0 * s;
                BorderImage {
                    bounds: Bounds::new(b.x + inset, b.y + inset, side, side),
                    color: crate::graphics::Pal::ACCENT,
                    thickness: 4.0 * s,
                    pad: 0.0,
                }
                .draw(list, icon);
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
                        b.x + text_left,
                        b.y + 12.0 * s,
                        b.width - text_left - 112.0 * s,
                        b.height - 24.0 * s,
                    ),
                );
                list.pop_clip();
                self.frame.icon_button(
                    list,
                    styles,
                    1001 + index * 5,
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
                    1002 + index * 5,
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
                        1003 + index * 5,
                        Bounds::new(b.x + b.width - 54.0 * s, b.y + 8.0 * s, 50.0 * s, 50.0 * s),
                        "export",
                        "clearNonei",
                        self.capabilities.workshop && !self.busy,
                        false,
                    );
                }
            }
            list.pop_clip();
            if self.with_updates.len() > 1 {
                self.draw_update_button(
                    list,
                    styles,
                    6,
                    self.update_all_button(),
                    bundle.resolve("@mods.update.all"),
                    true,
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
