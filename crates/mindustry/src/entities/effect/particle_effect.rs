// Source: core/src/mindustry/entities/effect/ParticleEffect.java
use super::{Effect, EffectContainer, EffectSystem};
use crate::{
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf, Rand, Vec2,
            interp::{Interp, Interpolation},
        },
    },
    graphics::{
        DrawList, TextureRegion,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{
    cell::{OnceCell, RefCell},
    ops::{Deref, DerefMut},
    rc::Rc,
};

pub struct ParticleEffect<B = Effect> {
    pub base: B,
    pub color_from: Color,
    pub color_to: Color,
    pub particles: i32,
    pub rand_length: bool,
    pub casing_flip: bool,
    pub cone: f32,
    pub length: f32,
    pub base_length: f32,
    pub interp: Interp,
    pub size_interp: Option<Interp>,
    pub color_interp: Option<Interp>,
    pub offset_x: f32,
    pub offset_y: f32,
    pub light_scl: f32,
    pub light_opacity: f32,
    pub light_color: Option<Color>,
    pub spin: f32,
    pub size_from: f32,
    pub size_to: f32,
    pub size_change_start: f32,
    pub width_change_start: f32,
    pub height_change_start: f32,
    pub use_rotation: bool,
    pub offset: f32,
    pub region: String,
    pub width_from: f32,
    pub width_to: f32,
    pub height_from: f32,
    pub height_to: f32,
    pub width_interp: Option<Interp>,
    pub height_interp: Option<Interp>,
    pub line: bool,
    pub stroke_from: f32,
    pub stroke_to: f32,
    pub len_from: f32,
    pub len_to: f32,
    pub cap: bool,
    tex: OnceCell<TextureRegion>,
}

impl Default for ParticleEffect {
    fn default() -> Self {
        Self {
            base: Effect::new("", 50.0, 0.0, render_particle),
            color_from: Color::WHITE,
            color_to: Color::WHITE,
            particles: 6,
            rand_length: true,
            casing_flip: false,
            cone: 180.0,
            length: 20.0,
            base_length: 0.0,
            interp: Interp::LINEAR,
            size_interp: None,
            color_interp: None,
            offset_x: 0.0,
            offset_y: 0.0,
            light_scl: 2.0,
            light_opacity: 0.6,
            light_color: None,
            spin: 0.0,
            size_from: 2.0,
            size_to: 0.0,
            size_change_start: 0.0,
            width_change_start: 0.0,
            height_change_start: 0.0,
            use_rotation: true,
            offset: 0.0,
            region: "circle".into(),
            width_from: 1.0,
            width_to: 1.0,
            height_from: 1.0,
            height_to: 1.0,
            width_interp: None,
            height_interp: None,
            line: false,
            stroke_from: 2.0,
            stroke_to: 0.0,
            len_from: 4.0,
            len_to: 2.0,
            cap: true,
            tex: OnceCell::new(),
        }
    }
}

impl ParticleEffect {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn init(&mut self) {
        self.base.clip = Mathf::max(
            self.base.clip,
            self.length + Mathf::max(self.size_from, self.size_to),
        );
        self.initialize_fields(self.base.lifetime);
    }

    pub fn into_effect(self, name: impl Into<String>) -> Effect {
        let Self {
            base,
            color_from,
            color_to,
            particles,
            rand_length,
            casing_flip,
            cone,
            length,
            base_length,
            interp,
            size_interp,
            color_interp,
            offset_x,
            offset_y,
            light_scl,
            light_opacity,
            light_color,
            spin,
            size_from,
            size_to,
            size_change_start,
            width_change_start,
            height_change_start,
            use_rotation,
            offset,
            region,
            width_from,
            width_to,
            height_from,
            height_to,
            width_interp,
            height_interp,
            line,
            stroke_from,
            stroke_to,
            len_from,
            len_to,
            cap,
            tex,
        } = self;
        let mut effect = base;
        effect.name = name.into();
        effect.renderer = render_particle;
        effect.initializer = Some(initialize_particle);
        effect.definition_data = Some(Rc::new(RefCell::new(ParticleEffect {
            base: (),
            color_from,
            color_to,
            particles,
            rand_length,
            casing_flip,
            cone,
            length,
            base_length,
            interp,
            size_interp,
            color_interp,
            offset_x,
            offset_y,
            light_scl,
            light_opacity,
            light_color,
            spin,
            size_from,
            size_to,
            size_change_start,
            width_change_start,
            height_change_start,
            use_rotation,
            offset,
            region,
            width_from,
            width_to,
            height_from,
            height_to,
            width_interp,
            height_interp,
            line,
            stroke_from,
            stroke_to,
            len_from,
            len_to,
            cap,
            tex,
        })));
        effect
    }

    pub fn register(self, effects: &mut EffectSystem, name: impl Into<String>) -> i32 {
        effects.register(self.into_effect(name))
    }
}

impl<B> ParticleEffect<B> {
    fn initialize_fields(&mut self, lifetime: f32) {
        self.size_change_start = Mathf::clamp_range(self.size_change_start, 0.0, lifetime);
        if self.size_interp.is_none() {
            self.size_interp = Some(self.interp);
        }
        if self.width_interp.is_none() {
            self.width_interp = self.size_interp;
        }
        if self.height_interp.is_none() {
            self.height_interp = self.size_interp;
        }
        if self.color_interp.is_none() {
            self.color_interp = Some(self.interp);
        }
    }

    pub fn render(
        &self,
        e: &EffectContainer<'_>,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        // Java resolves even line effects on their first render and retains the region.
        let tex = self.tex.get_or_init(|| e.assets.region(&self.region));
        let real_rotation = if self.use_rotation {
            if self.casing_flip {
                e.rotation.abs()
            } else {
                e.rotation
            }
        } else {
            e.definition.base_rotation
        };
        let flip = if self.casing_flip {
            -Mathf::sign(e.rotation)
        } else {
            1
        };
        let rawfin = e.fin();
        let fin = self.interp.apply(rawfin);
        let col_fin = self.color_interp.unwrap().apply(rawfin);
        let size_interp = self.size_interp.unwrap();
        let rad = size_interp.apply_range(
            self.size_from,
            self.size_to,
            Mathf::curve(rawfin, self.size_change_start / e.definition.lifetime, 1.0),
        ) * 2.0;
        let width = rad
            * self.width_interp.unwrap().apply_range(
                self.width_from,
                self.width_to,
                Mathf::curve(rawfin, self.width_change_start / e.definition.lifetime, 1.0),
            );
        let height = rad
            * self.height_interp.unwrap().apply_range(
                self.height_from,
                self.height_to,
                Mathf::curve(
                    rawfin,
                    self.height_change_start / e.definition.lifetime,
                    1.0,
                ),
            );
        let ox = e.x + Angles::trnsx_xy(real_rotation, self.offset_x * flip as f32, self.offset_y);
        let oy = e.y + Angles::trnsy_xy(real_rotation, self.offset_x * flip as f32, self.offset_y);
        draw.color = self.color_from;
        draw.color.lerp(self.color_to, col_fin);
        let light_color = self.light_color.unwrap_or(draw.color);
        if self.line {
            draw.stroke = size_interp.apply_range(self.stroke_from, self.stroke_to, rawfin);
            let len = size_interp.apply_range(self.len_from, self.len_to, rawfin);
            let mut rand = Rand::new(e.id as i64);
            for _ in 0..self.particles {
                let l = self.length * fin + self.base_length;
                let angle = real_rotation + rand.range(self.cone);
                let distance = if self.rand_length {
                    rand.random_max(l)
                } else {
                    l
                };
                let mut rv = Vec2::ZERO;
                rv.trns(angle, distance);
                line_angle(
                    draw,
                    ox + rv.x,
                    oy + rv.y,
                    Mathf::angle(rv.x, rv.y),
                    len,
                    self.cap,
                );
                lights.add(
                    lighting,
                    ox + rv.x,
                    oy + rv.y,
                    len * self.light_scl,
                    light_color,
                    self.light_opacity * draw.color.a,
                );
            }
        } else {
            let mut rand = Rand::new(e.id as i64);
            for _ in 0..self.particles {
                let l = self.length * fin + self.base_length;
                let angle = real_rotation + rand.range(self.cone);
                let distance = if self.rand_length {
                    rand.random_max(l)
                } else {
                    l
                };
                let mut rv = Vec2::ZERO;
                rv.trns(angle, distance);
                draw.sprite(
                    &tex.name,
                    ox + rv.x,
                    oy + rv.y,
                    width,
                    height / (tex.width / tex.height),
                    real_rotation + self.offset + e.time * self.spin,
                );
                lights.add(
                    lighting,
                    ox + rv.x,
                    oy + rv.y,
                    rad * self.light_scl,
                    light_color,
                    self.light_opacity * draw.color.a,
                );
            }
        }
    }
}

impl Deref for ParticleEffect {
    type Target = Effect;
    fn deref(&self) -> &Self::Target {
        &self.base
    }
}
impl DerefMut for ParticleEffect {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.base
    }
}

fn initialize_particle(effect: &mut Effect) {
    let mut parameters = effect
        .definition_data
        .as_ref()
        .unwrap()
        .downcast_ref::<RefCell<ParticleEffect<()>>>()
        .unwrap()
        .borrow_mut();
    effect.clip = Mathf::max(
        effect.clip,
        parameters.length + Mathf::max(parameters.size_from, parameters.size_to),
    );
    parameters.initialize_fields(effect.lifetime);
}

fn render_particle(
    e: &mut EffectContainer<'_>,
    draw: &mut DrawList,
    lights: &mut LightRenderer,
    lighting: &Lighting,
) {
    e.definition_data::<RefCell<ParticleEffect<()>>>()
        .unwrap()
        .borrow()
        .render(e, draw, lights, lighting);
}

// Arc Lines.lineAngle(..., cap) uses square-ended quads, not the generic
// polyline primitive. Preserve both its cap extension and zero-length arithmetic.
fn line_angle(draw: &mut DrawList, x: f32, y: f32, angle: f32, length: f32, cap: bool) {
    let mut vector = Vec2::ZERO;
    vector.trns(angle, length);
    let x2 = x + vector.x;
    let y2 = y + vector.y;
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
