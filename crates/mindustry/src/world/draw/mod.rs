pub mod draw_block;
pub use draw_block::{DrawBlock, DrawContext, Drawer, DrawerKind, PlanContext};
pub mod draw_arc_smelt;
pub use draw_arc_smelt::DrawArcSmelt;
pub mod draw_block_parts;
pub use draw_block_parts::DrawBlockParts;
pub mod draw_blur_spin;
pub use draw_blur_spin::DrawBlurSpin;
pub mod draw_bubbles;
pub use draw_bubbles::DrawBubbles;
pub mod draw_cells;
pub use draw_cells::DrawCells;
pub mod draw_circles;
pub use draw_circles::DrawCircles;
pub mod draw_crucible_flame;
pub use draw_crucible_flame::DrawCrucibleFlame;
pub mod draw_cultivator;
pub use draw_cultivator::DrawCultivator;
pub mod draw_default;
pub use draw_default::DrawDefault;
pub mod draw_fade;
pub use draw_fade::DrawFade;
pub mod draw_flame;
pub use draw_flame::DrawFlame;
pub mod draw_frames;
pub use draw_frames::DrawFrames;
pub mod draw_glow_region;
pub use draw_glow_region::DrawGlowRegion;
pub mod draw_heat_input;
pub use draw_heat_input::DrawHeatInput;
pub mod draw_heat_output;
pub use draw_heat_output::DrawHeatOutput;
pub mod draw_heat_region;
pub use draw_heat_region::DrawHeatRegion;
pub mod draw_liquid_outputs;
pub use draw_liquid_outputs::DrawLiquidOutputs;
pub mod draw_liquid_region;
pub use draw_liquid_region::DrawLiquidRegion;
pub mod draw_liquid_tile;
pub use draw_liquid_tile::DrawLiquidTile;
pub mod draw_multi;
pub use draw_multi::DrawMulti;
pub mod draw_multi_weave;
pub use draw_multi_weave::DrawMultiWeave;
pub mod draw_particles;
pub use draw_particles::DrawParticles;
pub mod draw_pistons;
pub use draw_pistons::DrawPistons;
pub mod draw_plasma;
pub use draw_plasma::DrawPlasma;
pub mod draw_power;
pub use draw_power::DrawPower;
pub mod draw_pulse_shape;
pub use draw_pulse_shape::DrawPulseShape;
pub mod draw_pump_liquid;
pub use draw_pump_liquid::DrawPumpLiquid;
pub mod draw_region;
pub use draw_region::DrawRegion;
pub mod draw_shape;
pub use draw_shape::DrawShape;
pub mod draw_side_region;
pub use draw_side_region::DrawSideRegion;
pub mod draw_soft_particles;
pub use draw_soft_particles::DrawSoftParticles;
pub mod draw_spikes;
pub use draw_spikes::DrawSpikes;
pub mod draw_turret;
pub use draw_turret::DrawTurret;
pub mod draw_warmup_region;
pub use draw_warmup_region::DrawWarmupRegion;
pub mod draw_weave;
pub use draw_weave::DrawWeave;

use crate::{
    arc::{graphics::Color, math::Rand},
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    world::Block,
};

/// Java's instanceof checks use the definition owning the drawer, not the
/// mutable Block.subclass metadata. DrawMulti passes the same owner to children.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrawerOwner {
    Block,
    GenericCrafter,
    Turret,
}

