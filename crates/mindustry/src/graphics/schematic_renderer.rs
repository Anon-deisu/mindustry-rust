// Source: core/src/mindustry/game/Schematics.java
// Source: core/src/mindustry/world/Block.java
//! Schematic framebuffer submissions and the shared construction-plan dispatcher.
//! Plans borrow the canonical content definitions; no tiles or buildings are placed.
use crate::{
    TeamId,
    arc::{
        math::{Mat, Mathf, Vec2, geom::QuadTree},
        util::Time,
    },
    core::World,
    entities::{UnitWorld, units::BuildPlan},
    game::{Schematic, SchematicHandle},
    graphics::{
        DrawList, Lod, Viewport,
        draw::{RegionSource, TextureRegion},
        unit_icons::RgbaImage,
    },
    input::input_handler::QueryEachable,
    world::{TILE_SIZE, draw::PlanContext},
};
use std::rc::Rc;

pub const SCHEMATIC_PADDING: i32 = 2;
pub const SCHEMATIC_RESOLUTION: i32 = 32;
pub const MAX_PREVIEWS_MOBILE: usize = 32;

/// Globals read by the original block plan methods, shared with the world renderer.
#[derive(Clone, Copy, Debug)]
pub struct PlanRenderOptions {
    pub player_team: Option<TeamId>,
    pub bridge_opacity: f32,
    pub laser_opacity: f32,
    pub lod: Lod,
}
impl Default for PlanRenderOptions {
    fn default() -> Self {
        Self {
            player_team: None,
            bridge_opacity: 0.75,
            laser_opacity: 0.5,
            lod: Lod::default(),
        }
    }
}

/// A plan-owned image (CanvasBlock), uploaded before consuming its draw commands.
pub struct PlanTexture {
    pub region: String,
    pub image: RgbaImage,
}

/// The two original passes. The desktop bridge composites the shadow texture
/// between these lists. Submission order is significant; neither list is Z sorted.
pub struct SchematicFrame {
    pub size: [u32; 2],
    pub shadow_crop: [u32; 2],
    pub shadow: DrawList,
    pub plans: DrawList,
    pub textures: Vec<PlanTexture>,
}

pub struct SchematicRenderer;
impl SchematicRenderer {
    pub fn size(schematic: &Schematic) -> [u32; 2] {
        [
            ((schematic.width + SCHEMATIC_PADDING) * SCHEMATIC_RESOLUTION) as u32,
            ((schematic.height + SCHEMATIC_PADDING) * SCHEMATIC_RESOLUTION) as u32,
        ]
    }

    pub fn prepare(
        schematic: &Schematic,
        world: &World,
        units: &UnitWorld,
        regions: &dyn RegionSource,
        options: PlanRenderOptions,
        texture_namespace: &str,
    ) -> SchematicFrame {
        let size = Self::size(schematic);
        let mut shadow = DrawList::new();
        for tile in &schematic.tiles {
            let block = world.resolve_block(&tile.block);
            // Java's integer division truncates toward zero, including even sizes.
            let offset = -(block.size - 1) / 2;
            for dx in 0..block.size {
                for dy in 0..block.size {
                    shadow.rect(
                        SCHEMATIC_PADDING as f32 / 2.0 + (tile.x as i32 + dx + offset) as f32,
                        SCHEMATIC_PADDING as f32 / 2.0 + (tile.y as i32 + dy + offset) as f32,
                        1.0,
                        1.0,
                    );
                }
            }
        }
        let plans: Vec<_> = schematic
            .tiles
            .iter()
            .map(|tile| {
                let mut plan = BuildPlan::configured(
                    tile.x as i32,
                    tile.y as i32,
                    tile.rotation as i32,
                    world.resolve_block(&tile.block),
                    tile.config.clone(),
                );
                plan.anim_scale = 1.0;
                plan.world_context = false;
                plan
            })
            .collect();
        let mut draw = DrawList::new();
        // Draw.proj().setOrtho(0, height, width, -height), expressed against the
        // backend's bottom-left pixel projection, then the original Draw.trans().
        let mut transform = Mat::new();
        transform
            .translate(0.0, size[1] as f32)
            .scale(1.0, -1.0)
            .scale(
                SCHEMATIC_RESOLUTION as f32 / TILE_SIZE,
                SCHEMATIC_RESOLUTION as f32 / TILE_SIZE,
            )
            .translate(TILE_SIZE * 1.5, TILE_SIZE * 1.5);
        draw.push_transform(transform);
        let mut renderer = PlanRenderer::new(world, units, regions, options, texture_namespace);
        let plan_refs: Vec<_> = plans.iter().collect();
        let query = QueryEachable::sequence(&plan_refs);
        for plan in &plans {
            renderer.draw_plan_region(plan, query, &mut draw);
        }
        for plan in &plans {
            renderer.draw_plan_config_top(plan, query, &mut draw);
        }
        draw.pop_transform();
        SchematicFrame {
            size,
            shadow_crop: [
                (schematic.width + SCHEMATIC_PADDING) as u32,
                (schematic.height + SCHEMATIC_PADDING) as u32,
            ],
            shadow,
            plans: draw,
            textures: renderer.textures,
        }
    }
}

