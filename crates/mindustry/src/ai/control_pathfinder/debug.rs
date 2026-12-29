// Source: core/src/mindustry/ai/ControlPathfinder.java, UnitGroup.java
use super::{
    CLUSTER_SIZE, Cluster, ControlPathCost, ControlPathfinder, D4, MOVE_DIRS, OFFSETS,
    PathfindResult,
};
use crate::{
    TeamId,
    ai::{Pathfinder, UnitGroupRef},
    arc::{
        graphics::Color,
        math::{Mathf, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{UnitRef, UnitWorld, application_tasks::ApplicationTask},
    game::team::SHARDED,
    graphics::{DrawList, Drawf, Layer, Primitive, draw::align},
    world::TILE_SIZE,
};
use std::{
    rc::Rc,
    sync::atomic::{AtomicBool, Ordering},
};

pub static SHOW_DEBUG: AtomicBool = AtomicBool::new(false);

impl ControlPathfinder {
    pub fn show_debug() -> bool {
        SHOW_DEBUG.load(Ordering::Relaxed)
    }

    pub fn begin_graphics_frame(&mut self, frame: u64) {
        self.debug_steering = Self::show_debug() && frame % 30 == 0;
    }

    /// Trigger.draw: connections use the local team's ground graph, weights
    /// include every published field. Hover costs always use Team.sharded.
    pub fn draw_debug(
        &self,
        team: TeamId,
        paths: &Pathfinder,
        mouse: [f32; 2],
        ui_scale: f32,
        draw: &mut DrawList,
    ) {
        let saved = (draw.z, draw.color, draw.stroke);
        draw.z = Layer::OVERLAY_UI;
        draw.stroke = 1.0;
        for cx in 0..self.cluster_width {
            for cy in 0..self.cluster_height {
                if let Some(cluster) = self.get_cluster(team, ControlPathCost::Ground, cx, cy) {
                    cluster.draw_debug(draw, cx, cy);
                }
            }
        }
        let (mx, my) = (World::to_tile(mouse[0]), World::to_tile(mouse[1]));
        for field in self.field_list.borrow().iter() {
            let field = field.borrow();
            let mut hover = None;
            for (&index, values) in &field.fields {
                let cx = index % self.cluster_width;
                let cy = index / self.cluster_width;
                for y in 0..CLUSTER_SIZE {
                    for x in 0..CLUSTER_SIZE {
                        let value = values[(x + y * CLUSTER_SIZE) as usize];
                        let tx = x + cx * CLUSTER_SIZE;
                        let ty = y + cy * CLUSTER_SIZE;
                        draw.stroke = 0.8;
                        draw.color = Color::from_hsv(value as f32 * 3.0, 1.0, 1.0, 0.5);
                        draw.rect(
                            tx as f32 * TILE_SIZE - TILE_SIZE / 2.0,
                            ty as f32 * TILE_SIZE - TILE_SIZE / 2.0,
                            TILE_SIZE,
                            TILE_SIZE,
                        );
                        if mx == tx && my == ty {
                            hover = Some(value);
                        }
                    }
                }
            }
            // The last cluster may extend beyond the packed map.
            if let Some(value) = hover.filter(|v| *v > -100) {
                if let Some(&tile) = paths.tiles.get((mx + my * paths.width) as usize) {
                    let cost = field.cost.get_cost(SHARDED, tile);
                    Drawf::text(
                        draw,
                        &format!("{value} / {cost}"),
                        mouse[0],
                        mouse[1],
                        0.0,
                        Color::WHITE,
                        1.0,
                        align::CENTER,
                        ui_scale,
                    );
                }
            }
        }
        (draw.z, draw.color, draw.stroke) = saved;
    }
}

impl Cluster {
    fn portal_to_vec(&self, cx: i32, cy: i32, direction: usize, index: usize) -> [f32; 2] {
        let portal = self.portals[direction][index];
        let average = (portal.from + portal.to) as f32 / 2.0;
        let (dx, dy) = MOVE_DIRS[direction];
        let (ox, oy) = OFFSETS[direction];
        let (nx, ny) = D4[direction];
        [
            (dx as f32 * average
                + (cx * CLUSTER_SIZE) as f32
                + (ox * (CLUSTER_SIZE - 1)) as f32
                + nx as f32 / 2.0)
                * TILE_SIZE,
            (dy as f32 * average
                + (cy * CLUSTER_SIZE) as f32
                + (oy * (CLUSTER_SIZE - 1)) as f32
                + ny as f32 / 2.0)
                * TILE_SIZE,
        ]
    }

    fn draw_debug(&self, draw: &mut DrawList, cx: i32, cy: i32) {
        let size = CLUSTER_SIZE as f32 * TILE_SIZE;
        let x = cx as f32 * size - TILE_SIZE / 2.0;
        let y = cy as f32 * size - TILE_SIZE / 2.0;
        draw.color = Color::GRAY;
        draw.rect(x, y, size, 1.0);
        draw.rect(x, y + size, size, -1.0);
        draw.rect(x + size, y, -1.0, size);
        draw.rect(x, y, 1.0, size);
        for (direction, portals) in self.portals.iter().enumerate() {
            for (index, portal) in portals.iter().enumerate() {
                let center = self.portal_to_vec(cx, cy, direction, index);
                let width = TILE_SIZE * ((portal.from - portal.to).abs() + 1) as f32;
                let rotation = direction as f32 * 90.0 - 90.0;
                let mut points = Vec::with_capacity(30);
                for side in 0..30 {
                    let angle = side as f32 * (360.0 / 30.0);
                    let mut point = Vec2::ZERO;
                    point.trns_xy(
                        rotation,
                        width / 2.0 * Mathf::cos_deg(angle),
                        TILE_SIZE / 2.0 * Mathf::sin_deg(angle),
                    );
                    points.push([center[0] + point.x, center[1] + point.y]);
                }
                draw.color = Color::BROWN;
                draw.push(Primitive::Polyline {
                    points,
                    stroke: draw.stroke,
                    closed: true,
                });
                draw.color = Color::FOREST;
                for edge in &self.portal_connections[direction][index] {
                    let other =
                        self.portal_to_vec(cx, cy, edge.direction as usize, edge.portal as usize);
                    draw.line(center, other);
                }
            }
        }
    }
}

impl PathfindResult {
    pub(crate) fn debug_effects(&self, world: &World, frame: &mut UnitFrameContext<'_, '_>) {
        if let Some((x, y)) = self.debug_placement {
            frame.emit_position_effect(
                world,
                "placeBlock",
                x as f32 * TILE_SIZE,
                y as f32 * TILE_SIZE,
                1.0,
                Color::WHITE,
            );
        }
        if self.debug_target {
            frame.emit_position_effect(
                world,
                "breakBlock",
                self.destination.x,
                self.destination.y,
                1.0,
                Color::WHITE,
            );
        }
    }
}

/// The path and formation workers post these effects to Core.app.
#[derive(Clone)]
pub enum PathDebugTask {
    Boundary(i32, i32),
    Ray(UnitRef, Vec2, Vec2),
    Formation(UnitGroupRef, Vec2),
}
impl PathDebugTask {
    pub(crate) fn post(self, world: &World) {
        world.app_tasks.post(ApplicationTask::PathDebug(self));
    }
    pub(crate) fn run(
        self,
        world: &World,
        units: &UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        match self {
            Self::Boundary(x, y) => frame.emit_position_effect(
                world,
                "placeBlock",
                x as f32 * TILE_SIZE,
                y as f32 * TILE_SIZE,
                1.0,
                Color::WHITE,
            ),
            Self::Ray(reference, from, to) => {
                let unit = units.resolve_ref(world, &reference, None);
                frame.emit_effect_data(
                    &world.timers,
                    "debugLine",
                    unit.x,
                    unit.y,
                    0.0,
                    Color::GREEN,
                    Some(Rc::new(vec![from, to])),
                    None,
                    None,
                );
            }
            Self::Formation(group, destination) => {
                let group = group.borrow();
                for xy in group.positions.as_ref().unwrap().chunks_exact(2) {
                    frame.emit_position_effect(
                        world,
                        "placeBlock",
                        xy[0] + destination.x,
                        xy[1] + destination.y,
                        1.0,
                        Color::GREEN,
                    );
                }
            }
        }
    }
}
