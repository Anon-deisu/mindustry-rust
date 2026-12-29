// Source: desktop/src/mindustry/desktop/steam/SWorkshop.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: core/src/mindustry/type/Publishable.java
use super::{Application, native_log, steam_stats::Steam};
use api::{Callback, Ugc};
use mindustry::{
    game::SchematicHandle,
    graphics::Pal,
    maps::Map,
    service::{Achievement, AchievementContext},
    ui::{
        UiAction, UiInput,
        dialogs::workshop_dialog::{WorkshopCommand, WorkshopDialog},
    },
};
use std::{
    cell::RefCell,
    collections::{BTreeMap, VecDeque},
    error::Error,
    path::PathBuf,
    rc::Rc,
};

mod api;

const AGREEMENT: &str = "https://steamcommunity.com/sharedfiles/workshoplegalagreement";

pub(super) enum WorkshopItem {
    Map(Map),
    Schematic(SchematicHandle),
    Mod(String),
}

pub(super) struct WorkshopData {
    pub(super) title: String,
    pub(super) description: Option<String>,
    pub(super) tags: Vec<String>,
    pub(super) preview: PathBuf,
    pub(super) folder: PathBuf,
}

#[derive(Default)]
pub(super) struct SWorkshop {
    api: Option<Ugc>,
    maps: Vec<PathBuf>,
    schematics: Vec<PathBuf>,
    mods: Vec<PathBuf>,
    callbacks: Rc<RefCell<Vec<Callback>>>,
    details: BTreeMap<u64, WorkshopItem>,
    creating: VecDeque<WorkshopItem>,
    updating: BTreeMap<u64, WorkshopItem>,
    progress: Option<u64>,
    pub(super) dialog: Option<(WorkshopItem, WorkshopDialog)>,
}

impl SWorkshop {
    pub(super) fn new(steam: &Steam) -> Result<Self, Box<dyn Error>> {
        let mut workshop = Self::default();
        let Some(library) = steam.library() else {
            return Ok(workshop);
        };
        let api = Ugc::new(library)?;
        for id in api.subscribed() {
            let Some(folder) = api.install_folder(id) else {
                continue;
            };
            let Ok(mut entries) = folder.read_dir() else {
                continue;
            };
            let Some(Ok(first)) = entries.next() else {
                continue;
            };
            if entries.next().is_none() {
                let path = first.path();
                match path.extension().and_then(|value| value.to_str()) {
                    Some("msav") => workshop.maps.push(path),
                    Some("msch") => workshop.schematics.push(path),
                    _ => {}
                }
            }
            if folder.join("mod.json").exists() || folder.join("mod.hjson").exists() {
                workshop.mods.push(folder);
            }
        }
        for (name, count) in [
            ("Map", workshop.maps.len()),
            ("Schematic", workshop.schematics.len()),
            ("LoadedMod", workshop.mods.len()),
        ] {
            native_log::info!("Fetched content ({name}): {count}");
        }
        let callbacks = Rc::clone(&workshop.callbacks);
        steam.add_callback(move |steam, id, bytes| {
            if let Some(callback) = Callback::read(steam, id, bytes) {
                callbacks.borrow_mut().push(callback);
            }
        });
        workshop.api = Some(api);
        Ok(workshop)
    }

    pub(super) fn maps(&self) -> &[PathBuf] {
        &self.maps
    }

    pub(super) fn schematics(&self) -> &[PathBuf] {
        &self.schematics
    }

    pub(super) fn mods(&self) -> &[PathBuf] {
        &self.mods
    }

    pub(super) fn view_listing_id(&self, id: &str) -> Result<(), Box<dyn Error>> {
        self.api
            .as_ref()
            .unwrap()
            .overlay(&format!("steam://url/CommunityFilePage/{id}"))
    }

    pub(super) fn open_workshop(&self) -> Result<(), Box<dyn Error>> {
        self.api
            .as_ref()
            .unwrap()
            .overlay("https://steamcommunity.com/app/1127400/workshop/")
    }
}

impl Application {
    fn workshop_achievement(&mut self, achievement: Achievement) {
        self.service.as_mut().unwrap().complete(
            achievement,
            &AchievementContext {
                console_shown: self.ui.menu.console_shown(),
                username: &self.os_username,
            },
        );
    }

    pub(super) fn activate_workshop(&mut self) {
        if !self.workshop.maps.is_empty() {
            self.workshop_achievement(Achievement::DownloadMapWorkshop);
        }
    }

