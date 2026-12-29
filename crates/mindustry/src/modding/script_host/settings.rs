// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: Arc/arc-core/src/arc/Settings.java
// Source: annotations/src/main/java/mindustry/annotations/impl/AssetsProcess.java
use super::{
    GameHost, HostError, HostEventHub, HostRuntime, HostValue, ScriptUiRequest, SettingValue, call_global,
    callback_arg, into_js, number_arg, string_arg, with_runtime,
};
use crate::{
    modding::scripts::Scripts,
    ui::dialogs::settings_menu_dialog::{
        CategoryIcon, Setting, SettingKind, SettingsCategory, SettingsIconDraw, SettingsMenuDialog, SettingsTable,
        ValueFormat, slider_derived, slider_value,
    },
};
use boa_engine::{JsResult, JsValue};
use std::{cell::RefCell, io, rc::Rc};

/// The native Setting identities are stable even if a mod reorders, removes or
/// moves them to another table. Preference values always live in Core.settings.
pub(super) struct MenuMetadata {
    tables: [SettingsTable; 5],
    last_ui_scale: i32,
}

impl HostEventHub {
    pub(crate) fn set_icon_source(&self, assets: &std::path::Path) {
        self.icon_source.get_or_init(|| assets.join("icons/icons.properties"));
    }

    pub(super) fn texture_icon_codes(&self) -> Result<HostValue, HostError> {
        use HostValue::{Array, String as Text};
        let path = self.icon_source.get().ok_or_else(|| HostError::new("Script assets are not loaded"))?;
        let source = std::fs::read_to_string(path).map_err(|error| HostError::new(error.to_string()))?;
        let icons = crate::ui::fonts::ContentIcons::load_headless(&source).map_err(HostError::new)?;
        Ok(Array(icons.entries().values().map(|icon| {
            Array(vec![Text(icon.region_name.clone()), Text(icon.character.to_string())])
        }).collect()))
    }

    pub fn set_settings_menu(&self, menu: &SettingsMenuDialog) {
        self.settings_menu.get_or_init(|| MenuMetadata {
            tables: [
                menu.main.clone(),
                menu.game.clone(),
                menu.graphics.clone(),
                menu.sound.clone(),
                menu.dev.clone(),
            ],
            last_ui_scale: menu.last_ui_scale,
        });
    }
}

pub enum MenuRequest {
    Categories(Vec<SettingsCategory>),
    Rebuild(i32, Vec<Setting>),
    Show,
    Hide,
}

impl MenuRequest {
    pub fn apply(self, dialog: &mut SettingsMenuDialog, scripts: &mut Scripts) -> io::Result<()> {
        match self {
            Self::Categories(categories) => {
                // Each rebuild supplies a fresh Image callback. Only release
                // the old actors when their replacement reaches the UI thread.
                for category in &dialog.categories {
                    if let Some(CategoryIcon::Script(id)) = &category.icon {
                        call_global(scripts.context(), "__releaseHostCallback", &[JsValue::from(*id as f64)])
                            .map_err(|error| io::Error::other(error.to_string()))?;
                    }
                }
                dialog.set_script_categories(categories);
            }
            Self::Rebuild(id, rows) => dialog.rebuild_table(id, rows),
            Self::Show => dialog.show(),
            Self::Hide => dialog.shown = false,
        }
        Ok(())
    }
}

pub(super) fn icon_codes() -> HostValue {
    use HostValue::{Array, String as Text};
    Array(crate::ui::fonts::ICON_CODES.iter().map(|(name, code)| {
        Array(vec![Text((*name).to_owned()), Text(code.to_string())])
    }).collect())
}

