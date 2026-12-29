// Source: core/src/mindustry/entities/Damage.java
use super::bullet::{Bullet, BulletBuilding, BulletContext, BulletTargetRef, BulletType};
use crate::{
    TeamId,
    arc::math::{
        Mathf, Vec2,
        geom::{Geometry, Intersector, Rect},
    },
    core::World,
    entities::{Unit, UnitRef},
    type_::UnitType,
    world::{Building, BuildingRef, TileRef},
};
use std::collections::HashSet;

pub trait LineDamageContext: BulletContext + LineQueryContext {
    fn unit_collision(
        &mut self,
        unit: &UnitRef,
        bullet: &mut Bullet,
        x: f32,
        y: f32,
    ) -> std::io::Result<()>;
}
/// Length queries are also used by the read-only rendering pass.
pub trait LineQueryContext {
    fn query_building_at(&self, x: i32, y: i32) -> Option<BulletBuilding>;
    fn query_building_collides(&mut self, bullet: &Bullet, building: &BuildingRef) -> bool;
    fn query_aim_building(&self, tile: &TileRef) -> Option<BuildingRef>;
    fn query_units(&self, team: TeamId, rect: Rect) -> Vec<UnitRef>;
    fn query_unit(&self, reference: &UnitRef) -> (&Unit, &UnitType);
}

pub fn find_absorber<'a>(
    world: &World,
    team: TeamId,
    x: f32,
    y: f32,
    end_x: f32,
    end_y: f32,
    mut building_at: impl FnMut(i32, i32) -> Option<&'a Building>,
) -> Option<BuildingRef> {
    let mut result = None;
    World::raycast_each_world(x, y, end_x, end_y, |tx, ty| {
        if let Some(building) = building_at(tx, ty)
            && building.team != team
            && world.resolve_block(&building.block).absorb_lasers
        {
            result = Some(building.object_ref());
            return true;
        }
        false
    });
    result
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
                if building.target.team != bullet.team && building.absorb_lasers {
                    hit = Some(Vec2::new(x as f32 * 8.0, y as f32 * 8.0));
                    return true;
                }
            }
            false
        },
    );
    hit.map_or(length, |point| {
        Mathf::max(6.0, Mathf::dst(bullet.x, bullet.y, point.x, point.y))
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
                    if building.target.team != bullet.team
                        && context.query_building_collides(bullet, &building.reference)
                        && bullet.check_under_build_with_aim(
                            definition,
                            bullet
                                .aim_tile
                                .as_ref()
                                .and_then(|tile| context.query_aim_building(tile)),
                            &building,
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
                            max_distance = Mathf::min(max_distance, distance);
                            return true;
                        }
                    }
                }
                false
            },
        );
    }
    for reference in context.query_units(bullet.team, rect) {
        let (unit, unit_type) = context.query_unit(&reference);
        let bounds = unit.hitbox.hitbox(unit.x, unit.y);
        if unit.check_target(definition.collides_air, definition.collides_ground)
            && unit.hittable(unit_type)
            && Intersector::intersect_segment_rectangle(start, end, bounds)
        {
            distances.push(Mathf::dst(unit.x, unit.y, start.x, start.y));
        }
    }
    distances.sort_by(f32::total_cmp);
    let pierce_length = if pierce_cap <= 0 || distances.len() < (pierce_cap as usize) {
        length
    } else {
        Mathf::max(6.0, distances[pierce_cap as usize - 1])
    };
    Mathf::min(pierce_length, max_distance)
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
pub fn linecast(
    context: &impl LineQueryContext,
    bullet: &Bullet,
    definition: &BulletType,
    x: f32,
    y: f32,
    angle: f32,
    length: f32,
) -> Option<BulletTargetRef> {
    let mut vector = Vec2::ZERO;
    vector.trns(angle, length);
    let (x2, y2) = (x + vector.x, y + vector.y);
    let mut building = None;
    if definition.collides_ground {
        World::raycast_each_world(x, y, x2, y2, |tx, ty| {
            if let Some(other) = context.query_building_at(tx, ty)
                && other.target.team != bullet.team
            {
                building = Some(other);
                return true;
            }
            false
        });
    }
    let mut rect = Rect::new(x, y, vector.x, vector.y);
    rect.normalize().grow(6.0);
    let mut target = None;
    let mut distance = 0.0;
    for reference in context.query_units(bullet.team, rect) {
        let (unit, unit_type) = context.query_unit(&reference);
        let next = Mathf::dst2(unit.x, unit.y, x, y);
        if (target.is_some() && next > distance)
            || !unit.check_target(definition.collides_air, definition.collides_ground)
            || !unit.targetable(unit_type, bullet.team)
        {
            continue;
        }
        let mut hitbox = unit.hitbox.hitbox(unit.x, unit.y);
        hitbox.grow(6.0);
        if Geometry::raycast_rect(x, y, x2, y2, hitbox).is_some() {
            target = Some(reference);
            distance = next;
        }
    }
    if let Some(building) = building {
        let position = building.target.position;
        if target.is_none() || Mathf::dst2(x, y, position.x, position.y) <= distance {
            return Some(BulletTargetRef::Building(building.reference));
        }
    }
    target.map(BulletTargetRef::Unit)
}

