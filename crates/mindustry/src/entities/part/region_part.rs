// Source: core/src/mindustry/entities/part/RegionPart.java
use super::{DrawPart, PartMove, PartParams, PartProgress};
use crate::{
    arc::{graphics::Color, math::Mathf},
    graphics::{
        draw::{BlendMode, DrawList, Primitive, RegionSource, TextureRegion},
        layer::Layer,
        light_renderer::{LightRenderer, Lighting},
        pal::Pal,
    },
};
#[derive(Clone, Debug)]
pub struct RegionPart {
    pub suffix: String,
    pub name: Option<String>,
    pub mirror: bool,
    pub outline: bool,
    pub replace_outline: bool,
    pub draw_region: bool,
    pub heat_light: bool,
    pub clamp_progress: bool,
    pub progress: PartProgress,
    pub grow_progress: PartProgress,
    pub heat_progress: PartProgress,
    pub blending: BlendMode,
    pub layer: f32,
    pub layer_offset: f32,
    pub heat_layer_offset: f32,
    pub turret_heat_layer: f32,
    pub outline_layer_offset: f32,
    pub x: f32,
    pub y: f32,
    pub x_scl: f32,
    pub y_scl: f32,
    pub rotation: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub move_x: f32,
    pub move_y: f32,
    pub grow_x: f32,
    pub grow_y: f32,
    pub move_rot: f32,
    pub heat_light_opacity: f32,
    pub color: Option<Color>,
    pub color_to: Option<Color>,
    pub mix_color: Option<Color>,
    pub mix_color_to: Option<Color>,
    pub heat_color: Color,
    pub children: Vec<DrawPart>,
    pub moves: Vec<PartMove>,
    pub regions: Vec<String>,
    pub outlines: Vec<String>,
    pub heat: String,
    pub light: String,
}
impl Default for RegionPart {
    fn default() -> Self {
        Self {
            suffix: String::new(),
            name: None,
            mirror: false,
            outline: true,
            replace_outline: false,
            draw_region: true,
            heat_light: false,
            clamp_progress: true,
            progress: PartProgress::Warmup,
            grow_progress: PartProgress::Warmup,
            heat_progress: PartProgress::Heat,
            blending: BlendMode::Normal,
            layer: -1.0,
            layer_offset: 0.0,
            heat_layer_offset: 1.0,
            turret_heat_layer: Layer::TURRET_HEAT,
            outline_layer_offset: -0.001,
            x: 0.0,
            y: 0.0,
            x_scl: 1.0,
            y_scl: 1.0,
            rotation: 0.0,
            origin_x: 0.0,
            origin_y: 0.0,
            move_x: 0.0,
            move_y: 0.0,
            grow_x: 0.0,
            grow_y: 0.0,
            move_rot: 0.0,
            heat_light_opacity: 0.3,
            color: None,
            color_to: None,
            mix_color: None,
            mix_color_to: None,
            heat_color: Pal::TURRET_HEAT,
            children: Vec::new(),
            moves: Vec::new(),
            regions: Vec::new(),
            outlines: Vec::new(),
            heat: String::new(),
            light: String::new(),
        }
    }
}
impl RegionPart {
    pub fn new(suffix: impl Into<String>) -> Self {
        Self {
            suffix: suffix.into(),
            ..Self::default()
        }
    }
    pub fn load(&mut self, name: &str, turret_shading: bool) {
        let parent_name = name;
        let name = self
            .name
            .clone()
            .unwrap_or_else(|| format!("{name}{}", self.suffix));
        if self.draw_region {
            if self.mirror && turret_shading {
                self.regions = vec![format!("{name}-r"), format!("{name}-l")];
                self.outlines = vec![format!("{name}-r-outline"), format!("{name}-l-outline")];
            } else {
                self.regions = vec![name.clone()];
                self.outlines = vec![format!("{name}-outline")];
            }
        }
        self.heat = format!("{name}-heat");
        self.light = format!("{name}-light");
        for child in &mut self.children {
            child.turret_shading = turret_shading;
            child.load(parent_name);
        }
    }
    fn motion(&self, p: &PartParams, time: f32) -> (f32, f32, f32, f32, f32, f32) {
        let prog = self.progress.get_clamp(p, time, self.clamp_progress);
        let grow = self.grow_progress.get_clamp(p, time, self.clamp_progress);
        let (mut mx, mut my, mut mr, mut gx, mut gy) = (
            self.move_x * prog,
            self.move_y * prog,
            self.move_rot * prog + self.rotation,
            self.grow_x * grow,
            self.grow_y * grow,
        );
        for mov in &self.moves {
            let t = mov.progress.get_clamp(p, time, self.clamp_progress);
            mx += mov.x * t;
            my += mov.y * t;
            mr += mov.rot * t;
            gx += mov.gx * t;
            gy += mov.gy * t;
        }
        (prog, mx, my, mr, gx, gy)
    }
    fn rect(&self, d: &mut DrawList, r: &TextureRegion, x: f32, y: f32, rotation: f32) {
        let w = r.width * r.scale * d.scale[0];
        let h = r.height * r.scale * d.scale[1];
        d.push(Primitive::Sprite {
            region: r.name.clone(),
            center: [x, y],
            size: [w, h],
            origin: [
                w / 2.0 + self.origin_x * d.scale[0],
                h / 2.0 + self.origin_y * d.scale[1],
            ],
            rotation,
        });
    }
    pub fn draw(
        &self,
        part: &DrawPart,
        p: &PartParams,
        r: &dyn RegionSource,
        d: &mut DrawList,
        time: f32,
    ) {
        let z = d.z;
        if self.layer > 0.0 {
            d.z = self.layer;
        }
        if part.under && part.turret_shading {
            d.z = z - 0.0001;
        }
        d.z += self.layer_offset;
        let previous_z = d.z;
        let (prog, mx, my, mr, gx, gy) = self.motion(p, time);
        let count = if self.mirror && p.side_override == -1 {
            2
        } else {
            1
        };
        let previous_scale = d.scale;
        d.scale[0] *= self.x_scl + gx;
        d.scale[1] *= self.y_scl + gy;
        let previous_color = d.color;
        let previous_mix = d.mix;
        for s in 0..count {
            let i = if p.side_override == -1 {
                s
            } else {
                p.side_override
            };
            let sign = if i == 0 { 1.0 } else { -1.0 } * p.side_multiplier as f32;
            let angle = (p.rotation - 90.0) * crate::arc::math::mathf::DEG_RAD;
            let cos = (angle as f64).cos() as f32;
            let sin = (angle as f64).sin() as f32;
            let mut x = (self.x + mx) * sign * cos - (self.y + my) * sin;
            let mut y = (self.x + mx) * sign * sin + (self.y + my) * cos;
            d.scale[0] *= sign;
            if self.origin_x != 0.0 || self.origin_y != 0.0 {
                let ox = -self.origin_x * d.scale[0];
                let oy = -self.origin_y * d.scale[1];
                let cos = Mathf::cos_deg(p.rotation - 90.0);
                let sin = Mathf::sin_deg(p.rotation - 90.0);
                x -= ox * cos - oy * sin + self.origin_x * d.scale[0];
                y -= ox * sin + oy * cos + self.origin_y * d.scale[1];
            }
            let (x, y, rotation) = (p.x + x, p.y + y, mr * sign + p.rotation - 90.0);
            if self.outline && self.draw_region {
                d.z = previous_z + self.outline_layer_offset;
                self.rect(
                    d,
                    &r.region(&self.outlines[(i as usize).min(self.regions.len() - 1)]),
                    x,
                    y,
                    rotation,
                );
                d.z = previous_z;
            }
            if self.draw_region && !self.regions.is_empty() {
                let name = &self.regions[(i as usize).min(self.regions.len() - 1)];
                if r.has_region(name) {
                    if let Some(color) = self.color {
                        d.color = color;
                        if let Some(to) = self.color_to {
                            d.color.lerp(to, prog);
                        }
                    }
                    if let Some(color) = self.mix_color {
                        d.mix = color;
                        if let Some(to) = self.mix_color_to {
                            d.mix.lerp(to, prog);
                        }
                    }
                    d.blend = self.blending;
                    self.rect(d, &r.region(name), x, y, rotation);
                    d.blend = BlendMode::Normal;
                    if self.color.is_some() {
                        d.color = Color::WHITE;
                    }
                }
            }
            if r.has_region(&self.heat) {
                let heat = self.heat_progress.get_clamp(p, time, self.clamp_progress);
                let old_z = d.z;
                d.z = if part.turret_shading {
                    self.turret_heat_layer
                } else {
                    old_z + self.heat_layer_offset
                };
                d.blend = BlendMode::Additive;
                d.color = self.heat_color;
                d.color.a = heat * self.heat_color.a;
                let region = r.region(&self.heat);
                let width = region.width * region.scale * d.scale[0];
                let height = region.height * region.scale * d.scale[1];
                d.push(Primitive::Sprite {
                    region: region.name,
                    center: [x, y],
                    size: [width, height],
                    origin: [
                        width / 2.0 + self.origin_x * region.scale * d.scale[0],
                        height / 2.0 + self.origin_y * region.scale * d.scale[1],
                    ],
                    rotation,
                });
                d.blend = BlendMode::Normal;
                d.color = Color::WHITE;
                d.z = old_z;
            }
            d.scale[0] *= sign;
        }
        d.color = previous_color;
        d.mix = previous_mix;
        d.z = z;
        for s in 0..count {
            let i = if p.side_override == -1 {
                s
            } else {
                p.side_override
            };
            let sign = if i == 1 { -1.0 } else { 1.0 } * p.side_multiplier as f32;
            let angle = (p.rotation - 90.0) * crate::arc::math::mathf::DEG_RAD;
            let cos = (angle as f64).cos() as f32;
            let sin = (angle as f64).sin() as f32;
            let mut child = *p;
            child.x = p.x + (self.x + mx) * sign * cos - (self.y + my) * sin;
            child.y = p.y + (self.x + mx) * sign * sin + (self.y + my) * cos;
            child.rotation = mr * sign + p.rotation;
            child.side_override = i;
            for part in &self.children {
                part.draw(&child, r, d, time);
            }
        }
        d.scale = previous_scale;
    }
    pub fn draw_light(
        &self,
        _part: &DrawPart,
        p: &PartParams,
        r: &dyn RegionSource,
        l: &mut LightRenderer,
        settings: &Lighting,
        time: f32,
        parent_scale: [f32; 2],
    ) {
        let (_, mx, my, mr, gx, gy) = self.motion(p, time);
        let count = if self.mirror && p.side_override == -1 {
            2
        } else {
            1
        };
        let scale = [
            parent_scale[0] * (self.x_scl + gx),
            parent_scale[1] * (self.y_scl + gy),
        ];
        for s in 0..count {
            let i = if p.side_override == -1 {
                s
            } else {
                p.side_override
            };
            let sign = if i == 0 { 1.0 } else { -1.0 } * p.side_multiplier as f32;
            let angle = (p.rotation - 90.0) * crate::arc::math::mathf::DEG_RAD;
            let cos = (angle as f64).cos() as f32;
            let sin = (angle as f64).sin() as f32;
            let child_x = p.x + (self.x + mx) * sign * cos - (self.y + my) * sin;
            let child_y = p.y + (self.x + mx) * sign * sin + (self.y + my) * cos;
            let (mut x, mut y) = (child_x, child_y);
            if self.origin_x != 0.0 || self.origin_y != 0.0 {
                let ox = -self.origin_x * scale[0] * sign;
                let oy = -self.origin_y * scale[1];
                let cos = Mathf::cos_deg(p.rotation - 90.0);
                let sin = Mathf::sin_deg(p.rotation - 90.0);
                x -= ox * cos - oy * sin + self.origin_x * scale[0] * sign;
                y -= ox * sin + oy * cos + self.origin_y * scale[1];
            }
            let rotation = mr * sign + p.rotation - 90.0;
            if self.heat_light && r.has_region(&self.heat) {
                let heat = self.heat_progress.get_clamp(p, time, self.clamp_progress);
                let mut color = self.heat_color;
                color.a = heat * self.heat_color.a;
                let name = if r.has_region(&self.light) {
                    &self.light
                } else {
                    &self.heat
                };
                l.add_region(
                    settings,
                    x,
                    y,
                    &r.region(name),
                    rotation,
                    color,
                    self.heat_light_opacity * heat,
                    [scale[0] * sign, scale[1]],
                );
            }
            let mut child = *p;
            child.x = child_x;
            child.y = child_y;
            child.rotation = mr * sign + p.rotation;
            child.side_override = i;
            for part in &self.children {
                part.draw_light_scaled(&child, r, l, settings, time, scale);
            }
        }
    }
    pub fn spawn_effects(&self, p: &PartParams, context: &mut super::PartEffectContext<'_>) {
        let (_, mx, my, mr, _, _) = self.motion(p, context.time);
        let count = if self.mirror && p.side_override == -1 {
            2
        } else {
            1
        };
        for s in 0..count {
            let i = if p.side_override == -1 {
                s
            } else {
                p.side_override
            };
            let sign = if i == 1 { -1.0 } else { 1.0 } * p.side_multiplier as f32;
            let angle = (p.rotation - 90.0) * crate::arc::math::mathf::DEG_RAD;
            let cos = (angle as f64).cos() as f32;
            let sin = (angle as f64).sin() as f32;
            let mut child = *p;
            child.x = p.x + (self.x + mx) * sign * cos - (self.y + my) * sin;
            child.y = p.y + (self.x + mx) * sign * sin + (self.y + my) * cos;
            child.rotation = mr * sign + p.rotation;
            child.side_override = i;
            for part in &self.children {
                part.spawn_effects(&child, context);
            }
        }
    }
    pub fn get_outlines(&self, r: &dyn RegionSource) -> Vec<TextureRegion> {
        let mut result = Vec::new();
        if self.outline && self.draw_region {
            result.extend(self.regions.iter().map(|name| r.region(name)));
        }
        for child in &self.children {
            result.extend(child.get_outlines(r));
        }
        result
    }
}
