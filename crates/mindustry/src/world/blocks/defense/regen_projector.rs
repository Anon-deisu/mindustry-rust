// Source: core/src/mindustry/world/blocks/defense/RegenProjector.java
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
        structs::int_float_map::IntFloatMap,
    },
    graphics::{
        Drawf,
        draw::{DrawList, RegionSource, TextureRegion},
        light_renderer::{LightRenderer, Lighting},
        pal::Pal,
    },
    world::{
        Block, Building, BuildingRef,
        draw::{DrawContext, Drawer, PlanContext},
        meta::{BlockFlag, BlockGroup, env},
    },
};

#[derive(Debug)]
pub struct RegenProjector {
    pub range: i32,
    pub heal_percent: f32,
    pub optional_multiplier: f32,
    pub optional_use_time: f32,
    pub drawer: Drawer,
    pub effect_chance: f32,
    pub base_color: Color,
    pub effect: String,
}
impl RegenProjector {
    pub fn new(block: &mut Block) -> Self {
        block.solid = true;
        block.update = true;
        block.group = BlockGroup::Projectors;
        block.has_power = true;
        block.has_items = true;
        block.emit_light = true;
        block.suppressable = true;
        block.env_enabled |= env::SPACE;
        block.rotate_draw = false;
        block.flags = vec![BlockFlag::BlockRepair];
        block.ambient_sound = "loopRegen".into();
        block.ambient_sound_volume = 0.45;
        Self {
            range: 14,
            heal_percent: 12.0 / 60.0,
            optional_multiplier: 2.0,
            optional_use_time: 480.0,
            drawer: Drawer::default(),
            effect_chance: 0.003,
            base_color: Pal::ACCENT,
            effect: "regenParticle".into(),
        }
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn repair_time_seconds(&self) -> i32 {
        (1.0 / (self.heal_percent / 100.0) / 60.0) as i32
    }
    pub fn draw_plan_region(
        &self,
        context: &PlanContext<'_>,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        self.drawer.draw_plan(context, regions, draw);
    }
    pub fn icons(&self, block: &Block, regions: &dyn RegionSource) -> Vec<TextureRegion> {
        self.drawer.final_icons(block, regions)
    }
    pub fn load(&mut self, block: &mut Block, regions: &dyn RegionSource) {
        self.drawer.load(block, regions);
    }
}
/// Source static mendMap/lastUpdateFrame. Keep one instance across all RegenProjectors.
#[derive(Clone, Debug)]
pub struct RegenShared {
    pub mend_map: IntFloatMap,
    pub last_update_frame: i64,
}
impl Default for RegenShared {
    fn default() -> Self {
        Self {
            mend_map: IntFloatMap::new(),
            last_update_frame: -1,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct RegenTarget {
    pub pos: TilePosition,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    pub max_health: f32,
    pub block_health: f32,
    pub block_size: i32,
    pub heal_suppressed: bool,
}
impl RegenTarget {
    pub fn damaged(&self) -> bool {
        self.health < self.max_health - 0.001
    }
}
pub trait RegenContext {
    fn tile_changes(&self) -> i32;
    fn update_id(&self) -> i64;
    fn targets(&self, building: &Building, side: f32) -> Vec<BuildingRef>;
    fn target(&self, reference: &BuildingRef, source: &Building) -> RegenTarget;
    fn check_suppression(&mut self, building: &Building) -> bool;
    fn consume(&mut self, building: &mut Building);
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn random_range(&mut self, amount: f32) -> f32;
    fn effect(&mut self, effect: &str, x: f32, y: f32);
    /// world.build(pos) null-check, then heal(value) and recentlyHealed().
    fn heal_at(
        &mut self,
        pos: TilePosition,
        amount: f32,
        source: &mut Building,
    ) -> std::io::Result<()>;
}
#[derive(Clone, Debug)]
pub struct RegenProjectorBuild {
    pub targets: Vec<BuildingRef>,
    pub last_change: i32,
    pub warmup: f32,
    pub total_time: f32,
    pub optional_timer: f32,
    pub any_targets: bool,
    pub did_regen: bool,
}
impl Default for RegenProjectorBuild {
    fn default() -> Self {
        Self {
            targets: Vec::new(),
            last_change: -2,
            warmup: 0.0,
            total_time: 0.0,
            optional_timer: 0.0,
            any_targets: false,
            did_regen: false,
        }
    }
}
impl RegenProjectorBuild {
    pub fn should_consume(&self) -> bool {
        self.any_targets
    }
    pub fn update_targets(
        &mut self,
        building: &Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        context: &impl RegenContext,
    ) {
        self.targets = context.targets(
            building,
            definition.with_regen(|config| config.range) as f32 * 8.0,
        );
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        definition: &crate::world::Definition<super::runtime::DefenseBlock>,
        shared: &mut RegenShared,
        delta: f32,
        context: &mut impl RegenContext,
    ) -> std::io::Result<()> {
        if self.last_change != context.tile_changes() {
            self.last_change = context.tile_changes();
            self.update_targets(building, definition, context);
        }
        let target = if self.did_regen { 1.0 } else { 0.0 };
        self.warmup = Mathf::approach_delta(self.warmup, target, 1.0 / 70.0, delta);
        self.total_time += self.warmup * delta;
        self.did_regen = false;
        self.any_targets = false;
        if context.check_suppression(building) {
            return Ok(());
        }
        self.any_targets = self
            .targets
            .iter()
            .any(|reference| context.target(reference, building).damaged());
        if building.efficiency > 0.0 {
            self.optional_timer += building.edelta(delta) * building.optional_efficiency;
            if self.optional_timer >= definition.with_regen(|config| config.optional_use_time) {
                context.consume(building);
                self.optional_timer = 0.0;
            }
            let heal_amount = (1.0
                + (definition.with_regen(|config| config.optional_multiplier) - 1.0)
                    * building.optional_efficiency)
                * definition.with_regen(|config| config.heal_percent);
            for reference in &self.targets {
                let target = context.target(reference, building);
                if !target.damaged() || target.heal_suppressed {
                    continue;
                }
                self.did_regen = true;
                let value = shared.mend_map.get(target.pos);
                shared.mend_map.put(
                    target.pos,
                    Mathf::min(
                        Mathf::max(
                            value,
                            heal_amount * building.edelta(delta) * target.block_health / 100.0,
                        ),
                        target.block_health - target.health,
                    ),
                );
                if value <= 0.0
                    && context.chance_delta(
                        (definition.with_regen(|config| config.effect_chance)
                            * target.block_size as f32
                            * target.block_size as f32) as f64,
                        delta,
                    )
                {
                    let x = target.x + context.random_range(target.block_size as f32 * 4.0 - 1.0);
                    let y = target.y + context.random_range(target.block_size as f32 * 4.0 - 1.0);
                    context.effect(&definition.with_regen(|config| config.effect.clone()), x, y);
                }
            }
        }
        // Deliberately flush on the first unsuppressed projector, not at end of frame.
        if shared.last_update_frame != context.update_id() {
            shared.last_update_frame = context.update_id();
            for entry in shared.mend_map.entries() {
                context.heal_at(entry.key, entry.value, building)?;
            }
            shared.mend_map.clear();
        }
        Ok(())
    }
    pub fn draw(
        &self,
        block: &RegenProjector,
        context: &mut DrawContext<'_>,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
    ) {
        context.warmup = self.warmup;
        context.total_progress = self.total_time;
        block.drawer.draw(context, regions, draw, random);
    }
    /// Building.drawLight precedes the drawer light pass at the shared runtime dispatch.
    pub fn draw_light(
        &self,
        block: &RegenProjector,
        context: &mut DrawContext<'_>,
        regions: &dyn RegionSource,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        context.warmup = self.warmup;
        context.total_progress = self.total_time;
        block.drawer.draw_light(context, regions, lights, lighting);
    }
    pub fn draw_select(
        &self,
        building: &Building,
        block: &RegenProjector,
        targets: &[(&Building, &Block)],
        selection_region: &TextureRegion,
        time: f32,
        draw: &mut DrawList,
    ) {
        Drawf::dash_square(
            draw,
            block.base_color,
            building.x,
            building.y,
            block.range as f32 * 8.0,
        );
        let mut color = block.base_color;
        color.a = Mathf::absin(time, 4.0, 1.0);
        for (target, definition) in targets {
            Drawf::selected(
                draw,
                target.tile_x(),
                target.tile_y(),
                definition.size,
                definition.offset,
                color,
                selection_region,
            );
        }
    }
}