    fn workshop_item_id(&self, item: &WorkshopItem) -> Option<String> {
        match item {
            WorkshopItem::Map(map) => map.steam_id().map(str::to_owned),
            WorkshopItem::Schematic(schematic) => schematic.borrow().steam_id().map(str::to_owned),
            WorkshopItem::Mod(name) => self.workshop_mod_id(name),
        }
    }

    fn workshop_set_id(
        &mut self,
        mut item: WorkshopItem,
        id: Option<&str>,
    ) -> Result<(), Box<dyn Error>> {
        match &mut item {
            WorkshopItem::Map(map) => self.workshop_map_set_id(map, id),
            WorkshopItem::Schematic(schematic) => self.workshop_schematic_set_id(schematic, id),
            WorkshopItem::Mod(name) => self.workshop_mod_set_id(name, id),
        }
    }

    fn pre_publish(&mut self, item: &mut WorkshopItem) -> Result<bool, Box<dyn Error>> {
        match item {
            WorkshopItem::Map(map) => self.workshop_map_pre_publish(map),
            WorkshopItem::Schematic(_) => Ok(true),
            WorkshopItem::Mod(name) => self.workshop_mod_pre_publish(name),
        }
    }

    pub(super) fn publish_workshop(
        &mut self,
        mut item: WorkshopItem,
    ) -> Result<(), Box<dyn Error>> {
        if self.workshop_item_id(&item).is_some() {
            return self.view_workshop_listing(item);
        }
        if self.pre_publish(&mut item)? {
            self.workshop.dialog = Some((item, WorkshopDialog::new(None)));
        }
        Ok(())
    }

    pub(super) fn input_workshop(&mut self, event: UiInput) -> Vec<UiAction> {
        let (_, dialog) = self.workshop.dialog.as_mut().unwrap();
        let metrics = self.native.as_ref().unwrap().renderer.font_metrics();
        let (command, actions) = dialog.input(event, metrics);
        if let Some(command) = command {
            if let Some(audio) = &mut self.audio {
                audio.borrow_mut().play_ui("uiButton");
            }
            if let Err(error) = self.handle_workshop_command(command) {
                self.ui.loading.hide();
                native_log::error!("Workshop: {error}");
            }
        }
        actions
    }

    fn handle_workshop_command(&mut self, command: WorkshopCommand) -> Result<(), Box<dyn Error>> {
        match command {
            WorkshopCommand::Agreement => {
                return self.workshop.api.as_ref().unwrap().overlay(AGREEMENT);
            }
            WorkshopCommand::Edit | WorkshopCommand::ToggleDescription => return Ok(()),
            WorkshopCommand::Cancel => {}
            WorkshopCommand::Close => self.workshop.dialog = None,
            WorkshopCommand::Publish => {
                let (item, _) = self.workshop.dialog.take().unwrap();
                self.workshop.creating.push_back(item);
                self.workshop.api.as_ref().unwrap().create();
                self.ui.loading.show("@publishing");
            }
            WorkshopCommand::View(id) => {
                self.workshop.view_listing_id(&(id as i64).to_string())?;
                self.workshop.dialog = None;
            }
            WorkshopCommand::Submit {
                changelog,
                description,
            } => {
                let (mut item, dialog) = self.workshop.dialog.take().unwrap();
                if !self.pre_publish(&mut item)? {
                    self.workshop.dialog = Some((item, dialog));
                    return Ok(());
                }
                let sid = self.workshop_item_id(&item).unwrap();
                let id = sid.parse::<i64>().unwrap_or(-1) as u64;
                self.ui.loading.show("@publishing");
                self.submit_workshop(item, id, Some(&changelog), description)?;
            }
        }
        if let Some(audio) = &mut self.audio {
            audio.borrow_mut().play_ui("uiBack");
        }
        Ok(())
    }

    pub(super) fn view_workshop_listing(
        &mut self,
        item: WorkshopItem,
    ) -> Result<(), Box<dyn Error>> {
        let Some(id) = self.workshop_item_id(&item) else {
            return Ok(());
        };
        let id = id.parse::<i64>().unwrap_or(-1) as u64;
        self.ui.loading.show("@loading");
        let query = self.workshop.api.as_ref().unwrap().query(id);
        self.workshop.details.insert(query, item);
        Ok(())
    }

