// Source: core/src/mindustry/entities/Lightning.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rand, Vec2, geom::Rect},
    },
    core::World,
};
use std::{
    collections::HashSet,
    sync::atomic::{AtomicI32, Ordering},
};

static LAST_SEED: AtomicI32 = AtomicI32::new(0);
#[derive(Clone, Copy, Debug)]
pub struct LightningTarget {
    pub id: EntityId,
    pub position: Vec2,
    pub flying: bool,
    pub grounded: bool,
}
#[derive(Clone, Debug)]
pub struct LightningBranch {
    pub bullet_type: ContentId,
    pub owner: Option<EntityId>,
    pub owner_unit: Option<super::unit_ref::UnitRef>,
    pub owner_building: Option<crate::world::BuildingRef>,
    pub owner_bullet: Option<super::entity_pool::EntityHandle>,
    pub team: TeamId,
    pub color: Color,
    pub damage: f32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub length: i32,
    pub hitter: bool,
    pub damage_multiplier: f32,
    pub collides_air: bool,
    pub collides_ground: bool,
    pub pierce_cap: i32,
}
pub trait LightningContext {
    fn create_damage_bullet(
        &mut self,
        branch: LightningBranch,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> std::io::Result<()>;
    fn jitter(&mut self, range: f32) -> f32;
    fn insulated_enemy(&self, team: TeamId, x: i32, y: i32) -> bool;
    fn nearby_enemy_units(&self, team: TeamId, rect: Rect) -> Vec<LightningTarget>;
    fn lightning_effect(&mut self, x: f32, y: f32, rotation: f32, color: Color, lines: Vec<Vec2>);
}
pub struct Lightning;
impl Lightning {
    pub fn create(
        context: &mut impl LightningContext,
        branch: LightningBranch,
    ) -> std::io::Result<()> {
        let seed = LAST_SEED.fetch_add(1, Ordering::Relaxed);
        Self::create_seeded(context, branch, seed)
    }
    pub fn create_seeded(
        context: &mut impl LightningContext,
        branch: LightningBranch,
        seed: i32,
    ) -> std::io::Result<()> {
        let mut random = Rand::new(seed as i64);
        let mut hit = HashSet::new();
        let mut lines = Vec::new();
        let (mut x, mut y, mut rotation) = (branch.x, branch.y, branch.rotation);
        for _ in 0..branch.length / 2 {
            context.create_damage_bullet(branch.clone(), x, y, rotation)?;
            lines.push(Vec2::new(x + context.jitter(3.0), y + context.jitter(3.0)));
            if lines.len() > 1 {
                let from = lines[lines.len() - 2];
                let to = lines[lines.len() - 1];
                let mut snapped = None;
                World::raycast(
                    World::to_tile(from.x),
                    World::to_tile(from.y),
                    World::to_tile(to.x),
                    World::to_tile(to.y),
                    |tx, ty| {
                        if context.insulated_enemy(branch.team, tx, ty) {
                            snapped = Some(Vec2::new(tx as f32 * 8.0, ty as f32 * 8.0));
                            true
                        } else {
                            false
                        }
                    },
                );
                if let Some(point) = snapped {
                    *lines.last_mut().unwrap() = point;
                    break;
                }
            }
            let mut candidates = Vec::new();
            if hit.len() < 8 {
                for unit in context
                    .nearby_enemy_units(branch.team, Rect::new(x - 15.0, y - 15.0, 30.0, 30.0))
                {
                    if !hit.contains(&unit.id)
                        && (!branch.hitter
                            || unit.flying && branch.collides_air
                            || unit.grounded && branch.collides_ground)
                    {
                        candidates.push(unit);
                    }
                }
            }
            if branch.hitter && branch.pierce_cap > 0 && hit.len() as i32 >= branch.pierce_cap {
                break;
            }
            let mut furthest = None;
            let mut distance = 0.0;
            for target in candidates {
                let next = Mathf::dst2(x, y, target.position.x, target.position.y);
                if furthest.is_none() || next > distance {
                    furthest = Some(target);
                    distance = next;
                }
            }
            if let Some(target) = furthest
                .filter(|target| Mathf::within(target.position.x, target.position.y, x, y, 60.0))
            {
                hit.insert(target.id);
                x = target.position.x;
                y = target.position.y;
            } else {
                rotation += random.range(20.0);
                x += Angles::trnsx(rotation, 15.0);
                y += Angles::trnsy(rotation, 15.0);
            }
        }
        context.lightning_effect(x, y, rotation, branch.color, lines);
        Ok(())
    }
}
