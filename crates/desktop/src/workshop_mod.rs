// Source: core/src/mindustry/mod/Mods.java (LoadedMod implements Publishable)
// Source: core/src/mindustry/type/Publishable.java
use super::{Application, steam_workshop::WorkshopData};
use mindustry::arc::settings::SettingValue;
use std::{error::Error, path};

impl Application {
    pub(super) fn workshop_mod_id(&self, name: &str) -> Option<String> {
        self.ui
            .settings
            .settings
            .get_string(&format!("{name}-steamid"))
            .map(str::to_owned)
    }

    pub(super) fn workshop_mod_set_id(
        &mut self,
        name: &str,
        id: Option<&str>,
    ) -> Result<(), Box<dyn Error>> {
        let key = format!("{name}-steamid");
        let settings = &mut self.ui.settings.settings;
        if let Some(id) = id {
            settings.put(key, SettingValue::String(id.into()));
        } else {
            settings.remove(&key);
        }
        let loaded = self.mods.mods.iter_mut().find(|m| m.name == name).unwrap();
        loaded.workshop_id = id.map(str::to_owned);
        self.ui.mods.sync(&self.mods, settings, &self.version);
        Ok(())
    }

    pub(super) fn workshop_mod_pre_publish(
        &mut self,
        name: &str,
    ) -> Result<bool, Box<dyn Error>> {
        let file = &self.mods.get_mod(name).unwrap().file;
        if !file.is_dir() {
            self.ui.show_error_message("@mod.folder.missing");
            return Ok(false);
        }
        if !file.join("preview.png").exists() {
            self.ui.show_error_message("@mod.preview.missing");
            return Ok(false);
        }
        Ok(true)
    }

    pub(super) fn workshop_mod_data(
        &mut self,
        name: &str,
        _id: &str,
    ) -> Result<WorkshopData, Box<dyn Error>> {
        let loaded = self.mods.get_mod(name).unwrap();
        let folder = path::absolute(&loaded.file)?;
        Ok(WorkshopData {
            title: loaded.meta.name.clone().unwrap(),
            description: loaded.meta.description.clone(),
            tags: vec!["mod".into()],
            preview: folder.join("preview.png"),
            folder,
        })
    }
}