impl GameHost<'_> {
    pub(super) fn settings_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, String as Text, Undefined};
        if name == "isModified" {
            return Ok(Bool(self.settings.modified()));
        }
        if name == "keys" {
            return Ok(HostValue::Array(self.settings.keys().cloned().map(Text).collect()));
        }
        if name == "keySize" {
            return Ok(Number(self.settings.key_size() as f64));
        }
        if name == "defaults" {
            for pair in args.chunks(2) {
                let key = string_arg(pair, 0)?;
                let value = pair.get(1).ok_or_else(|| HostError::new("Missing setting default"))?;
                self.settings.defaults(key, Self::setting_value(value.clone())?);
            }
            return Ok(Undefined);
        }
        let key = string_arg(args, 0)?;
        let value = args.get(1);
        Ok(match name {
            "get" if !self.settings.has(key) && value.is_some() => value.unwrap().clone(),
            "get" => self.settings.get(key).map_or(Null, Self::setting),
            "getDefault" => self.settings.get_default(key).map_or(Null, Self::setting),
            "has" => Bool(self.settings.has(key)),
            "getBoolOnce" => Bool(self.settings.get_bool_once(key)),
            "getBool" => Bool(match value {
                Some(Bool(default)) => self.settings.get_bool_or(key, *default),
                None => self.settings.get_bool(key),
                _ => return Err(HostError::new("getBool requires a boolean default")),
            }),
            "getInt" => Number(match value {
                Some(_) => self.settings.get_int_or(key, number_arg(args, 1)? as i32),
                None => self.settings.get_int(key),
            } as f64),
            "getLong" => Number(match value {
                Some(_) => self.settings.get_long_or(key, number_arg(args, 1)? as i64),
                None => self.settings.get_long(key),
            } as f64),
            "getBytes" => match value {
                Some(default) if !self.settings.has(key) => default.clone(),
                _ => self.settings.get(key).map_or(Null, Self::setting),
            },
            "getFloat" => Number(match value {
                Some(_) => self.settings.get_float_or(key, number_arg(args, 1)? as f32),
                None => self.settings.get_float(key),
            } as f64),
            "getString" => match value {
                Some(Text(default)) => Text(self.settings.get_string_or(key, default).into()),
                Some(Null) if !self.settings.has(key) => Null,
                None | Some(Null) => self.settings.get_string(key).map_or(Null, |s| Text(s.into())),
                _ => return Err(HostError::new("getString requires a string default")),
            },
            "put" | "putInt" | "putFloat" => {
                let value = match name {
                    "putInt" => SettingValue::Int(number_arg(args, 1)? as i32),
                    "putFloat" => SettingValue::Float(number_arg(args, 1)? as f32),
                    _ => Self::setting_value(
                        value.cloned().ok_or_else(|| HostError::new("Settings.put requires a value"))?,
                    )?,
                };
                self.settings.put(key, value);
                Undefined
            }
            "remove" => {
                self.settings.remove(key);
                Undefined
            }
            "toggle" => {
                self.settings.toggle(key);
                Undefined
            }
            _ => return Err(HostError::new(format!("Unknown Settings method '{name}'"))),
        })
    }

    fn menu_metadata(&self) -> Result<&MenuMetadata, HostError> {
        self.event_hub.settings_menu.get()
            .ok_or_else(|| HostError::new("No settings dialog is attached to this client"))
    }

    fn menu_table(&self, id: i32) -> Result<&SettingsTable, HostError> {
        self.menu_metadata()?.tables.get((id + 1) as usize)
            .ok_or_else(|| HostError::new(format!("Unknown built-in settings table {id}")))
    }

    fn native_setting(&self, source: &[HostValue]) -> Result<&Setting, HostError> {
        let table = self.menu_table(number_arg(source, 0)? as i32)?;
        let index = number_arg(source, 1)? as usize;
        table.settings.get(index).ok_or_else(|| HostError::new(format!("Unknown preference {index}")))
    }

    fn setting_row(&self, row: &HostValue) -> Result<Setting, HostError> {
        let HostValue::Array(args) = row else {
            return Err(HostError::new("Expected settings table row"));
        };
        let name = string_arg(args, 1)?.to_owned();
        let display = if args.len() > 8 {
            let description = match args.get(9) {
                Some(HostValue::Null) => None,
                _ => Some(string_arg(args, 9)?.to_owned()),
            };
            Some((string_arg(args, 8)?.to_owned(), description))
        } else {
            None
        };
        if let Some(HostValue::Array(source)) = args.get(10) {
            let mut setting = self.native_setting(source)?.clone();
            setting.name = name;
            setting.display = display;
            return Ok(setting);
        }
        let (default, kind, label) = match string_arg(args, 0)? {
            "check" => {
                let Some(HostValue::Bool(value)) = args.get(2) else {
                    return Err(HostError::new("checkPref requires a boolean default"));
                };
                (SettingValue::Bool(*value), SettingKind::Check, None)
            }
            method @ ("text" | "area") => (
                SettingValue::String(string_arg(args, 2)?.to_owned()),
                SettingKind::Text { multiline: method == "area" },
                None,
            ),
            "slider" => {
                let label = Rc::new(RefCell::new(string_arg(args, 7)?.to_owned()));
                let min = number_arg(args, 4)? as i32;
                let max = number_arg(args, 5)? as i32;
                let step = number_arg(args, 6)? as i32;
                if step <= 0 || min > max {
                    return Err(HostError::new("Invalid slider range or step"));
                }
                (
                    SettingValue::Int(number_arg(args, 2)? as i32),
                    SettingKind::Slider { min, max, step, format: ValueFormat::Custom(label.clone()) },
                    Some(label),
                )
            }
            method => return Err(HostError::new(format!("Unknown preference type '{method}'"))),
        };
        let mut setting = Setting { name, default, kind, changed: None, display };
        if !matches!(args.get(3), Some(HostValue::Null)) {
            let callback = callback_arg(args, 3)?;
            let queue = Rc::downgrade(&self.event_hub.ui_requests);
            setting.changed = Some(Rc::new(RefCell::new(move |value| {
                queue.upgrade().unwrap().borrow_mut().push(ScriptUiRequest::SettingChanged {
                    callback,
                    value,
                    label: label.clone(),
                });
            })));
        }
        Ok(setting)
    }

    fn settings_category(&self, entry: &HostValue) -> Result<SettingsCategory, HostError> {
        use HostValue::{Array, Callback, Null, Number, String as Text};
        let Array(fields) = entry else {
            return Err(HostError::new("Expected a SettingsCategory"));
        };
        let [Number(id), Text(name), drawable, Array(rows)] = fields.as_slice() else {
            return Err(HostError::new("Expected settings category table, name, icon and rows"));
        };
        let icon = match drawable {
            Null => None,
            Callback(id) => Some(CategoryIcon::Script(*id)),
            _ => return Err(HostError::new("Expected a category drawable")),
        };
        let rows: Vec<_> = rows.iter().map(|row| self.setting_row(row)).collect::<Result<_, _>>()?;
        Ok(SettingsCategory {
            name: name.clone(),
            icon,
            table: SettingsTable { settings: rows.clone() },
            builder: Rc::new(RefCell::new(move |table: &mut SettingsTable| table.settings.clone_from(&rows))),
            script_table: Some(*id as i32),
        })
    }

    pub(super) fn settings_menu_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let request = match name {
            "__builtins" => {
                use HostValue::{Array, Null, Number, String as Text};
                let id = number_arg(args, 0)? as i32;
                let table = self.menu_table(id)?;
                return Ok(Array(table.settings.iter().enumerate().map(|(index, setting)| {
                    let (kind, range) = match setting.kind {
                        SettingKind::Check => ("check", [Null, Null, Null]),
                        SettingKind::Text { multiline } => {
                            (if multiline { "area" } else { "text" }, [Null, Null, Null])
                        }
                        SettingKind::Slider { min, max, step, .. } => (
                            "slider", [Number(min as f64), Number(max as f64), Number(step as f64)],
                        ),
                    };
                    let [min, max, step] = range;
                    Array(vec![
                        Text(kind.to_owned()),
                        Text(setting.name.clone()),
                        Self::setting(&setting.default),
                        Null, min, max, step, Text(String::new()),
                        Text(setting.title(self.bundle).to_owned()),
                        setting.description(self.bundle).map_or(Null, |text| Text(text.to_owned())),
                        Array(vec![Number(id as f64), Number(index as f64)]),
                    ])
                }).collect()));
            }
            "__formatSlider" => {
                let Some(HostValue::Array(source)) = args.first() else {
                    return Err(HostError::new("Expected built-in slider"));
                };
                let setting = self.native_setting(source)?;
                let SettingKind::Slider { format, .. } = &setting.kind else {
                    return Err(HostError::new("Expected SliderSetting"));
                };
                let value = number_arg(args, 1)? as i32;
                let label = format.format(value, self.bundle);
                let derived = slider_derived(&setting.name, value, self.menu_metadata()?.last_ui_scale, true);
                if let Some((name, value)) = derived {
                    self.settings.put(name, value);
                }
                return Ok(HostValue::String(label));
            }
            "__title" => {
                let key = string_arg(args, 0)?;
                return Ok(HostValue::Array(vec![
                    HostValue::String(Setting::title_for(key, self.bundle).to_owned()),
                    Setting::description_for(key, self.bundle)
                        .map_or(HostValue::Null, |text| HostValue::String(text.to_owned())),
                ]));
            }
            "__sliderValue" => {
                let key = string_arg(args, 0)?;
                let min = number_arg(args, 1)? as i32;
                let max = number_arg(args, 2)? as i32;
                let step = number_arg(args, 3)? as i32;
                if step <= 0 || min > max {
                    return Err(HostError::new("Invalid slider range or step"));
                }
                let value = slider_value(self.settings.get_int(key) as f32, min, max, step);
                self.settings.put(key, SettingValue::Int(value));
                return Ok(HostValue::Number(value as f64));
            }
            "__categories" => {
                let Some(HostValue::Array(entries)) = args.first() else {
                    return Err(HostError::new("Expected a sequence of settings categories"));
                };
                MenuRequest::Categories(
                    entries.iter().map(|entry| self.settings_category(entry)).collect::<Result<_, _>>()?,
                )
            }
            "__rebuild" => {
                let Some(HostValue::Array(rows)) = args.get(1) else {
                    return Err(HostError::new("Expected settings table rows"));
                };
                MenuRequest::Rebuild(
                    number_arg(args, 0)? as i32,
                    rows.iter().map(|row| self.setting_row(row)).collect::<Result<_, _>>()?,
                )
            }
            "show" => MenuRequest::Show,
            "hide" => MenuRequest::Hide,
            _ => return Err(HostError::new(format!("Unknown SettingsMenuDialog method '{name}'"))),
        };
        self.event_hub.request_ui(ScriptUiRequest::Settings(request));
        Ok(HostValue::Undefined)
    }
}

