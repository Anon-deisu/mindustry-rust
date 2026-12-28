// Source: Arc/arc-core/src/arc/math/geom/Rect.java
// Original author: badlogicgames@gmail.com.
use super::Vec2;
use crate::arc::math::Mathf;
#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}
impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
    pub fn set(&mut self, x: f32, y: f32, width: f32, height: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self.width = width;
        self.height = height;
        self
    }
    pub fn set_rect(&mut self, rect: Self) -> &mut Self {
        *self = rect;
        self
    }
    pub fn set_centered(&mut self, x: f32, y: f32, width: f32, height: f32) -> &mut Self {
        self.set(x - width / 2.0, y - height / 2.0, width, height)
    }
    pub fn set_centered_square(&mut self, x: f32, y: f32, size: f32) -> &mut Self {
        self.set_centered(x, y, size, size)
    }
    pub fn set_x(&mut self, x: f32) -> &mut Self {
        self.x = x;
        self
    }
    pub fn set_y(&mut self, y: f32) -> &mut Self {
        self.y = y;
        self
    }
    pub fn set_width(&mut self, width: f32) -> &mut Self {
        self.width = width;
        self
    }
    pub fn set_height(&mut self, height: f32) -> &mut Self {
        self.height = height;
        self
    }
    pub fn position(self) -> Vec2 {
        Vec2::new(self.x, self.y)
    }
    pub fn set_position(&mut self, x: f32, y: f32) -> &mut Self {
        self.x = x;
        self.y = y;
        self
    }
    pub fn move_by(&mut self, x: f32, y: f32) -> &mut Self {
        self.x += x;
        self.y += y;
        self
    }
    pub fn set_size(&mut self, width: f32, height: f32) -> &mut Self {
        self.width = width;
        self.height = height;
        self
    }
    pub fn size(self) -> Vec2 {
        Vec2::new(self.width, self.height)
    }
    pub fn contains(self, x: f32, y: f32) -> bool {
        self.x <= x && self.x + self.width >= x && self.y <= y && self.y + self.height >= y
    }
    pub fn contains_point(self, point: Vec2) -> bool {
        self.contains(point.x, point.y)
    }
    pub fn contains_circle(self, x: f32, y: f32, radius: f32) -> bool {
        x - radius >= self.x
            && x + radius <= self.x + self.width
            && y - radius >= self.y
            && y + radius <= self.y + self.height
    }
    /// Rectangle containment excludes the boundary; point containment includes it.
    pub fn contains_rect(self, rect: Self) -> bool {
        let xmax = rect.x + rect.width;
        let ymax = rect.y + rect.height;
        rect.x > self.x
            && rect.x < self.x + self.width
            && xmax > self.x
            && xmax < self.x + self.width
            && rect.y > self.y
            && rect.y < self.y + self.height
            && ymax > self.y
            && ymax < self.y + self.height
    }
    pub fn overlaps(self, rect: Self) -> bool {
        self.x < rect.x + rect.width
            && self.x + self.width > rect.x
            && self.y < rect.y + rect.height
            && self.y + self.height > rect.y
    }
    pub fn overlaps_xy(self, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.overlaps(Self::new(x, y, width, height))
    }
    pub fn grow(&mut self, amount: f32) -> &mut Self {
        self.grow_xy(amount, amount)
    }
    pub fn grow_xy(&mut self, x: f32, y: f32) -> &mut Self {
        self.x -= x / 2.0;
        self.y -= y / 2.0;
        self.width += x;
        self.height += y;
        self
    }
    pub fn merge(&mut self, rect: Self) -> &mut Self {
        let min_x = Mathf::min(self.x, rect.x);
        let max_x = Mathf::max(self.x + self.width, rect.x + rect.width);
        let min_y = Mathf::min(self.y, rect.y);
        let max_y = Mathf::max(self.y + self.height, rect.y + rect.height);
        self.set(min_x, min_y, max_x - min_x, max_y - min_y)
    }
    pub fn merge_point(&mut self, point: Vec2) -> &mut Self {
        let min_x = Mathf::min(self.x, point.x);
        let max_x = Mathf::max(self.x + self.width, point.x);
        let min_y = Mathf::min(self.y, point.y);
        let max_y = Mathf::max(self.y + self.height, point.y);
        self.set(min_x, min_y, max_x - min_x, max_y - min_y)
    }
    pub fn merge_points(&mut self, points: &[Vec2]) -> &mut Self {
        let mut min_x = self.x;
        let mut max_x = self.x + self.width;
        let mut min_y = self.y;
        let mut max_y = self.y + self.height;
        for point in points {
            min_x = Mathf::min(min_x, point.x);
            max_x = Mathf::max(max_x, point.x);
            min_y = Mathf::min(min_y, point.y);
            max_y = Mathf::max(max_y, point.y);
        }
        self.set(min_x, min_y, max_x - min_x, max_y - min_y)
    }
    pub fn normalize(&mut self) -> &mut Self {
        if self.width < 0.0 {
            self.x += self.width;
            self.width = -self.width;
        }
        if self.height < 0.0 {
            self.y += self.height;
            self.height = -self.height;
        }
        self
    }
    pub fn aspect_ratio(self) -> f32 {
        if self.height == 0.0 {
            f32::NAN
        } else {
            self.width / self.height
        }
    }
    pub fn center(self) -> Vec2 {
        Vec2::new(self.x + self.width / 2.0, self.y + self.height / 2.0)
    }
    pub fn set_center(&mut self, x: f32, y: f32) -> &mut Self {
        self.set_position(x - self.width / 2.0, y - self.height / 2.0)
    }
    pub fn fit_outside(&mut self, rect: Self) -> &mut Self {
        let ratio = self.aspect_ratio();
        if ratio > rect.aspect_ratio() {
            self.set_size(rect.height * ratio, rect.height);
        } else {
            self.set_size(rect.width, rect.width / ratio);
        }
        self.set_position(
            rect.x + rect.width / 2.0 - self.width / 2.0,
            rect.y + rect.height / 2.0 - self.height / 2.0,
        )
    }
    pub fn fit_inside(&mut self, rect: Self) -> &mut Self {
        let ratio = self.aspect_ratio();
        if ratio < rect.aspect_ratio() {
            self.set_size(rect.height * ratio, rect.height);
        } else {
            self.set_size(rect.width, rect.width / ratio);
        }
        self.set_position(
            rect.x + rect.width / 2.0 - self.width / 2.0,
            rect.y + rect.height / 2.0 - self.height / 2.0,
        )
    }
    pub fn area(self) -> f32 {
        self.width * self.height
    }
    pub fn perimeter(self) -> f32 {
        2.0 * (self.width + self.height)
    }
    pub fn java_hash_code(self) -> i32 {
        let mut result = 1i32;
        for value in [self.height, self.width, self.x, self.y] {
            result = result.wrapping_mul(31).wrapping_add(value.to_bits() as i32);
        }
        result
    }
}
impl PartialEq for Rect {
    fn eq(&self, other: &Self) -> bool {
        self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
            && self.width.to_bits() == other.width.to_bits()
            && self.height.to_bits() == other.height.to_bits()
    }
}
impl std::fmt::Display for Rect {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            out,
            "[{},{},{},{}]",
            self.x, self.y, self.width, self.height
        )
    }
}
impl std::str::FromStr for Rect {
    type Err = String;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let malformed = || format!("Malformed Rectangle: {value}");
        let inner = value
            .strip_prefix('[')
            .and_then(|value| value.strip_suffix(']'))
            .ok_or_else(malformed)?;
        let mut components = inner.splitn(4, ',');
        let x = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        let y = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        let width = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        let height = components
            .next()
            .ok_or_else(malformed)?
            .parse()
            .map_err(|_| malformed())?;
        Ok(Self::new(x, y, width, height))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swept_hitbox_merge_keeps_java_float_bounds() {
        let mut bounds = Rect::new(0.0, 2.0, 4.0, 3.0);
        bounds.merge(Rect::new(-0.0, 1.0, 3.0, 2.0));
        assert_eq!(bounds, Rect::new(-0.0, 1.0, 4.0, 4.0));
        bounds.merge(Rect::new(f32::NAN, 4.0, 4.0, 2.0));
        assert!(bounds.x.is_nan() && bounds.width.is_nan());
        assert_eq!((bounds.y, bounds.height), (1.0, 5.0));
    }
}
