// Source: core/src/mindustry/net/ServerGroup.java
#[derive(Clone, Debug, Default)]
pub struct ServerGroup {
    pub name: String,
    pub addresses: Vec<String>,
    pub prioritized: bool,
}

pub trait ServerGroupSettings {
    fn get_bool(&self, key: &str, default: bool) -> bool;
    fn put_bool(&mut self, key: &str, value: bool);
}
impl ServerGroup {
    pub fn new(name: String, addresses: Vec<String>, prioritized: bool) -> Self {
        Self {
            name,
            addresses,
            prioritized,
        }
    }
    pub fn key(&self) -> String {
        format!(
            "server-{}",
            if self.name.is_empty() {
                self.addresses.first().map_or("", String::as_str)
            } else {
                &self.name
            }
        )
    }
    pub fn hidden(&self, settings: &impl ServerGroupSettings) -> bool {
        settings.get_bool(&format!("{}-hidden", self.key()), false)
    }
    pub fn favorite(&self, settings: &impl ServerGroupSettings) -> bool {
        settings.get_bool(&format!("{}-favorite", self.key()), false)
    }
    pub fn set_hidden(&self, settings: &mut impl ServerGroupSettings, value: bool) {
        settings.put_bool(&format!("{}-hidden", self.key()), value);
    }
    pub fn set_favorite(&self, settings: &mut impl ServerGroupSettings, value: bool) {
        settings.put_bool(&format!("{}-favorite", self.key()), value);
    }
}
