// Source: core/src/mindustry/graphics/Drawf.java
//! Source-level drawing helpers. Scene lookups are explicit inputs, as is time.
use super::{
    Layer, Pal,
    draw::{BlendMode, DrawList, FontKind, Primitive, TextureRegion},
};
use crate::arc::{
    graphics::Color,
    math::{Mathf, Vec2},
};

pub struct Drawf;

impl Drawf {
    /// Java `Drawf.underwater(Runnable)`: queue the body as a deferred
    /// underwater draw.  FloorRenderer expands the marked commands once for
    /// each visible liquid cache layer after floor registration completes.
    pub fn underwater<R>(draw: &mut DrawList, run: impl FnOnce(&mut DrawList) -> R) -> R {
        let previous = draw.underwater;
        draw.underwater = true;
        let result = run(draw);
        draw.underwater = previous;
        result
    }

    /// ArmorPlateAbility's Shaders.armor pass. `time` is the already scaled
    /// source shader time, not world ticks.
    pub fn unit_armor(
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        rotation: f32,
        progress: f32,
        time: f32,
        color: Color,
    ) {
        draw.color = color;
        draw.push(Primitive::UnitArmor {
            region: region.name.clone(),
            center: [x, y],
            size: [
                region.width * region.scale * draw.scale[0],
                region.height * region.scale * draw.scale[1],
            ],
            rotation,
            progress,
            time,
        });
    }
    /// Drawf.construct(x, y, region, color, rotation, progress, alpha, time).
    pub fn construct(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        region: &TextureRegion,
        color: Color,
        rotation: f32,
        progress: f32,
        alpha: f32,
        time: f32,
    ) {
        Self::construct_sprite(draw, x, y, region, color, rotation, progress, alpha, time);
        draw.reset();
    }
    fn construct_sprite(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        region: &TextureRegion,
        mut color: Color,
        rotation: f32,
        progress: f32,
        alpha: f32,
        time: f32,
    ) {
        color.a = alpha;
        draw.push(Primitive::UnitBuild {
            region: region.name.clone(),
            center: [x, y],
            size: [
                region.width * region.scale * draw.scale[0],
                region.height * region.scale * draw.scale[1],
            ],
            rotation,
            progress,
            time: -time / 20.0,
            color,
        });
    }
    /// Building overload also draws the original vertical scan line.
    pub fn construct_building(
        draw: &mut DrawList,
        building: &crate::world::Building,
        region: &TextureRegion,
        color: Color,
        rotation: f32,
        progress: f32,
        alpha: f32,
        time: f32,
        size: f32,
    ) {
        Self::construct_sprite(
            draw, building.x, building.y, region, color, rotation, progress, alpha, time,
        );
        draw.color = Pal::ACCENT;
        draw.alpha(alpha);
        line_angle_center(
            draw,
            building.x + Mathf::sin_scaled(time, 20.0, size / 2.0),
            building.y,
            90.0,
            size,
        );
        draw.reset();
    }
    pub fn light_circle(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        radius: f32,
        color: Color,
        opacity: f32,
    ) {
        draw.lights
            .push(super::light_renderer::LightRequest::Circle {
                x,
                y,
                radius,
                color,
                opacity,
                underwater: draw.underwater,
            });
    }
    pub fn light_line(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        stroke: f32,
        color: Color,
        opacity: f32,
    ) {
        draw.lights.push(super::light_renderer::LightRequest::Line {
            x,
            y,
            x2,
            y2,
            stroke,
            color,
            opacity,
            underwater: draw.underwater,
        });
    }
    pub fn laser_edge(
        draw: &mut DrawList,
        line: &TextureRegion,
        edge: &TextureRegion,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        scale: f32,
        lod: &super::Lod,
    ) {
        Self::laser(draw, line, edge, edge, x, y, x2, y2, scale, lod);
    }
    pub fn laser(
        draw: &mut DrawList,
        line: &TextureRegion,
        start: &TextureRegion,
        end: &TextureRegion,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        scale: f32,
        lod: &super::Lod,
    ) {
        Self::laser_full(draw, line, start, end, x, y, x2, y2, scale, lod, true, true);
    }
    pub fn laser_full(
        draw: &mut DrawList,
        line: &TextureRegion,
        start: &TextureRegion,
        end: &TextureRegion,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        scale: f32,
        lod: &super::Lod,
        light: bool,
        use_lod: bool,
    ) {
        let inset = 8.0 * scale * 0.25;
        let rotation = Mathf::angle(x2 - x, y2 - y);
        let vx = Mathf::cos_deg(rotation) * inset;
        let vy = Mathf::sin_deg(rotation) * inset;
        let fade = if use_lod {
            if start.width * scale * start.scale < 10.0 {
                lod.alpha1
            } else {
                lod.alpha2
            }
        } else {
            1.0
        };
        let alpha = draw.color.a;
        if alpha >= 1.0 / 255.0 {
            if fade > 0.0001 {
                draw.alpha(fade * alpha);
                for (region, center, angle) in
                    [(start, [x, y], rotation + 180.0), (end, [x2, y2], rotation)]
                {
                    draw.sprite_sized(
                        &region.name,
                        center,
                        [
                            region.width * scale * region.scale,
                            region.height * scale * region.scale,
                        ],
                        angle,
                    );
                }
                draw.alpha(alpha);
            }
            draw.stroke = 12.0 * scale;
            // Arc Lines.line(region, ..., false) emits a flat-ended quad.
            // DrawList's texture coordinates start at the bottom left.
            let (ax, ay, bx, by) = (x + vx, y + vy, x2 - vx, y2 - vy);
            let length = Mathf::len(bx - ax, by - ay);
            let dx = (bx - ax) / length * (draw.stroke / 2.0);
            let dy = (by - ay) / length * (draw.stroke / 2.0);
            draw.textured_quad(
                &line.name,
                [
                    [ax + dy, ay - dx],
                    [bx + dy, by - dx],
                    [bx - dy, by + dx],
                    [ax - dy, ay + dx],
                ],
                [draw.color; 4],
            );
            draw.stroke = 1.0;
        }
        if light {
            Self::light_line(draw, x, y, x2, y2, 30.0, Color::ORANGE, 0.3);
        }
    }
    pub fn text(
        draw: &mut DrawList,
        text: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        scale: f32,
        align: i32,
        ui_scale: f32,
    ) {
        // Native glyphs already bake Scl; DrawList's normalized scale divides
        // it once. The source FontData scale is 0.25 / Scl * scale.
        let _ = ui_scale;
        // The outline Font has its own color, independent of Draw.color.
        let previous_color = draw.color;
        draw.color = color;
        let integer_positions = draw.text_integer_positions;
        draw.text_integer_positions = false;
        draw.text_with_rotation_alignment(
            text,
            [x, y],
            0.25 * scale,
            rotation,
            align | super::draw::align::TOP,
            FontKind::Outline,
            Some(align),
        );
        draw.text_integer_positions = integer_positions;
        draw.color = previous_color;
    }
    pub fn text_layer(draw: &mut DrawList, pixelate: bool) -> f32 {
        let z = draw.z;
        if pixelate {
            draw.z = Layer::END_PIXELED;
        }
        z
    }
    pub fn flame(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        divisions: i32,
        rotation: f32,
        length: f32,
        width: f32,
        pan: f32,
    ) {
        let len1 = length * pan;
        let len2 = length * (1.0 - pan);
        let mut points = Vec::with_capacity((divisions * 2) as usize);
        for i in 0..divisions {
            let rot = 90.0 + 180.0 * i as f32 / divisions as f32;
            let [vx, vy] = trns_exact(rot, width);
            points.push(point((vx + width) / width * len1, vy, x, y, rotation));
        }
        for i in 0..divisions {
            let rot = -90.0 + 180.0 * i as f32 / divisions as f32;
            let [vx, vy] = trns_exact(rot, width);
            points.push(point(len1 + vx / width * len2, vy, x, y, rotation));
        }
        draw.push(Primitive::Polygon(points));
    }
    pub fn flame_front(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        divisions: i32,
        rotation: f32,
        length: f32,
        width: f32,
    ) {
        let divisions = divisions / 2 * 2 + 1;
        let mut points = Vec::with_capacity((divisions + 1) as usize);
        for i in 0..=divisions {
            let rot = -90.0 + 180.0 * i as f32 / divisions as f32;
            let [vx, vy] = trns_exact(rot, width);
            points.push(point(vx / width * length, vy, x, y, rotation));
        }
        draw.push(Primitive::Polygon(points));
    }
    pub fn build_beam(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        tx: f32,
        ty: f32,
        radius: f32,
        animate_shields: bool,
    ) {
        let angle = Mathf::angle(tx - x, ty - y);
        let mut points = [
            [tx - radius, ty - radius],
            [tx + radius, ty - radius],
            [tx - radius, ty + radius],
            [tx + radius, ty + radius],
        ];
        points.sort_by(|a, b| {
            let aa = -angle_dist(Mathf::angle(a[0] - x, a[1] - y), angle);
            let bb = -angle_dist(Mathf::angle(b[0] - x, b[1] - y), angle);
            aa.total_cmp(&bb)
        });
        let mut closest = 0;
        let mut distance = f32::MAX;
        for (i, p) in points.iter().enumerate() {
            let d = (p[0] - x) * (p[0] - x) + (p[1] - y) * (p[1] - y);
            if d < distance {
                distance = d;
                closest = i;
            }
        }
        if animate_shields {
            if closest != 0 && closest != 1 {
                draw.triangle([[x, y], points[0], points[closest]]);
                draw.triangle([[x, y], points[1], points[closest]]);
            } else {
                draw.triangle([[x, y], points[0], points[1]]);
            }
        } else {
            draw.line([x, y], points[0]);
            draw.line([x, y], points[1]);
        }
    }
    pub fn additive(
        draw: &mut DrawList,
        region: &TextureRegion,
        color: Color,
        alpha: f32,
        x: f32,
        y: f32,
        rotation: f32,
        layer: f32,
    ) {
        let z = draw.z;
        draw.z = layer;
        draw.color = with_alpha(color, alpha * color.a);
        draw.blend = BlendMode::Additive;
        sprite(draw, region, x, y, rotation);
        draw.blend = BlendMode::Normal;
        draw.color = white();
        draw.z = z;
    }
    pub fn additive_sized(
        draw: &mut DrawList,
        region: &TextureRegion,
        color: Color,
        alpha: f32,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        layer: f32,
    ) {
        let z = draw.z;
        draw.z = layer;
        draw.color = with_alpha(color, alpha * color.a);
        draw.blend = BlendMode::Additive;
        draw.sprite_sized(&region.name, [x, y], [width, height], 0.0);
        draw.blend = BlendMode::Normal;
        draw.color = white();
        draw.z = z;
    }
    /// Drawf.additive's origin overload takes the pivot in texture pixels.
    pub fn additive_origin(
        draw: &mut DrawList,
        region: &TextureRegion,
        color: Color,
        alpha: f32,
        x: f32,
        y: f32,
        rotation: f32,
        layer: f32,
        origin_x: f32,
        origin_y: f32,
    ) {
        let z = draw.z;
        let w = region.width * region.scale * draw.scale[0];
        let h = region.height * region.scale * draw.scale[1];
        draw.z = layer;
        draw.color = with_alpha(color, alpha * color.a);
        draw.blend = BlendMode::Additive;
        draw.push(Primitive::Sprite {
            region: region.name.clone(),
            center: [x, y],
            size: [w, h],
            origin: [
                w / 2.0 + origin_x * region.scale * draw.scale[0],
                h / 2.0 + origin_y * region.scale * draw.scale[1],
            ],
            rotation,
        });
        draw.blend = BlendMode::Normal;
        draw.color = white();
        draw.z = z;
    }
    pub fn limit_line(
        draw: &mut DrawList,
        start: [f32; 2],
        dest: [f32; 2],
        len1: f32,
        len2: f32,
        color: Color,
    ) {
        let mut first = Vec2::new(dest[0] - start[0], dest[1] - start[1]);
        if first.len2() < (len1 + len2) * (len1 + len2) {
            return;
        }
        first.set_length(len1);
        let mut second = first;
        second.scl(-1.0).set_length(len2);
        Self::line(
            draw,
            color,
            start[0] + first.x,
            start[1] + first.y,
            dest[0] + second.x,
            dest[1] + second.y,
        );
    }
    pub fn line(draw: &mut DrawList, color: Color, x: f32, y: f32, x2: f32, y2: f32) {
        draw.stroke = 3.0;
        draw.color = with_alpha(Pal::GRAY, color.a);
        draw.line([x, y], [x2, y2]);
        draw.stroke = 1.0;
        draw.color = color;
        draw.line([x, y], [x2, y2]);
        draw.reset();
    }
    pub fn dash_line(
        draw: &mut DrawList,
        color: Color,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        segments: i32,
    ) {
        draw.stroke = 3.0;
        draw.color = with_alpha(Pal::GRAY, color.a);
        dash_line(draw, x, y, x2, y2, segments);
        draw.stroke = 1.0;
        draw.color = color;
        dash_line(draw, x, y, x2, y2, segments);
        draw.reset();
    }
    pub fn dash_line_dst(draw: &mut DrawList, color: Color, x: f32, y: f32, x2: f32, y2: f32) {
        let dst = ((x2 - x) * (x2 - x) + (y2 - y) * (y2 - y)).sqrt();
        Self::dash_line(draw, color, x, y, x2, y2, (dst / 8.0 * 1.6) as i32);
    }
    pub fn dash_line_auto(draw: &mut DrawList, color: Color, x: f32, y: f32, x2: f32, y2: f32) {
        Self::dash_line(
            draw,
            color,
            x,
            y,
            x2,
            y2,
            ((x - x2).abs().max((y - y2).abs()) / 8.0 * 2.0) as i32,
        );
    }
    pub fn dash_line_basic(draw: &mut DrawList, x: f32, y: f32, x2: f32, y2: f32) {
        dash_line(
            draw,
            x,
            y,
            x2,
            y2,
            ((x - x2).abs().max((y - y2).abs()) / 8.0 * 2.0) as i32,
        );
    }
    pub fn dash_rect(draw: &mut DrawList, color: Color, x: f32, y: f32, width: f32, height: f32) {
        for (a, b) in rect_edges(x, y, width, height) {
            Self::dash_line_auto(draw, color, a[0], a[1], b[0], b[1]);
        }
    }
    pub fn dash_rect_basic(draw: &mut DrawList, x: f32, y: f32, width: f32, height: f32) {
        for (a, b) in rect_edges(x, y, width, height) {
            Self::dash_line_basic(draw, a[0], a[1], b[0], b[1]);
        }
    }
    pub fn dash_square(draw: &mut DrawList, color: Color, x: f32, y: f32, size: f32) {
        Self::dash_rect(draw, color, x - size / 2.0, y - size / 2.0, size, size);
    }
    pub fn dash_square_basic(draw: &mut DrawList, x: f32, y: f32, size: f32) {
        Self::dash_rect_basic(draw, x - size / 2.0, y - size / 2.0, size, size);
    }
    pub fn target(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        radius: f32,
        alpha: f32,
        color: Color,
        time: f32,
    ) {
        for (stroke, c) in [(3.0, Pal::GRAY), (1.0, color)] {
            draw.stroke = stroke;
            draw.color = with_alpha(c, alpha);
            line_poly(draw, x, y, 4, radius, time * 1.5);
            spikes(
                draw,
                x,
                y,
                3.0 / 7.0 * radius,
                6.0 / 7.0 * radius,
                4,
                time * 1.5,
            );
        }
        draw.reset();
    }
    pub fn selected(
        draw: &mut DrawList,
        x: i32,
        y: i32,
        block_size: i32,
        block_offset: f32,
        color: Color,
        region: &TextureRegion,
    ) {
        draw.color = color;
        for (i, [dx, dy]) in [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]]
            .into_iter()
            .enumerate()
        {
            let offset = -(block_size - 1).max(0) as f32 / 2.0 * 8.0;
            sprite(
                draw,
                region,
                x as f32 * 8.0 + block_offset + offset * dx,
                y as f32 * 8.0 + block_offset + offset * dy,
                i as f32 * 90.0,
            );
        }
        draw.reset();
    }
    pub fn square_shadow(draw: &mut DrawList, x: f32, y: f32, radius: f32, alpha: f32) {
        draw.color = with_alpha(Color::BLACK, 0.4 * alpha);
        draw.sprite("square-shadow", x, y, radius, radius, 0.0);
        draw.color = white();
    }
    pub fn shadow(draw: &mut DrawList, x: f32, y: f32, radius: f32, alpha: f32) {
        draw.color = with_alpha(Color::BLACK, 0.4 * alpha);
        draw.sprite("circle-shadow", x, y, radius, radius, 0.0);
        draw.color = white();
    }
    pub fn shadow_region(
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        rotation: f32,
    ) {
        draw.color = Pal::SHADOW;
        sprite(draw, region, x, y, rotation);
        draw.color = white();
    }
    pub fn shadow_sized(
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        rotation: f32,
    ) {
        draw.color = Pal::SHADOW;
        draw.sprite_sized(&region.name, [x, y], [width, height], rotation);
        draw.color = white();
    }
    pub fn liquid(
        draw: &mut DrawList,
        region: &TextureRegion,
        x: f32,
        y: f32,
        alpha: f32,
        color: Color,
        rotation: f32,
    ) {
        if alpha < 1.0 / 255.0 {
            return;
        }
        draw.color = with_alpha(color, alpha * color.a);
        sprite(draw, region, x, y, rotation);
        draw.color = white();
    }
    pub fn circles(draw: &mut DrawList, x: f32, y: f32, radius: f32, color: Color) {
        for (stroke, c) in [(3.0, Pal::GRAY), (1.0, color)] {
            draw.stroke = stroke;
            draw.color = c;
            line_poly(draw, x, y, 11 + (radius * 0.4) as i32, radius, 0.0);
        }
        draw.reset();
    }
    pub fn dash_circle(draw: &mut DrawList, x: f32, y: f32, radius: f32, color: Color) {
        for (stroke, c) in [(3.0, Pal::GRAY), (1.0, color)] {
            draw.stroke = stroke;
            draw.color = c;
            dash_circle_lines(draw, x, y, radius);
        }
        draw.reset();
    }
    pub fn select(draw: &mut DrawList, x: f32, y: f32, radius: f32, color: Color) {
        draw.stroke = 3.0;
        draw.color = Pal::GRAY;
        axis_square(draw, x, y, radius + 1.0);
        draw.stroke = 1.0;
        draw.color = color;
        axis_square(draw, x, y, radius);
        draw.reset();
    }
    pub fn square(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        radius: f32,
        rotation: f32,
        color: Color,
        bg: Color,
        scaling: f32,
    ) {
        draw.stroke = 3.0 * scaling;
        draw.color = bg;
        line_square(draw, x, y, radius + scaling, rotation);
        draw.stroke = scaling;
        draw.color = color;
        line_square(draw, x, y, radius + scaling, rotation);
        draw.reset();
    }
    pub fn cross(draw: &mut DrawList, x: f32, y: f32, radius: f32, color: Color) {
        for (stroke, c) in [(3.0, with_alpha(Pal::GRAY, color.a)), (1.0, color)] {
            draw.stroke = stroke;
            draw.color = c;
            for angle in [45.0, 135.0] {
                line_angle_center(draw, x, y, angle, radius + 1.0);
            }
        }
        draw.reset();
    }
    pub fn poly(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        sides: i32,
        radius: f32,
        rotation: f32,
        color: Color,
    ) {
        for (stroke, c) in [(3.0, Pal::GRAY), (1.0, color)] {
            draw.stroke = stroke;
            draw.color = c;
            line_poly(draw, x, y, sides, radius + 1.0, rotation);
        }
        draw.reset();
    }
    pub fn fill_poly(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        sides: i32,
        radius: f32,
        rotation: f32,
        color: Color,
        bg: Color,
        scale: f32,
    ) {
        draw.color = with_alpha(bg, color.a);
        fill_poly(draw, x, y, sides, radius + 2.0 * scale, rotation);
        draw.color = color;
        fill_poly(draw, x, y, sides, radius, rotation);
        draw.reset();
    }
    pub fn arrow(
        draw: &mut DrawList,
        x: f32,
        y: f32,
        x2: f32,
        y2: f32,
        length: f32,
        radius: f32,
        color: Color,
    ) {
        let angle = Mathf::angle(x2 - x, y2 - y);
        let dx = x2 - x;
        let dy = y2 - y;
        let len2 = dx * dx + dy * dy;
        let scale = if len2 > length * length {
            (length * length / len2).sqrt()
        } else {
            1.0
        };
        let vx = x + dx * scale;
        let vy = y + dy * scale;
        draw.color = Pal::GRAY;
        fill_poly(draw, vx, vy, 3, radius + 2.0, angle);
        draw.color = color;
        fill_poly(draw, vx, vy, 3, radius, angle);
        draw.color = white();
    }
    pub fn tri(draw: &mut DrawList, x: f32, y: f32, width: f32, length: f32, rotation: f32) {
        let [fx, fy] = trns(rotation, length);
        let [rx, ry] = trns(rotation - 90.0, width / 2.0);
        draw.triangle([[x + rx, y + ry], [x + fx, y + fy], [x - rx, y - ry]]);
    }
    pub fn spin_sprite(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
        let alpha = draw.color.a;
        let rotation = Mathf::modulo(rotation, 90.0);
        sprite(draw, region, x, y, rotation);
        draw.alpha(rotation / 90.0 * alpha);
        sprite(draw, region, x, y, rotation - 90.0);
        draw.alpha(alpha);
    }
}

