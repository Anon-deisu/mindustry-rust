// Source: core/src/mindustry/ui/dialogs/ModBrowserDialog.java
// Source: core/src/mindustry/ui/dialogs/ModsDialog.java
//! HTTP workers return owned bytes; Mods, settings and GPU resources stay on the app thread.
use mindustry::{
    core::logic::LogicEvent,
    game::event_type::Trigger,
    graphics::{draw::RegionSource, unit_icons::RgbaImage},
    modding::ModListing,
    ui::dialogs::mod_browser_dialog::{BrowserRelease, ModBrowserCommand},
};
use std::{
    collections::VecDeque,
    error::Error,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
};

const CATALOG_URLS: [&str; 2] = [
    "https://raw.githubusercontent.com/Anuken/MindustryMods/master/mods.json",
    "https://cdn.jsdelivr.net/gh/anuken/mindustrymods/mods.json",
];
const GH_API: &str = "https://api.github.com";

type WorkerError = Box<dyn Error + Send + Sync>;

#[derive(Default)]
struct DownloadControl {
    cancelled: AtomicBool,
    progress: AtomicU32,
}

enum DownloadResult {
    File(PathBuf),
    Cancelled,
}
enum DownloadFailure {
    Request(WorkerError),
    HandleMod(WorkerError),
}
enum CatalogFailure {
    Request(ureq::Error),
    Parse(String),
}
struct DownloadRequest {
    repo: String,
    is_java: bool,
    release: Option<String>,
    force_enable: bool,
}
enum CatalogEvent {
    Catalog(Result<Vec<ModListing>, CatalogFailure>),
    Releases {
        repo: String,
        is_java: bool,
        reinstall: bool,
        result: Result<Vec<BrowserRelease>, WorkerError>,
    },
    Download {
        request: DownloadRequest,
        control: Arc<DownloadControl>,
        result: Result<DownloadResult, DownloadFailure>,
    },
    Icon {
        repo: String,
        result: Result<RgbaImage, String>,
    },
}

pub(super) struct NativeModCatalog {
    sender: Sender<CatalogEvent>,
    incoming: Receiver<CatalogEvent>,
    fetching: bool,
    download: Option<Arc<DownloadControl>>,
    import_control: Arc<DownloadControl>,
    pending_dependencies: Vec<Vec<String>>,
    update_queue: VecDeque<DownloadRequest>,
}
impl Default for NativeModCatalog {
    fn default() -> Self {
        let (sender, incoming) = mpsc::channel();
        Self {
            sender,
            incoming,
            fetching: false,
            download: None,
            import_control: Arc::new(DownloadControl::default()),
            pending_dependencies: Vec::new(),
            update_queue: VecDeque::new(),
        }
    }
}

impl super::Application {
    pub(super) fn import_installed_mod(
        &mut self,
        file: &Path,
        force_enable: bool,
    ) -> Result<String, Box<dyn Error>> {
        let imported = self
            .mods
            .import_mod(file, force_enable, &mut self.ui.settings.settings);
        self.release_java_commands()?;
        let name = imported?;
        self.fire_native_trigger(Trigger::ImportMod)?;
        if self.scripts.is_some() {
            self.logic
                .events
                .push(LogicEvent::Trigger(Trigger::ImportMod));
            self.pump_script_events()?;
        }
        self.dispose_mod_icon(&name);
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        renderer.load_mod_icon(self.mods.get_mod(&name).unwrap());
        let region = format!("mod-icon:{name}");
        if RegionSource::has_region(renderer, &region) {
            self.ui
                .mods
                .set_icon(name.clone(), RegionSource::region(renderer, &region));
        }
        Ok(name)
    }

    pub(super) fn release_java_commands(&mut self) -> std::io::Result<()> {
        self.net_server.apply_java_actions(
            &mut self.net,
            &self.logic,
            self.mods.take_unloaded_java_actions(),
        )
    }

    pub(super) fn dispose_mod_icon(&mut self, name: &str) {
        if self.ui.mods.clear_icon(name) {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .remove_generated_texture(&format!("mod-icon:{name}"));
        }
    }

    pub(super) fn refresh_installed_mod_updates(&mut self) -> Result<(), Box<dyn Error>> {
        if let Some(listings) = self
            .ui
            .mod_browser
            .cached_catalog()
            .map(|listings| listings.to_vec())
        {
            self.ui.mods.set_updates(&listings, &self.version);
        } else {
            self.mod_browser_command(ModBrowserCommand::FetchCatalog)?;
        }
        Ok(())
    }