    fn submit_workshop(
        &mut self,
        item: WorkshopItem,
        id: u64,
        changelog: Option<&str>,
        update_description: bool,
    ) -> Result<(), Box<dyn Error>> {
        let sid = (id as i64).to_string();
        let data = match &item {
            WorkshopItem::Map(map) => self.workshop_map_data(map, &sid),
            WorkshopItem::Schematic(schematic) => self.workshop_schematic_data(schematic, &sid),
            WorkshopItem::Mod(name) => self.workshop_mod_data(name, &sid),
        }?;
        let handle =
            self.workshop
                .api
                .as_ref()
                .unwrap()
                .submit(id, &data, changelog, update_description)?;
        if matches!(&item, WorkshopItem::Map(_)) {
            self.workshop_achievement(Achievement::PublishMap);
        }
        self.workshop.progress = Some(handle);
        self.workshop.updating.insert(id, item);
        Ok(())
    }

    fn workshop_error(&mut self, key: &str, result: i32) {
        let message = self.ui.bundle.format(key, &[api::result_name(result)]);
        self.ui.show_error_message(message);
    }

    pub(super) fn update_workshop(&mut self) {
        let callbacks = std::mem::take(&mut *self.workshop.callbacks.borrow_mut());
        for callback in callbacks {
            if let Err(error) = self.workshop_callback(callback) {
                self.ui.loading.hide();
                native_log::error!("Workshop: {error}");
            }
        }
        if let Some(handle) = self.workshop.progress {
            let status = self.workshop.api.as_ref().unwrap().progress(handle);
            let labels = [
                "@done",
                "@preparingconfig",
                "@preparingcontent",
                "@uploadingcontent",
                "@uploadingpreviewfile",
                "@committingchanges",
            ];
            self.ui.loading.set_text_color(labels[status], Pal::ACCENT);
            self.ui.loading.set_progress(if status == 0 {
                1.0
            } else {
                status as f32 / labels.len() as f32
            });
        }
    }

    fn workshop_callback(&mut self, callback: Callback) -> Result<(), Box<dyn Error>> {
        match callback {
            Callback::Query {
                handle,
                result,
                count,
            } => {
                let Some(item) = self.workshop.details.remove(&handle) else {
                    return Ok(());
                };
                self.ui.loading.hide();
                let api = self.workshop.api.as_ref().unwrap();
                let details = (count > 0).then(|| api.details(handle));
                api.release(handle);
                if count == 0 {
                    self.workshop_error("workshop.error", api::FILE_NOT_FOUND);
                } else if result != api::OK {
                    self.workshop_error("workshop.error", result);
                } else {
                    let (id, owner, result) = details.unwrap();
                    match result {
                        api::OK if self.steam.user_id() == Some(owner) => {
                            self.workshop.dialog = Some((item, WorkshopDialog::new(Some(id))));
                        }
                        api::OK => self.workshop.view_listing_id(&(id as i64).to_string())?,
                        api::FILE_NOT_FOUND => {
                            self.workshop_set_id(item, None)?;
                            self.ui.show_error_message("@missing");
                        }
                        _ => self.workshop_error("workshop.error", result),
                    }
                }
            }
            Callback::Create { id, result } => {
                if let Some(item) = self.workshop.creating.pop_front() {
                    if result == api::OK {
                        self.submit_workshop(item, id, None, true)?;
                    } else {
                        self.workshop_error("publish.error", result);
                    }
                }
            }
            Callback::Submit {
                id,
                result,
                agreement,
            } => {
                self.workshop.progress = None;
                self.ui.loading.hide();
                let item = self.workshop.updating.remove(&id);
                if result == api::OK {
                    let sid = (id as i64).to_string();
                    self.workshop.view_listing_id(&sid)?;
                    if agreement {
                        self.workshop.api.as_ref().unwrap().overlay(AGREEMENT)?;
                    }
                    if let Some(item) = item {
                        self.workshop_set_id(item, Some(&sid))?;
                    }
                } else {
                    self.workshop_error("publish.error", result);
                }
            }
            Callback::Install { id, action } => {
                let folder = self.workshop.api.as_ref().unwrap().install_folder(id);
                native_log::info!("Item {action}: {folder:?}");
                if matches!(action, "subscribed" | "downloaded") {
                    self.workshop_achievement(Achievement::DownloadMapWorkshop);
                }
            }
        }
        Ok(())
    }
}
