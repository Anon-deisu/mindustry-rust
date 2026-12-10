// Source: core/src/mindustry/graphics/FogRenderer.java
//! Exact framebuffer work for the static/dynamic fog passes. The backend keeps
//! the static texture between frames and composites using the original shader.
use super::{DrawList, Viewport, draw::Primitive};
use crate::{
    TeamId,
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::unit_world::UnitWorld,
    game::{
        Rules,
        fog_control::{FogControl, FogEvent},
    },
    world::meta::BlockFlag,
};

pub const FOG_ALPHA_GLSL: &str = "(1.0 - floor(color.r / 0.3) * 0.3) * step(color.r, 0.99)";

pub struct FogFrame {
    pub width: i32,
    pub height: i32,
    /// Coordinates are world units; projection is [0,width*8] x [0,height*8].
    pub dynamic: DrawList,
    /// Coordinates are tile units; projection is [0,width] x [0,height].
    pub static_update: Option<DrawList>,
    pub clear_static: bool,
    pub scissor: [i32; 4],
    pub dynamic_color: Color,
    pub static_color: Color,
    pub static_fog: bool,
}
impl FogFrame {
    /// Arc Draw.fbo viewport UV, in bottom-left texture coordinates. Static fog
    /// includes the upstream half-tile sampling offset, dynamic fog does not.
    pub fn uv(&self, view: Viewport, static_fog: bool) -> [f32; 4] {
        let offset = if static_fog { 4.0 } else { 0.0 };
        let x = view.x + offset;
        let y = view.y + offset;
        [
            (x - view.width / 2.0) / (self.width as f32 * 8.0),
            (y - view.height / 2.0) / (self.height as f32 * 8.0),
            (x + view.width / 2.0) / (self.width as f32 * 8.0),
            (y + view.height / 2.0) / (self.height as f32 * 8.0),
        ]
    }
}

#[derive(Default)]
pub struct FogRenderer {
    width: i32,
    height: i32,
    last_team: Option<TeamId>,
    events: Vec<FogEvent>,
}
impl FogRenderer {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn world_loaded(&mut self) {
        self.last_team = None;
        self.events.clear();
    }
    pub fn handle_event(&mut self, event: FogEvent) {
        self.events.push(event);
    }
    pub fn prepare(
        &mut self,
        world: &World,
        units: &UnitWorld,
        fog: &FogControl,
        rules: &Rules,
        team: TeamId,
    ) -> Option<FogFrame> {
        let discovered = fog.get_discovered(team)?;
        let resized = self.width != world.width() || self.height != world.height();
        self.width = world.width();
        self.height = world.height();
        let mut static_update = None;
        let mut clear_static = false;
        if rules.static_fog && self.last_team != Some(team) {
            let mut draw = DrawList::new();
            for i in 0..self.width * self.height {
                if discovered.get(i as usize) {
                    let x = i % self.width;
                    let y = i / self.width;
                    if x > 0 && y > 0 && x < self.width - 1 && y < self.height - 1 {
                        draw.rect(x as f32, y as f32, 1.0, 1.0);
                    }
                }
            }
            static_update = Some(draw);
            clear_static = true;
            self.last_team = Some(team);
        }
        let mut dynamic = DrawList::new();
        for build in world.buildings.values() {
            if build.team == team
                && world
                    .resolve_block(&build.block)
                    .flags
                    .contains(&BlockFlag::HasFogRadius)
            {
                poly(
                    &mut dynamic,
                    build.x,
                    build.y,
                    world.fog_radius(build.id) * 8.0,
                );
            }
        }
        // TeamData.units is populated from Groups.unit, not its ID lookup.
        // Resolve each group reference so reused IDs keep their own reveal.
        for reference in units.unit_group.copy() {
            let unit = units.resolve_ref(world, &reference, None);
            if unit.team == team {
                poly(
                    &mut dynamic,
                    unit.x,
                    unit.y,
                    units.resolve_unit_type(unit.type_ref()).fog_radius * 8.0,
                );
            }
        }
        if rules.static_fog && (resized || !self.events.is_empty()) {
            let draw = static_update.get_or_insert_with(DrawList::new);
            if resized {
                clear_static = true;
            }
            for event in &self.events {
                let mut offset = 0.0;
                if let Some(tile) = world.tile(event.x(), event.y()) {
                    let center = tile
                        .build_id()
                        .is_none_or(|id| world.buildings[&id].tile == tile.pos());
                    if world.resolve_block(&tile.block).size % 2 == 0 && center {
                        offset = 0.5;
                    }
                }
                poly(
                    draw,
                    event.x() as f32 + 0.5 + offset,
                    event.y() as f32 + 0.5 + offset,
                    event.radius() as f32 + 0.3,
                );
            }
            self.events.clear();
        }
        let dynamic_color = Color {
            a: if rules.dynamic_color.a.is_nan() {
                0.5
            } else {
                rules.dynamic_color.a.max(0.5)
            },
            ..rules.dynamic_color
        };
        Some(FogFrame {
            width: self.width,
            height: self.height,
            dynamic,
            static_update,
            clear_static,
            scissor: [1, 1, self.width - 2, self.height - 2],
            dynamic_color,
            static_color: Color {
                a: 1.0,
                ..rules.static_color
            },
            static_fog: rules.static_fog,
        })
    }
}
fn poly(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    draw.push(Primitive::Polygon(
        (0..20)
            .map(|i| {
                let angle = i as f32 * 360.0 / 20.0;
                [
                    x + Mathf::cos_deg(angle) * radius,
                    y + Mathf::sin_deg(angle) * radius,
                ]
            })
            .collect(),
    ));
}
