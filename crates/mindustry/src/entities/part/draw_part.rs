// Source: core/src/mindustry/entities/part/DrawPart.java
use super::{
    EffectSpawnerPart, FlarePart, HaloPart, HoverPart, PartEffectContext, RegionPart, ShapePart,
};
use crate::{
    arc::math::{
        Mathf,
        interp::{Interp, Interpolation},
    },
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
};

#[derive(Clone, Copy, Debug)]
pub struct PartParams {
    pub warmup: f32,
    pub reload: f32,
    pub smooth_reload: f32,
    pub heat: f32,
    pub recoil: f32,
    pub life: f32,
    pub charge: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub side_override: i32,
    pub side_multiplier: i32,
}
impl Default for PartParams {
    fn default() -> Self {
        Self {
            warmup: 0.0,
            reload: 0.0,
            smooth_reload: 0.0,
            heat: 0.0,
            recoil: 0.0,
            life: 0.0,
            charge: 0.0,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            side_override: -1,
            side_multiplier: 1,
        }
    }
}
impl PartParams {
    pub fn set(
        &mut self,
        warmup: f32,
        reload: f32,
        smooth_reload: f32,
        heat: f32,
        recoil: f32,
        charge: f32,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> &mut Self {
        *self = Self {
            warmup,
            reload,
            smooth_reload,
            heat,
            recoil,
            charge,
            x,
            y,
            rotation,
            ..Self::default()
        };
        self
    }
    pub fn set_recoil(&mut self, recoil: f32) -> &mut Self {
        self.recoil = recoil;
        self
    }
}
#[derive(Clone, Debug)]
pub enum PartProgress {
    Reload,
    SmoothReload,
    Warmup,
    Charge,
    Recoil,
    Heat,
    Life,
    Time,
    Constant(f32),
    Inv(Box<Self>),
    Slope(Box<Self>),
    Clamp(Box<Self>),
    Add(Box<Self>, Box<Self>),
    Delay(Box<Self>, f32),
    Curve(Box<Self>, f32, f32),
    Sustain(Box<Self>, f32, f32, f32),
    Shorten(Box<Self>, f32),
    Compress(Box<Self>, f32, f32),
    Blend(Box<Self>, Box<Self>, f32),
    Mul(Box<Self>, Box<Self>),
    Min(Box<Self>, Box<Self>),
    Sin(Box<Self>, f32, f32, f32),
    Absin(Box<Self>, f32, f32),
    Mod(Box<Self>, f32),
    Loop(Box<Self>, f32),
    Apply(Box<Self>, Box<Self>, fn(f32, f32) -> f32),
    Interp(Box<Self>, Interp),
}
impl Default for PartProgress {
    fn default() -> Self {
        Self::Warmup
    }
}
impl PartProgress {
    pub fn get(&self, p: &PartParams, time: f32) -> f32 {
        match self {
            Self::Reload => p.reload,
            Self::SmoothReload => p.smooth_reload,
            Self::Warmup => p.warmup,
            Self::Charge => p.charge,
            Self::Recoil => p.recoil,
            Self::Heat => p.heat,
            Self::Life => p.life,
            Self::Time => time,
            Self::Constant(value) => *value,
            Self::Inv(a) => 1.0 - a.get(p, time),
            Self::Slope(a) => Mathf::slope(a.get(p, time)),
            Self::Clamp(a) => a.get(p, time).clamp(0.0, 1.0),
            Self::Add(a, b) => a.get(p, time) + b.get(p, time),
            Self::Delay(a, v) => (a.get(p, time) - v) / (1.0 - v),
            Self::Curve(a, offset, duration) => (a.get(p, time) - offset) / duration,
            Self::Sustain(a, offset, grow, sustain) => {
                let value = a.get(p, time) - offset;
                (value.max(0.0) / grow).min((grow + sustain + grow - value) / grow)
            }
            Self::Shorten(a, v) => a.get(p, time) / (1.0 - v),
            Self::Compress(a, start, end) => Mathf::curve(a.get(p, time), *start, *end),
            Self::Blend(a, b, amount) => {
                let av = a.get(p, time);
                av + (b.get(p, time) - av) * amount
            }
            Self::Mul(a, b) => a.get(p, time) * b.get(p, time),
            Self::Min(a, b) => a.get(p, time).min(b.get(p, time)),
            Self::Sin(a, offset, scale, mag) => {
                a.get(p, time) + Mathf::sin_scaled(time + offset, *scale, *mag)
            }
            Self::Absin(a, scale, mag) => a.get(p, time) + Mathf::absin(time, *scale, *mag),
            Self::Mod(a, v) => Mathf::modulo(a.get(p, time), *v),
            Self::Loop(a, v) => Mathf::modulo(a.get(p, time) / v, 1.0),
            Self::Apply(a, b, func) => func(a.get(p, time), b.get(p, time)),
            Self::Interp(a, interp) => interp.apply(a.get(p, time)),
        }
    }
    pub fn get_clamp(&self, p: &PartParams, time: f32, clamp: bool) -> f32 {
        let value = self.get(p, time);
        if clamp { value.clamp(0.0, 1.0) } else { value }
    }
    pub fn constant(value: f32) -> Self {
        Self::Constant(value)
    }
    pub fn inv(self) -> Self {
        Self::Inv(Box::new(self))
    }
    pub fn slope(self) -> Self {
        Self::Slope(Box::new(self))
    }
    pub fn clamp(self) -> Self {
        Self::Clamp(Box::new(self))
    }
    pub fn add(self, value: f32) -> Self {
        self.add_progress(Self::Constant(value))
    }
    pub fn add_progress(self, value: Self) -> Self {
        Self::Add(Box::new(self), Box::new(value))
    }
    pub fn delay(self, value: f32) -> Self {
        Self::Delay(Box::new(self), value)
    }
    pub fn curve(self, offset: f32, duration: f32) -> Self {
        Self::Curve(Box::new(self), offset, duration)
    }
    pub fn sustain(self, offset: f32, grow: f32, sustain: f32) -> Self {
        Self::Sustain(Box::new(self), offset, grow, sustain)
    }
    pub fn shorten(self, value: f32) -> Self {
        Self::Shorten(Box::new(self), value)
    }
    pub fn compress(self, start: f32, end: f32) -> Self {
        Self::Compress(Box::new(self), start, end)
    }
    pub fn blend(self, other: Self, amount: f32) -> Self {
        Self::Blend(Box::new(self), Box::new(other), amount)
    }
    pub fn mul(self, value: f32) -> Self {
        self.mul_progress(Self::Constant(value))
    }
    pub fn mul_progress(self, other: Self) -> Self {
        Self::Mul(Box::new(self), Box::new(other))
    }
    pub fn min(self, other: Self) -> Self {
        Self::Min(Box::new(self), Box::new(other))
    }
    pub fn sin(self, offset: f32, scale: f32, mag: f32) -> Self {
        Self::Sin(Box::new(self), offset, scale, mag)
    }
    pub fn absin(self, scale: f32, mag: f32) -> Self {
        Self::Absin(Box::new(self), scale, mag)
    }
    pub fn modulo(self, value: f32) -> Self {
        Self::Mod(Box::new(self), value)
    }
    pub fn looping(self, time: f32) -> Self {
        Self::Loop(Box::new(self), time)
    }
    pub fn apply(self, other: Self, func: fn(f32, f32) -> f32) -> Self {
        Self::Apply(Box::new(self), Box::new(other), func)
    }
    pub fn curve_interp(self, interp: Interp) -> Self {
        Self::Interp(Box::new(self), interp)
    }
}
#[derive(Clone, Debug, Default)]
pub struct PartMove {
    pub progress: PartProgress,
    pub x: f32,
    pub y: f32,
    pub gx: f32,
    pub gy: f32,
    pub rot: f32,
}
impl PartMove {
    pub fn new(progress: PartProgress, x: f32, y: f32, rot: f32) -> Self {
        Self {
            progress,
            x,
            y,
            rot,
            gx: 0.0,
            gy: 0.0,
        }
    }
    pub fn with_growth(progress: PartProgress, x: f32, y: f32, gx: f32, gy: f32, rot: f32) -> Self {
        Self {
            progress,
            x,
            y,
            gx,
            gy,
            rot,
        }
    }
}

#[derive(Clone, Debug)]
pub enum PartKind {
    Region(RegionPart),
    Shape(ShapePart),
    Hover(HoverPart),
    Flare(FlarePart),
    Halo(HaloPart),
    EffectSpawner(EffectSpawnerPart),
}
#[derive(Clone, Debug)]
pub struct DrawPart {
    pub turret_shading: bool,
    pub under: bool,
    pub weapon_index: i32,
    pub recoil_index: i32,
    pub kind: PartKind,
}
impl From<RegionPart> for DrawPart {
    fn from(value: RegionPart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::Region(value),
        }
    }
}
impl DrawPart {
    pub fn load(&mut self, name: &str) {
        match &mut self.kind {
            PartKind::Region(part) => part.load(name, self.turret_shading),
            PartKind::Shape(_)
            | PartKind::Hover(_)
            | PartKind::Flare(_)
            | PartKind::Halo(_)
            | PartKind::EffectSpawner(_) => {}
        }
    }
    pub fn draw(
        &self,
        params: &PartParams,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        time: f32,
    ) {
        match &self.kind {
            PartKind::Region(part) => part.draw(self, params, regions, draw, time),
            PartKind::Shape(part) => part.draw(self, params, draw, time),
            PartKind::Hover(part) => part.draw(self, params, draw, time),
            PartKind::Flare(part) => part.draw(self, params, draw, time),
            PartKind::Halo(part) => part.draw(self, params, draw, time),
            PartKind::EffectSpawner(part) => part.draw(params, draw),
        }
    }
    pub fn draw_light(
        &self,
        params: &PartParams,
        regions: &dyn RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        time: f32,
    ) {
        self.draw_light_scaled(params, regions, lights, lighting, time, [1.0, 1.0]);
    }
    pub(crate) fn draw_light_scaled(
        &self,
        params: &PartParams,
        regions: &dyn RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        time: f32,
        scale: [f32; 2],
    ) {
        match &self.kind {
            PartKind::Region(part) => {
                part.draw_light(self, params, regions, lights, lighting, time, scale)
            }
            PartKind::Shape(_)
            | PartKind::Hover(_)
            | PartKind::Flare(_)
            | PartKind::Halo(_)
            | PartKind::EffectSpawner(_) => {}
        }
    }
    pub fn spawn_effects(&self, params: &PartParams, context: &mut PartEffectContext<'_>) {
        match &self.kind {
            PartKind::EffectSpawner(part) => part.spawn_effects(params, context),
            PartKind::Region(part) => part.spawn_effects(params, context),
            PartKind::Shape(_) | PartKind::Hover(_) | PartKind::Flare(_) | PartKind::Halo(_) => {}
        }
    }
    pub fn get_outlines(&self, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        match &self.kind {
            PartKind::Region(part) => part.get_outlines(regions),
            PartKind::Shape(_)
            | PartKind::Hover(_)
            | PartKind::Flare(_)
            | PartKind::Halo(_)
            | PartKind::EffectSpawner(_) => Vec::new(),
        }
    }
}
impl From<ShapePart> for DrawPart {
    fn from(value: ShapePart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::Shape(value),
        }
    }
}
impl From<HoverPart> for DrawPart {
    fn from(value: HoverPart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::Hover(value),
        }
    }
}
impl From<FlarePart> for DrawPart {
    fn from(value: FlarePart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::Flare(value),
        }
    }
}
impl From<HaloPart> for DrawPart {
    fn from(value: HaloPart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::Halo(value),
        }
    }
}
impl From<EffectSpawnerPart> for DrawPart {
    fn from(value: EffectSpawnerPart) -> Self {
        Self {
            turret_shading: false,
            under: false,
            weapon_index: 0,
            recoil_index: -1,
            kind: PartKind::EffectSpawner(value),
        }
    }
}
