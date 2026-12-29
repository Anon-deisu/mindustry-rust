// Source: core/src/mindustry/ui/dialogs/SettingsMenuDialog.java
// Source: Arc/arc-core/src/arc/Settings.java
use super::{
    GameHost, HostError, HostRuntime, HostValue, ScriptUiRequest, SettingValue, call_global,
    callback_arg, into_js, number_arg, string_arg, with_runtime,
};
use crate::{
    modding::scripts::Scripts,
    ui::dialogs::settings_menu_dialog::{
        Setting, SettingKind, SettingsMenuDialog, SettingsTable, ValueFormat, slider_value,
    },
};
use boa_engine::{JsResult, JsValue};
use std::{cell::RefCell, io, rc::Rc};

pub enum MenuRequest {
    Category {
        name: String,
        icon: Option<String>,
        rows: Vec<Setting>,
    },
    Add(i32, Setting),
    SliderLabel(i32, String, String),
    Show,
    Hide,
}

impl MenuRequest {
    pub fn apply(self, dialog: &mut SettingsMenuDialog) {
        fn table(dialog: &mut SettingsMenuDialog, id: i32) -> &mut SettingsTable {
            match id {
                -1 => &mut dialog.main,
                0 => &mut dialog.game,
                1 => &mut dialog.graphics,
                2 => &mut dialog.sound,
                3 => &mut dialog.dev,
                _ => &mut dialog.categories[id as usize - 4].table,
            }
        }
        match self {
            Self::Category { name, icon, rows } => {
                dialog.add_category(name, icon, move |table| table.settings.clone_from(&rows));
            }
            Self::Add(id, setting) => table(dialog, id).pref(setting),
            Self::SliderLabel(id, name, label) => {
                for row in &table(dialog, id).settings {
                    if row.name == name {
                        if let SettingKind::Slider { format: ValueFormat::Custom(text), .. } = &row.kind {
                            text.replace(label);
                            break;
                        }
                    }
                }
            }
            Self::Show => dialog.show(),
            Self::Hide => dialog.shown = false,
        }
    }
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

    fn setting_row(&self, row: &HostValue) -> Result<Setting, HostError> {
        let HostValue::Array(args) = row else {
            return Err(HostError::new("Expected settings table row"));
        };
        let name = string_arg(args, 1)?.to_owned();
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
        let mut setting = Setting { name, default, kind, changed: None };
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

    pub(super) fn settings_menu_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let request = match name {
            "__default" => {
                let setting = self.setting_row(&args[0])?;
                // Builders can read defaults and further change Core.settings synchronously.
                self.settings.defaults(&setting.name, setting.default.clone());
                return Ok(HostValue::Array(vec![
                    HostValue::String(setting.title(self.bundle).to_owned()),
                    setting.description(self.bundle)
                        .map_or(HostValue::Null, |text| HostValue::String(text.to_owned())),
                ]));
            }
            "__sliderValue" => {
                let key = string_arg(args, 0)?;
                let value = slider_value(
                    self.settings.get_int(key) as f32,
                    number_arg(args, 1)? as i32,
                    number_arg(args, 2)? as i32,
                    number_arg(args, 3)? as i32,
                );
                self.settings.put(key, SettingValue::Int(value));
                return Ok(HostValue::Number(value as f64));
            }
            "__sliderLabel" => MenuRequest::SliderLabel(
                number_arg(args, 0)? as i32,
                string_arg(args, 1)?.to_owned(),
                string_arg(args, 2)?.to_owned(),
            ),
            "__addCategory" => {
                let Some(HostValue::Array(rows)) = args.get(2) else {
                    return Err(HostError::new("Expected a category settings table"));
                };
                MenuRequest::Category {
                    name: string_arg(args, 0)?.to_owned(),
                    icon: match args.get(1) {
                        Some(HostValue::Null) => None,
                        _ => Some(string_arg(args, 1)?.to_owned()),
                    },
                    rows: rows.iter().map(|row| self.setting_row(row)).collect::<Result<_, _>>()?,
                }
            }
            "__addPref" => MenuRequest::Add(number_arg(args, 0)? as i32, self.setting_row(&args[1])?),
            "show" => MenuRequest::Show,
            "hide" => MenuRequest::Hide,
            _ => return Err(HostError::new(format!("Unknown SettingsMenuDialog method '{name}'"))),
        };
        self.event_hub.request_ui(ScriptUiRequest::Settings(request));
        Ok(HostValue::Undefined)
    }
}

impl Scripts {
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