/// Sized adapter lets existing block-family providers share a dynamic atlas.
pub struct PlanRegions<'a>(pub &'a dyn RegionSource);
impl RegionSource for PlanRegions<'_> {
    fn region(&self, name: &str) -> TextureRegion {
        self.0.region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.0.has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.0.is_found(region)
    }
}

pub struct PlanRenderer<'a> {
    pub world: &'a World,
    units: &'a UnitWorld,
    pub regions: PlanRegions<'a>,
    pub options: PlanRenderOptions,
    pub textures: Vec<PlanTexture>,
    texture_namespace: &'a str,
}
impl<'a> PlanRenderer<'a> {
    pub fn new(
        world: &'a World,
        units: &'a UnitWorld,
        regions: &'a dyn RegionSource,
        options: PlanRenderOptions,
        texture_namespace: &'a str,
    ) -> Self {
        Self {
            world,
            units,
            regions: PlanRegions(regions),
            options,
            textures: Vec::new(),
            texture_namespace,
        }
    }

    pub fn context(&self, plan: &BuildPlan) -> PlanContext<'a> {
        let block = self.world.resolve_block(plan.block.as_ref().unwrap());
        PlanContext {
            world: self.world,
            block,
            x: plan.x as f32 * TILE_SIZE + block.offset,
            y: plan.y as f32 * TILE_SIZE + block.offset,
            rotation: plan.rotation,
            plan_team: if plan.world_context {
                self.options.player_team
            } else {
                None
            },
            output_liquids: &[],
            liquid_output_directions: &[],
        }
    }

    /// This is the inherited Block implementation, not a replacement for a
    /// subclass provider. DrawDefault performs the original fullIcon/team pass.
    pub fn draw_default_plan_region(
        world: &World,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        plan_team: Option<TeamId>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        use crate::world::draw::{DrawBehavior, DrawDefault};
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        DrawDefault.draw_plan(
            &PlanContext {
                world,
                block,
                x: plan.draw_x(world),
                y: plan.draw_y(world),
                rotation: plan.rotation,
                plan_team: if plan.world_context { plan_team } else { None },
                output_liquids: &[],
                liquid_output_directions: &[],
            },
            regions,
            draw,
        );
        Self::draw_plan_config(world, plan, plans, regions, draw);
    }

    pub(crate) fn draw_plan_config(
        world: &World,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        crate::world::blocks::distribution::runtime::LogisticsRuntime::draw_plan_config(
            world, plan, regions, draw,
        );
        world
            .production
            .draw_plan_config(world, plan, plans, regions, draw);
    }

    pub fn draw_plan_region(
        &mut self,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        draw: &mut DrawList,
    ) {
        use crate::world::blocks::{
            distribution::runtime::LogisticsRuntime, logic::runtime::LogicDefinition,
        };
        let world = self.world;
        let regions = &self.regions;
        let team = if plan.world_context {
            self.options.player_team
        } else {
            None
        };
        if let Some(definition) = world
            .processors
            .definitions
            .get(&plan.block.as_ref().unwrap().object_id())
        {
            let config = definition.borrow();
            if let LogicDefinition::Canvas(canvas) = &*config {
                let region = format!("{}-canvas-{}", self.texture_namespace, self.textures.len());
                if let Some(pixmap) = canvas.draw_plan_region(
                    world.resolve_block(plan.block.as_ref().unwrap()),
                    plan,
                    plans,
                    &region,
                    regions,
                    draw,
                ) {
                    self.textures.push(PlanTexture {
                        region,
                        image: RgbaImage {
                            width: pixmap.width as u32,
                            height: pixmap.height as u32,
                            pixels: pixmap.rgba,
                        },
                    });
                    return;
                }
            }
        }
        if LogisticsRuntime::draw_plan_region(world, plan, plans, regions, draw, team)
            || world
                .production
                .draw_plan_region(world, plan, plans, team, regions, draw)
            || world
                .payloads
                .draw_plan_region(world, plan, plans, team, regions, draw)
            || world
                .defense
                .draw_plan_region(world, self.units, plan, plans, team, regions, draw)
            || world.environment.draw_plan_region(
                world,
                plan,
                plans,
                team,
                regions,
                draw,
                &mut |draw| Self::draw_default_plan_region(world, plan, plans, team, regions, draw),
            )
        {
            return;
        }
        Self::draw_default_plan_region(world, plan, plans, team, regions, draw);
    }

    pub fn draw_plan_config_top(
        &mut self,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        draw: &mut DrawList,
    ) {
        crate::world::blocks::distribution::runtime::LogisticsRuntime::draw_plan_config_top(
            self.world,
            plan,
            plans,
            &self.regions,
            draw,
            &self.options.lod,
            self.options.bridge_opacity,
            self.options.laser_opacity,
        );
    }

    pub(crate) fn mix_plan(draw: &mut DrawList, valid: bool, global_time: f32) {
        use crate::{
            arc::{graphics::Color, math::Mathf},
            graphics::Pal,
        };
        draw.mix = if valid {
            Color::WHITE
        } else {
            Pal::BREAK_INVALID
        };
        draw.mix.a = (if valid { 0.24 } else { 0.4 }) + Mathf::absin(global_time, 6.0, 0.28);
    }

    /// Block.drawPlan, shared by live builder ghosts and schematic placement.
    pub fn draw_plan(
        &mut self,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        valid: bool,
        alpha: f32,
        global_time: f32,
        draw: &mut DrawList,
    ) {
        draw.reset();
        if let Some(opacity) = self
            .world
            .environment
            .removal_plan_alpha(plan, valid, alpha)
        {
            draw.color.a = opacity;
        } else {
            Self::mix_plan(draw, valid, global_time);
            draw.color.a = alpha;
        }
        let previous = draw.scale;
        draw.scale = [previous[0] * plan.anim_scale, previous[1] * plan.anim_scale];
        self.draw_plan_region(plan, plans, draw);
        draw.scale = previous;
        draw.reset();
    }

    pub fn draw_other_player_plan(
        &mut self,
        plan: &BuildPlan,
        plans: QueryEachable<'_>,
        alpha: f32,
        global_time: f32,
        draw: &mut DrawList,
    ) {
        use crate::arc::graphics::Color;
        draw.mix = Color::WHITE;
        draw.mix.a = Mathf::absin(global_time, 6.0, 0.15);
        draw.color.a = alpha;
        let previous = draw.scale;
        draw.scale = [previous[0] * plan.anim_scale, previous[1] * plan.anim_scale];
        self.draw_plan_region(plan, plans, draw);
        draw.scale = previous;
        draw.reset();
    }

    /// InputHandler.drawOtherBuildPlans: the camera restricts submissions, not
    /// the owner's QueryEachable. Offscreen neighbors still affect autotiling.
    pub(crate) fn draw_other_player_plans<'p>(
        &mut self,
        tree: &QuadTree<usize>,
        plans: &'p mut [BuildPlan],
        view: Viewport,
        cursor: Vec2,
        time: &Time,
        draw: &mut DrawList,
    ) -> Option<&'p BuildPlan> {
        let world = self.world;
        let mut camera = view.bounds();
        camera.grow(TILE_SIZE * 2.0);
        let mut visible = tree.intersect(camera, &mut |i| plans[i].hitbox(world));
        visible.retain(|&i| plans[i].block.is_some() && !plans[i].is_done(world));
        for &i in &visible {
            let plan = &mut plans[i];
            plan.anim_scale = Mathf::lerp_delta(plan.anim_scale, 1.0, 0.2, time.delta);
        }

        // Keep the owner's original indices; neighbor queries use their own
        // windows, not the subset intersecting the camera.
        let plans: &[BuildPlan] = plans;
        let indexed: Vec<_> = plans.iter().collect();
        let all = QueryEachable::indexed(world, tree, &indexed);
        let mut overlapping = None;
        for i in visible {
            let plan = &plans[i];
            let hovered = plan.hitbox(world).contains_point(cursor);
            if hovered {
                overlapping = Some(plan);
            }
            self.draw_other_player_plan(
                plan,
                all,
                if hovered { 0.7 } else { 0.25 },
                time.global_time,
                draw,
            );
        }
        overlapping
    }
}

