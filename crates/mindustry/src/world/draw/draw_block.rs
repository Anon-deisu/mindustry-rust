// Source: core/src/mindustry/world/draw/DrawBlock.java
use super::{
    DrawArcSmelt, DrawBehavior, DrawBlockParts, DrawBlurSpin, DrawBubbles, DrawCells, DrawCircles,
    DrawCrucibleFlame, DrawCultivator, DrawDefault, DrawFade, DrawFlame, DrawFrames,
    DrawGlowRegion, DrawHeatInput, DrawHeatOutput, DrawHeatRegion, DrawLiquidOutputs,
    DrawLiquidRegion, DrawLiquidTile, DrawMulti, DrawMultiWeave, DrawParticles, DrawPistons,
    DrawPlasma, DrawPower, DrawPulseShape, DrawPumpLiquid, DrawRegion, DrawShape, DrawSideRegion,
    DrawSoftParticles, DrawSpikes, DrawTurret, DrawWarmupRegion, DrawWeave,
};
use crate::{
    ctype::ContentRef,
    arc::math::Rand,
    core::World,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
    },
    type_::LiquidStack,
    world::{
        Block, Building,
        blocks::defense::turrets::{TurretBuild, TurretDefinition},
    },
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
    pub liquid_drop: Option<ContentRef>,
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
    /// Player team when plan.worldContext is true; no team pass for UI previews.
    pub plan_team: Option<crate::TeamId>,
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
    ArcSmelt(DrawArcSmelt),
    BlockParts(DrawBlockParts),
    BlurSpin(DrawBlurSpin),
    Bubbles(DrawBubbles),
    Cells(DrawCells),
    Circles(DrawCircles),
    CrucibleFlame(DrawCrucibleFlame),
    Cultivator(DrawCultivator),
    Default(DrawDefault),
    Fade(DrawFade),
    Flame(DrawFlame),
    Frames(DrawFrames),
    GlowRegion(DrawGlowRegion),
    HeatInput(DrawHeatInput),
    HeatOutput(DrawHeatOutput),
    HeatRegion(DrawHeatRegion),
    LiquidOutputs(DrawLiquidOutputs),
    LiquidRegion(DrawLiquidRegion),
    LiquidTile(DrawLiquidTile),
    Multi(DrawMulti),
    MultiWeave(DrawMultiWeave),
    Particles(DrawParticles),
    Pistons(DrawPistons),
    Plasma(DrawPlasma),
    Power(DrawPower),
    PulseShape(DrawPulseShape),
    PumpLiquid(DrawPumpLiquid),
    Region(DrawRegion),
    Shape(DrawShape),
    SideRegion(DrawSideRegion),
    SoftParticles(DrawSoftParticles),
    Spikes(DrawSpikes),
    Turret(DrawTurret),
    WarmupRegion(DrawWarmupRegion),
    Weave(DrawWeave),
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
    pub fn visit_resource_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        match &self.kind {
            DrawerKind::Multi(multi) => { for drawer in &multi.drawers { drawer.visit_resource_refs(visitor); } },
            DrawerKind::LiquidRegion(value) => { for liquid in &value.draw_liquid { visitor(liquid); } },
            DrawerKind::LiquidTile(value) => { for liquid in &value.draw_liquid { visitor(liquid); } },
            DrawerKind::Turret(value) => {
                for liquid in &value.liquid_draw { visitor(liquid); }
                for content in value.ammo_parts.keys() {
                    match content {
                        crate::ctype::ContentValue::Item(reference) | crate::ctype::ContentValue::Liquid(reference) | crate::ctype::ContentValue::Status(reference) => visitor(reference),
                        _ => {},
                    }
                }
            },
            _ => {},
        }
    }
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        match &self.kind {
            DrawerKind::Multi(multi) => {
                for drawer in &multi.drawers {
                    drawer.visit_block_refs(visitor);
                }
            }
            DrawerKind::Turret(turret) => {
                for content in turret.ammo_parts.keys() {
                    if let crate::ctype::ContentValue::Block(block) = content {
                        visitor(block);
                    }
                }
            }
            _ => {}
        }
    }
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
            DrawerKind::ArcSmelt(d) => d,
            DrawerKind::BlockParts(d) => d,
            DrawerKind::BlurSpin(d) => d,
            DrawerKind::Bubbles(d) => d,
            DrawerKind::Cells(d) => d,
            DrawerKind::Circles(d) => d,
            DrawerKind::CrucibleFlame(d) => d,
            DrawerKind::Cultivator(d) => d,
            DrawerKind::Default(d) => d,
            DrawerKind::Fade(d) => d,
            DrawerKind::Flame(d) => d,
            DrawerKind::Frames(d) => d,
            DrawerKind::GlowRegion(d) => d,
            DrawerKind::HeatInput(d) => d,
            DrawerKind::HeatOutput(d) => d,
            DrawerKind::HeatRegion(d) => d,
            DrawerKind::LiquidOutputs(d) => d,
            DrawerKind::LiquidRegion(d) => d,
            DrawerKind::LiquidTile(d) => d,
            DrawerKind::Multi(d) => d,
            DrawerKind::MultiWeave(d) => d,
            DrawerKind::Particles(d) => d,
            DrawerKind::Pistons(d) => d,
            DrawerKind::Plasma(d) => d,
            DrawerKind::Power(d) => d,
            DrawerKind::PulseShape(d) => d,
            DrawerKind::PumpLiquid(d) => d,
            DrawerKind::Region(d) => d,
            DrawerKind::Shape(d) => d,
            DrawerKind::SideRegion(d) => d,
            DrawerKind::SoftParticles(d) => d,
            DrawerKind::Spikes(d) => d,
            DrawerKind::Turret(d) => d,
            DrawerKind::WarmupRegion(d) => d,
            DrawerKind::Weave(d) => d,
        }
    }
    fn behavior_mut(&mut self) -> &mut dyn DrawBehavior {
        match &mut self.kind {
            DrawerKind::Block(d) => d,
            DrawerKind::ArcSmelt(d) => d,
            DrawerKind::BlockParts(d) => d,
            DrawerKind::BlurSpin(d) => d,
            DrawerKind::Bubbles(d) => d,
            DrawerKind::Cells(d) => d,
            DrawerKind::Circles(d) => d,
            DrawerKind::CrucibleFlame(d) => d,
            DrawerKind::Cultivator(d) => d,
            DrawerKind::Default(d) => d,
            DrawerKind::Fade(d) => d,
            DrawerKind::Flame(d) => d,
            DrawerKind::Frames(d) => d,
            DrawerKind::GlowRegion(d) => d,
            DrawerKind::HeatInput(d) => d,
            DrawerKind::HeatOutput(d) => d,
            DrawerKind::HeatRegion(d) => d,
            DrawerKind::LiquidOutputs(d) => d,
            DrawerKind::LiquidRegion(d) => d,
            DrawerKind::LiquidTile(d) => d,
            DrawerKind::Multi(d) => d,
            DrawerKind::MultiWeave(d) => d,
            DrawerKind::Particles(d) => d,
            DrawerKind::Pistons(d) => d,
            DrawerKind::Plasma(d) => d,
            DrawerKind::Power(d) => d,
            DrawerKind::PulseShape(d) => d,
            DrawerKind::PumpLiquid(d) => d,
            DrawerKind::Region(d) => d,
            DrawerKind::Shape(d) => d,
            DrawerKind::SideRegion(d) => d,
            DrawerKind::SoftParticles(d) => d,
            DrawerKind::Spikes(d) => d,
            DrawerKind::Turret(d) => d,
            DrawerKind::WarmupRegion(d) => d,
            DrawerKind::Weave(d) => d,
        }
    }
    pub fn prepare(&mut self) {
        self.behavior_mut().prepare();
    }
    pub fn spawn_effects(
        &self,
        context: &DrawContext<'_>,
        effects: &mut crate::entities::part::PartEffectContext<'_>,
    ) {
        self.behavior().spawn_effects(context, effects);
    }
    pub fn load(&mut self, block: &mut Block, regions: &dyn RegionSource) {
        self.behavior_mut().load(block, regions);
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
    /// Uses the exact turret state held by the caller, including a carried
    /// Building's DefensePayloadState. No live-world state lookup is needed.
    pub fn draw_with_turret(
        &self,
        context: &DrawContext<'_>,
        config: &TurretDefinition,
        state: &TurretBuild,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
    ) {
        match &self.kind {
            DrawerKind::Multi(multi) => {
                for drawer in &multi.drawers {
                    drawer.draw_with_turret(context, config, state, regions, draw, random);
                }
            }
            DrawerKind::Turret(turret) => turret.draw_turret(
                config,
                state,
                context.building,
                context.world,
                regions,
                draw,
            ),
            _ => self.draw(context, regions, draw, random),
        }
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
    pub fn draw_light_with_turret(
        &self,
        context: &DrawContext<'_>,
        config: &TurretDefinition,
        state: &TurretBuild,
        regions: &dyn RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        match &self.kind {
            DrawerKind::Multi(multi) => {
                for drawer in &multi.drawers {
                    drawer
                        .draw_light_with_turret(context, config, state, regions, lights, lighting);
                }
            }
            DrawerKind::Turret(turret) => turret.draw_turret_light(
                config,
                state,
                context.building,
                context.world,
                regions,
                lights,
                lighting,
            ),
            _ => self.draw_light(context, regions, lights, lighting),
        }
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
drawer_from!(Block:DrawBlock,ArcSmelt:DrawArcSmelt,BlockParts:DrawBlockParts,BlurSpin:DrawBlurSpin,Bubbles:DrawBubbles,Cells:DrawCells,Circles:DrawCircles,CrucibleFlame:DrawCrucibleFlame,Cultivator:DrawCultivator,Default:DrawDefault,Fade:DrawFade,Flame:DrawFlame,Frames:DrawFrames,GlowRegion:DrawGlowRegion,HeatInput:DrawHeatInput,HeatOutput:DrawHeatOutput,HeatRegion:DrawHeatRegion,LiquidOutputs:DrawLiquidOutputs,LiquidRegion:DrawLiquidRegion,LiquidTile:DrawLiquidTile,Multi:DrawMulti,MultiWeave:DrawMultiWeave,Particles:DrawParticles,Pistons:DrawPistons,Plasma:DrawPlasma,Power:DrawPower,PulseShape:DrawPulseShape,PumpLiquid:DrawPumpLiquid,Region:DrawRegion,Shape:DrawShape,SideRegion:DrawSideRegion,SoftParticles:DrawSoftParticles,Spikes:DrawSpikes,Turret:DrawTurret,WarmupRegion:DrawWarmupRegion,Weave:DrawWeave);
