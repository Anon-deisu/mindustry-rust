// Source: Arc/arc-core/src/arc/graphics/Color.java
// Original author: mzechner.
// Source: core/src/mindustry/io/JsonIO.java (Color serializer)
use crate::arc::math::{Mathf, Rand};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Clone, Copy, Debug, Default)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

const fn clamped(value: f32) -> f32 {
    if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

impl Color {
    pub const WHITE: Self = Self::new(1.0, 1.0, 1.0, 1.0);
    pub const LIGHT_GRAY: Self = Self::rgba8888(0xbfbfbfff);
    pub const GRAY: Self = Self::rgba8888(0x7f7f7fff);
    pub const DARK_GRAY: Self = Self::rgba8888(0x3f3f3fff);
    pub const BLACK: Self = Self::new(0.0, 0.0, 0.0, 1.0);
    pub const CLEAR: Self = Self::new(0.0, 0.0, 0.0, 0.0);
    pub const BLUE: Self = Self::new(0.0, 0.0, 1.0, 1.0);
    pub const NAVY: Self = Self::new(0.0, 0.0, 0.5, 1.0);
    pub const ROYAL: Self = Self::rgba8888(0x4169e1ff);
    pub const SLATE: Self = Self::rgba8888(0x708090ff);
    pub const SKY: Self = Self::rgba8888(0x87ceebff);
    pub const CYAN: Self = Self::new(0.0, 1.0, 1.0, 1.0);
    pub const TEAL: Self = Self::new(0.0, 0.5, 0.5, 1.0);
    pub const GREEN: Self = Self::rgba8888(0x00ff00ff);
    pub const ACID: Self = Self::rgba8888(0x7fff00ff);
    pub const LIME: Self = Self::rgba8888(0x32cd32ff);
    pub const FOREST: Self = Self::rgba8888(0x228b22ff);
    pub const OLIVE: Self = Self::rgba8888(0x6b8e23ff);
    pub const YELLOW: Self = Self::rgba8888(0xffff00ff);
    pub const GOLD: Self = Self::rgba8888(0xffd700ff);
    pub const GOLDENROD: Self = Self::rgba8888(0xdaa520ff);
    pub const ORANGE: Self = Self::rgba8888(0xffa500ff);
    pub const BROWN: Self = Self::rgba8888(0x8b4513ff);
    pub const TAN: Self = Self::rgba8888(0xd2b48cff);
    pub const BRICK: Self = Self::rgba8888(0xb22222ff);
    pub const RED: Self = Self::rgba8888(0xff0000ff);
    pub const SCARLET: Self = Self::rgba8888(0xff341cff);
    pub const CRIMSON: Self = Self::rgba8888(0xdc143cff);
    pub const CORAL: Self = Self::rgba8888(0xff7f50ff);
    pub const SALMON: Self = Self::rgba8888(0xfa8072ff);
    pub const PINK: Self = Self::rgba8888(0xff69b4ff);
    pub const MAGENTA: Self = Self::new(1.0, 0.0, 1.0, 1.0);
    pub const PURPLE: Self = Self::rgba8888(0xa020f0ff);
    pub const VIOLET: Self = Self::rgba8888(0xee82eeff);
    pub const MAROON: Self = Self::rgba8888(0xb03060ff);

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self {
            r: clamped(r),
            g: clamped(g),
            b: clamped(b),
            a: clamped(a),
        }
    }
    pub const fn rgb(r: f32, g: f32, b: f32) -> Self {
        Self::new(r, g, b, 1.0)
    }
    pub const fn rgb_bytes(r: u8, g: u8, b: u8) -> Self {
        Self::rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }
    pub const fn grays(value: f32) -> Self {
        Self::rgb(value, value, value)
    }
    pub const fn rgba8888(value: u32) -> Self {
        Self {
            r: (value >> 24) as f32 / 255.0,
            g: ((value >> 16) & 255) as f32 / 255.0,
            b: ((value >> 8) & 255) as f32 / 255.0,
            a: (value & 255) as f32 / 255.0,
        }
    }
    pub fn from_hex(hex: &str) -> Result<Self, ColorParseError> {
        Self::value_of(hex)
    }
    pub fn value_of(hex: &str) -> Result<Self, ColorParseError> {
        let units: Vec<u16> = hex.encode_utf16().collect();
        let first = *units.first().ok_or(ColorParseError { length: 0 })?;
        let offset = usize::from(first == b'#' as u16);
        if units.len() < offset + 6 {
            return Err(ColorParseError {
                length: units.len(),
            });
        }
        let component = |start: usize| {
            let digit = |value| {
                // Character.digit returns -1 for a non-hex UTF-16 character;
                // Color.parseHex still includes it before Color.set clamps.
                crate::arc::util::strings::character_digit(value, 16).unwrap_or(-1)
            };
            (digit(units[start]) * 16 + digit(units[start + 1])) as f32 / 255.0
        };
        Ok(Self::new(
            component(offset),
            component(offset + 2),
            component(offset + 4),
            if units.len() - offset == 8 {
                component(offset + 6)
            } else {
                1.0
            },
        ))
    }
    pub fn rgba(self) -> u32 {
        ((self.r * 255.0) as i32 as u32) << 24
            | ((self.g * 255.0) as i32 as u32) << 16
            | ((self.b * 255.0) as i32 as u32) << 8
            | (self.a * 255.0) as i32 as u32
    }
    pub fn abgr(self) -> u32 {
        ((self.a * 255.0) as i32 as u32) << 24
            | ((self.b * 255.0) as i32 as u32) << 16
            | ((self.g * 255.0) as i32 as u32) << 8
            | (self.r * 255.0) as i32 as u32
    }
    pub fn argb8888(self) -> u32 {
        ((self.a * 255.0) as i32 as u32) << 24
            | ((self.r * 255.0) as i32 as u32) << 16
            | ((self.g * 255.0) as i32 as u32) << 8
            | (self.b * 255.0) as i32 as u32
    }
    pub fn rgb888(self) -> u32 {
        ((self.r * 255.0) as i32 as u32) << 16
            | ((self.g * 255.0) as i32 as u32) << 8
            | (self.b * 255.0) as i32 as u32
    }
    pub fn rgba4444(self) -> u32 {
        ((self.r * 15.0) as i32 as u32) << 12
            | ((self.g * 15.0) as i32 as u32) << 8
            | ((self.b * 15.0) as i32 as u32) << 4
            | (self.a * 15.0) as i32 as u32
    }
    pub fn rgb565(self) -> u32 {
        ((self.r * 31.0) as i32 as u32) << 11
            | ((self.g * 63.0) as i32 as u32) << 5
            | (self.b * 31.0) as i32 as u32
    }
    pub const fn pack_rgba(r: u32, g: u32, b: u32, a: u32) -> u32 {
        (r << 24) | (g << 16) | (b << 8) | a
    }
    pub fn alpha(alpha: f32) -> i32 {
        (alpha * 255.0) as i32
    }
    pub fn luminance_alpha(luminance: f32, alpha: f32) -> i32 {
        ((luminance * 255.0) as i32) << 8 | (alpha * 255.0) as i32
    }
    pub fn set_rgb565(&mut self, value: u32) -> &mut Self {
        self.r = ((value >> 11) & 31) as f32 / 31.0;
        self.g = ((value >> 5) & 63) as f32 / 63.0;
        self.b = (value & 31) as f32 / 31.0;
        self
    }
    pub fn set_rgba4444(&mut self, value: u32) -> &mut Self {
        self.r = ((value >> 12) & 15) as f32 / 15.0;
        self.g = ((value >> 8) & 15) as f32 / 15.0;
        self.b = ((value >> 4) & 15) as f32 / 15.0;
        self.a = (value & 15) as f32 / 15.0;
        self
    }
    pub fn set_rgb888(&mut self, value: u32) -> &mut Self {
        self.r = ((value >> 16) & 255) as f32 / 255.0;
        self.g = ((value >> 8) & 255) as f32 / 255.0;
        self.b = (value & 255) as f32 / 255.0;
        self
    }
    pub fn set_rgba8888(&mut self, value: u32) -> &mut Self {
        *self = Self::rgba8888(value);
        self
    }
    pub fn set_argb8888(&mut self, value: u32) -> &mut Self {
        self.set_rgb888(value);
        self.a = (value >> 24) as f32 / 255.0;
        self
    }
    pub fn set_abgr8888(&mut self, value: f32) -> &mut Self {
        let c = Self::float_to_int_color(value);
        self.r = (c & 255) as f32 / 255.0;
        self.g = ((c >> 8) & 255) as f32 / 255.0;
        self.b = ((c >> 16) & 255) as f32 / 255.0;
        self.a = (c >> 24) as f32 / 255.0;
        self
    }
    pub fn int_to_float_color(value: u32) -> f32 {
        f32::from_bits(value & 0xfeffffff)
    }
    pub fn float_to_int_color(value: f32) -> u32 {
        let bits = value.to_bits();
        bits | ((((bits >> 24) as f32 * (255.0 / 254.0)) as u32) << 24)
    }
    pub fn to_float_bits(self) -> f32 {
        Self::int_to_float_color(self.abgr())
    }
    pub fn to_double_bits(self) -> f64 {
        f64::from_bits(self.rgba() as u64)
    }
    pub fn from_double(value: f64) -> Self {
        Self::rgba8888(value.to_bits() as u32)
    }
    pub fn set(&mut self, other: Self) -> &mut Self {
        *self = other;
        self
    }
    pub fn set_rgba(&mut self, r: f32, g: f32, b: f32, a: f32) -> &mut Self {
        self.r = r;
        self.g = g;
        self.b = b;
        self.a = a;
        self.clamp()
    }
    pub fn set_rgb(&mut self, r: f32, g: f32, b: f32) -> &mut Self {
        self.r = r;
        self.g = g;
        self.b = b;
        self.clamp()
    }
    pub fn clamp(&mut self) -> &mut Self {
        self.r = clamped(self.r);
        self.g = clamped(self.g);
        self.b = clamped(self.b);
        self.a = clamped(self.a);
        self
    }
    pub fn mul(&mut self, value: f32) -> &mut Self {
        self.r *= value;
        self.g *= value;
        self.b *= value;
        self.clamp()
    }
    pub fn mul_rgba(&mut self, value: f32) -> &mut Self {
        self.r *= value;
        self.g *= value;
        self.b *= value;
        self.a *= value;
        self.clamp()
    }
    pub fn mul_color(&mut self, other: Self) -> &mut Self {
        self.r *= other.r;
        self.g *= other.g;
        self.b *= other.b;
        self.a *= other.a;
        self.clamp()
    }
    pub fn add(&mut self, other: Self) -> &mut Self {
        self.r += other.r;
        self.g += other.g;
        self.b += other.b;
        self.clamp()
    }
    pub fn sub(&mut self, other: Self) -> &mut Self {
        self.r -= other.r;
        self.g -= other.g;
        self.b -= other.b;
        self.clamp()
    }
    pub fn add_rgba(&mut self, r: f32, g: f32, b: f32, a: f32) -> &mut Self {
        self.r += r;
        self.g += g;
        self.b += b;
        self.a += a;
        self.clamp()
    }
    pub fn sub_rgba(&mut self, r: f32, g: f32, b: f32, a: f32) -> &mut Self {
        self.r -= r;
        self.g -= g;
        self.b -= b;
        self.a -= a;
        self.clamp()
    }
    pub fn inv(&mut self) -> &mut Self {
        self.r = 1.0 - self.r;
        self.g = 1.0 - self.g;
        self.b = 1.0 - self.b;
        self
    }
    pub fn r(&mut self, r: f32) -> &mut Self {
        self.r = r;
        self
    }
    pub fn g(&mut self, g: f32) -> &mut Self {
        self.g = g;
        self
    }
    pub fn b(&mut self, b: f32) -> &mut Self {
        self.b = b;
        self
    }
    pub fn a(&mut self, a: f32) -> &mut Self {
        self.a = a;
        self
    }
    pub fn mul_a(&mut self, a: f32) -> &mut Self {
        self.a *= a;
        self
    }
    pub fn sum(self) -> f32 {
        self.r + self.g + self.b
    }
    pub fn lerp(&mut self, target: Self, t: f32) -> &mut Self {
        self.r += t * (target.r - self.r);
        self.g += t * (target.g - self.g);
        self.b += t * (target.b - self.b);
        self.a += t * (target.a - self.a);
        self.clamp()
    }
    pub fn lerp_colors(&mut self, colors: &[Self], s: f32) -> &mut Self {
        let index = s * (colors.len() - 1) as f32;
        let a = colors[Mathf::clamp_int(index as i32, 0, colors.len() as i32 - 1) as usize];
        let b = colors[Mathf::clamp_int((index + 1.0) as i32, 0, colors.len() as i32 - 1) as usize];
        let n = index - index as i32 as f32;
        let i = 1.0 - n;
        self.set_rgba(a.r * i + b.r * n, a.g * i + b.g * n, a.b * i + b.b * n, 1.0)
    }
    pub fn premultiply_alpha(&mut self) -> &mut Self {
        self.r *= self.a;
        self.g *= self.a;
        self.b *= self.a;
        self
    }
    pub fn dst(self, other: Self) -> f32 {
        let r = self.r - other.r;
        let g = self.g - other.g;
        let b = self.b - other.b;
        Mathf::sqrt(r * r + g * g + b * b)
    }
    pub fn to_hsv(self) -> [f32; 3] {
        let max = self.r.max(self.g).max(self.b);
        let min = self.r.min(self.g).min(self.b);
        let range = max - min;
        let h = if range == 0.0 {
            0.0
        } else if max == self.r {
            (60.0 * (self.g - self.b) / range + 360.0) % 360.0
        } else if max == self.g {
            60.0 * (self.b - self.r) / range + 120.0
        } else {
            60.0 * (self.r - self.g) / range + 240.0
        };
        [h, if max > 0.0 { 1.0 - min / max } else { 0.0 }, max]
    }
    pub fn hue(self) -> f32 {
        self.to_hsv()[0]
    }
    pub fn saturation(self) -> f32 {
        self.to_hsv()[1]
    }
    pub fn value(self) -> f32 {
        self.to_hsv()[2]
    }
    pub fn set_hue(&mut self, amount: f32) -> &mut Self {
        let hsv = self.to_hsv();
        self.set_hsv(amount, hsv[1], hsv[2])
    }
    pub fn set_saturation(&mut self, amount: f32) -> &mut Self {
        let hsv = self.to_hsv();
        self.set_hsv(hsv[0], amount, hsv[2])
    }
    pub fn set_value(&mut self, amount: f32) -> &mut Self {
        let hsv = self.to_hsv();
        self.set_hsv(hsv[0], hsv[1], amount)
    }
    pub fn shift_hue(&mut self, amount: f32) -> &mut Self {
        self.set_hue(self.hue() + amount)
    }
    pub fn shift_saturation(&mut self, amount: f32) -> &mut Self {
        self.set_saturation(self.saturation() + amount)
    }
    pub fn shift_value(&mut self, amount: f32) -> &mut Self {
        self.set_value(self.value() + amount)
    }
    pub fn from_hsv(h: f32, s: f32, v: f32, a: f32) -> Self {
        let mut result = Self { a, ..Self::CLEAR };
        result.set_hsv(h, s, v);
        result
    }
    pub fn set_hsv(&mut self, h: f32, s: f32, v: f32) -> &mut Self {
        let x = (h / 60.0 + 6.0) % 6.0;
        let i = x as i32;
        let f = x - i as f32;
        self.set_hsv_sector(i, f, s, v)
    }
    fn set_hsv_sector(&mut self, i: i32, f: f32, s: f32, v: f32) -> &mut Self {
        let p = v * (1.0 - s);
        let q = v * (1.0 - s * f);
        let t = v * (1.0 - s * (1.0 - f));
        let (r, g, b) = match i {
            0 => (v, t, p),
            1 => (q, v, p),
            2 => (p, v, t),
            3 => (p, q, v),
            4 => (t, p, v),
            _ => (v, p, q),
        };
        self.set_rgb(r, g, b)
    }
    /// The HSVtoRGB API uses percentages, unlike from_hsv/set_hsv.
    pub fn hsv_to_rgb(mut h: f32, s: f32, v: f32, alpha: f32) -> Self {
        if h == 360.0 {
            h = 359.0;
        }
        h = Mathf::clamp_range(h, 0.0, 360.0) / 60.0;
        let i = Mathf::floor(h);
        let mut result = Self::WHITE;
        result.set_hsv_sector(
            i,
            h - i as f32,
            Mathf::clamp_range(s, 0.0, 100.0) / 100.0,
            Mathf::clamp_range(v, 0.0, 100.0) / 100.0,
        );
        result.a = alpha;
        result
    }
    pub fn rgb_to_hsv(self) -> [i32; 3] {
        let min = self.r.min(self.g).min(self.b);
        let max = self.r.max(self.g).max(self.b);
        let delta = max - min;
        if max == 0.0 {
            return [0, 0, Mathf::round(max)];
        }
        let mut h = if delta == 0.0 {
            0.0
        } else if self.r == max {
            (self.g - self.b) / delta
        } else if self.g == max {
            2.0 + (self.b - self.r) / delta
        } else {
            4.0 + (self.r - self.g) / delta
        };
        h *= 60.0;
        if h < 0.0 {
            h += 360.0;
        }
        [
            Mathf::round(h),
            Mathf::round(delta / max * 100.0),
            Mathf::round(max * 100.0),
        ]
    }
    pub fn diff(self, other: Self) -> f32 {
        (self.hue() - other.hue()).abs() / 360.0
            + (self.value() - other.value()).abs()
            + (self.saturation() - other.saturation()).abs()
    }
    pub fn rand(&mut self, rand: &mut Rand) -> &mut Self {
        self.set_rgba(rand.next_float(), rand.next_float(), rand.next_float(), 1.0)
    }
    pub fn rand_hue(&mut self, rand: &mut Rand) -> &mut Self {
        self.set_hsv(rand.random_max(360.0), 1.0, 1.0);
        self.a = 1.0;
        self
    }
    pub fn cpy(&self) -> Self {
        *self
    }
    pub const fn ri(rgba: u32) -> u32 {
        rgba >> 24
    }
    pub const fn gi(rgba: u32) -> u32 {
        (rgba >> 16) & 255
    }
    pub const fn bi(rgba: u32) -> u32 {
        (rgba >> 8) & 255
    }
    pub const fn ai(rgba: u32) -> u32 {
        rgba & 255
    }
    fn clamp_byte(value: f32) -> u32 {
        (value as i32).clamp(0, 255) as u32
    }
    pub fn muli(a: u32, b: u32) -> u32 {
        Self::pack_rgba(
            Self::clamp_byte((Self::ri(a) * Self::ri(b)) as f32 / 255.0),
            Self::clamp_byte((Self::gi(a) * Self::gi(b)) as f32 / 255.0),
            Self::clamp_byte((Self::bi(a) * Self::bi(b)) as f32 / 255.0),
            Self::clamp_byte((Self::ai(a) * Self::ai(b)) as f32 / 255.0),
        )
    }
    pub fn muli_scalar(rgba: u32, value: f32) -> u32 {
        Self::pack_rgba(
            Self::clamp_byte(Self::ri(rgba) as f32 * value),
            Self::clamp_byte(Self::gi(rgba) as f32 * value),
            Self::clamp_byte(Self::bi(rgba) as f32 * value),
            Self::ai(rgba),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColorParseError {
    pub length: usize,
}
impl std::fmt::Display for ColorParseError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "Color.valueOf: UTF-16 index {} is outside length {}",
            self.length, self.length
        )
    }
}
impl std::error::Error for ColorParseError {}

