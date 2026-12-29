// Source: Arc/arc-core/src/arc/util/Strings.java
use crate::arc::graphics::colors::Colors;

/// Arc Strings.formatByteCount, including String.format's half-up rounding.
pub fn format_byte_count(mut bytes: i64) -> String {
    if -1000 < bytes && bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut unit = 0;
    while bytes <= -999_950 || bytes >= 999_950 {
        bytes /= 1000;
        unit += 1;
    }
    let sign = if bytes < 0 { "-" } else { "" };
    let tenths = (bytes.unsigned_abs() + 50) / 100;
    let prefix = ['k', 'M', 'G', 'T', 'P', 'E'][unit];
    format!("{sign}{}.{} {prefix}B", tenths / 10, tenths % 10)
}

/// Arc Strings.capitalize changes only the first char and those after '_' or '-'.
pub fn capitalize(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut initial = true;
    for ch in text.chars() {
        if ch == '_' || ch == '-' {
            result.push(' ');
            initial = true;
        } else {
            // Character.toUpperCase(char) never expands a single UTF-16 unit.
            result.push(if initial && ch.len_utf16() == 1 {
                let mut upper = ch.to_uppercase();
                let first = upper.next().unwrap();
                if upper.next().is_none() { first } else { ch }
            } else {
                ch
            });
            initial = false;
        }
    }
    result
}

/// Arc Strings.checkNewerSemver's loose version comparison used by the mod
/// updater. Non-version text compares unequal unless both inputs are identical.
pub fn check_newer_semver(version: Option<&str>, target: Option<&str>) -> bool {
    let (Some(version), Some(target)) = (version, target) else {
        return false;
    };
    let version_numbers = sanitize_version(version);
    let target_numbers = sanitize_version(target);
    match (version_numbers, target_numbers) {
        (Some(version), Some(target)) => version > target,
        _ => version != target,
    }
}

pub fn sanitize_version(raw: &str) -> Option<[i32; 4]> {
    // Arc tests individual UTF-16 chars: BMP decimal digits count, surrogate pairs do not.
    let core =
        raw.trim_matches(|c: char| c.len_utf16() != 1 || character_digit(c as u16, 10).is_none());
    let mut numbers = [0; 4];
    for (index, part) in core.split('.').enumerate() {
        if part.is_empty() {
            return None;
        }
        *numbers.get_mut(index)? = part.encode_utf16().try_fold(0_i32, |value, unit| {
            value
                .checked_mul(10)?
                .checked_add(character_digit(unit, 10)?)
        })?;
    }
    Some(numbers)
}

/// Arc Strings.sanitizeFilename, including the original ASCII-insensitive
/// Windows reserved-name pattern rather than host filesystem rules.
pub fn sanitize_filename(value: &str) -> String {
    if value == "." {
        return "_".into();
    }
    if value == ".." {
        return "__".into();
    }
    let stem = value.split_once('.').map_or(value, |(stem, _)| stem);
    let device = ["CON", "AUX", "PRN", "NUL"]
        .iter()
        .any(|name| stem.eq_ignore_ascii_case(name))
        || (stem.len() == 4
            && (stem.as_bytes()[..3].eq_ignore_ascii_case(b"COM")
                || stem.as_bytes()[..3].eq_ignore_ascii_case(b"LPT"))
            && stem.as_bytes()[3].is_ascii_digit());
    // Pattern's `.*` does not consume Java line terminators without DOTALL.
    let reserved = device
        && !value
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}'));
    let mut result = String::new();
    if reserved {
        result.push('_');
    }
    result.extend(value.chars().map(|c| match c {
        '\0' | '/' | '"' | '<' | '>' | '|' | ':' | '*' | '?' | '\\' => '_',
        _ => c,
    }));
    result
}

/// Arc Strings.fixed/fixedBuilder, including its supported precision range and Java casts.
pub fn fixed(value: f32, decimal_places: i32) -> String {
    assert!(
        (0..=8).contains(&decimal_places),
        "Unsupported number of decimal places: {decimal_places}"
    );
    let negative = value < 0.0;
    let digits =
        ((value.abs() as f64 * 10.0_f64.powi(decimal_places) + 0.0001_f32 as f64) as f32) as i32;
    let digits = digits.to_string();
    let mut result = String::new();
    if negative {
        result.push('-');
    }
    if decimal_places == 0 {
        result.push_str(&digits);
        return result;
    }
    let decimal_position = digits.len() as i32 - decimal_places;
    if decimal_position > 0 {
        let split = decimal_position as usize;
        result.push_str(&digits[..split]);
        result.push('.');
        result.push_str(&digits[split..]);
    } else {
        result.push_str("0.");
        for _ in decimal_position..0 {
            result.push('0');
        }
        result.push_str(&digits);
    }
    result
}

