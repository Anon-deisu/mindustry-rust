// Source: core/src/mindustry/type/MapLocales.java
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct MapLocales(pub HashMap<String, HashMap<String, String>>);
impl MapLocales {
    /// MapLocales.read requests String.class even for Arc's unquoted scalar values.
    pub fn read_json(text: &str) -> Result<Self, String> {
        let mut value = crate::io::json_reader::parse(&text.replace("io.anuke.", ""))
            .map_err(|error| error.to_string())?;
        if let Some(locales) = value.as_object_mut() {
            for bundle in locales.values_mut() {
                if let Some(properties) = bundle.as_object_mut() {
                    for property in properties.values_mut() {
                        if property.is_number() || property.is_boolean() {
                            *property = serde_json::Value::String(property.to_string());
                        }
                    }
                }
            }
        }
        serde_json::from_value(value).map_err(|error| error.to_string())
    }

    pub fn copy(&self) -> Self {
        self.clone()
    }
    pub fn contains_in_locale(&self, locale: &str, key: &str) -> bool {
        self.0
            .get(locale)
            .is_some_and(|properties| properties.contains_key(key))
    }
    pub fn contains_property(&self, locale: &str, key: &str) -> bool {
        self.contains_in_locale(locale, key) || self.contains_in_locale("en", key)
    }
    pub fn get_property(
        &self,
        locale: &str,
        key: &str,
        bundle: &HashMap<String, String>,
    ) -> String {
        if let Some(value) = self
            .0
            .get(locale)
            .and_then(|properties| properties.get(key))
        {
            return value.clone();
        }
        if let Some(value) = self.0.get("en").and_then(|properties| properties.get(key)) {
            return value.clone();
        }
        if let Some(value) = bundle.get(key) {
            return value.clone();
        }
        format!("???{key}???")
    }
    /// Formatted map messages deliberately do not consult the global bundle.
    pub fn get_formatted(&self, locale: &str, key: &str, args: &[impl ToString]) -> String {
        let value = self
            .0
            .get(locale)
            .and_then(|properties| properties.get(key))
            .or_else(|| self.0.get("en").and_then(|properties| properties.get(key)));
        let Some(value) = value else {
            return format!("???{key}???");
        };
        let mut result = value.clone();
        for argument in args {
            let Some(index) = result.find('@') else {
                break;
            };
            result.replace_range(index..index + 1, &argument.to_string());
        }
        result
    }
    pub fn current_locale<'a>(configured: &'a str, system_language: &'a str) -> &'a str {
        if configured == "default" {
            system_language
        } else {
            configured
        }
    }
}
impl std::ops::Deref for MapLocales {
    type Target = HashMap<String, HashMap<String, String>>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}
impl std::ops::DerefMut for MapLocales {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}