    pub(super) fn update_installed_mods(
        &mut self,
        updates: Vec<mindustry::ui::dialogs::mods_dialog::ModUpdate>,
    ) -> Result<(), Box<dyn Error>> {
        self.mod_catalog.update_queue = updates
            .into_iter()
            .map(|update| DownloadRequest {
                repo: update.repo,
                is_java: update.is_java,
                release: update.release,
                force_enable: false,
            })
            .collect();
        self.start_next_installed_mod_update()
    }

    fn start_next_installed_mod_update(&mut self) -> Result<(), Box<dyn Error>> {
        if self.mod_catalog.download.is_some() {
            return Ok(());
        }
        if let Some(update) = self.mod_catalog.update_queue.pop_front() {
            self.mod_browser_command(ModBrowserCommand::Install {
                repo: update.repo,
                is_java: update.is_java,
                release: update.release,
                force_enable: update.force_enable,
            })?;
        }
        Ok(())
    }

    pub(super) fn mod_browser_command(
        &mut self,
        command: ModBrowserCommand,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            ModBrowserCommand::FetchCatalog => {
                if self.mod_catalog.fetching {
                    return Ok(());
                }
                self.mod_catalog.fetching = true;
                let sender = self.mod_catalog.sender.clone();
                thread::Builder::new()
                    .name("Mindustry mod catalog".into())
                    .spawn(move || {
                        sender.send(CatalogEvent::Catalog(fetch_catalog())).unwrap();
                    })?;
            }
            ModBrowserCommand::Install {
                repo,
                is_java,
                release,
                force_enable,
            } => {
                let request = DownloadRequest {
                    repo: repo.clone(),
                    is_java,
                    release,
                    force_enable,
                };
                // ModsDialog owns one cancelledImport/progress pair shared by all
                // concurrently requested dependency imports, just as the source.
                let control = Arc::clone(&self.mod_catalog.import_control);
                control.cancelled.store(false, Ordering::Relaxed);
                control.progress.store(0.0f32.to_bits(), Ordering::Relaxed);
                self.mod_catalog.download = Some(Arc::clone(&control));
                self.ui.mods.busy = true;
                self.ui
                    .loading
                    .show(self.ui.bundle.format("mods.downloading", &[&repo]));
                let progress = Arc::clone(&control);
                self.ui.loading.set_progress_provider(move || {
                    f32::from_bits(progress.progress.load(Ordering::Relaxed))
                });
                let cancel = Arc::clone(&control);
                self.ui
                    .loading
                    .set_button(move || cancel.cancelled.store(true, Ordering::Relaxed));
                let directory = self.ui.settings.settings.get_data_directory().join("tmp");
                let sender = self.mod_catalog.sender.clone();
                thread::Builder::new()
                    .name("Mindustry mod download".into())
                    .spawn(move || {
                        let result = download_mod(&request, &directory, &control);
                        sender
                            .send(CatalogEvent::Download {
                                request,
                                control,
                                result,
                            })
                            .unwrap();
                    })?;
            }
            ModBrowserCommand::ViewReleases {
                repo,
                is_java,
                reinstall,
            } => {
                self.ui.loading.show("@mods.browser.fetching");
                let sender = self.mod_catalog.sender.clone();
                thread::Builder::new()
                    .name("Mindustry mod releases".into())
                    .spawn(move || {
                        let result = fetch_releases(&repo);
                        sender
                            .send(CatalogEvent::Releases {
                                repo,
                                is_java,
                                reinstall,
                                result,
                            })
                            .unwrap();
                    })?;
            }
            ModBrowserCommand::OpenUri(uri) => self.open_url(&uri)?,
            ModBrowserCommand::DownloadDependencies(names) => {
                if self.ui.mod_browser.cached_catalog().is_some() {
                    self.schedule_mod_dependencies(names)?;
                } else {
                    self.mod_catalog.pending_dependencies.push(names);
                    self.mod_browser_command(ModBrowserCommand::FetchCatalog)?;
                }
            }
            ModBrowserCommand::ExitForReload => {
                crate::native_log::info!("[Mods] Exiting to reload mods.");
                self.ui.settings.settings.force_save()?;
                self.ui_actions.exit_requested = true;
            }
            ModBrowserCommand::CancelDownload => {
                if let Some(control) = self.mod_catalog.download.take() {
                    control.cancelled.store(true, Ordering::Relaxed);
                }
                self.ui.loading.hide();
                self.ui.mods.busy = false;
            }
            ModBrowserCommand::TextField(_) => {
                unreachable!("Text commands route through the native text dispatcher")
            }
        }
        Ok(())
    }

    pub(super) fn reload_mods(&mut self) {
        use mindustry::modding::mods::ModReloadPlan;
        self.ui.mods.shown = false;
        self.ui.mods.busy = false;
        match self.mods.prepare_reload() {
            ModReloadPlan::Exit => self.ui.mod_browser.show_reload_exit(),
            ModReloadPlan::Dependencies { entries, soft } => {
                self.ui.mod_browser.show_dependency_prompt(entries, soft)
            }
        }
    }

    pub(super) fn show_startup_mod_dependencies(&mut self) {
        use mindustry::modding::mods::ModReloadPlan;
        if let Some(ModReloadPlan::Dependencies { entries, soft }) = self
            .mods
            .missing_dependency_prompt(&self.ui.settings.settings)
        {
            self.ui.loading.hide();
            self.ui.mod_browser.show_dependency_prompt(entries, soft);
        }
    }

    fn schedule_mod_dependencies(&mut self, names: Vec<String>) -> Result<(), Box<dyn Error>> {
        let mut remaining = names.clone();
        let mut imports = Vec::new();
        for listing in self.ui.mod_browser.cached_catalog().unwrap() {
            if let Some(index) = remaining
                .iter()
                .position(|name| listing.internal_name.as_ref() == Some(name))
            {
                remaining.remove(index);
                // downloadDependencies calls the repo overload, not getMatchingRelease.
                imports.push(ModBrowserCommand::Install {
                    repo: listing.repo.as_ref().unwrap().clone(),
                    is_java: listing.has_java,
                    release: None,
                    force_enable: true,
                });
            }
        }
        for command in imports {
            self.mod_browser_command(command)?;
        }
        let scheduled: Vec<_> = names
            .into_iter()
            .filter(|name| !remaining.contains(name))
            .collect();
        self.mods.dependency_import_scheduled(!scheduled.is_empty());
        self.ui
            .mod_browser
            .show_dependency_status(remaining, scheduled);
        Ok(())
    }

    pub(super) fn import_github_mod(&mut self, repo: String) -> Result<(), Box<dyn Error>> {
        self.ui.settings.settings.put(
            "lastmod",
            mindustry::arc::settings::SettingValue::String(repo.clone()),
        );
        let listing = self.ui.mod_browser.get_cached_mod(&repo);
        let command = if let Some(listing) = listing {
            ModBrowserCommand::Install {
                repo: listing.repo.as_ref().unwrap().clone(),
                is_java: listing.has_java,
                release: listing
                    .matching_game_release(&self.version)
                    .map(|release| release.id.clone()),
                force_enable: true,
            }
        } else {
            ModBrowserCommand::Install {
                repo,
                is_java: false,
                release: None,
                force_enable: true,
            }
        };
        self.ui.settings.settings.force_save()?;
        self.mod_browser_command(command)
    }

    /// ModsDialog.showModError distinguishes transport failures from exceptions
    /// that carry expandable details, including Android's writable-dex error.
    fn show_mod_error(&mut self, error: &(dyn Error + 'static)) {
        use mindustry::arc::util::{http, strings};

        self.ui.loading.hide();
        self.ui.mods.busy = false;
        let mut cause = Some(error);
        while let Some(current) = cause {
            let message = current.to_string();
            if matches!(
                current.downcast_ref::<ureq::Error>(),
                Some(ureq::Error::Tls(_) | ureq::Error::Rustls(_))
            ) || message.contains("trust anchor")
                || message.contains("SSL")
                || message.contains("protocol")
                || message.contains("NoSuchMethodError")
            {
                self.ui.show_error_message("@feature.unsupported");
                return;
            }
            cause = current.source();
        }
        if let Some(ureq::Error::StatusCode(code)) = error.downcast_ref::<ureq::Error>() {
            let status = strings::capitalize(&http::status_name(*code).to_ascii_lowercase());
            self.ui
                .show_error_message(self.ui.bundle.format("connectfail", &[&status]));
        } else if error.to_string().to_ascii_lowercase().contains("writable dex") {
            self.ui.show_exception("@error.moddex", error);
        } else {
            self.ui.show_exception("", error);
        }
    }

    pub(super) fn poll_mod_catalog(&mut self) {
        if self
            .mod_catalog
            .download
            .as_ref()
            .is_some_and(|control| control.cancelled.load(Ordering::Relaxed))
        {
            self.mod_catalog.download.take();
            self.ui.loading.hide();
            self.ui.mods.busy = false;
            self.mod_catalog.update_queue.clear();
        }
        while let Ok(event) = self.mod_catalog.incoming.try_recv() {
            let result = self.accept_mod_catalog_event(event);
            if let Err(error) = result {
                self.mod_catalog.update_queue.clear();
                self.show_mod_error(error.as_ref());
            }
        }
        // The UI enqueues only icons whose clipped card was actually drawn.
        for listing in self.ui.mod_browser.take_icon_requests() {
            let repo = listing.repo.as_ref().unwrap().clone();
            // Core.files.cache uses the platform cache, not persistent user data.
            #[cfg(any(target_os = "android", target_os = "ios"))]
            let directory = self.platform.cache.join("modIconCache");
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            let directory = if self.ui.mod_browser.mobile {
                PathBuf::from("cache")
            } else {
                self.ui.settings.settings.get_data_directory()
            }
            .join("modIconCache");
            let sender = self.mod_catalog.sender.clone();
            let spawn = thread::Builder::new()
                .name("Mindustry mod icon".into())
                .spawn(move || {
                    let result =
                        fetch_icon(&listing, &directory).map_err(|error| error.to_string());
                    sender.send(CatalogEvent::Icon { repo, result }).unwrap();
                });
            if let Err(error) = spawn {
                self.ui.show_error_message(error.to_string());
            }
        }
    }

    fn accept_mod_catalog_event(&mut self, event: CatalogEvent) -> Result<(), Box<dyn Error>> {
        match event {
            CatalogEvent::Catalog(result) => {
                self.mod_catalog.fetching = false;
                match result {
                    Ok(listings) => {
                        self.ui.mods.set_updates(&listings, &self.version);
                        self.ui.mod_browser.set_catalog(listings);
                        let callbacks = std::mem::take(&mut self.mod_catalog.pending_dependencies);
                        for names in callbacks {
                            self.schedule_mod_dependencies(names)?;
                        }
                    }
                    Err(failure) => {
                        self.mod_catalog.pending_dependencies.clear();
                        self.ui.mod_browser.fetch_failed();
                        match failure {
                            CatalogFailure::Request(error) => {
                                self.ui.mod_browser.shown = false;
                                return Err(error.into());
                            }
                            CatalogFailure::Parse(message) => {
                                crate::native_log::error!("{message}");
                                self.ui.show_exception("", &std::io::Error::other(message));
                            }
                        }
                    }
                }
            }
            CatalogEvent::Releases {
                repo,
                is_java,
                reinstall,
                result,
            } => {
                self.ui.loading.hide();
                let releases = match result {
                    Ok(releases) => releases,
                    Err(error) => return Err(error),
                };
                if releases.is_empty() {
                    if reinstall && !is_java {
                        self.mod_browser_command(ModBrowserCommand::Install {
                            repo,
                            is_java,
                            release: None,
                            force_enable: false,
                        })?;
                    } else {
                        self.ui.show_info("@mods.browser.noreleases");
                    }
                } else {
                    self.ui
                        .mod_browser
                        .set_releases(repo, is_java, reinstall, releases);
                }
            }
            CatalogEvent::Download {
                request,
                control,
                result,
            } => {
                if self
                    .mod_catalog
                    .download
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, &control))
                {
                    self.mod_catalog.download = None;
                    self.ui.loading.hide();
                    self.ui.mods.busy = false;
                }
                let outcome = match result {
                    Err(DownloadFailure::Request(error)) => return Err(error),
                    Err(DownloadFailure::HandleMod(error)) => {
                        if control.cancelled.load(Ordering::Relaxed) {
                            return Ok(());
                        }
                        return Err(error);
                    }
                    Ok(outcome) => outcome,
                };
                if control.cancelled.load(Ordering::Relaxed) {
                    return Ok(());
                }
                match outcome {
                    DownloadResult::File(path) => {
                        let name = self.import_installed_mod(&path, request.force_enable)?;
                        self.mods
                            .get_mod(&name)
                            .unwrap()
                            .set_repo(&mut self.ui.settings.settings, request.repo.clone());
                        fs::remove_file(path)?;
                        self.ui.settings.settings.force_save()?;
                        // handleMod removes a matching update even for a manual
                        // GitHub import or a reinstall from the releases list.
                        self.ui.mods.update_completed(
                            &request.repo,
                            &self.mods,
                            &self.ui.settings.settings,
                            &self.version,
                        );
                        self.ui
                            .mod_browser
                            .sync_installed(&self.mods, &self.ui.settings.settings);
                        self.ui.mod_browser.download_finished();
                        self.start_next_installed_mod_update()?;
                    }
                    DownloadResult::Cancelled => {}
                }
            }
            CatalogEvent::Icon { repo, result } => match result {
                Ok(image) => {
                    let renderer = &mut self.native.as_mut().unwrap().renderer;
                    let name = renderer.install_catalog_icon(&repo, image)?;
                    self.ui
                        .mod_browser
                        .set_icon(repo, RegionSource::region(renderer, &name));
                }
                Err(message) => crate::native_log::error!("[Mod browser icon] {repo}: {message}"),
            },
        }
        Ok(())
    }
}

