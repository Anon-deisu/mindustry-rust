// Source: core/src/mindustry/core/UI.java (formatIcons, formatTime, formatAmount, roundAmount)
use super::Bundle;

pub fn format_icons(text: &str, icons: &dyn super::fonts::ContentIconSource) -> String {
    if !text.contains(':') {
        return text.to_owned();
    }
    let mut output = String::new();
    let mut changed = false;
    let mut check_icon = false;
    // Java String.split discards trailing empty tokens.
    let mut tokens: Vec<_> = text.split(':').collect();
    while tokens.last() == Some(&"") {
        tokens.pop();
    }
    for token in tokens {
        if check_icon {
            if let Some(character) = super::fonts::icon_code(token) {
                output.push(character);
                changed = true;
                check_icon = false;
            } else if icons.has_unicode_str(token) {
                output.push_str(&icons.unicode_str(token));
                changed = true;
                check_icon = false;
            } else {
                output.push(':');
                output.push_str(token);
            }
        } else {
            output.push_str(token);
            check_icon = true;
        }
    }
    if changed { output } else { text.to_owned() }
}

pub fn format_time(ticks: f32) -> String {
    let seconds = (ticks / 60.0) as i32;
    if seconds < 60 {
        return format!("0:{}{seconds}", if seconds < 10 { "0" } else { "" });
    }
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    if minutes < 60 {
        return format!("{minutes}:{}{seconds}", if seconds < 10 { "0" } else { "" });
    }
    let hours = minutes / 60;
    let minutes = minutes % 60;
    format!(
        "{hours}:{}{minutes}:{}{seconds}",
        if minutes < 10 { "0" } else { "" },
        if seconds < 10 { "0" } else { "" }
    )
}

pub fn format_amount(number: i64, bundle: &Bundle) -> String {
    if number == i64::MAX {
        return "∞".into();
    }
    if number == i64::MIN {
        return "-∞".into();
    }
    let magnitude = number.abs();
    let sign = if number < 0 { "-" } else { "" };
    let (value, unit) = if magnitude >= 1_000_000_000 {
        (
            format!("{sign}{}", fixed_one(magnitude as f32 / 1_000_000_000.0)),
            "unit.billions",
        )
    } else if magnitude >= 1_000_000 {
        (
            format!("{sign}{}", fixed_one(magnitude as f32 / 1_000_000.0)),
            "unit.millions",
        )
    } else if magnitude >= 10_000 {
        ((number / 1000).to_string(), "unit.thousands")
    } else if magnitude >= 1000 {
        (
            format!("{sign}{}", fixed_one(magnitude as f32 / 1000.0)),
            "unit.thousands",
        )
    } else {
        return number.to_string();
    };
    format!(
        "{value}[gray]{}[]",
        bundle
            .get(unit)
            .expect("UI.init requires localized amount units")
    )
}

/// Arc Strings.fixed truncates after an epsilon; Rust's decimal formatter rounds instead.
fn fixed_one(value: f32) -> String {
    let integer = ((value as f64 * 10.0 + 0.0001_f32 as f64) as f32) as i32;
    format!("{}.{}", integer / 10, integer % 10)
}

pub fn round_amount(number: i32) -> i32 {
    let step = if number >= 1_000_000_000 {
        100_000_000
    } else if number >= 1_000_000 {
        100_000
    } else if number >= 10_000 {
        1000
    } else if number >= 100 {
        100
    } else if number >= 10 {
        10
    } else {
        return number;
    };
    number / step * step
}
