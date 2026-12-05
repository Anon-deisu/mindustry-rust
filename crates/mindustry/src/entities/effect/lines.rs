// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
use crate::{
    arc::math::{Mathf, Vec2},
    graphics::DrawList,
};

/// Effect Lines.line calls retain Arc's cap extension and zero-length arithmetic.
pub(crate) fn line(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    x2: f32,
    y2: f32,
    cap: bool,
) {
    let hstroke = draw.stroke / 2.0;
    let len = Mathf::len(x2 - x, y2 - y);
    let diffx = (x2 - x) / len * hstroke;
    let diffy = (y2 - y) / len * hstroke;
    if cap {
        draw.quad([
            [x - diffx - diffy, y - diffy + diffx],
            [x - diffx + diffy, y - diffy - diffx],
            [x2 + diffx + diffy, y2 + diffy - diffx],
            [x2 + diffx - diffy, y2 + diffy + diffx],
        ]);
    } else {
        draw.quad([
            [x - diffy, y + diffx],
            [x + diffy, y - diffx],
            [x2 + diffy, y2 - diffx],
            [x2 - diffy, y2 + diffx],
        ]);
    }
}

pub(crate) fn line_angle(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    angle: f32,
    length: f32,
    cap: bool,
) {
    let mut vector = Vec2::ZERO;
    vector.trns(angle, length);
    line(draw, x, y, x + vector.x, y + vector.y, cap);
}