pub(crate) fn get_text(url: &str) -> Result<String, ureq::Error> {
    ureq::get(url)
        .header("User-Agent", "Mindustry")
        .call()?
        .body_mut()
        .with_config()
        .lossy_utf8(true)
        .read_to_string()
}

fn fetch_catalog() -> Result<Vec<ModListing>, CatalogFailure> {
    // These are the two explicitly ordered upstream catalog hosts, not invented mirrors.
    for (index, url) in CATALOG_URLS.iter().enumerate() {
        match get_text(url) {
            Ok(text) => {
                return ModListing::parse_catalog(&text)
                    .map_err(|error| CatalogFailure::Parse(error.to_string()));
            }
            Err(error) if index + 1 == CATALOG_URLS.len() => return Err(CatalogFailure::Request(error)),
            Err(error) => crate::native_log::error!("[Mod catalog] {url}: {error}"),
        }
    }
    unreachable!()
}

fn fetch_releases(repo: &str) -> Result<Vec<BrowserRelease>, WorkerError> {
    let json =
        mindustry::io::json_reader::parse(&get_text(&format!("{GH_API}/repos/{repo}/releases"))?)?;
    json.as_array()
        .ok_or("GitHub releases response is not an array")?
        .iter()
        .map(|entry| {
            let text = |field| {
                entry
                    .get(field)
                    .and_then(|value| value.as_str())
                    .ok_or_else(|| format!("GitHub release has no {field}"))
            };
            let url = text("url")?;
            Ok(BrowserRelease {
                name: text("name")?.into(),
                published_at: text("published_at")?.into(),
                html_url: text("html_url")?.into(),
                id: url.rsplit('/').next().unwrap().into(),
            })
        })
        .collect()
}

