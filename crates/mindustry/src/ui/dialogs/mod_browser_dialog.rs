// Source: core/src/mindustry/ui/dialogs/ModBrowserDialog.java
// Source: core/src/mindustry/ui/dialogs/ModsDialog.java (viewReleases)
use super::network_widgets::DialogFrame;
use crate::{
    arc::{
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
        settings::Settings,
        util::strings::parse_double,
    },
    core::Version,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    modding::{ModListing, Mods, mods::ModDependencyEntry},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub enum ModBrowserCommand {
    FetchCatalog,
    Install {
        repo: String,
        is_java: bool,
        release: Option<String>,
        force_enable: bool,
    },
    ViewReleases {
        repo: String,
        is_java: bool,
        reinstall: bool,
    },
    OpenUri(String),
    CancelDownload,
    DownloadDependencies(Vec<String>),
    ExitForReload,
    TextField(TextFieldCommand),
}

#[derive(Clone, Debug)]
pub struct BrowserRelease {
    pub name: String,
    pub published_at: String,
    pub html_url: String,
    pub id: String,
}

struct Releases {
    repo: String,
    is_java: bool,
    reinstall: bool,
    entries: Vec<BrowserRelease>,
    scroll: f32,
}

enum DependencyContent {
    Prompt {
        entries: Vec<ModDependencyEntry>,
        soft: bool,
    },
    Status {
        failed: Vec<String>,
        success: Vec<String>,
    },
    ReloadExit,
}

struct DependencyLayer {
    content: DependencyContent,
    underlying_shown: bool,
    scroll: f32,
}

/// Catalogs, release lists and textures are delivered by the application's
/// actual asynchronous provider. UI commands never stand in for installation.
pub struct ModBrowserDialog {
    pub shown: bool,
    pub mobile: bool,
    pub ios: bool,
    frame: DialogFrame,
    browser_shown: bool,
    catalog: Option<Vec<ModListing>>,
    fetching: bool,
    installed: BTreeSet<String>,
    version: Version,
    search: TextField,
    search_text: String,
    order_date: bool,
    scroll: f32,
    selected: Option<usize>,
    detail_scroll: f32,
    releases: Option<Releases>,
    icons: BTreeMap<String, TextureRegion>,
    requested_icons: BTreeSet<String>,
    icon_requests: Vec<ModListing>,
    dependency: Option<DependencyLayer>,
}

impl Default for ModBrowserDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            ios: false,
            frame: DialogFrame::default(),
            browser_shown: false,
            catalog: None,
            fetching: false,
            installed: BTreeSet::new(),
            version: Version::default(),
            search: TextField::default(),
            search_text: String::new(),
            order_date: true,
            scroll: 0.0,
            selected: None,
            detail_scroll: 0.0,
            releases: None,
            icons: BTreeMap::new(),
            requested_icons: BTreeSet::new(),
            icon_requests: Vec::new(),
            dependency: None,
        }
    }
}

