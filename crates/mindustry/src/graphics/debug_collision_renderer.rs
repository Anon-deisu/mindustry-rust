// Source: core/src/mindustry/graphics/DebugCollisionRenderer.java
use crate::{
    arc::{graphics::Color, math::geom::Rect},
    asyncs::unit_physics::UNIT_COLLISION_RADIUS_SCALE,
    core::World,
    entities::{CombatWorld, UnitWorld, draw_group::DrawEntity},
    game::Rules,
    world::TILE_SIZE,
};

use super::{DrawList, Layer, Viewport, drawf::line_poly};

const EDGES: [[f32; 2]; 4] = [[1.0, -1.0], [1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0]];
const DIRECTIONS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

#[derive(Default)]
pub struct DebugCollisionRenderer {
    /// Vars.debugDrawAvoidance is a separate developer flag, initially false.
    /// The overlay reads the same published avoidance grid as pathfinding.
    pub draw_avoidance: bool,
}

impl DebugCollisionRenderer {
    pub fn draw(
        &self,
        world: &World,
        units: &mut UnitWorld,
        combat: &CombatWorld,
        rules: &Rules,
        editor: bool,
        view: Viewport,
        draw: &mut DrawList,
    ) {
        let camera = Rect::new(
            view.x - view.width / 2.0,
            view.y - view.height / 2.0,
            view.width,
            view.height,
        );
        let z = draw.z;
        draw.z = Layer::OVERLAY_UI;

        draw.color = Color {
            a: 0.3,
            ..Color::GREEN
        };
        world.draw_entities.each(|entity| {
            let (x, y, hit_size, clip_size) = match entity {
                DrawEntity::Unit(reference) => {
                    let unit = units.resolve_ref(world, &reference, None);
                    let definition = &units.unit_types[&unit.type_id];
                    (
                        unit.x,
                        unit.y,
                        unit.hit_size,
                        unit.clip_size(definition, world, rules, editor),
                    )
                }
                DrawEntity::Bullet(reference) => {
                    let bullet = combat.captured_bullet_ref(&reference);
                    (
                        bullet.x,
                        bullet.y,
                        bullet.hit_size,
                        combat.bullet_types[bullet.type_id as usize].draw_size,
                    )
                }
                _ => return,
            };
            if overlaps(camera, x, y, clip_size) {
                draw.rect(x - hit_size / 2.0, y - hit_size / 2.0, hit_size, hit_size);
            }
        });

        draw.stroke = 0.4;
        draw.color = Color::MAGENTA;
        let rx = ((view.width / TILE_SIZE / 2.0) as i32 + 1).clamp(0, world.width() / 2);
        let ry = ((view.height / TILE_SIZE / 2.0) as i32 + 1).clamp(0, world.height() / 2);
        for x in -rx..=rx {
            for y in -ry..=ry {
                let wx = World::to_tile(view.x) + x;
                let wy = World::to_tile(view.y) + y;
                let tile = world.tile(wx, wy);
                if tile.is_some() && world.solid(wx, wy) {
                    for (i, [dx, dy]) in DIRECTIONS.into_iter().enumerate() {
                        if world.tile(wx + dx, wy + dy).is_none() || !world.solid(wx + dx, wy + dy)
                        {
                            let current = EDGES[i];
                            let next = EDGES[(i + 1) % 4];
                            draw.line(
                                [
                                    wx as f32 * TILE_SIZE + current[0] * TILE_SIZE / 2.0,
                                    wy as f32 * TILE_SIZE + current[1] * TILE_SIZE / 2.0,
                                ],
                                [
                                    wx as f32 * TILE_SIZE + next[0] * TILE_SIZE / 2.0,
                                    wy as f32 * TILE_SIZE + next[1] * TILE_SIZE / 2.0,
                                ],
                            );
                        }
                    }
                }
                if self.draw_avoidance && tile.is_some() {
                    if let Some(avoidance) = units.ai.avoidance.get_avoidance() {
                        if avoidance[world.pack_array(wx, wy) as usize] != 0 {
                            // Source does not restore magenta in this loop: the
                            // later outlines retain the last avoidance color.
                            draw.color = Color {
                                a: 0.25,
                                ..Color::CYAN
                            };
                            draw.rect(
                                wx as f32 * TILE_SIZE - 4.0,
                                wy as f32 * TILE_SIZE - 4.0,
                                8.0,
                                8.0,
                            );
                        }
                    }
                }
            }
        }

        world.draw_entities.each(|entity| {
            if let DrawEntity::Unit(reference) = entity {
                let unit = units.resolve_ref(world, &reference, None);
                let definition = &units.unit_types[&unit.type_id];
                if overlaps(
                    camera,
                    unit.x,
                    unit.y,
                    unit.clip_size(definition, world, rules, editor),
                ) && !unit.is_flying()
                {
                    let rect = unit.hitbox.hitbox_tile(unit.x, unit.y);
                    // Lines.rect uses inward Fill.crect strips, not centered
                    // polyline strokes. Negative dimensions are intentional.
                    draw.rect(rect.x, rect.y, rect.width, draw.stroke);
                    draw.rect(rect.x, rect.y + rect.height, rect.width, -draw.stroke);
                    draw.rect(rect.x + rect.width, rect.y, -draw.stroke, rect.height);
                    draw.rect(rect.x, rect.y, draw.stroke, rect.height);
                }
            }
        });

        draw.stroke = 0.5;
        draw.color = Color {
            a: 0.5,
            ..Color::RED
        };
        world.draw_entities.each(|entity| {
            if let DrawEntity::Unit(reference) = entity {
                let unit = units.resolve_ref(world, &reference, None);
                let definition = &units.unit_types[&unit.type_id];
                if overlaps(
                    camera,
                    unit.x,
                    unit.y,
                    unit.clip_size(definition, world, rules, editor),
                ) {
                    let radius = unit.hit_size * UNIT_COLLISION_RADIUS_SCALE;
                    line_poly(
                        draw,
                        unit.x,
                        unit.y,
                        11 + (radius * 0.4) as i32,
                        radius,
                        0.0,
                    );
                }
            }
        });
        draw.reset();
        draw.z = z;
    }
}

fn overlaps(camera: Rect, x: f32, y: f32, size: f32) -> bool {
    camera.overlaps(Rect::new(x - size / 2.0, y - size / 2.0, size, size))
}