fn download_mod(
    request: &DownloadRequest,
    directory: &Path,
    control: &DownloadControl,
) -> Result<DownloadResult, DownloadFailure> {
    let response = fetch_mod_response(request, control).map_err(DownloadFailure::Request)?;
    let Some(response) = response else {
        return Ok(DownloadResult::Cancelled);
    };
    stream_mod_download(&request.repo, directory, control, response)
        .map_err(DownloadFailure::HandleMod)
}

fn fetch_mod_response(
    request: &DownloadRequest,
    control: &DownloadControl,
) -> Result<Option<ureq::http::Response<ureq::Body>>, WorkerError> {
    let repo = &request.repo;
    let mut is_java = request.is_java;
    let mut branch = None;
    if !is_java {
        let text = get_text(&format!("{GH_API}/repos/{repo}"))?;
        if control.cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let json = mindustry::io::json_reader::parse(&text)?;
        branch = Some(
            json["default_branch"]
                .as_str()
                .ok_or("GitHub repository has no default_branch")?
                .to_owned(),
        );
        is_java = matches!(
            json["language"].as_str(),
            Some("Java" | "Kotlin" | "Groovy" | "Scala")
        );
    }
    let url = if is_java {
        let release = request.release.as_deref().unwrap_or("latest");
        let text = get_text(&format!("{GH_API}/repos/{repo}/releases/{release}"))?;
        if control.cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let json = mindustry::io::json_reader::parse(&text)?;
        let assets = json["assets"]
            .as_array()
            .ok_or("GitHub release has no assets")?;
        let asset = assets.iter().find(|entry| entry["name"].as_str().is_some_and(|name| name.starts_with("dexed") && name.ends_with(".jar")))
            .or_else(|| assets.iter().find(|entry| entry["name"].as_str().is_some_and(|name| name.ends_with(".jar"))))
            .ok_or("No JAR file found in releases. Make sure you have a valid jar file in the mod's latest Github Release.")?;
        asset["browser_download_url"]
            .as_str()
            .ok_or("GitHub release asset has no browser_download_url")?
            .to_owned()
    } else if let Some(release) = &request.release {
        let text = get_text(&format!("{GH_API}/repos/{repo}/releases/{release}"))?;
        if control.cancelled.load(Ordering::Relaxed) {
            return Ok(None);
        }
        let json = mindustry::io::json_reader::parse(&text)?;
        json["zipball_url"]
            .as_str()
            .ok_or("GitHub release has no zipball_url")?
            .to_owned()
    } else {
        format!("{GH_API}/repos/{repo}/zipball/{}", branch.unwrap())
    };
    if control.cancelled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let response = ureq::get(&url).header("User-Agent", "Mindustry").call()?;
    if control.cancelled.load(Ordering::Relaxed) {
        return Ok(None);
    }
    Ok(Some(response))
}

