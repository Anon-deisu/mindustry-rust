// Source: Arc/arc-core/src/arc/util/I18NBundle.java
// Source: Rhino NativeJavaMethod.call (Object... conversion)
use super::{HostError, HostValue};
use crate::{
    arc::util::strings,
    ui::{Bundle, bundle::FormatArgument},
};
use std::borrow::Cow;

pub(super) fn call(
    bundle: &Bundle,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use HostValue::{Bool, Null, Number, String, Utf16};
    let invalid = || HostError::new(format!("No matching I18NBundle.{name} overload"));
    let (key, args) = match args {
        [String(key), args @ ..] => (key.as_str(), args),
        [Null, ..] => return Err(HostError::new("key cannot be null.")),
        _ => return Err(invalid()),
    };
    Ok(match (name, args) {
        ("get", []) => String(bundle.get_or_missing(key).into_owned()),
        ("get", [def @ (String(_) | Utf16(_) | Null)]) => match bundle.get(key) {
            Some(text) => String(text.to_owned()),
            None => def.clone(),
        },
        ("has", []) => Bool(bundle.get(key).is_some()),
        ("getOrNull", []) => bundle.get(key).map_or(Null, |text| String(text.to_owned())),
        ("getNotNull", []) => {
            let text = bundle
                .get(key)
                .ok_or_else(|| HostError::new(format!("No key with name \"{key}\" found!")))?;
            String(text.to_owned())
        }
        ("format" | "formatString", args) => {
            let pattern = if name == "format" {
                bundle.get_or_missing(key)
            } else {
                Cow::Borrowed(key)
            };
            // A single JS array is the Object[] itself. A lone null is a
            // null array, distinct from [null] which has one null element.
            let values = match args {
                [HostValue::Array(values)] => values.as_slice(),
                [Null] => &[],
                values => values,
            };
            let arguments = values
                .iter()
                .map(|value| {
                    Ok(match value {
                        String(text) => FormatArgument::Text(text),
                        Number(value) => FormatArgument::Number(*value),
                        Bool(value) => FormatArgument::Text(if *value { "true" } else { "false" }),
                        Null => FormatArgument::Null,
                        HostValue::Undefined => FormatArgument::Text("undefined"),
                        _ => return Err(invalid()),
                    })
                })
                .collect::<Result<Vec<_>, HostError>>()?;
            String(
                bundle
                    .format_arguments(&pattern, &arguments)
                    .map_err(HostError::new)?,
            )
        }
        ("formatFloat", [Number(value), Number(places)]) => {
            let places = places.trunc();
            if !(i32::MIN as f64..=i32::MAX as f64).contains(&places) {
                return Err(invalid());
            }
            let places = places as i32;
            if !(0..=8).contains(&places) {
                return Err(HostError::new(format!(
                    "Unsupported number of decimal places: {places}"
                )));
            }
            let fixed = strings::fixed(*value as f32, places);
            String(
                bundle
                    .format_string(&bundle.get_or_missing(key), &[&fixed])
                    .map_err(HostError::new)?,
            )
        }
        _ => return Err(invalid()),
    })
}