/// OrderedMap semantics with canonical Schematic reference identity. Retaining
/// the handle also prevents a deleted object's address from becoming a new key.
pub struct SchematicPreviewCache<T> {
    entries: Vec<(SchematicHandle, T)>,
    errored: Vec<SchematicHandle>,
    last_clear_time: i64,
}
impl<T> Default for SchematicPreviewCache<T> {
    fn default() -> Self {
        Self {
            entries: Vec::new(),
            errored: Vec::new(),
            last_clear_time: 0,
        }
    }
}
impl<T> SchematicPreviewCache<T> {
    pub fn get(&self, schematic: &SchematicHandle) -> Option<&T> {
        self.entries
            .iter()
            .find(|(key, _)| Rc::ptr_eq(key, schematic))
            .map(|(_, value)| value)
    }
    pub fn has_preview(&self, schematic: &SchematicHandle) -> bool {
        self.get(schematic).is_some()
    }
    pub fn insert(&mut self, schematic: SchematicHandle, value: T) {
        self.entries.push((schematic, value));
    }
    pub fn remove(&mut self, schematic: &SchematicHandle) -> Option<T> {
        let index = self
            .entries
            .iter()
            .position(|(key, _)| Rc::ptr_eq(key, schematic))?;
        Some(self.entries.remove(index).1)
    }
    pub fn errored(&self, schematic: &SchematicHandle) -> bool {
        self.errored.iter().any(|key| Rc::ptr_eq(key, schematic))
    }
    pub fn mark_errored(&mut self, schematic: SchematicHandle) {
        self.errored.push(schematic);
    }
    pub fn drain(&mut self) -> impl Iterator<Item = T> + '_ {
        self.errored.clear();
        self.drain_previews()
    }
    /// GPU invalidation does not retry previews that already failed or
    /// reset the timing of the next mobile eviction.
    pub fn drain_previews(&mut self) -> impl Iterator<Item = T> + '_ {
        self.entries.drain(..).map(|(_, value)| value)
    }
    /// The source loop tests the shrinking map's size on each iteration, rather
    /// than precomputing a removal count; keep that ordered eviction behavior.
    pub fn trim_mobile(&mut self, mobile: bool, now_millis: i64) -> Vec<T> {
        let mut removed = Vec::new();
        if mobile
            && now_millis - self.last_clear_time > 2_000
            && self.entries.len() > MAX_PREVIEWS_MOBILE
        {
            let mut index = 0;
            while index < self.entries.len() as i32 - MAX_PREVIEWS_MOBILE as i32 {
                removed.push(self.entries.remove(0).1);
                index += 1;
            }
            self.last_clear_time = now_millis;
        }
        removed
    }
}
