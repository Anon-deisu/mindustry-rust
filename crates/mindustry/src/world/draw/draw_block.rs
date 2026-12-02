// Source: core/src/mindustry/world/draw/DrawBlock.java
use super::{
    DrawBehavior, DrawBlurSpin, DrawDefault, DrawFade, DrawFrames, DrawGlowRegion, DrawHeatInput,
    DrawHeatOutput, DrawHeatRegion, DrawLiquidOutputs, DrawLiquidRegion, DrawLiquidTile, DrawMulti,
    DrawPistons, DrawPower, DrawPumpLiquid, DrawRegion, DrawSideRegion, DrawWarmupRegion,
};
use crate::{
    ContentId,
    arc::math::Rand,
    core::World,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    type_::LiquidStack,
    world::{Block, Building},
};

pub struct DrawContext<'a> {
    pub world: &'a World,
    pub building: &'a Building,
    pub block: &'a Block,
    pub warmup: f32,
    pub total_progress: f32,
    pub progress: f32,
    pub heat: f32,
    pub heat_fraction: f32,
    pub heat_requirement: f32,
    pub lod: crate::graphics::lod::Lod,
    pub side_heat: [f32; 4],
    pub liquid_drop: Option<ContentId>,
    pub output_liquids: &'a [LiquidStack],
    pub liquid_output_directions: &'a [i32],
}
impl DrawContext<'_> {
    pub fn rotation(&self) -> f32 {
        self.building.rotation as f32 * 90.0
    }
    pub fn draw_rotation(&self) -> f32 {
        if self.block.rotate && self.block.rotate_draw {
            self.rotation()
        } else {
            0.0
        }
    }
}
pub struct PlanContext<'a> {
    pub world: &'a World,
    pub block: &'a Block,
    pub x: f32,
    pub y: f32,
    pub rotation: i32,
    pub output_liquids: &'a [LiquidStack],
    pub liquid_output_directions: &'a [i32],
}