impl ModBrowserDialog {
    pub fn show(
        &mut self,
        mods: &Mods,
        settings: &Settings,
        version: &Version,
    ) -> Vec<ModBrowserCommand> {
        self.shown = true;
        self.browser_shown = true;
        if let Some(layer) = &mut self.dependency {
            layer.underlying_shown = true;
        }
        self.version = version.clone();
        self.sync_installed(mods, settings);
        self.frame.pressed = None;
        self.selected = None;
        self.releases = None;
        if self.catalog.is_none() && !self.fetching {
            self.fetching = true;
            vec![ModBrowserCommand::FetchCatalog]
        } else {
            Vec::new()
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.clamp_scroll();
    }

    pub fn sync_installed(&mut self, mods: &Mods, settings: &Settings) {
        self.installed = mods
            .mods
            .iter()
            .filter_map(|loaded| loaded.repo(settings).map(str::to_owned))
            .collect();
    }

    /// The provider preserves getModListInternal's parsed-date descending order.
    pub fn set_catalog(&mut self, listings: Vec<ModListing>) {
        self.catalog = Some(listings);
        self.fetching = false;
        self.clamp_scroll();
    }

    pub fn get_cached_mod(&self, repo: &str) -> Option<&ModListing> {
        self.catalog.as_ref()?.iter().find(|listing| {
            listing
                .repo
                .as_deref()
                .is_some_and(|name| name.eq_ignore_ascii_case(repo))
        })
    }

    pub fn cached_catalog(&self) -> Option<&[ModListing]> {
        self.catalog.as_deref()
    }

    fn show_dependency(&mut self, content: DependencyContent) {
        let underlying_shown = match &self.dependency {
            Some(layer) => layer.underlying_shown,
            None => self.shown,
        };
        self.dependency = Some(DependencyLayer {
            content,
            underlying_shown,
            scroll: 0.0,
        });
        self.shown = true;
        self.search.set_focused(false);
        self.frame.pressed = None;
    }

    pub fn show_dependency_prompt(&mut self, entries: Vec<ModDependencyEntry>, soft: bool) {
        self.show_dependency(DependencyContent::Prompt { entries, soft });
    }

    /// The source's success list means catalog matches scheduled for import;
    /// asynchronous archive transfers need not have finished at this point.
    pub fn show_dependency_status(&mut self, failed: Vec<String>, success: Vec<String>) {
        self.show_dependency(DependencyContent::Status { failed, success });
    }

    pub fn show_reload_exit(&mut self) {
        self.show_dependency(DependencyContent::ReloadExit);
    }

    pub fn set_icon(&mut self, repo: String, region: TextureRegion) {
        self.icons.insert(repo, region);
    }

    pub fn take_icon_requests(&mut self) -> Vec<ModListing> {
        std::mem::take(&mut self.icon_requests)
    }

    pub fn set_releases(
        &mut self,
        repo: String,
        is_java: bool,
        reinstall: bool,
        entries: Vec<BrowserRelease>,
    ) {
        if !self.shown {
            self.browser_shown = false;
        }
        self.shown = true;
        self.search.set_focused(false);
        self.frame.pressed = None;
        self.releases = Some(Releases {
            repo,
            is_java,
            reinstall,
            entries,
            scroll: 0.0,
        });
    }

    pub fn fetch_failed(&mut self) {
        self.fetching = false;
    }

    pub fn download_finished(&mut self) {
        self.selected = None;
        self.releases = None;
        self.frame.pressed = None;
        if let Some(layer) = &mut self.dependency {
            layer.underlying_shown = self.browser_shown;
            self.shown = true;
        } else {
            self.shown = self.browser_shown;
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        (self.shown
            && self.dependency.is_none()
            && self.selected.is_none()
            && self.releases.is_none()
            && self.search.focused())
        .then(|| self.search.instance_id())
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search.cancel_native_repeat(field_id);
    }

    fn columns(&self) -> usize {
        ((self.frame.width / (480.0 * self.frame.scale)) as usize).max(1)
    }

    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let width = (self.columns() as f32 * 446.0 * s + 20.0 * s).min(self.frame.width - 24.0 * s);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            84.0 * s,
            width,
            self.frame.height - 196.0 * s,
        )
    }

    fn search_bounds(&self) -> Bounds {
        let pane = self.pane();
        let s = self.frame.scale;
        Bounds::new(
            pane.x + 36.0 * s,
            pane.y + pane.height + 4.0 * s,
            pane.width - 80.0 * s,
            40.0 * s,
        )
    }

    fn sort_bounds(&self) -> Bounds {
        let field = self.search_bounds();
        Bounds::new(
            field.x + field.width + 4.0 * self.frame.scale,
            field.y,
            40.0 * self.frame.scale,
            field.height,
        )
    }

    fn visible(&self) -> Vec<usize> {
        let Some(catalog) = &self.catalog else {
            return Vec::new();
        };
        let query = self.search_text.to_lowercase();
        let matches = |text: Option<&str>| {
            query.is_empty() || text.is_some_and(|text| text.to_lowercase().contains(&query))
        };
        let mut indexes: Vec<_> = catalog
            .iter()
            .enumerate()
            .filter(|(_, listing)| {
                !((listing.has_java || listing.has_scripts && !listing.ios_compatible) && self.ios)
                    && (matches(listing.name.as_deref()) || matches(listing.repo.as_deref()))
            })
            .map(|(index, _)| index)
            .collect();
        if !self.order_date {
            indexes.sort_by(|&a, &b| catalog[b].stars.cmp(&catalog[a].stars));
        }
        indexes
    }

    fn clamp_scroll(&mut self) {
        let rows = self.visible().len().div_ceil(self.columns());
        self.scroll = self.scroll.clamp(
            0.0,
            (rows as f32 * 88.0 * self.frame.scale + 20.0 * self.frame.scale - self.pane().height)
                .max(0.0),
        );
    }

    fn card(&self, position: usize) -> Bounds {
        let pane = self.pane();
        let s = self.frame.scale;
        let width = (pane.width - 20.0 * s) / self.columns() as f32;
        Bounds::new(
            pane.x + 10.0 * s + (position % self.columns()) as f32 * width + 4.0 * s,
            pane.y + pane.height - 10.0 * s + self.scroll
                - (position / self.columns() + 1) as f32 * 88.0 * s
                + 4.0 * s,
            width - 8.0 * s,
            80.0 * s,
        )
    }

    fn detail_button(&self, index: usize) -> Bounds {
        let columns = if self.frame.height > self.frame.width {
            2
        } else {
            4
        };
        let s = self.frame.scale;
        let cell = (154.0 * s).min((self.frame.width - 24.0 * s) / columns as f32);
        Bounds::new(
            (self.frame.width - cell * columns as f32) / 2.0
                + (index % columns) as f32 * cell
                + 2.0 * s,
            8.0 * s + (4 / columns - 1 - index / columns) as f32 * 58.0 * s,
            cell - 4.0 * s,
            54.0 * s,
        )
    }

