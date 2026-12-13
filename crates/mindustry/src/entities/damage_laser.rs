// Source: core/src/mindustry/entities/Damage.java
use super::bullet::{Bullet, BulletBuilding, BulletContext, BulletTarget, BulletType};
use crate::{
    EntityId, TeamId,
    arc::math::{
        Mathf, Vec2,
        geom::{Geometry, Intersector, Rect},
    },
    core::World,
};
use std::collections::HashSet;

#[derive(Clone, Copy)]
pub struct LineUnit {
    pub target: BulletTarget,
    pub hitbox: Rect,
    pub hittable: bool,
    pub check_target: bool,
}
pub trait LineDamageContext: BulletContext {
    fn line_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<LineUnit>;
    fn line_building_at(
        &self,
        x: i32,
        y: i32,
    ) -> Option<(crate::world::BuildingRef, BulletBuilding)>;
    fn line_building(&self, reference: &crate::world::BuildingRef) -> BulletBuilding;
    fn unit_collision(
        &mut self,
        unit: EntityId,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
    ) -> std::io::Result<()>;
}
/// The original length calculations only query world objects. Rendering uses
/// these same algorithms without inventing mutation hooks for a read-only view.
pub trait LineQueryContext {
    fn query_building_at(&self, x: i32, y: i32) -> Option<BulletBuilding>;
    fn query_building_collides(&mut self, bullet: &Bullet, building: EntityId) -> bool;
    fn query_aim_building(&self, tile: crate::TilePosition) -> Option<EntityId>;
    fn query_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<LineUnit>;
}
impl<T: LineDamageContext> LineQueryContext for T {
    fn query_building_at(&self, x: i32, y: i32) -> Option<BulletBuilding> {
        self.building_at(x, y)
    }
    fn query_building_collides(&mut self, bullet: &Bullet, building: EntityId) -> bool {
        self.building_collides(bullet, building)
    }
    fn query_aim_building(&self, tile: crate::TilePosition) -> Option<EntityId> {
        self.aim_building(tile)
    }
    fn query_units(&self, team: TeamId, rect: Rect, air: bool, ground: bool) -> Vec<LineUnit> {
        self.line_units(team, rect, air, ground)
    }
}
pub fn find_laser_length(context: &mut impl LineQueryContext, bullet: &Bullet, length: f32) -> f32 {
    let mut vector = Vec2::ZERO;
    vector.trns_exact(bullet.rotation(), length);
    let mut hit = None;
    World::raycast(
        World::to_tile(bullet.x),
        World::to_tile(bullet.y),
        World::to_tile(bullet.x + vector.x),
        World::to_tile(bullet.y + vector.y),
        |x, y| {
            if let Some(building) = context.query_building_at(x, y) {
                if building.target.team != Some(bullet.team) && building.absorb_lasers {
                    hit = Some(Vec2::new(x as f32 * 8.0, y as f32 * 8.0));
                    return true;
                }
            }
            false
        },
    );
    hit.map_or(length, |point| {
        Mathf::dst(bullet.x, bullet.y, point.x, point.y).max(6.0)
    })
}
pub fn find_pierce_length(
    context: &mut impl LineQueryContext,
    bullet: &Bullet,
    definition: &BulletType,
    pierce_cap: i32,
    laser: bool,
    length: f32,
) -> f32 {
    let mut vector = Vec2::ZERO;
    vector.trns_exact(bullet.rotation(), length);
    let start = Vec2::new(bullet.x, bullet.y);
    let end = Vec2::new(bullet.x + vector.x, bullet.y + vector.y);
    let mut rect = Rect::new(start.x, start.y, vector.x, vector.y);
    rect.normalize().grow(3.0);
    let mut max_distance = f32::INFINITY;
    let mut distances = Vec::new();
    if definition.collides_ground && definition.collides_tiles {
        World::raycast(
            World::to_tile(start.x),
            World::to_tile(start.y),
            World::to_tile(end.x),
            World::to_tile(end.y),
            |x, y| {
                if let Some(building) = context.query_building_at(x, y) {
                    if building.target.team != Some(bullet.team)
                        && context.query_building_collides(bullet, building.target.id)
                        && bullet.check_under_build_with_aim(
                            definition,
                            bullet
                                .aim_tile
                                .and_then(|tile| context.query_aim_building(tile)),
                            building,
                            x as f32 * 8.0,
                            y as f32 * 8.0,
                        )
                    {
                        let distance = Mathf::dst(
                            start.x,
                            start.y,
                            building.target.position.x,
                            building.target.position.y,
                        );
                        distances.push(distance);
                        if laser && building.absorb_lasers {
                            max_distance = max_distance.min(distance);
                            return true;
                        }
                    }
                }
                false
            },
        );
    }
    for unit in context.query_units(
        bullet.team,
        rect,
        definition.collides_air,
        definition.collides_ground,
    ) {
        if unit.check_target
            && unit.hittable
            && Intersector::intersect_segment_rectangle(start, end, unit.hitbox)
        {
            distances.push(Mathf::dst(
                start.x,
                start.y,
                unit.target.position.x,
                unit.target.position.y,
            ));
        }
    }
    distances.sort_by(f32::total_cmp);
    (if pierce_cap <= 0 || distances.len() < (pierce_cap as usize) {
        length
    } else {
        distances[pierce_cap as usize - 1].max(6.0)
    })
    .min(max_distance)
}
pub fn find_length(
    context: &mut impl LineQueryContext,
    bullet: &Bullet,
    definition: &BulletType,
    length: f32,
    laser: bool,
    pierce_cap: i32,
) -> f32 {
    if pierce_cap > 0 {
        find_pierce_length(context, bullet, definition, pierce_cap, laser, length)
    } else if laser {
        find_laser_length(context, bullet, length)
    } else {
        length
    }
}
pub fn collide_laser(
    context: &mut impl LineDamageContext,
    bullet: &mut Bullet,
    definition: &BulletType,
    length: f32,
    large: bool,
    laser: bool,
    pierce_cap: i32,
) -> std::io::Result<f32> {
    let result = find_pierce_length(context, bullet, definition, pierce_cap, laser, length);
    collide_line(
        context,
        bullet,
        definition,
        bullet.x,
        bullet.y,
        bullet.rotation(),
        result,
        large,
        laser,
        pierce_cap,
    )?;
    bullet.fdata = result;
    Ok(result)
}
#[derive(Clone)]
enum CollisionTarget {
    Unit(BulletTarget),
    Building(crate::world::BuildingRef),
}
#[derive(Clone)]
struct LineCollision {
    x: f32,
    y: f32,
    target: CollisionTarget,
}
pub fn collide_line(
    context: &mut impl LineDamageContext,
    bullet: &mut Bullet,
    definition: &BulletType,
    x: f32,
    y: f32,
    angle: f32,
    length: f32,
    large: bool,
    laser: bool,
    pierce_cap: i32,
) -> std::io::Result<()> {
    let length = find_length(context, bullet, definition, length, laser, pierce_cap);
    bullet.fdata = length;
    let mut vector = Vec2::ZERO;
    vector.trns_exact(angle, length);
    let start = Vec2::new(x, y);
    let end = Vec2::new(x + vector.x, y + vector.y);
    let mut blocks = HashSet::new();
    let mut collided = Vec::new();
    if definition.collides_ground && definition.collides_tiles {
        World::raycast_no_diagonal(
            World::to_tile(x),
            World::to_tile(y),
            World::to_tile(end.x),
            World::to_tile(end.y),
            |cx, cy| {
                if let Some((reference, building)) = context.line_building_at(cx, cy) {
                    let collide = context.building_collides_ref(bullet, &reference)
                        && bullet.check_under_build(
                            definition,
                            context,
                            building,
                            cx as f32 * 8.0,
                            cy as f32 * 8.0,
                        )
                        && ((building.target.team != Some(bullet.team)
                            && context.building_collides_ref(bullet, &reference))
                            || context.type_test_collision_ref(bullet, &reference))
                        && blocks.insert(building.tile_position);
                    if collide {
                        collided.push(LineCollision {
                            x: cx as f32 * 8.0,
                            y: cy as f32 * 8.0,
                            target: CollisionTarget::Building(reference),
                        });
                        for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                            let (tx, ty) = (cx + dx, cy + dy);
                            if context.tile_at(tx, ty).is_some()
                                && (large
                                    || Intersector::intersect_segment_rectangle(
                                        start,
                                        end,
                                        Rect::new(
                                            tx as f32 * 8.0 - 4.0,
                                            ty as f32 * 8.0 - 4.0,
                                            8.0,
                                            8.0,
                                        ),
                                    ))
                            {
                                if let Some((reference, other)) = context.line_building_at(tx, ty) {
                                    if bullet.check_under_build(
                                        definition,
                                        context,
                                        other,
                                        cx as f32 * 8.0,
                                        cy as f32 * 8.0,
                                    ) && blocks.insert(other.tile_position)
                                    {
                                        // Preserve the upstream neighbor X expression's mixed units.
                                        collided.push(LineCollision {
                                            x: dx as f32 + cx as f32 * 8.0,
                                            y: (dy + cy) as f32 * 8.0,
                                            target: CollisionTarget::Building(reference),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                false
            },
        );
    }
    let mut rect = Rect::new(x, y, vector.x, vector.y);
    rect.normalize().grow(6.0);
    for unit in context.line_units(
        bullet.team,
        rect,
        definition.collides_air,
        definition.collides_ground,
    ) {
        if unit.check_target && unit.hittable {
            let mut bounds = unit.hitbox;
            bounds.grow(6.0);
            if let Some(point) = Geometry::raycast_rect(x, y, end.x, end.y, bounds) {
                collided.push(LineCollision {
                    x: point.x,
                    y: point.y,
                    target: CollisionTarget::Unit(unit.target),
                });
            }
        }
    }
    collided.sort_by(|a, b| {
        Mathf::dst2(bullet.x, bullet.y, a.x, a.y)
            .total_cmp(&Mathf::dst2(bullet.x, bullet.y, b.x, b.y))
    });
    let mut count = 0;
    for collision in collided {
        if bullet.damage > 0.0 && (pierce_cap <= 0 || count < pierce_cap) {
            match collision.target {
                CollisionTarget::Unit(target) => {
                    context.unit_collision(target.id, bullet, collision.x, collision.y)?;
                    let target = context.target(target.id).unwrap();
                    bullet.collision(definition, context, target, collision.x, collision.y)?;
                    count += 1;
                }
                CollisionTarget::Building(reference) => {
                    let building = context.line_building(&reference);
                    let health = building.target.health.unwrap();
                    if building.target.team != Some(bullet.team)
                        && context.building_collides_ref(bullet, &reference)
                    {
                        context.building_collision_ref(bullet, &reference)?;
                        context.hit(bullet, definition, collision.x, collision.y)?;
                        count += 1;
                    }
                    if context.type_test_collision_ref(bullet, &reference) {
                        context.hit_tile_ref(
                            bullet,
                            definition,
                            &reference,
                            collision.x,
                            collision.y,
                            health,
                            false,
                        )?;
                    }
                }
            }
        }
    }
    Ok(())
}
