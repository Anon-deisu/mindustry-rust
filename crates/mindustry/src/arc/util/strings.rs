// Source: Arc/arc-core/src/arc/util/Strings.java
use crate::arc::graphics::colors::Colors;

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

fn parse_color_markup(value: &str, start: usize, named_color_exists: &impl Fn(&str) -> bool) -> Option<usize> {
    let bytes = value.as_bytes();
    if start >= bytes.len() { return None; }
    match bytes[start] {
        b'#' => {
            for index in start + 1..bytes.len() {
                let character = bytes[index];
                if character == b']' {
                    return (index >= start + 2 && index <= start + 9).then_some(index - start);
                }
                if !character.is_ascii_hexdigit() { return None; }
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
    value.chars().filter(|character| !('\u{e000}'..='\u{f8ff}').contains(character)).collect()
}