/// Arc Strings.autoFixed; source truncation precedes fractional precision selection.
pub fn auto_fixed(mut value: f32, max: i32) -> String {
    use crate::arc::math::Mathf;
    let factor = Mathf::pow(10.0, max as f32);
    value = Mathf::floor(value * factor + 0.001) as f32 / factor;
    let precision = if (Mathf::floor(value) as f32 - value).abs() < 0.0001 {
        0
    } else if (Mathf::floor(value * 10.0) as f32 - value * 10.0).abs() < 0.0001 {
        1
    } else if (Mathf::floor(value * 100.0) as f32 - value * 100.0).abs() < 0.0001 {
        2
    } else if (Mathf::floor(value * 1000.0) as f32 - value * 1000.0).abs() < 0.0001 {
        3
    } else {
        4
    };
    fixed(value, max.min(precision))
}

/// Arc Strings.formatMillis, retaining Java's signed remainder and the
/// overflowing Math.abs(Long.MIN_VALUE) result.
pub fn format_millis(value: i64) -> String {
    let mut result = String::new();
    let sign = if value < 0 { "-" } else { "" };
    let mut value = value.wrapping_abs();
    append_time(&mut result, sign, 0, value / 3_600_000);
    value %= 3_600_000;
    append_time(&mut result, ":", 2, value / 60_000);
    value %= 60_000;
    append_time(&mut result, ":", 2, value / 1_000);
    result
}

fn append_time(target: &mut String, prefix: &str, digits: i32, value: i64) {
    target.push_str(prefix);
    if digits > 1 {
        let mut padding = digits - 1;
        let mut remaining = value;
        while remaining > 9 && padding > 0 {
            remaining /= 10;
            padding -= 1;
        }
        for _ in 0..padding {
            target.push('0');
        }
    }
    target.push_str(&value.to_string());
}

/// Removes recognized Arc color markup. Unknown named tags and malformed hex
/// tags remain text, and each '[' of an escaped opening is processed separately.
pub fn strip_colors(value: &str) -> String {
    strip_colors_with(value, |name| Colors::get(name).is_some())
}

pub fn strip_colors_with(value: &str, named_color_exists: impl Fn(&str) -> bool) -> String {
    let mut result = String::with_capacity(value.len());
    let mut index = 0;
    while index < value.len() {
        let character = value[index..].chars().next().unwrap();
        if character == '[' {
            if let Some(length) = parse_color_markup(value, index + 1, &named_color_exists) {
                index += length + 2;
                continue;
            }
        }
        result.push(character);
        index += character.len_utf8();
    }
    result
}

pub(crate) fn parse_color_markup(
    value: &str,
    start: usize,
    named_color_exists: &impl Fn(&str) -> bool,
) -> Option<usize> {
    let bytes = value.as_bytes();
    if start >= bytes.len() {
        return None;
    }
    match bytes[start] {
        b'#' => {
            for index in start + 1..bytes.len() {
                let character = bytes[index];
                if character == b']' {
                    return (index >= start + 2 && index <= start + 9).then_some(index - start);
                }
                if !character.is_ascii_hexdigit() {
                    return None;
                }
            }
            None
        }
        b'[' => None,
        b']' => Some(0),
        _ => {
            let relative_end = value[start..].find(']')?;
            named_color_exists(&value[start..start + relative_end]).then_some(relative_end)
        }
    }
}

pub fn strip_glyphs(value: &str) -> String {
    value
        .chars()
        .filter(|character| !('\u{e000}'..='\u{f8ff}').contains(character))
        .collect()
}

#[cfg(test)]
mod version_tests {
    use super::{check_newer_semver, sanitize_version};

    #[test]
    fn loose_versions_compare_numeric_components_and_suffixes() {
        assert!(check_newer_semver(Some("[v155.1.0]"), Some("154.9")));
        assert!(check_newer_semver(Some("v1.10"), Some("1.9.9")));
        assert!(!check_newer_semver(Some("1.2.0"), Some("1.2")));
        assert!(check_newer_semver(Some("development"), Some("release")));
        assert!(!check_newer_semver(None, Some("1.0")));
    }