impl Scripts {
    pub fn draw_setting_icon(
        &mut self,
        runtime: &mut dyn HostRuntime,
        icon: SettingsIconDraw,
    ) -> io::Result<()> {
        let context = self.context();
        let result = with_runtime(runtime, || -> JsResult<()> {
            let bounds = icon.bounds.rect().map(|v| HostValue::Number(v as f64));
            let bounds = into_js(HostValue::Array(bounds.into()), context)?;
            call_global(context, "__dispatchHostEvent", &[JsValue::from(icon.callback as f64), bounds])?;
            Ok(())
        });
        context.clear_kept_objects();
        result.map_err(|error| io::Error::other(error.to_string()))
    }

    pub fn dispatch_setting_callback(
        &mut self,
        runtime: &mut dyn HostRuntime,
        callback: u64,
        value: SettingValue,
        label: Option<Rc<RefCell<String>>>,
    ) -> io::Result<()> {
        let context = self.context();
        let result = with_runtime(runtime, || -> JsResult<()> {
            let value = into_js(GameHost::setting(&value), context)?;
            let result = call_global(
                context,
                "__dispatchHostEvent",
                &[JsValue::from(callback as f64), value],
            )?;
            if let Some(label) = label {
                label.replace(result.to_string(context)?.to_std_string_escaped());
            }
            Ok(())
        });
        context.clear_kept_objects();
        result.map_err(|error| io::Error::other(error.to_string()))
    }
}
