// Source: core/src/mindustry/entities/Damage.java
use crate::{
    EntityId, TeamId,
    arc::{
        math::{Mathf, Point2},
        structs::IntFloatMap,
    },
};

pub fn apply_armor(damage: f32, armor: f32) -> f32 {
    let reduced = damage - armor;
    let minimum = 0.1 * damage;
    if reduced.is_nan() || minimum.is_nan() {
        f32::NAN
    } else {
        reduced.max(minimum)
    }
}
pub fn calculate_damage(distance: f32, radius: f32, damage: f32) -> f32 {
    let scaled = if radius <= 0.00001 {
        1.0
    } else {
        Mathf::lerp(1.0 - distance / radius, 1.0, 0.4)
    };
    damage * scaled
}

/// A snapshot of the fields used by the original tile explosion algorithm.
#[derive(Clone, Copy, Debug)]
pub struct ExplosionBuilding {
    pub id: EntityId,
    pub team: TeamId,
    pub size: i32,
    pub health: f32,
}
pub trait TileDamageWorld {
    fn width(&self) -> i32;
    fn height(&self) -> i32;
    fn building_at(&self, x: i32, y: i32) -> Option<ExplosionBuilding>;
    fn damage_building(
        &mut self,
        building: EntityId,
        source: Option<crate::entities::entity_pool::EntityHandle>,
        team: Option<TeamId>,
        damage: f32,
    ) -> std::io::Result<()>;
}

/// Executes the callback that Java queues with Time.run(0): the caller schedules it after this tick.
pub fn tile_damage(
    world: &mut impl TileDamageWorld,
    damages: &mut IntFloatMap,
    team: Option<TeamId>,
    tx: i32,
    ty: i32,
    base_radius: f32,
    damage: f32,
    source: Option<crate::entities::entity_pool::EntityHandle>,
) -> std::io::Result<()> {
    let x = tx.clamp(-100, world.width() + 100);
    let y = ty.clamp(-100, world.height() + 100);
    if let Some(building) = world.building_at(x, y) {
        if Some(building.team) != team && building.size > 1 && building.health > damage {
            world.damage_building(
                building.id,
                source,
                team,
                damage * (building.size as f32).min(base_radius * 0.4),
            )?;
            return Ok(());
        }
    }
    let radius = base_radius.min(100.0);
    let radius_squared = radius * radius;
    let rays = Mathf::ceil(radius * 2.0 * Mathf::PI);
    let spacing = std::f64::consts::PI * 2.0 / rays as f64;
    damages.clear();
    for ray in 0..=rays {
        let mut dealt = 0.0;
        let (mut start_x, mut start_y) = (x, y);
        let end_x = x + ((spacing * ray as f64).cos() * radius as f64) as i32;
        let end_y = y + ((spacing * ray as f64).sin() * radius as f64) as i32;
        let x_dist = (end_x - start_x).abs();
        let y_dist = -(end_y - start_y).abs();
        let x_step = if start_x < end_x { 1 } else { -1 };
        let y_step = if start_y < end_y { 1 } else { -1 };
        let mut error = x_dist + y_dist;
        while start_x != end_x || start_y != end_y {
            if let Some(building) = world.building_at(start_x, start_y) {
                if Some(building.team) != team {
                    let mult = (1.0
                        - Mathf::dst2(start_x as f32, start_y as f32, x as f32, y as f32)
                            / radius_squared
                        + 0.6)
                        / 1.6;
                    let next = damage * mult - dealt;
                    let position = Point2::pack(start_x, start_y);
                    let previous = damages.get(position);
                    let amount = if previous.is_nan() || next.is_nan() {
                        f32::NAN
                    } else {
                        previous.max(next)
                    };
                    damages.put(position, amount);
                    dealt += building.health;
                    if next - dealt <= 0.0 {
                        break;
                    }
                }
            }
            if 2 * error - y_dist > x_dist - 2 * error {
                error += y_dist;
                start_x += x_step;
            } else {
                error += x_dist;
                start_y += y_step;
            }
        }
    }
    for entry in damages.entries() {
        let x = Point2::x(entry.key) as i32;
        let y = Point2::y(entry.key) as i32;
        if let Some(building) = world.building_at(x, y) {
            world.damage_building(building.id, source.clone(), team, entry.value)?;
        }
    }
    Ok(())
}

pub fn complete_damage(
    world: &mut impl TileDamageWorld,
    team: Option<TeamId>,
    x: f32,
    y: f32,
    radius: f32,
    damage: f32,
) -> std::io::Result<()> {
    let radius_tiles = (radius / 8.0) as i32;
    // Math.round(float) rounds the quotient, without an intermediate f32 addition.
    let tile_x = ((x / 8.0) as f64 + 0.5).floor() as i32;
    let tile_y = ((y / 8.0) as f64 + 0.5).floor() as i32;
    for dx in -radius_tiles..=radius_tiles {
        for dy in -radius_tiles..=radius_tiles {
            if let Some(building) = world.building_at(tile_x + dx, tile_y + dy) {
                if (team.is_none() || Some(building.team) != team)
                    && dx * dx + dy * dy <= radius_tiles * radius_tiles
                {
                    world.damage_building(building.id, None, team, damage)?;
                }
            }
        }
    }
    Ok(())
}