    #[test]
    fn version_components_use_java_char_digits_and_integer_range() {
        assert_eq!(sanitize_version("v１２.٣.4 release"), Some([12, 3, 4, 0]));
        assert!(!check_newer_semver(Some("v１.٠"), Some("1.0.0")));
        assert_eq!(sanitize_version("𝟙.2"), Some([2, 0, 0, 0]));
        assert_eq!(sanitize_version("1..2"), None);
        assert_eq!(sanitize_version("1.2.3.4.5"), None);
        assert_eq!(sanitize_version("2147483648"), None);
    }
}

/// Arc Strings.parseInt; invalid syntax or Java integer overflow returns the supplied default.
pub fn parse_int(value: &str, default: i32) -> i32 {
    parse_int_radix(value, 10, default)
}
pub fn parse_int_radix(value: &str, radix: i32, default: i32) -> i32 {
    let units: Vec<u16> = value.encode_utf16().collect();
    if units.is_empty() {
        return default;
    }
    let (mut index, mut negative, mut limit) = (0, false, -i32::MAX);
    if units[0] < b'0' as u16 {
        if units[0] == b'-' as u16 {
            negative = true;
            limit = i32::MIN;
        } else if units[0] != b'+' as u16 {
            return default;
        }
        if units.len() == 1 {
            return default;
        }
        index += 1;
    }
    // parseInt defers division by radix until after Character.digit succeeds.
    // parseLong below intentionally performs that division before its loop.
    let limit_for_max_radix = -i32::MAX / 36;
    let mut limit_before_multiply = limit_for_max_radix;
    let mut result = 0i32;
    while index < units.len() {
        let Some(digit) = character_digit(units[index], radix) else {
            return default;
        };
        index += 1;
        if result < limit_before_multiply {
            if limit_before_multiply == limit_for_max_radix {
                limit_before_multiply = limit / radix;
                if result < limit_before_multiply {
                    return default;
                }
            } else {
                return default;
            }
        }
        result = result.wrapping_mul(radix);
        if result < limit + digit {
            return default;
        }
        result -= digit;
    }
    if negative { result } else { -result }
}
pub fn parse_long(value: &str, default: i64) -> i64 {
    parse_long_radix(value, 10, default)
}
pub fn parse_long_radix(value: &str, radix: i32, default: i64) -> i64 {
    parse_integer_units(
        &value.encode_utf16().collect::<Vec<_>>(),
        radix,
        i64::MIN,
        i64::MAX,
    )
    .unwrap_or(default)
}
fn parse_integer_units(units: &[u16], radix: i32, minimum: i64, maximum: i64) -> Option<i64> {
    if units.is_empty() {
        return None;
    }
    let (mut index, mut negative, mut limit) = (0, false, -maximum);
    if units[0] < b'0' as u16 {
        if units[0] == b'-' as u16 {
            negative = true;
            limit = minimum;
        } else if units[0] != b'+' as u16 {
            return None;
        }
        if units.len() == 1 {
            return None;
        }
        index += 1;
    }
    let multiply_minimum = limit.wrapping_div(radix as i64);
    let mut result = 0i64;
    while index < units.len() {
        let digit = character_digit(units[index], radix)? as i64;
        index += 1;
        if result < multiply_minimum {
            return None;
        }
        result *= radix as i64;
        if result < limit + digit {
            return None;
        }
        result -= digit;
    }
    Some(if negative { result } else { -result })
}
/// Java Character.digit(char, radix): UTF-16 surrogate units are not code points.
pub(crate) fn character_digit(unit: u16, radix: i32) -> Option<i32> {
    let code = unit as u32;
    let digit = match unit {
        0x0041..=0x005a => Some((unit - 0x0041) as i32 + 10),
        0x0061..=0x007a => Some((unit - 0x0061) as i32 + 10),
        0xff21..=0xff3a => Some((unit - 0xff21) as i32 + 10),
        0xff41..=0xff5a => Some((unit - 0xff41) as i32 + 10),
        _ => [
            0x0030, 0x0660, 0x06f0, 0x07c0, 0x0966, 0x09e6, 0x0a66, 0x0ae6, 0x0b66, 0x0be6, 0x0c66,
            0x0ce6, 0x0d66, 0x0de6, 0x0e50, 0x0ed0, 0x0f20, 0x1040, 0x1090, 0x17e0, 0x1810, 0x1946,
            0x19d0, 0x1a80, 0x1a90, 0x1b50, 0x1bb0, 0x1c40, 0x1c50, 0xa620, 0xa8d0, 0xa900, 0xa9d0,
            0xa9f0, 0xaa50, 0xabf0, 0xff10,
        ]
        .into_iter()
        .find(|&zero| code >= zero && code <= zero + 9)
        .map(|zero| (code - zero) as i32),
    };
    digit.filter(|&digit| (2..=36).contains(&radix) && digit < radix)
}

