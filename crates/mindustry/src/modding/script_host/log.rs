// Source: Arc/arc-core/src/arc/util/Log.java
use super::{argument, member};
use crate::arc::util::log::{self, Level};
use boa_engine::{Context, JsNativeError, JsResult, JsString, JsValue};

fn level(value: &JsValue, context: &mut Context) -> JsResult<Level> {
    let ordinal = value.to_index(context)?;
    Level::ALL.get(ordinal as usize).copied().ok_or_else(|| {
        JsNativeError::range()
            .with_message(format!("Unknown LogLevel ordinal {ordinal}"))
            .into()
    })
}

/// Arc's static logging configuration is shared with game code, including
/// messages written before the content loader has created a GameHost.
pub(super) fn call(_: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    let method = member(argument(args, 0)?)?;
    match method.as_str() {
        "level" => {
            if let Some(value) = args.get(1) {
                log::set_level(level(value, context)?);
            }
            Ok(JsValue::from(log::level() as u32))
        }
        "useColors" => {
            if let Some(value) = args.get(1) {
                log::set_use_colors(value.to_boolean());
            }
            Ok(log::use_colors().into())
        }
        "colors" => {
            let text = member(argument(args, 1)?)?;
            let text = if argument(args, 2)?.to_boolean() {
                log::add_colors(&text)
            } else {
                log::remove_colors(&text)
            };
            Ok(JsString::from(text).into())
        }
        "write" | "default" => {
            let level = level(argument(args, 1)?, context)?;
            let text = member(argument(args, 2)?)?;
            if method == "default" {
                log::default_logger(level, &text);
            } else {
                log::write_formatted(level, &text);
            }
            Ok(JsValue::undefined())
        }
        _ => Err(JsNativeError::typ()
            .with_message(format!("Unknown Log method: {method}"))
            .into()),
    }
}