fn white() -> Color {
    Color {
        r: 1.0,
        g: 1.0,
        b: 1.0,
        a: 1.0,
    }
}
fn with_alpha(mut color: Color, alpha: f32) -> Color {
    color.a = Mathf::clamp(alpha);
    color
}
fn sprite(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
fn trns(angle: f32, length: f32) -> [f32; 2] {
    [
        Mathf::cos_deg(angle) * length,
        Mathf::sin_deg(angle) * length,
    ]
}
fn trns_exact(angle: f32, length: f32) -> [f32; 2] {
    let angle = angle * crate::arc::math::mathf::DEG_RAD;
    [
        (angle as f64).cos() as f32 * length,
        (angle as f64).sin() as f32 * length,
    ]
}
fn point(x: f32, y: f32, bx: f32, by: f32, rotation: f32) -> [f32; 2] {
    let angle = rotation * crate::arc::math::mathf::DEG_RAD;
    let cos = (angle as f64).cos() as f32;
    let sin = (angle as f64).sin() as f32;
    [x * cos - y * sin + bx, x * sin + y * cos + by]
}
fn angle_dist(a: f32, b: f32) -> f32 {
    let a = Mathf::modulo(a, 360.0);
    let b = Mathf::modulo(b, 360.0);
    (a - b).abs().min(360.0 - (a - b).abs())
}
fn rect_edges(x: f32, y: f32, w: f32, h: f32) -> [([f32; 2], [f32; 2]); 4] {
    [
        ([x, y], [x + w, y]),
        ([x + w, y], [x + w, y + h]),
        ([x + w, y + h], [x, y + h]),
        ([x, y + h], [x, y]),
    ]
}
fn dash_line(draw: &mut DrawList, x: f32, y: f32, x2: f32, y2: f32, divisions: i32) {
    for i in (0..divisions).step_by(2) {
        let a = i as f32 / divisions as f32;
        let b = (i as f32 + 1.0) / divisions as f32;
        draw.line(
            [x + a * (x2 - x), y + a * (y2 - y)],
            [x + b * (x2 - x), y + b * (y2 - y)],
        );
    }
}
pub(crate) fn fill_poly(draw: &mut DrawList, x: f32, y: f32, sides: i32, radius: f32, rotation: f32) {
    draw.push(Primitive::Polygon(
        (0..sides)
            .map(|i| {
                let [px, py] = trns(360.0 / sides as f32 * i as f32 + rotation, radius);
                [x + px, y + py]
            })
            .collect(),
    ));
}
pub(crate) fn line_poly(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    sides: i32,
    radius: f32,
    rotation: f32,
) {
    let space = (rotation + 360.0 - rotation) / sides as f32;
    let half = draw.stroke / 2.0 / Mathf::cos_deg(space / 2.0);
    let r1 = radius - half;
    let r2 = radius + half;
    for i in 0..sides {
        let a = space * i as f32 + rotation;
        let [c, s] = trns(a, 1.0);
        let [c2, s2] = trns(a + space, 1.0);
        draw.quad([
            [x + r1 * c, y + r1 * s],
            [x + r1 * c2, y + r1 * s2],
            [x + r2 * c2, y + r2 * s2],
            [x + r2 * c, y + r2 * s],
        ]);
    }
}
fn line_square(draw: &mut DrawList, x: f32, y: f32, radius: f32, rotation: f32) {
    line_poly(draw, x, y, 4, radius, rotation - 45.0);
}
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (dashCircle)
pub(crate) fn dash_circle_lines(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    let mut sides = 10 + (radius * 0.6) as i32;
    if sides % 2 == 1 {
        sides += 1;
    }
    let mut offset = Vec2::ZERO;
    for i in (0..sides).step_by(2) {
        offset.trns(360.0 / sides as f32 * i as f32 + 90.0, radius);
        let from = [offset.x + x, offset.y + y];
        offset.trns(360.0 / sides as f32 * (i + 1) as f32 + 90.0, radius);
        draw.line(from, [offset.x + x, offset.y + y]);
    }
}
pub(crate) fn axis_square(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    let x = x - radius;
    let y = y - radius;
    let size = radius * 2.0;
    let stroke = draw.stroke;
    draw.rect(x, y, size, stroke);
    draw.rect(x, y + size, size, -stroke);
    draw.rect(x + size, y, -stroke, size);
    draw.rect(x, y, stroke, size);
}
pub(crate) fn line_angle_center(draw: &mut DrawList, x: f32, y: f32, rotation: f32, length: f32) {
    let mut offset = Vec2::ZERO;
    offset.trns(rotation, length);
    draw.line(
        [x - offset.x / 2.0, y - offset.y / 2.0],
        [x + offset.x / 2.0, y + offset.y / 2.0],
    );
}
pub(crate) fn spikes(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    radius: f32,
    length: f32,
    count: i32,
    rotation: f32,
) {
    let step = 360.0 / count as f32;
    let mut offset = Vec2::ZERO;
    for i in 0..count {
        offset.trns(i as f32 * step + rotation, radius);
        let from = [x + offset.x, y + offset.y];
        offset.set_length(radius + length);
        draw.line(from, [x + offset.x, y + offset.y]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{Lod, light_renderer::LightRequest};

    #[test]
    fn laser_uses_world_dimensions_and_flat_ends_under_sprite_scaling() {
        let mut draw = DrawList::new();
        draw.scale = [-2.0, 3.0];
        draw.color = with_alpha(Color::ORANGE, 0.75);
        let lod = Lod {
            alpha1: 0.5,
            ..Lod::default()
        };
        Drawf::laser(
            &mut draw,
            &TextureRegion::new("beam", 24.0, 48.0),
            &TextureRegion::new("start", 16.0, 24.0),
            &TextureRegion::new("end", 32.0, 8.0),
            0.0,
            0.0,
            0.0,
            16.0,
            1.0,
            &lod,
        );
        assert_eq!(draw.scale, [-2.0, 3.0]);
        assert_eq!(draw.commands.len(), 3);
        for (cap, expected_size) in draw.commands.iter().zip([[4.0, 6.0], [8.0, 2.0]]) {
            let Primitive::Sprite { size, .. } = &cap.primitive else {
                panic!("missing laser cap")
            };
            assert_eq!(*size, expected_size);
            assert_eq!(cap.color.a, 0.375);
        }
        assert_eq!(
            draw.commands[2].primitive,
            Primitive::TexturedQuad {
                region: "beam".into(),
                points: [[6.0, 2.0], [6.0, 14.0], [-6.0, 14.0], [-6.0, 2.0]],
                colors: [with_alpha(Color::ORANGE, 0.75); 4],
            }
        );
        assert!(matches!(
            draw.lights.as_slice(),
            [LightRequest::Line {
                y: 0.0,
                y2: 16.0,
                ..
            }]
        ));
    }

    #[test]
    fn limit_line_clips_only_overlapping_radii_and_reuses_the_first_offset() {
        let mut draw = DrawList::new();
        Drawf::limit_line(&mut draw, [0.0, 0.0], [12.0, 0.0], 6.5, 6.5, Pal::ACCENT);
        assert!(draw.commands.is_empty());
        Drawf::limit_line(&mut draw, [0.0, 0.0], [13.0, 0.0], 6.5, 6.5, Pal::ACCENT);
        assert_eq!(draw.commands.len(), 2);
        Drawf::limit_line(&mut draw, [0.0, 0.0], [12.0, 0.0], 0.0, 6.5, Pal::ACCENT);
        let Primitive::Polyline { points, .. } = &draw.commands[3].primitive else {
            panic!("missing foreground line")
        };
        assert_eq!(points, &[[-0.5, 0.0], [12.5, 0.0]]);
    }
}
