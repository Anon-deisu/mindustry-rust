// Source: Arc/arc-core/src/arc/graphics/Pixmap.java
use super::{HostError, HostValue, RgbaImage, number_arg, rgba};

/// getRaw and setRaw use a flat ByteBuffer index: x can address the next
/// scanline, but a byte offset outside that buffer throws in the script.
pub(super) fn pixel(
    image: &mut RgbaImage,
    x: i32,
    y: i32,
) -> Result<&mut [u8; 4], HostError> {
    let at = x.wrapping_add(y.wrapping_mul(image.width as i32)).wrapping_mul(4);
    image.pixels.get_mut(at as usize..)
        .and_then(|tail| tail.get_mut(..4))
        .map(|bytes| bytes.try_into().unwrap())
        .ok_or_else(|| HostError::new(format!("Pixmap byte index {at} out of bounds")))
}

struct Paint<'a> {
    image: &'a mut RgbaImage,
    color: [u8; 4],
}

impl Paint<'_> {
    fn set(&mut self, x: i32, y: i32) {
        if x >= 0 && x < self.image.width as i32 && y >= 0 && y < self.image.height as i32 {
            self.image.set_raw(x as u32, y as u32, self.color);
        }
    }

    fn hline(&mut self, x1: i32, x2: i32, y: i32) {
        if y < 0 || y >= self.image.height as i32 {
            return;
        }
        let x = x1.min(x2).max(0);
        let end = x1.max(x2).min(self.image.width as i32 - 1);
        for i in x..=end {
            self.image.set_raw(i as u32, y as u32, self.color);
        }
    }

    fn vline(&mut self, y1: i32, y2: i32, x: i32) {
        if x < 0 || x >= self.image.width as i32 {
            return;
        }
        let y = y1.min(y2).max(0);
        let end = y1.max(y2).min(self.image.height as i32 - 1);
        for i in y..=end {
            self.image.set_raw(x as u32, i as u32, self.color);
        }
    }

    fn line(&mut self, mut x: i32, mut y: i32, x2: i32, y2: i32) {
        let dx = (x2 - x).abs();
        let dy = (y2 - y).abs();
        let sx = if x < x2 { 1 } else { -1 };
        let sy = if y < y2 { 1 } else { -1 };
        let mut error = dx - dy;
        loop {
            self.set(x, y);
            if x == x2 && y == y2 {
                break;
            }
            let twice = 2 * error;
            if twice > -dy {
                error -= dy;
                x += sx;
            }
            if twice < dx {
                error += dx;
                y += sy;
            }
        }
    }

    fn circle_points(&mut self, cx: i32, cy: i32, x: i32, y: i32) {
        if x == 0 {
            self.set(cx, cy + y);
            self.set(cx, cy - y);
            self.set(cx + y, cy);
            self.set(cx - y, cy);
            return;
        }
        if x <= y {
            self.set(cx + x, cy + y);
            self.set(cx - x, cy + y);
            self.set(cx + x, cy - y);
            self.set(cx - x, cy - y);
        }
        if x < y {
            self.set(cx + y, cy + x);
            self.set(cx - y, cy + x);
            self.set(cx + y, cy - x);
            self.set(cx - y, cy - x);
        }
    }

    fn circle(&mut self, x: i32, y: i32, radius: i32) {
        let (mut px, mut py) = (0, radius);
        let mut p = (5 - radius * 4) / 4;
        self.circle_points(x, y, px, py);
        while px < py {
            px += 1;
            if p < 0 {
                p += 2 * px + 1;
            } else {
                py -= 1;
                p += 2 * (px - py) + 1;
            }
            self.circle_points(x, y, px, py);
        }
    }

    fn fill_circle(&mut self, x: i32, y: i32, radius: i32) {
        let mut f = 1 - radius;
        let (mut dx, mut dy) = (1, -2 * radius);
        let (mut px, mut py) = (0, radius);
        self.hline(x, x, y + radius);
        self.hline(x, x, y - radius);
        self.hline(x - radius, x + radius, y);
        while px < py {
            if f >= 0 {
                py -= 1;
                dy += 2;
                f += dy;
            }
            px += 1;
            dx += 2;
            f += dx;
            self.hline(x - px, x + px, y + py);
            self.hline(x - px, x + px, y - py);
            self.hline(x - py, x + py, y + px);
            self.hline(x - py, x + py, y - px);
        }
    }
}

pub(super) fn paint(
    image: &mut RgbaImage,
    method: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let int = |i| number_arg(args, i).map(|v| v as i32);
    let (x, y) = (int(0)?, int(1)?);
    let channel = if method.ends_with("Circle") { 3 } else { 4 };
    let color = rgba(args.get(channel).ok_or_else(|| HostError::new("Expected RGBA color"))?)?;
    let mut painter = Paint { image, color: color.to_be_bytes() };
    match method {
        "drawLine" => painter.line(x, y, int(2)?, int(3)?),
        "drawRect" => {
            let (x2, y2) = (x + int(2)? - 1, y + int(3)? - 1);
            painter.hline(x, x2, y);
            painter.hline(x, x2, y2);
            painter.vline(y, y2, x);
            painter.vline(y, y2, x2);
        }
        "fillRect" => {
            let (x2, y2) = (x + int(2)? - 1, y + int(3)? - 1);
            if x < painter.image.width as i32 && x2 >= 0 {
                for row in y.max(0)..=y2.min(painter.image.height as i32 - 1) {
                    painter.hline(x.max(0), x2, row);
                }
            }
        }
        "drawCircle" => painter.circle(x, y, int(2)?),
        "fillCircle" => painter.fill_circle(x, y, int(2)?),
        _ => unreachable!(),
    }
    Ok(HostValue::Undefined)
}
