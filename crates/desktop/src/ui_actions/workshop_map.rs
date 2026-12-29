// Source: core/src/mindustry/editor/MapEditorDialog.java (publish)
// Source: core/src/mindustry/maps/Map.java (Publishable)
use crate::{
    Application, native_log,
    steam_workshop::{WorkshopData, WorkshopItem},
};
use mindustry::{
    game::{Gamemode, event_type::MapPublishEvent},
    maps::Map,
};
use std::{error::Error, path::absolute};

impl Application {
    pub(super) fn publish_editor_map(&mut self) -> Result<(), Box<dyn Error>> {
        let tags = &self.ui.editor.editor.tags;
        if let Some(id) = tags.get("steamid") {
            let name = tags
                .get("name")
                .map_or("", String::as_str)
                .trim_matches(|c| c <= '\u{20}');
            if self
                .ui
                .custom
                .list
                .maps
                .iter()
                .find(|map| map.name() == name)
                .is_some_and(|map| !map.custom)
            {
                return self.workshop.view_listing_id(id);
            }
        }
        let Some(map) = self.save_editor_map()? else {
            return Ok(());
        };
        if self.ui.editor.editor.tags.contains_key("steamid") {
            return self.view_workshop_listing(WorkshopItem::Map(map));
        }
        if map
            .tags
            .get("description")
            .map_or(0, |text| text.encode_utf16().count())
            < 4
        {
            self.ui.show_error_message("@editor.nodescription");
        } else if !Gamemode::ALL
            .iter()
            .any(|mode| mode.valid(map.spawns, map.teams.len()))
        {
            self.ui.show_error_message("@map.nospawn");
        } else {
            self.publish_workshop(WorkshopItem::Map(map))?;
        }
        Ok(())
    }

    // Publishing retains the original Map even when a subsequent editor save
    // replaces the catalogue entry. Do not update a different map at that path.
    fn set_workshop_map_tag(&mut self, map: &mut Map, key: &str, value: Option<&str>) {
        let reference = map.reference();
        let registered = self
            .ui
            .custom
            .list
            .maps
            .iter_mut()
            .find(|entry| entry.reference() == reference);
        let tags = [&mut map.tags, &mut self.ui.editor.editor.tags];
        for tags in tags
            .into_iter()
            .chain(registered.map(|entry| &mut entry.tags))
        {
            if let Some(value) = value {
                tags.insert(key.to_owned(), value.to_owned());
            } else {
                tags.remove(key);
            }
        }
    }

    pub(crate) fn workshop_map_pre_publish(
        &mut self,
        map: &mut Map,
    ) -> Result<bool, Box<dyn Error>> {
        let name = self
            .logic
            .players
            .player(self.local_player_id)
            .name
            .clone()
            .unwrap();
        self.set_workshop_map_tag(map, "author", Some(&name));
        self.save_editor_map()?;
        Ok(true)
    }

    pub(crate) fn workshop_map_data(
        &mut self,
        map: &Map,
        id: &str,
    ) -> Result<WorkshopData, Box<dyn Error>> {
        let data = absolute(self.ui.settings.settings.get_data_directory())?;
        let unknown = self.ui.bundle.get("unknown").unwrap_or("unknown");
        let mut tags: Vec<_> = map.extra_tags().into_iter().map(str::to_owned).collect();
        tags.push(map.steam_tag().to_owned());
        Ok(WorkshopData {
            title: map.tag("name", unknown).to_owned(),
            description: Some(map.tag("description", unknown).to_owned()),
            tags,
            preview: map.create_steam_preview(&data.join("previews")),
            folder: map.create_steam_folder(id, &data.join("tmp"))?,
        })
    }

    pub(crate) fn workshop_map_set_id(
        &mut self,
        map: &mut Map,
        id: Option<&str>,
    ) -> Result<(), Box<dyn Error>> {
        self.set_workshop_map_tag(map, "steamid", id);
        if let Err(error) = self.save_editor_map() {
            native_log::error!("[Map] {error}");
        }
        if id.is_some() {
            self.fire_native_ui_event(&mut MapPublishEvent)?;
        }
        Ok(())
    }
}