impl PartialEq for Color {
    fn eq(&self, other: &Self) -> bool {
        self.abgr() == other.abgr()
    }
}
impl std::fmt::Display for Color {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "{:08x}", self.rgba())
    }
}
impl Serialize for Color {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}
impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Repr {
            Hex(String),
            Numeric(f64),
            Components {
                #[serde(default)]
                r: f32,
                #[serde(default)]
                g: f32,
                #[serde(default)]
                b: f32,
                #[serde(default)]
                a: f32,
            },
        }
        match Repr::deserialize(deserializer)? {
            Repr::Hex(hex) => Self::from_hex(&hex).map_err(serde::de::Error::custom),
            // JsonIO only calls Color.valueOf for strings. A numeric JsonValue
            // (such as the unquoted 00000000 in navalFortress) has no fields
            // for Json.readFields to copy into the zero-initialized Color.
            Repr::Numeric(_number) => Ok(Self::CLEAR),
            Repr::Components { r, g, b, a } => Ok(Self { r, g, b, a }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Color;
    use crate::{content::ContentRegistry, game::Rules, io::json_io};

    #[test]
    fn map_rule_colors_distinguish_numeric_values_from_hex_strings() {
        let rules: Rules = json_io::read(
            r#"{ambientLight:00000000,dynamicColor:12345678,staticColor:"12345678",cloudColor:{a:0.5}}"#,
            &ContentRegistry::new(),
        )
        .unwrap();
        assert_eq!(rules.ambient_light, Color::CLEAR);
        assert_eq!(rules.dynamic_color, Color::CLEAR);
        assert_eq!(rules.static_color, Color::rgba8888(0x12345678));
        assert_eq!(rules.cloud_color, Color::new(0.0, 0.0, 0.0, 0.5));
    }
}