/// The empty inherited methods correspond to DrawBlock's original extension hooks.
pub trait DrawBehavior {
    fn draw(
        &self,
        context: &DrawContext<'_>,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
    );
    fn draw_plan(
        &self,
        _context: &PlanContext<'_>,
        _regions: &dyn RegionSource,
        _draw: &mut DrawList,
    ) {
    }
    fn draw_light(
        &self,
        _context: &DrawContext<'_>,
        _regions: &dyn RegionSource,
        _lights: &mut LightRenderer,
        _lighting: &Lighting,
    ) {
    }
    fn icons(
        &self,
        _block: &Block,
        _regions: &dyn RegionSource,
        _main: &TextureRegion,
    ) -> Vec<TextureRegion> {
        Vec::new()
    }
    fn outline_regions(
        &self,
        _block: &Block,
        _regions: &dyn RegionSource,
        _root: &Drawer,
    ) -> Vec<TextureRegion> {
        Vec::new()
    }
    fn prepare(&mut self) {}
    /// Bind block-specific state even when a map patch creates the drawer
    /// outside Renderer.load. Regions are looked up when drawing.
    fn load_block(&mut self, _block: &mut Block, _owner: DrawerOwner) -> Result<(), String> {
        self.prepare();
        Ok(())
    }
    fn spawn_effects(
        &self,
        _context: &DrawContext<'_>,
        _effects: &mut crate::entities::part::PartEffectContext<'_>,
    ) {
    }
}

/// Block.load replaces the main region with variantRegions[0].
pub(crate) fn block_region(block: &Block, regions: &dyn RegionSource) -> TextureRegion {
    if block.variants != 0 {
        regions.region(&format!("{}1", block.name))
    } else {
        regions.region(&block.name)
    }
}

pub(crate) fn sprite(draw: &mut DrawList, region: &TextureRegion, x: f32, y: f32, rotation: f32) {
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
pub(crate) fn white() -> Color {
    Color::new(1.0, 1.0, 1.0, 1.0)
}
pub(crate) fn rgba(rgb: u32) -> Color {
    Color::new(
        ((rgb >> 16) & 255) as f32 / 255.0,
        ((rgb >> 8) & 255) as f32 / 255.0,
        (rgb & 255) as f32 / 255.0,
        1.0,
    )
}

pub(crate) fn fill_circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    draw.sprite_sized("circle", [x, y], [radius * 2.0; 2], 0.0);
}
pub(crate) fn polygon(
    draw: &mut DrawList,
    x: f32,
    y: f32,
    sides: i32,
    radius: f32,
    rotation: f32,
    filled: bool,
) {
    use crate::arc::math::Mathf;
    if filled {
        let space = 360.0 / sides as f32;
        let points = (0..sides)
            .map(|i| {
                let angle = space * i as f32 + rotation;
                [
                    x + Mathf::cos_deg(angle) * radius,
                    y + Mathf::sin_deg(angle) * radius,
                ]
            })
            .collect();
        draw.push(crate::graphics::draw::Primitive::Polygon(points));
    } else {
        // Lines.poly passes start and end separately, including the rounding of start + 360.
        let space = (rotation + 360.0 - rotation) / sides as f32;
        let half_step = draw.stroke / 2.0 / Mathf::cos_deg(space / 2.0);
        let inner = radius - half_step;
        let outer = radius + half_step;
        for i in 0..sides {
            let angle = space * i as f32 + rotation;
            let (cos, sin) = (Mathf::cos_deg(angle), Mathf::sin_deg(angle));
            let (cos2, sin2) = (Mathf::cos_deg(angle + space), Mathf::sin_deg(angle + space));
            draw.quad([
                [x + inner * cos, y + inner * sin],
                [x + inner * cos2, y + inner * sin2],
                [x + outer * cos2, y + outer * sin2],
                [x + outer * cos, y + outer * sin],
            ]);
        }
    }
}
pub(crate) fn line_circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    polygon(draw, x, y, 11 + (radius * 0.4) as i32, radius, 0.0, false);
}
#[derive(Clone, Copy, Debug)]
pub enum DrawInterp {
    Linear,
    One,
    Zero,
    Arc(crate::arc::math::interp::Interp),
    PowIn(f32),
    PowOut(f32),
    Slope,
}
impl DrawInterp {
    pub fn apply(self, value: f32) -> f32 {
        match self {
            Self::Linear => value,
            Self::One => 1.0,
            Self::Zero => 0.0,
            Self::Arc(interp) => crate::arc::math::interp::Interpolation::apply(&interp, value),
            Self::PowIn(power) => (value as f64).powf(power as f64) as f32,
            Self::PowOut(power) => 1.0 - ((1.0 - value) as f64).powf(power as f64) as f32,
            Self::Slope => crate::arc::math::Mathf::slope(value),
        }
    }
}