pub fn collide_point(
    context: &mut impl LineDamageContext,
    bullet: &mut Bullet,
    definition: &BulletType,
    x: f32,
    y: f32,
) -> std::io::Result<()> {
    let team = bullet.team;
    if definition.collides_ground
        && let Some(building) = context.building_at(World::to_tile(x), World::to_tile(y))
        && bullet.damage > 0.0
    {
        collide_building(context, bullet, definition, team, &building, x, y)?;
    }
    for reference in context.query_units(team, Rect::new(x - 0.5, y - 0.5, 1.0, 1.0)) {
        let (unit, unit_type) = context.query_unit(&reference);
        if unit.check_target(definition.collides_air, definition.collides_ground)
            && unit.hittable(unit_type)
        {
            context.unit_collision(&reference, bullet, x, y)?;
            bullet.collision(definition, context, &reference, x, y)?;
        }
    }
    Ok(())
}

fn collide_building(
    context: &mut impl LineDamageContext,
    bullet: &mut Bullet,
    definition: &BulletType,
    team: TeamId,
    building: &BulletBuilding,
    x: f32,
    y: f32,
) -> std::io::Result<bool> {
    let reference = &building.reference;
    let hit = building.target.team != team && context.building_collides(bullet, reference);
    if hit {
        context.building_collision(bullet, reference)?;
        context.hit(bullet, definition, x, y)?;
    }
    if context.type_test_collision(bullet, reference) {
        context.hit_tile(bullet, definition, reference, x, y, building.target.health, false)?;
    }
    Ok(hit)
}

struct LineCollision {
    x: f32,
    y: f32,
    target: BulletTargetRef,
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
    // Damage.collideLine receives the firing team by value, even if a wall reflects the hitter.
    let team = bullet.team;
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
                if let Some(building) = context.building_at(cx, cy) {
                    let collide = context.building_collides(bullet, &building.reference)
                        && bullet.check_under_build(
                            definition,
                            context,
                            &building,
                            cx as f32 * 8.0,
                            cy as f32 * 8.0,
                        )
                        && ((building.target.team != team
                            && context.building_collides(bullet, &building.reference))
                            || context.type_test_collision(bullet, &building.reference))
                        && blocks.insert(building.reference.pos());
                    if collide {
                        collided.push(LineCollision {
                            x: cx as f32 * 8.0,
                            y: cy as f32 * 8.0,
                            target: BulletTargetRef::Building(building.reference),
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
                                if let Some(other) = context.building_at(tx, ty) {
                                    if bullet.check_under_build(
                                        definition,
                                        context,
                                        &other,
                                        cx as f32 * 8.0,
                                        cy as f32 * 8.0,
                                    ) && blocks.insert(other.reference.pos())
                                    {
                                        // Preserve the upstream neighbor X expression's mixed units.
                                        collided.push(LineCollision {
                                            x: dx as f32 + cx as f32 * 8.0,
                                            y: (dy + cy) as f32 * 8.0,
                                            target: BulletTargetRef::Building(other.reference),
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
    for reference in context.query_units(team, rect) {
        let (unit, unit_type) = context.query_unit(&reference);
        if unit.check_target(definition.collides_air, definition.collides_ground)
            && unit.hittable(unit_type)
        {
            let mut bounds = unit.hitbox.hitbox(unit.x, unit.y);
            bounds.grow(6.0);
            if let Some(point) = Geometry::raycast_rect(x, y, end.x, end.y, bounds) {
                collided.push(LineCollision {
                    x: point.x,
                    y: point.y,
                    target: BulletTargetRef::Unit(reference),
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
                BulletTargetRef::Unit(reference) => {
                    context.unit_collision(&reference, bullet, collision.x, collision.y)?;
                    bullet.collision(definition, context, &reference, collision.x, collision.y)?;
                    count += 1;
                }
                BulletTargetRef::Building(reference) => {
                    let building = context.collision_building(&reference);
                    if collide_building(
                        context, bullet, definition, team, &building, collision.x, collision.y,
                    )? {
                        count += 1;
                    }
                }
            }
        }
    }
    Ok(())
}