fn stream_mod_download(
    repo: &str,
    directory: &Path,
    control: &DownloadControl,
    mut response: ureq::http::Response<ureq::Body>,
) -> Result<DownloadResult, WorkerError> {
    let length = match response.headers().get("Content-Length") {
        Some(value) => Some(value.to_str()?.parse::<u64>()?),
        None => None,
    };
    fs::create_dir_all(directory)?;
    let name = mindustry::arc::util::strings::sanitize_filename(&repo.replace('/', ""));
    let path = directory.join(format!("{name}.zip"));
    let mut file = fs::File::create(&path)?;
    let mut stream = response.body_mut().as_reader();
    let mut buffer = [0; 4096];
    let mut copied = 0u64;
    loop {
        if control.cancelled.load(Ordering::Relaxed) {
            return Ok(DownloadResult::Cancelled);
        }
        let count = stream.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        file.write_all(&buffer[..count])?;
        copied += count as u64;
        if let Some(length) = length.filter(|length| *length > 0) {
            control
                .progress
                .store((copied as f32 / length as f32).to_bits(), Ordering::Relaxed);
        }
    }
    Ok(DownloadResult::File(path))
}

fn fetch_icon(listing: &ModListing, directory: &Path) -> Result<RgbaImage, Box<dyn Error>> {
    let repo = listing.repo.as_ref().unwrap();
    fs::create_dir_all(directory)?;
    let name =
        mindustry::arc::util::strings::sanitize_filename(&format!("{repo}_{}", listing.icon_hash));
    let path = directory.join(format!("{name}.png"));
    let cached = path.exists();
    let bytes = if cached {
        fs::read(&path)?
    } else {
        let file = repo.replace('/', "_");
        let url =
            format!("https://raw.githubusercontent.com/Anuken/MindustryMods/master/icons/{file}");
        let response = ureq::get(&url)
            .config()
            .timeout_global(Some(std::time::Duration::from_secs(15)))
            .build()
            .call();
        let mut response = match response {
            Ok(response) => response,
            Err(error @ ureq::Error::StatusCode(404)) => return Err(error.into()),
            Err(error) => {
                crate::native_log::error!("[Mod icon] {url}: {error}");
                ureq::get(&format!(
                    "https://cdn.jsdelivr.net/gh/anuken/mindustrymods/icons/{file}"
                ))
                .config()
                .timeout_global(Some(std::time::Duration::from_secs(15)))
                .build()
                .call()?
            }
        };
        response.body_mut().with_config().read_to_vec()?
    };
    let image = match image::load_from_memory(&bytes) {
        Ok(image) => image.to_rgba8(),
        Err(error) => {
            if cached {
                fs::remove_file(&path)?;
            }
            return Err(error.into());
        }
    };
    if !cached {
        fs::write(path, bytes)?;
    }
    Ok(RgbaImage {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}