pub fn parse_float(value: &str, default: f32) -> f32 {
    parse_double(value, f64::from(default)) as f32
}
pub fn parse_double(value: &str, default: f64) -> f64 {
    let units: Vec<u16> = value.encode_utf16().collect();
    let length = units.len();
    if length == 0 {
        return default;
    }
    let (mut sign, mut start, mut end) = (1_i64, 0, length);
    if matches!(units[length - 1], 0x46 | 0x66 | 0x2e) {
        end -= 1;
    }
    if units[0] == b'+' as u16 {
        start = 1;
    }
    if units[0] == b'-' as u16 {
        start = 1;
        sign = -1;
    }
    if start >= end {
        return default;
    }
    let (mut dot, mut exponent_index, mut dots, mut exponents) = (None, None, 0, 0);
    for index in start..end {
        if units[index] == b'.' as u16 {
            dot = Some(index);
            dots += 1;
        }
        if units[index] == b'e' as u16 || units[index] == b'E' as u16 {
            exponent_index = Some(index);
            exponents += 1;
        }
    }
    if dots > 1 || exponents > 1 {
        return default;
    }
    if let (Some(dot), Some(exponent)) = (dot, exponent_index) {
        if dot > exponent {
            return default;
        }
    }
    let mantissa_end = exponent_index.unwrap_or(end);
    let parse = |start: usize, end: usize| {
        parse_integer_units(&units[start..end], 10, i64::MIN, i64::MAX).unwrap_or(i64::MIN)
    };
    let exponent = if let Some(index) = exponent_index {
        if index + 1 >= end {
            return default;
        }
        let value = parse(index + 1, end);
        if value == i64::MIN {
            return default;
        }
        value
    } else {
        0
    };
    if let Some(dot) = dot {
        let whole = if start == dot { 0 } else { parse(start, dot) };
        if whole == i64::MIN || whole < 0 {
            return default;
        }
        let digits = mantissa_end - (dot + 1);
        if digits == 0 {
            return whole as f64 * 10f64.powf(exponent as f64) * sign as f64;
        }
        let used = digits.min(18);
        let decimal = parse(dot + 1, dot + 1 + used);
        if decimal < 0 {
            return default;
        }
        for &unit in &units[dot + 1 + used..mantissa_end] {
            if unit < b'0' as u16 || unit > b'9' as u16 {
                return default;
            }
        }
        let power = 10f64.powf(used as f64);
        let integer_power = power as i64;
        let mantissa = if whole <= (i64::MAX - decimal) / integer_power {
            (whole * integer_power + decimal) as f64 / power
        } else {
            whole as f64 + decimal as f64 / power
        };
        return mantissa * 10f64.powf(exponent as f64) * sign as f64;
    }
    if let Some(index) = exponent_index {
        let whole = parse(start, index);
        if whole == i64::MIN {
            return default;
        }
        return whole as f64 * 10f64.powf(exponent as f64) * sign as f64;
    }
    let result = parse(start, end);
    if result == i64::MIN {
        default
    } else {
        // The integer branch multiplies two integers before widening to double.
        (result * sign) as f64
    }
}

/// Java String.equalsIgnoreCase checks UTF-16 length, then single-character
/// mappings. Full case expansions would change comparisons of map names.
pub fn equals_ignore_case(left: &str, right: &str) -> bool {
    let fold = |value: char| {
        let mut upper = value.to_uppercase();
        let first = upper.next().unwrap();
        let upper = if upper.next().is_none() { first } else { value };
        upper.to_lowercase().next().unwrap()
    };
    left.encode_utf16().count() == right.encode_utf16().count()
        && left.chars().map(fold).eq(right.chars().map(fold))
}

#[cfg(test)]
mod decimal_tests {
    use super::parse_double;

    #[test]
    fn only_floating_mantissas_and_exponents_retain_negative_zero() {
        for integer in ["-0", "-0.", "-0f"] {
            assert_eq!(parse_double(integer, f64::NAN).to_bits(), 0.0_f64.to_bits());
        }
        for decimal in ["-0.0", "-0e0", "-0.f"] {
            assert_eq!(
                parse_double(decimal, f64::NAN).to_bits(),
                (-0.0_f64).to_bits()
            );
        }
    }
}
