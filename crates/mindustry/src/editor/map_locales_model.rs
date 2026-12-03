// Source: core/src/mindustry/editor/MapLocalesDialog.java
//! Editing state and clipboard format of the original map-locales dialog.
//! The owning dialog performs Apply/confirmed-close commits at their source points.
use crate::type_::MapLocales;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PropertyStatus {
    Correct,
    Missing,
    Same,
}

pub struct MapLocalesModel {
    pub locales: MapLocales,
    pub last_saved: MapLocales,
    pub saved: bool,
    pub selected_locale: String,
    pub apply_to_all: bool,
    pub collapsed: bool,
    pub search: String,
    pub search_by_value: bool,
    pub show_correct: bool,
    pub show_missing: bool,
    pub show_same: bool,
}

impl MapLocalesModel {
    pub fn read_json(text: &str) -> Result<MapLocales, String> {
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

    pub fn new(selected_locale: String) -> Self {
        Self {
            locales: MapLocales::default(),
            last_saved: MapLocales::default(),
            saved: true,
            selected_locale,
            apply_to_all: true,
            collapsed: false,
            search: String::new(),
            search_by_value: false,
            show_correct: true,
            show_missing: true,
            show_same: true,
        }
    }

    pub fn show(&mut self, locales: MapLocales) {
        self.locales = locales;
        // The source snapshot precedes shown/setup's insertion of the selected locale.
        self.last_saved = self.locales.copy();
        self.saved = true;
        self.build_tables();
    }

    pub fn build_tables(&mut self) {
        self.locales
            .entry(self.selected_locale.clone())
            .or_default();
    }

    pub fn select_locale(&mut self, locale: &str) {
        if self.selected_locale == locale {
            return;
        }
        self.selected_locale = locale.to_owned();
        self.build_tables();
    }

    pub fn add_locale(&mut self, locale: &str) -> bool {
        if self.selected_locale == locale {
            return false;
        }
        self.locales.insert(locale.to_owned(), HashMap::new());
        self.selected_locale = locale.to_owned();
        self.saved = false;
        self.build_tables();
        true
    }

    /// Called by the confirmed locale deletion, not when its dialog opens.
    pub fn delete_locale(&mut self, locale: &str, configured_locale: &str) {
        self.locales.remove(locale);
        self.selected_locale = if self.locales.is_empty() {
            configured_locale.to_owned()
        } else {
            self.locales.keys().next().unwrap().clone()
        };
        self.saved = false;
        self.build_tables();
    }

    pub fn add_property(&mut self, key: String, value: String) {
        if self.apply_to_all {
            for properties in self.locales.values_mut() {
                properties.insert(key.clone(), value.clone());
            }
        } else {
            self.locales
                .get_mut(&self.selected_locale)
                .unwrap()
                .insert(key, value);
        }
        self.saved = false;
    }

    /// False is the source duplicate-name rejection; the field still displays
    /// the typed name, while the card keeps its previous committed propKey.
    pub fn rename_property(
        &mut self,
        previous_key: &str,
        captured_value: &str,
        new_key: String,
    ) -> bool {
        if self.locales[&self.selected_locale].contains_key(&new_key) {
            return false;
        }
        if self.apply_to_all {
            for properties in self.locales.values_mut() {
                if !properties.contains_key(&new_key) {
                    if let Some(value) = properties.remove(previous_key) {
                        properties.insert(new_key.clone(), value);
                    }
                }
            }
        } else {
            let properties = self.locales.get_mut(&self.selected_locale).unwrap();
            properties.remove(previous_key);
            properties.insert(new_key, captured_value.to_owned());
        }
        self.saved = false;
        true
    }

    pub fn remove_property(&mut self, key: &str) {
        if self.apply_to_all {
            for properties in self.locales.values_mut() {
                properties.remove(key);
            }
        } else {
            self.locales
                .get_mut(&self.selected_locale)
                .unwrap()
                .remove(key);
        }
        self.saved = false;
    }

    /// Editing a value always updates its own locale, independent of applyToAll.
    pub fn set_value(&mut self, locale: &str, key: &str, value: String) {
        self.locales
            .get_mut(locale)
            .unwrap()
            .insert(key.to_owned(), value);
        self.saved = false;
    }

    pub fn add_to_other(&mut self, key: &str, value: &str) {
        for properties in self.locales.values_mut() {
            if !properties.contains_key(key) {
                properties.insert(key.to_owned(), value.to_owned());
            }
        }
        self.saved = false;
    }

    pub fn append_icon(&mut self, key: &str, captured_value: &str, icon: &str) {
        self.locales
            .get_mut(&self.selected_locale)
            .unwrap()
            .insert(key.to_owned(), format!("{captured_value}{icon}"));
        self.saved = false;
    }

    pub fn can_rollback_property(&self, key: &str) -> bool {
        self.last_saved
            .get(&self.selected_locale)
            .is_some_and(|properties| {
                properties.get(key).is_some_and(|value| {
                    self.locales[&self.selected_locale].get(key) != Some(value)
                })
            })
    }

    /// The source's rollback-property action does not assign its saved flag.
    pub fn rollback_property(&mut self, key: &str) {
        let value = self.last_saved[&self.selected_locale][key].clone();
        self.locales
            .get_mut(&self.selected_locale)
            .unwrap()
            .insert(key.to_owned(), value);
        self.build_tables();
    }

    pub fn rollback_all(&mut self) {
        self.locales = self.last_saved.copy();
        self.saved = true;
        self.build_tables();
    }

    /// Invoke after the actual tags/state Apply commit. Confirmed close does
    /// not execute this: only Apply refreshes lastSaved and saved in Java.
    pub fn mark_applied(&mut self) {
        self.last_saved = self.locales.copy();
        self.saved = true;
    }

    /// buildPropView's missing-property Add uses this literal and deliberately
    /// leaves saved unchanged until an actual text edit occurs.
    pub fn add_missing_view_property(&mut self, locale: &str, key: &str) {
        self.locales
            .get_mut(locale)
            .unwrap()
            .insert(key.to_owned(), "moai".to_owned());
    }

    pub fn property_status(
        &self,
        key: &str,
        value: Option<&str>,
        locale: &str,
        for_view: bool,
    ) -> PropertyStatus {
        if for_view && value.is_none() {
            return PropertyStatus::Missing;
        }
        for (name, properties) in self.locales.iter() {
            if (!for_view && name == &self.selected_locale) || (for_view && name == locale) {
                continue;
            }
            match properties.get(key) {
                None if !for_view => return PropertyStatus::Missing,
                Some(other) if Some(other.as_str()) == value => return PropertyStatus::Same,
                _ => {}
            }
        }
        PropertyStatus::Correct
    }

    pub fn shows_status(&self, status: PropertyStatus) -> bool {
        match status {
            PropertyStatus::Correct => self.show_correct,
            PropertyStatus::Missing => self.show_missing,
            PropertyStatus::Same => self.show_same,
        }
    }

    pub fn visible_keys(&self) -> Vec<String> {
        let properties = &self.locales[&self.selected_locale];
        let search = self.search.to_lowercase();
        let mut keys: Vec<_> = properties
            .keys()
            .filter(|key| {
                let comparison = if self.search_by_value {
                    &properties[*key]
                } else {
                    key
                };
                (search.is_empty() || comparison.to_lowercase().contains(&search))
                    && self.shows_status(self.property_status(
                        key,
                        Some(&properties[*key]),
                        &self.selected_locale,
                        false,
                    ))
            })
            .cloned()
            .collect();
        // Java String.compareTo is lexicographic over UTF-16, not scalar values.
        keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
        keys
    }

    /// Caller supplies Vars.locales order and locale display names from the
    /// actual UI locale. Missing-value rows deliberately bypass text filtering.
    pub fn visible_property_locales(
        &self,
        key: &str,
        ordered_locale_display_names: &[(String, String)],
    ) -> Vec<String> {
        let search = self.search.to_lowercase();
        ordered_locale_display_names
            .iter()
            .filter_map(|(locale, display)| {
                let properties = self.locales.get(locale)?;
                let value = properties.get(key);
                let status = self.property_status(key, value.map(String::as_str), locale, true);
                if !self.shows_status(status) {
                    return None;
                }
                if status != PropertyStatus::Missing {
                    let comparison = if self.search_by_value {
                        value.unwrap()
                    } else {
                        display
                    };
                    if !search.is_empty() && !comparison.to_lowercase().contains(&search) {
                        return None;
                    }
                }
                Some(locale.clone())
            })
            .collect()
    }

    pub fn write_locale(&self, locale: &str) -> String {
        let Some(properties) = self.locales.get(locale) else {
            return String::new();
        };
        let mut text = String::new();
        for (key, value) in properties {
            text.push_str(key);
            text.push_str(" = ");
            text.push_str(&value.replace("\\n", "\\\\n").replace('\n', "\\n"));
            text.push('\n');
        }
        text
    }

    pub fn write_bundles(&self) -> String {
        let mut text = String::new();
        for locale in self.locales.keys() {
            text.push_str(locale);
            text.push_str(":\n");
            text.push_str(&self.write_locale(locale));
        }
        text
    }

    pub fn read_locale(text: &str) -> HashMap<String, String> {
        let mut properties = HashMap::new();
        for line in clipboard_lines(text) {
            if let Some((key, value)) = line.split_once(" = ") {
                properties.insert(key.to_owned(), decode_value(value));
            }
        }
        properties
    }

    pub fn read_bundles(text: &str) -> MapLocales {
        let mut locales = MapLocales::default();
        let mut current_locale = "";
        for line in clipboard_lines(text) {
            if line.ends_with(':') && !line.contains('=') {
                current_locale = &line[..line.len() - 1];
                locales.insert(current_locale.to_owned(), HashMap::new());
            } else if let Some((key, value)) = line.split_once(" = ") {
                if !current_locale.is_empty() {
                    locales
                        .get_mut(current_locale)
                        .unwrap()
                        .insert(key.to_owned(), decode_value(value));
                }
            }
        }
        locales
    }

    pub fn import_locale(&mut self, locale: &str, text: &str) {
        self.locales
            .insert(locale.to_owned(), Self::read_locale(text));
        self.build_tables();
        self.saved = false;
    }

    pub fn import_bundles(&mut self, text: &str) {
        self.locales = Self::read_bundles(text);
        self.build_tables();
        self.saved = false;
    }
}

fn decode_value(value: &str) -> String {
    value.replace("\\n", "\n").replace("\\\n", "\\n")
}

fn clipboard_lines(text: &str) -> impl Iterator<Item = &str> {
    // Splitting CRLF into an additional empty line is not equivalent when
    // parsing arbitrary properties; consume the optional LF as one separator.
    text.split_inclusive(['\r', '\n'])
        .scan(false, |after_cr, segment| {
            let bare = segment.trim_end_matches(['\r', '\n']);
            let skip = *after_cr && segment == "\n";
            *after_cr = segment.ends_with('\r');
            Some((!skip).then_some(bare))
        })
        .flatten()
}