#[derive(Clone, Debug, Default)]
pub struct DrawBlock;
impl DrawBehavior for DrawBlock {
    fn draw(&self, _: &DrawContext<'_>, _: &dyn RegionSource, _: &mut DrawList, _: &mut Rand) {}
}

#[derive(Clone, Debug)]
pub enum DrawerKind {
    Block(DrawBlock),
    BlurSpin(DrawBlurSpin),
    Default(DrawDefault),
    Fade(DrawFade),
    Frames(DrawFrames),
    GlowRegion(DrawGlowRegion),
    HeatInput(DrawHeatInput),
    HeatOutput(DrawHeatOutput),
    HeatRegion(DrawHeatRegion),
    LiquidOutputs(DrawLiquidOutputs),
    LiquidRegion(DrawLiquidRegion),
    LiquidTile(DrawLiquidTile),
    Multi(DrawMulti),
    Pistons(DrawPistons),
    Power(DrawPower),
    PumpLiquid(DrawPumpLiquid),
    Region(DrawRegion),
    SideRegion(DrawSideRegion),
    WarmupRegion(DrawWarmupRegion),
}
#[derive(Clone, Debug)]
pub struct Drawer {
    pub kind: DrawerKind,
    pub icon_override: Option<Vec<String>>,
}
impl Default for Drawer {
    fn default() -> Self {
        DrawDefault.into()
    }
}
impl Drawer {
    pub fn new(kind: DrawerKind) -> Self {
        Self {
            kind,
            icon_override: None,
        }
    }
    pub fn multi(drawers: Vec<Drawer>) -> Self {
        DrawMulti { drawers }.into()
    }
    pub fn region(suffix: impl Into<String>) -> Self {
        DrawRegion::new(suffix).into()
    }
    fn behavior(&self) -> &dyn DrawBehavior {
        match &self.kind {
            DrawerKind::Block(d) => d,
            DrawerKind::BlurSpin(d) => d,
            DrawerKind::Default(d) => d,
            DrawerKind::Fade(d) => d,
            DrawerKind::Frames(d) => d,
            DrawerKind::GlowRegion(d) => d,
            DrawerKind::HeatInput(d) => d,
            DrawerKind::HeatOutput(d) => d,
            DrawerKind::HeatRegion(d) => d,
            DrawerKind::LiquidOutputs(d) => d,
            DrawerKind::LiquidRegion(d) => d,
            DrawerKind::LiquidTile(d) => d,
            DrawerKind::Multi(d) => d,
            DrawerKind::Pistons(d) => d,
            DrawerKind::Power(d) => d,
            DrawerKind::PumpLiquid(d) => d,
            DrawerKind::Region(d) => d,
            DrawerKind::SideRegion(d) => d,
            DrawerKind::WarmupRegion(d) => d,
        }
    }
    fn behavior_mut(&mut self) -> &mut dyn DrawBehavior {
        match &mut self.kind {
            DrawerKind::Block(d) => d,
            DrawerKind::BlurSpin(d) => d,
            DrawerKind::Default(d) => d,
            DrawerKind::Fade(d) => d,
            DrawerKind::Frames(d) => d,
            DrawerKind::GlowRegion(d) => d,
            DrawerKind::HeatInput(d) => d,
            DrawerKind::HeatOutput(d) => d,
            DrawerKind::HeatRegion(d) => d,
            DrawerKind::LiquidOutputs(d) => d,
            DrawerKind::LiquidRegion(d) => d,
            DrawerKind::LiquidTile(d) => d,
            DrawerKind::Multi(d) => d,
            DrawerKind::Pistons(d) => d,
            DrawerKind::Power(d) => d,
            DrawerKind::PumpLiquid(d) => d,
            DrawerKind::Region(d) => d,
            DrawerKind::SideRegion(d) => d,
            DrawerKind::WarmupRegion(d) => d,
        }
    }
    pub fn prepare(&mut self) {
        self.behavior_mut().prepare();
    }
    pub fn load(&mut self, block: &mut Block, regions: &dyn RegionSource) {
        self.behavior_mut().load(block,regions);
    }
    pub fn draw(
        &self,
        context: &DrawContext<'_>,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
    ) {
        self.behavior().draw(context, regions, draw, random);
    }
    pub fn draw_plan(
        &self,
        context: &PlanContext<'_>,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        self.behavior().draw_plan(context, regions, draw);
    }
    pub fn draw_light(
        &self,
        context: &DrawContext<'_>,
        regions: &dyn RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        self.behavior()
            .draw_light(context, regions, lights, lighting);
    }
    pub fn icons(&self, block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        self.behavior().icons(block, regions)
    }
    pub fn outline_regions(&self, block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        self.behavior().outline_regions(block, regions)
    }
    pub fn final_icons(&self, block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        if let Some(suffixes) = &self.icon_override {
            return suffixes
                .iter()
                .map(|suffix| regions.region(&format!("{}{suffix}", block.name)))
                .collect();
        }
        let icons = self.icons(block, regions);
        if icons.is_empty() {
            vec![regions.region("error")]
        } else {
            icons
        }
    }
}
macro_rules! drawer_from {
    ($($kind:ident:$ty:ty),+ $(,)?) => {$ (impl From<$ty> for Drawer { fn from(value:$ty)->Self { Self::new(DrawerKind::$kind(value)) } })+};
}
drawer_from!(Block:DrawBlock,BlurSpin:DrawBlurSpin,Default:DrawDefault,Fade:DrawFade,Frames:DrawFrames,GlowRegion:DrawGlowRegion,HeatInput:DrawHeatInput,HeatOutput:DrawHeatOutput,HeatRegion:DrawHeatRegion,LiquidOutputs:DrawLiquidOutputs,LiquidRegion:DrawLiquidRegion,LiquidTile:DrawLiquidTile,Multi:DrawMulti,Pistons:DrawPistons,Power:DrawPower,PumpLiquid:DrawPumpLiquid,Region:DrawRegion,SideRegion:DrawSideRegion,WarmupRegion:DrawWarmupRegion);
