// Source: Arc/arc-core/src/arc/input/KeyBind.java
// Source: Arc/arc-core/src/arc/input/KeyCode.java
// Source: Arc/arc-core/src/arc/Input.java
// Source: core/src/mindustry/input/Binding.java
use super::{GameHost, HostError, HostEventHub, HostValue, number_arg, string_arg};
use crate::input::{Binding, BindingValue, InputState, Key, KeyBindings};

#[derive(Default)]
pub(super) struct ScriptInput {
    bindings: KeyBindings,
    state: InputState,
}

impl HostEventHub {
    pub fn set_key_bindings(&self, bindings: &KeyBindings) {
        self.input.borrow_mut().bindings = bindings.clone();
    }

    pub fn set_input_state(&self, input: &InputState) {
        self.input.borrow_mut().state.clone_from(input);
    }
}

fn java_name(value: impl std::fmt::Debug) -> HostValue {
    let mut name = format!("{value:?}");
    name[..1].make_ascii_lowercase();
    HostValue::String(name)
}

fn key_value(value: BindingValue) -> HostValue {
    let ordinal = |key: Key| HostValue::Number(key.ordinal() as f64);
    HostValue::Array(match value {
        BindingValue::Key(key) => vec![ordinal(key)],
        BindingValue::Axis(min, max) => vec![ordinal(min), ordinal(max)],
    })
}

fn key(ordinal: f64) -> Result<Key, HostError> {
    Key::by_ordinal(ordinal as i32).map_err(|error| HostError::new(error.to_string()))
}

fn axis(value: &HostValue) -> Result<BindingValue, HostError> {
    let HostValue::Array(keys) = value else {
        return Err(HostError::new("Expected KeyBind.Axis"));
    };
    match keys.as_slice() {
        [HostValue::Number(single)] => Ok(BindingValue::Key(key(*single)?)),
        [HostValue::Number(min), HostValue::Number(max)] => {
            Ok(BindingValue::Axis(key(*min)?, key(*max)?))
        }
        _ => Err(HostError::new("Expected a key or a min/max pair")),
    }
}

impl GameHost<'_> {
    pub(super) fn input_method(
        &mut self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Array, Bool, Null, Number, String, Undefined};
        let input = self.event_hub.input.borrow();
        let state = &input.state;
        let bindings = &input.bindings;
        if name == "__addBinding" {
            let [HostValue::String(name), category, Bool(is_axis), value] = args else {
                return Err(HostError::new("Expected KeyBind.add(name, defaultValue, category)"));
            };
            let category = match category {
                Null => None,
                _ => Some(string_arg(args, 1)?.to_owned()),
            };
            let id = bindings.add(name.clone(), category, axis(value)?, *is_axis, self.settings)
                .map_err(|error| HostError::new(error.to_string()))?;
            return Ok(Number(id as f64));
        }
        let all = bindings.all();
        let entry = |id: f64| {
            all.get(id as usize)
                .ok_or_else(|| HostError::new(format!("Unknown KeyBind: {id}")))
        };
        Ok(match name {
            "__keyCodes" => Array(Key::ALL.into_iter().map(|key| {
                let display = if self.headless { key.value() } else { key.display_name() };
                Array(vec![
                    java_name(key),
                    String(key.value().to_owned()),
                    java_name(key.key_type()),
                    Bool(key.is_axis()),
                    String(display.to_owned()),
                ])
            }).collect()),
            "__bindings" => Array(all.iter().enumerate().map(|(id, binding)| {
                Array(vec![
                    String(binding.name.clone()),
                    binding.category.clone().map_or(Null, String),
                    Bool(binding.axis),
                    key_value(binding.default_value),
                    Binding::ALL.get(id).map_or(Null, java_name),
                ])
            }).collect()),
            "__resetBindings" => {
                for binding in all.iter() {
                    binding.reset_to_default(self.settings);
                }
                Undefined
            }
            "__bindingValue" => key_value(entry(number_arg(args, 0)?)?.value()),
            "__setBinding" => {
                let [Number(id), value] = args else {
                    return Err(HostError::new("Expected KeyBind and Axis"));
                };
                entry(*id)?.set_value(axis(value)?);
                Undefined
            }
            "__saveBinding" => {
                entry(number_arg(args, 0)?)?.save(self.settings);
                Undefined
            }
            "__loadBinding" => {
                entry(number_arg(args, 0)?)?.load(self.settings)
                    .map_err(|error| HostError::new(error.to_string()))?;
                Undefined
            }
            "__resetBinding" => {
                entry(number_arg(args, 0)?)?.reset_to_default(self.settings);
                Undefined
            }
            "mouseX" => Number(state.pointer[0] as i32 as f64),
            "mouseY" => Number(state.pointer[1] as i32 as f64),
            "shift" => Bool(state.pressed(Key::ShiftLeft) || state.pressed(Key::ShiftRight)),
            "alt" => Bool(state.pressed(Key::AltLeft) || state.pressed(Key::AltRight)),
            "ctrl" => Bool(state.ctrl()),
            "keyDown" | "keyTap" | "keyRelease" | "axis" | "axisTap" => {
                let value = match args {
                    [Number(ordinal)] => BindingValue::Key(key(*ordinal)?),
                    [Number(id), Bool(true)] => entry(*id)?.value(),
                    _ => return Err(HostError::new("Expected KeyCode or KeyBind")),
                };
                match (name, value) {
                    ("axis", value) => Number(state.axis_value(value) as f64),
                    ("axisTap", value) => Number(state.axis_tap_value(value) as f64),
                    ("keyDown", BindingValue::Key(key)) => Bool(state.pressed(key)),
                    ("keyTap", BindingValue::Key(key)) => Bool(state.tapped(key)),
                    ("keyRelease", BindingValue::Key(key)) => Bool(state.released(key)),
                    _ => Bool(false),
                }
            }
            _ => return Err(HostError::new(format!("Unknown Input method '{name}'"))),
        })
    }
}