    fn detail_pane(&self) -> Bounds {
        let s = self.frame.scale;
        let width =
            ((if self.mobile { 400.0 } else { 500.0 }) * s).min(self.frame.width - 24.0 * s);
        let bottom = if self.frame.height > self.frame.width {
            132.0 * s
        } else {
            74.0 * s
        };
        Bounds::new(
            (self.frame.width - width) / 2.0,
            bottom,
            width,
            self.frame.height - bottom - 70.0 * s,
        )
    }

    fn release_pane(&self) -> Bounds {
        let s = self.frame.scale;
        let width = (500.0 * s).min(self.frame.width - 24.0 * s);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            78.0 * s,
            width,
            self.frame.height - 146.0 * s,
        )
    }

    fn release_card(&self, position: usize) -> Bounds {
        let pane = self.release_pane();
        let s = self.frame.scale;
        let releases = self.releases.as_ref().unwrap();
        let extra = releases.reinstall && !releases.is_java;
        let offset = if extra && position > 0 {
            -28.0 * s
        } else {
            0.0
        };
        let height = if extra && position == 0 {
            126.0 * s
        } else {
            154.0 * s
        };
        Bounds::new(
            pane.x + 5.0 * s,
            pane.y + pane.height + releases.scroll - (position + 1) as f32 * 164.0 * s - offset
                + (154.0 * s - height),
            pane.width - 10.0 * s,
            height,
        )
    }

    fn release_button(&self, position: usize, button: usize) -> Bounds {
        let card = self.release_card(position);
        let s = self.frame.scale;
        let width = (150.0 * s).min((card.width - 14.0 * s) / 2.0);
        Bounds::new(
            card.x + card.width - 7.0 * s - (2 - button) as f32 * (width + 4.0 * s),
            card.y + 7.0 * s,
            width,
            54.0 * s,
        )
    }

    fn clipped(bounds: Bounds, pane: Bounds) -> Option<Bounds> {
        let bottom = bounds.y.max(pane.y);
        let top = (bounds.y + bounds.height).min(pane.y + pane.height);
        (top > bottom).then_some(Bounds::new(bounds.x, bottom, bounds.width, top - bottom))
    }

    fn buttons(&self) -> Vec<(usize, Bounds, bool)> {
        if let Some(releases) = &self.releases {
            let mut buttons = vec![(0, self.frame.footer(0, 1), true)];
            let count =
                releases.entries.len() + usize::from(releases.reinstall && !releases.is_java);
            for position in 0..count {
                for button in 0..2 {
                    if let Some(bounds) =
                        Self::clipped(self.release_button(position, button), self.release_pane())
                    {
                        buttons.push((2000 + position * 2 + button, bounds, true));
                    }
                }
            }
            return buttons;
        }
        if self.selected.is_some() {
            return (0..4)
                .map(|index| (10 + index, self.detail_button(index), true))
                .collect();
        }
        let mut buttons = vec![
            (0, self.frame.footer(0, 1), true),
            (1, self.sort_bounds(), true),
        ];
        for (position, index) in self.visible().into_iter().enumerate() {
            if let Some(bounds) = Self::clipped(self.card(position), self.pane()) {
                buttons.push((1000 + index, bounds, true));
            }
        }
        buttons
    }

    fn close(&mut self) {
        if self.releases.take().is_some() {
            self.shown = self.browser_shown || self.selected.is_some();
        } else if self.selected.take().is_none() {
            self.shown = false;
            self.browser_shown = false;
        }
        self.search.set_focused(false);
        self.frame.pressed = None;
    }

    fn activate(&mut self, id: usize) -> Vec<ModBrowserCommand> {
        if self.releases.is_some() {
            if id == 0 {
                self.close();
                return Vec::new();
            }
            let releases = self.releases.as_ref().unwrap();
            let position = (id - 2000) / 2;
            let install = (id - 2000) % 2 == 1;
            let current = releases.reinstall && !releases.is_java && position == 0;
            let release = (!current).then(|| {
                &releases.entries[position - usize::from(releases.reinstall && !releases.is_java)]
            });
            return vec![if install {
                ModBrowserCommand::Install {
                    repo: releases.repo.clone(),
                    is_java: releases.is_java,
                    release: release.map(|release| release.id.clone()),
                    force_enable: !current,
                }
            } else {
                ModBrowserCommand::OpenUri(match release {
                    Some(release) => release.html_url.clone(),
                    None => format!("https://github.com/{}", releases.repo),
                })
            }];
        }
        match id {
            0 | 10 => self.close(),
            1 => {
                self.order_date = !self.order_date;
                self.clamp_scroll();
            }
            11..=13 => {
                let listing = &self.catalog.as_ref().unwrap()[self.selected.unwrap()];
                let repo = listing.repo.as_ref().unwrap().clone();
                let command = match id {
                    11 => ModBrowserCommand::Install {
                        repo,
                        is_java: listing.has_java,
                        release: listing
                            .matching_game_release(&self.version)
                            .map(|release| release.id.clone()),
                        force_enable: true,
                    },
                    12 => ModBrowserCommand::OpenUri(format!("https://github.com/{repo}")),
                    13 => ModBrowserCommand::ViewReleases {
                        repo,
                        is_java: listing.has_java,
                        reinstall: false,
                    },
                    _ => unreachable!(),
                };
                if id == 11 {
                    self.selected = None;
                }
                return vec![command];
            }
            1000.. => {
                self.selected = Some(id - 1000);
                self.detail_scroll = 0.0;
                self.search.set_focused(false);
            }
            _ => unreachable!(),
        }
        Vec::new()
    }

    pub fn input(
        &mut self,
        event: UiInput,
        _bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<ModBrowserCommand> {
        if self.dependency.is_some() {
            return self.dependency_input(event, _bundle, metrics);
        }
        let mut commands = Vec::new();
        if self.selected.is_none() && self.releases.is_none() {
            self.search.set_bounds(self.search_bounds(), metrics);
            let response = self.search.input(&event, metrics);
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => {
                        self.search.set_focused(false);
                        commands.push(ModBrowserCommand::TextField(
                            TextFieldCommand::OnscreenKeyboard(false),
                        ));
                    }
                    command => commands.push(ModBrowserCommand::TextField(command)),
                }
            }
            if response.changed {
                self.search_text = self.search.text().unwrap();
                self.clamp_scroll();
            }
        }
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.buttons());
                if !self
                    .search_bounds()
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
                {
                    self.search.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.buttons())
                    .filter(|id| Some(*id) == pressed)
                {
                    commands.extend(self.activate(id));
                }
            }
            UiInput::KeyEscape => self.close(),
            UiInput::Scroll { amount } => {
                let pane = self.release_pane();
                if let Some(releases) = &mut self.releases {
                    let extra = releases.reinstall && !releases.is_java;
                    let height = releases.entries.len() as f32 * 164.0 * self.frame.scale
                        + if extra { 136.0 * self.frame.scale } else { 0.0 };
                    releases.scroll = (releases.scroll + amount * 40.0 * self.frame.scale)
                        .clamp(0.0, (height - pane.height).max(0.0));
                } else if let Some(selected) = self.selected {
                    let listing = &self.catalog.as_ref().unwrap()[selected];
                    let text = Self::description(listing, _bundle);
                    let pane = self.detail_pane();
                    let height = metrics.wrapped_height(
                        &text,
                        FontKind::Default,
                        self.frame.scale,
                        pane.width - 8.0 * self.frame.scale,
                    );
                    self.detail_scroll = (self.detail_scroll + amount * 40.0 * self.frame.scale)
                        .clamp(
                            0.0,
                            (height + 8.0 * self.frame.scale - pane.height).max(0.0),
                        );
                } else {
                    self.scroll += amount * 40.0 * self.frame.scale;
                    self.clamp_scroll();
                }
            }
            _ => {}
        }
        commands
    }

    fn description(listing: &ModListing, bundle: &Bundle) -> String {
        // Java string concatenation renders a nullable author/description as "null".
        format!(
            "{}\n\n[accent]{}[lightgray] {}",
            listing.description.as_deref().unwrap_or("null"),
            bundle.resolve("@editor.author"),
            listing.author.as_deref().unwrap_or("null")
        )
    }

    fn action_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        id: usize,
        bounds: Bounds,
        text: &str,
        icon: &str,
    ) {
        self.frame
            .button(list, bundle, styles, id, bounds, "", true);
        let s = self.frame.scale;
        let label = bundle.resolve(text);
        let width = metrics.width(label, FontKind::Default, s);
        let left = bounds.x + (bounds.width - width - 36.0 * s) / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            crate::ui::fonts::icon_font(icon),
            [left + 14.0 * s, bounds.y + bounds.height / 2.0],
        );
        list.text(
            label,
            [left + 36.0 * s, bounds.y + bounds.height / 2.0],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }

    fn draw_details(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let listing = &self.catalog.as_ref().unwrap()[self.selected.unwrap()];
        self.frame
            .background(list, bundle, styles, listing.name.as_deref().unwrap());
        let pane = self.detail_pane();
        let s = self.frame.scale;
        list.push_clip(pane.rect());
        list.color = WHITE;
        list.text_wrapped(
            Self::description(listing, bundle),
            [
                pane.x + 4.0 * s,
                pane.y + pane.height - 4.0 * s + self.detail_scroll,
            ],
            pane.width - 8.0 * s,
            s,
            align::TOP | align::LEFT,
            FontKind::Default,
        );
        list.pop_clip();
        let installed = self.installed.contains(listing.repo.as_ref().unwrap());
        for (index, (text, icon)) in [
            ("@back", "left"),
            (
                if installed {
                    "@mods.browser.reinstall"
                } else {
                    "@mods.browser.add"
                },
                "download",
            ),
            ("@mods.github.open", "link"),
            ("@mods.browser.view-releases", "zoom"),
        ]
        .into_iter()
        .enumerate()
        {
            self.action_button(
                list,
                bundle,
                styles,
                metrics,
                10 + index,
                self.detail_button(index),
                text,
                icon,
            );
        }
    }

    fn draw_releases(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        self.frame
            .background(list, bundle, styles, "@mods.browser.releases");
        let releases = self.releases.as_ref().unwrap();
        let extra = releases.reinstall && !releases.is_java;
        let s = self.frame.scale;
        let pane = self.release_pane();
        list.push_clip(pane.rect());
        for position in 0..releases.entries.len() + usize::from(extra) {
            let card = self.release_card(position);
            if Self::clipped(card, pane).is_none() {
                continue;
            }
            let current = extra && position == 0;
            list.color = Pal::DARKEST_GRAY;
            list.rect(card.x, card.y, card.width, card.height);
            list.color = WHITE;
            if current {
                list.text_wrapped(
                    bundle.resolve("@mods.browser.current"),
                    [card.x + 10.0 * s, card.y + card.height - 10.0 * s],
                    card.width - 20.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
            } else {
                let index = position - usize::from(extra);
                let release = &releases.entries[index];
                let name = format!(
                    "[accent]{}{}",
                    release.name,
                    if index == 0 {
                        format!(" {}", bundle.resolve("@mods.browser.latest"))
                    } else {
                        String::new()
                    }
                );
                list.text_wrapped(
                    name,
                    [card.x + 10.0 * s, card.y + card.height - 10.0 * s],
                    card.width - 20.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                list.color = Pal::GRAY;
                list.text(
                    release.published_at[..10].replace('-', "/"),
                    [card.x + 10.0 * s, card.y + 84.0 * s],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
            self.action_button(
                list,
                bundle,
                styles,
                metrics,
                2000 + position * 2,
                self.release_button(position, 0),
                if current {
                    "@mods.github.open"
                } else {
                    "@mods.github.open-release"
                },
                "link",
            );
            self.action_button(
                list,
                bundle,
                styles,
                metrics,
                2001 + position * 2,
                self.release_button(position, 1),
                "@mods.browser.add",
                "download",
            );
        }
        list.pop_clip();
        self.action_button(
            list,
            bundle,
            styles,
            metrics,
            0,
            self.frame.footer(0, 1),
            "@back",
            "left",
        );
    }

    fn dependency_rows(&self, bundle: &Bundle) -> Vec<(String, f32, f32)> {
        let mut rows = Vec::new();
        match &self.dependency.as_ref().unwrap().content {
            DependencyContent::Prompt { entries, soft } => {
                for entry in entries {
                    rows.push((
                        format!(
                            "{} [accent]{}",
                            bundle.resolve("@mods.name"),
                            entry.display_name
                        ),
                        0.0,
                        0.0,
                    ));
                    for name in &entry.missing_required {
                        rows.push((format!("[lightgray] > []{name}"), 8.0, 0.0));
                    }
                    if *soft {
                        for name in &entry.missing_soft {
                            rows.push((
                                format!(
                                    "[lightgray] > []{name} [lightgray]{}",
                                    bundle.resolve("@mod.dependencies.soft")
                                ),
                                8.0,
                                0.0,
                            ));
                        }
                    }
                    // The source keeps each mod row, even if its missing lists
                    // are empty; the nested dependency table still has padding.
                    rows.last_mut().unwrap().2 = 8.0;
                }
            }
            DependencyContent::Status { failed, success } => {
                if !success.is_empty() {
                    rows.push((
                        format!("[accent]{}", bundle.resolve("@mod.dependencies.success")),
                        0.0,
                        0.0,
                    ));
                    for name in success {
                        rows.push((format!("[accent] > []{name}"), 8.0, 0.0));
                    }
                    rows.last_mut().unwrap().2 = 8.0;
                }
                if !failed.is_empty() {
                    rows.push((
                        format!("[scarlet]{}", bundle.resolve("@mod.dependencies.failure")),
                        0.0,
                        0.0,
                    ));
                    for name in failed {
                        rows.push((format!("[scarlet] > []{name}"), 8.0, 0.0));
                    }
                    rows.last_mut().unwrap().2 = 8.0;
                }
            }
            DependencyContent::ReloadExit => {}
        }
        rows
    }

    fn dependency_reload_panel(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let s = self.frame.scale;
        let width = (430.0 * s).min(self.frame.width - 30.0 * s);
        let height = metrics.wrapped_height(
            bundle.resolve("@mods.reloadexit"),
            FontKind::Default,
            s,
            width - 30.0 * s,
        ) + 88.0 * s;
        Bounds::new(
            (self.frame.width - width) / 2.0,
            (self.frame.height - height) / 2.0,
            width,
            height,
        )
    }

    fn dependency_buttons(
        &self,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<(usize, Bounds, bool)> {
        let s = self.frame.scale;
        match &self.dependency.as_ref().unwrap().content {
            DependencyContent::Prompt { soft, .. } => {
                let portrait = *soft && self.frame.height > self.frame.width;
                let columns = if *soft && !portrait { 3 } else { 2 };
                let width = (160.0 * s).min((self.frame.width - 30.0 * s) / columns as f32);
                (0..if *soft { 3 } else { 2 })
                    .map(|index| {
                        let column = if index == 2 && portrait { 0 } else { index };
                        let y = if portrait && index < 2 {
                            65.0 * s
                        } else {
                            15.0 * s
                        };
                        (
                            index,
                            Bounds::new(
                                (self.frame.width - columns as f32 * width) / 2.0
                                    + column as f32 * width,
                                y,
                                width,
                                50.0 * s,
                            ),
                            true,
                        )
                    })
                    .collect()
            }
            DependencyContent::Status { .. } => {
                let width = (300.0 * s).min(self.frame.width - 30.0 * s);
                vec![(
                    0,
                    Bounds::new((self.frame.width - width) / 2.0, 15.0 * s, width, 50.0 * s),
                    true,
                )]
            }
            DependencyContent::ReloadExit => {
                let panel = self.dependency_reload_panel(bundle, metrics);
                vec![(
                    0,
                    Bounds::new(
                        self.frame.width / 2.0 - 55.0 * s,
                        panel.y + 4.0 * s,
                        110.0 * s,
                        50.0 * s,
                    ),
                    true,
                )]
            }
        }
    }

    fn dependency_pane(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> Bounds {
        let s = self.frame.scale;
        let content = &self.dependency.as_ref().unwrap().content;
        let (minimum, title, bottom) = match content {
            DependencyContent::Prompt { soft, .. } => {
                let portrait = *soft && self.frame.height > self.frame.width;
                (
                    if *soft && !portrait { 480.0 } else { 320.0 },
                    "@mod.dependencies.error",
                    if portrait { 130.0 * s } else { 80.0 * s },
                )
            }
            DependencyContent::Status { success, .. } => {
                let footer = if success.is_empty() {
                    0.0
                } else {
                    metrics.wrapped_height(
                        bundle.resolve("@mods.reloadexit"),
                        FontKind::Default,
                        s,
                        (480.0 * s).min(self.frame.width - 30.0 * s),
                    ) + 20.0 * s
                };
                (480.0, "@mod.dependencies.status", 80.0 * s + footer)
            }
            DependencyContent::ReloadExit => return self.dependency_reload_panel(bundle, metrics),
        };
        let width = (minimum * s)
            .max(metrics.width(bundle.resolve(title), FontKind::Default, s))
            .min(self.frame.width - 30.0 * s);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            bottom,
            width,
            self.frame.height - bottom - 90.0 * s,
        )
    }

    fn hide_dependency(&mut self) -> Vec<ModBrowserCommand> {
        let layer = self.dependency.take().unwrap();
        self.shown = layer.underlying_shown;
        self.frame.pressed = None;
        match layer.content {
            DependencyContent::Status { success, .. } if !success.is_empty() => {
                vec![ModBrowserCommand::ExitForReload]
            }
            DependencyContent::ReloadExit => vec![ModBrowserCommand::ExitForReload],
            _ => Vec::new(),
        }
    }

    fn dependency_activate(&mut self, id: usize) -> Vec<ModBrowserCommand> {
        if let DependencyContent::Prompt { entries, .. } =
            &self.dependency.as_ref().unwrap().content
        {
            if id == 0 {
                return self.hide_dependency();
            }
            let mut names = Vec::new();
            for entry in entries {
                for name in &entry.missing_required {
                    if !names.contains(name) {
                        names.push(name.clone());
                    }
                }
            }
            if id == 2 {
                for entry in entries {
                    for name in &entry.missing_soft {
                        if !names.contains(name) {
                            names.push(name.clone());
                        }
                    }
                }
            }
            self.hide_dependency();
            vec![ModBrowserCommand::DownloadDependencies(names)]
        } else {
            self.hide_dependency()
        }
    }

    fn dependency_input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<ModBrowserCommand> {
        match event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [x, y],
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(self.dependency_buttons(bundle, metrics))
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if let Some(id) = self
                    .frame
                    .hits(self.dependency_buttons(bundle, metrics))
                    .filter(|id| Some(*id) == pressed)
                {
                    return self.dependency_activate(id);
                }
            }
            UiInput::KeyEscape => {
                if !matches!(
                    self.dependency.as_ref().unwrap().content,
                    DependencyContent::Prompt { .. }
                ) {
                    return self.hide_dependency();
                }
            }
            UiInput::Scroll { amount } => {
                if !matches!(
                    self.dependency.as_ref().unwrap().content,
                    DependencyContent::ReloadExit
                ) {
                    let pane = self.dependency_pane(bundle, metrics);
                    let s = self.frame.scale;
                    let height: f32 = self
                        .dependency_rows(bundle)
                        .iter()
                        .map(|(text, indent, gap)| {
                            metrics.wrapped_height(
                                text,
                                FontKind::Default,
                                s,
                                pane.width - indent * s,
                            ) + gap * s
                        })
                        .sum();
                    let layer = self.dependency.as_mut().unwrap();
                    layer.scroll = (layer.scroll + amount * 40.0 * s)
                        .clamp(0.0, (height - pane.height).max(0.0));
                }
            }
            // Neither checkDependencies nor showInfoOnHidden installs Enter;
            // only the latter/status dialogs install closeOnBack.
            _ => {}
        }
        Vec::new()
    }

    fn draw_dependency(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.frame.scale;
        let full = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        let dialog = styles.get("defaultDialog");
        dialog
            .drawable("stageBackground")
            .unwrap()
            .draw(list, full, s, 1.0);
        let is_reload = matches!(
            self.dependency.as_ref().unwrap().content,
            DependencyContent::ReloadExit
        );
        let panel = if is_reload {
            self.dependency_reload_panel(bundle, metrics)
        } else {
            full
        };
        dialog
            .drawable("background")
            .unwrap()
            .draw(list, panel, s, 1.0);
        if is_reload {
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve("@mods.reloadexit"),
                [self.frame.width / 2.0, panel.y + panel.height - 15.0 * s],
                panel.width - 30.0 * s,
                s,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
        } else {
            let prompt = matches!(
                self.dependency.as_ref().unwrap().content,
                DependencyContent::Prompt { .. }
            );
            list.color = if prompt { WHITE } else { Pal::ACCENT };
            list.text(
                bundle.resolve(if prompt {
                    "@mod.dependencies.error"
                } else {
                    "@mod.dependencies.status"
                }),
                [self.frame.width / 2.0, self.frame.height - 37.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.color = if prompt {
                rgba(0xff341cff)
            } else {
                Pal::ACCENT
            };
            list.rect(
                self.frame.width / 2.0 - 150.0 * s,
                self.frame.height - 64.0 * s,
                300.0 * s,
                4.0 * s,
            );
            let pane = self.dependency_pane(bundle, metrics);
            let rows = self.dependency_rows(bundle);
            let height: f32 = rows
                .iter()
                .map(|(text, indent, gap)| {
                    metrics.wrapped_height(text, FontKind::Default, s, pane.width - indent * s)
                        + gap * s
                })
                .sum();
            let layer = self.dependency.as_mut().unwrap();
            layer.scroll = layer.scroll.clamp(0.0, (height - pane.height).max(0.0));
            let mut top = pane.y + pane.height + layer.scroll;
            list.push_clip(pane.rect());
            for (text, indent, gap) in rows {
                list.color = WHITE;
                let width = pane.width - indent * s;
                let height = metrics.wrapped_height(&text, FontKind::Default, s, width);
                list.text_wrapped(
                    text,
                    [pane.x + indent * s, top],
                    width,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                top -= height + gap * s;
            }
            list.pop_clip();
            if matches!(&self.dependency.as_ref().unwrap().content, DependencyContent::Status { success, .. } if !success.is_empty())
            {
                list.color = Pal::ACCENT;
                list.rect(
                    self.frame.width / 2.0 - 150.0 * s,
                    pane.y - 8.0 * s,
                    300.0 * s,
                    4.0 * s,
                );
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve("@mods.reloadexit"),
                    [self.frame.width / 2.0, pane.y - 14.0 * s],
                    pane.width,
                    s,
                    align::TOP | align::CENTER,
                    FontKind::Default,
                );
            }
        }
        for (id, bounds, _) in self.dependency_buttons(bundle, metrics) {
            if let DependencyContent::Prompt { soft, .. } =
                self.dependency.as_ref().unwrap().content
            {
                let (text, icon) = match id {
                    0 => ("@cancel", "cancel"),
                    1 => (
                        if soft {
                            "@mod.dependencies.downloadreq"
                        } else {
                            "@mod.dependencies.download"
                        },
                        "download",
                    ),
                    2 => ("@mod.dependencies.downloadall", "download"),
                    _ => unreachable!(),
                };
                self.action_button(list, bundle, styles, metrics, id, bounds, text, icon);
            } else {
                self.frame
                    .button(list, bundle, styles, id, bounds, "@ok", true);
            }
        }
        list.reset();
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if self
            .dependency
            .as_ref()
            .is_none_or(|layer| layer.underlying_shown)
        {
            self.draw_browser(list, bundle, styles, metrics, assets);
        }
        if self.dependency.is_some() {
            self.draw_dependency(list, bundle, styles, metrics);
        }
    }

    fn draw_browser(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        if self.releases.is_some() {
            self.draw_releases(list, bundle, styles, metrics);
            list.reset();
            return;
        }
        if self.selected.is_some() {
            self.draw_details(list, bundle, styles, metrics);
            list.reset();
            return;
        }
        self.frame.background(list, bundle, styles, "@mods.browser");
        let s = self.frame.scale;
        self.search.scale = s;
        self.search.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        self.search.set_bounds(self.search_bounds(), metrics);
        self.search.prepare(metrics);
        self.search.draw(list, metrics, 1.0);
        let field = self.search_bounds();
        list.color = WHITE;
        crate::ui::icon_draw::centered_font(
            list,
            icon_code("zoom").unwrap(),
            crate::ui::fonts::icon_font("zoom"),
            [field.x - 20.0 * s, field.y + field.height / 2.0],
        );
        self.frame.icon_button(
            list,
            styles,
            1,
            self.sort_bounds(),
            if self.order_date { "list" } else { "star" },
            "emptyi",
            true,
            false,
        );
        self.clamp_scroll();
        let pane = self.pane();
        list.push_clip(pane.rect());
        if self.catalog.is_none() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@loading"),
                [pane.x + pane.width / 2.0, pane.y + pane.height - 24.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for (position, index) in self.visible().into_iter().enumerate() {
            let card = self.card(position);
            if Self::clipped(card, pane).is_none() {
                continue;
            }
            let listing = &self.catalog.as_ref().unwrap()[index];
            let repo = listing.repo.as_ref().unwrap();
            if !self.icons.contains_key(repo)
                && self.requested_icons.insert(repo.clone())
                && listing.has_icon
            {
                self.icon_requests.push(listing.clone());
            }
            let state = if self.frame.pressed == Some(1000 + index) {
                "down"
            } else if card.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, card, s, 1.0);
            let icon = self.icons.get(repo);
            let region = match icon {
                Some(icon) => icon.clone(),
                None => assets.region("nomap"),
            };
            let fit = (64.0 * s / region.width).min(64.0 * s / region.height);
            let icon_width = region.width * fit;
            let icon_height = region.height * fit;
            let center = [card.x + 40.0 * s, card.y + card.height / 2.0];
            list.color = WHITE;
            list.sprite(
                &region.name,
                center[0],
                center[1],
                icon_width,
                icon_height,
                0.0,
            );
            list.color = if self.installed.contains(repo) {
                Pal::ACCENT
            } else {
                rgba(0xbfbfbfff)
            };
            list.stroke = 4.0 * s;
            let border = Bounds::new(
                center[0] - icon_width / 2.0 - 4.0 * s,
                center[1] - icon_height / 2.0 - 4.0 * s,
                icon_width + 8.0 * s,
                icon_height + 8.0 * s,
            );
            list.line([border.x, border.y], [border.x + border.width, border.y]);
            list.line(
                [border.x + border.width, border.y],
                [border.x + border.width, border.y + border.height],
            );
            list.line(
                [border.x + border.width, border.y + border.height],
                [border.x, border.y + border.height],
            );
            list.line([border.x, border.y + border.height], [border.x, border.y]);
            let mut text = format!(
                "[accent]{}",
                listing.name.as_deref().unwrap().replace('\n', "")
            );
            if self.installed.contains(repo) {
                text.push_str(&format!(
                    "\n[lightgray]{}",
                    bundle.resolve("@mod.installed")
                ));
            }
            text.push_str(&format!("\n[lightgray]\u{e809} {}", listing.stars));
            if !self
                .version
                .is_at_least(listing.min_game_version.as_deref())
            {
                text.push_str(&format!(
                    "\n{}",
                    bundle.format(
                        "mod.requiresversion",
                        &[listing.min_game_version.as_deref().unwrap()]
                    )
                ));
            } else if listing.has_java
                && parse_double(listing.min_game_version.as_deref().unwrap_or("null"), 0.0) < 154.0
                && !listing.legacy_compatible
            {
                text.push_str(&format!("\n{}", bundle.resolve("@mod.incompatiblemod")));
            }
            list.color = WHITE;
            list.push_clip(card.rect());
            list.text_wrapped(
                text,
                [card.x + 82.0 * s, card.y + card.height - 4.0 * s],
                card.width - 88.0 * s,
                s,
                align::TOP | align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
        }
        list.pop_clip();
        self.action_button(
            list,
            bundle,
            styles,
            metrics,
            0,
            self.frame.footer(0, 1),
            "@back",
            "left",
        );
        if self
            .sort_bounds()
            .contains(self.frame.pointer[0], self.frame.pointer[1])
        {
            let text = bundle.resolve(if self.order_date {
                "@mods.browser.sortdate"
            } else {
                "@mods.browser.sortstars"
            });
            let width = metrics.width(text, FontKind::Default, s) + 20.0 * s;
            let height = metrics.line_height(FontKind::Default, s) + 12.0 * s;
            let bounds = Bounds::new(
                (self.frame.pointer[0] + 12.0 * s).min(self.frame.width - width),
                self.frame.pointer[1] - height - 10.0 * s,
                width,
                height,
            );
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, bounds, s, 1.0);
            list.color = WHITE;
            list.text(
                text,
                [bounds.x + 10.0 * s, bounds.y + height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.reset();
    }
}
