// Source: core/src/mindustry/type/Publishable.java
use std::path::PathBuf;

pub trait Publishable {
    fn steam_id(&self) -> Option<&str>;
    fn add_steam_id(&mut self, id: &str);
    fn remove_steam_id(&mut self);
    fn steam_title(&self) -> String;
    fn steam_description(&self) -> Option<String>;
    fn steam_tag(&self) -> String;
    fn create_steam_folder(&self, id: &str) -> PathBuf;
    fn create_steam_preview(&self, id: &str) -> PathBuf;
    fn extra_tags(&self) -> Vec<String> {
        Vec::new()
    }
    fn has_steam_id(&self, steam: bool) -> bool {
        self.steam_id().is_some() && steam
    }
    fn pre_publish(&mut self) -> bool {
        true
    }
}
