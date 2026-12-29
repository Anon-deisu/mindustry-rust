// Source: core/src/mindustry/entities/Lightning.java
use super::combat_world::{BulletSource, BulletSpawn, CombatContext};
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
    io,
    sync::atomic::{AtomicI32, Ordering},
};

static LAST_SEED: AtomicI32 = AtomicI32::new(0);
const MAX_CHAIN: usize = 8;
const HIT_RANGE: f32 = 30.0;

/// The original shares these fields across calls, including a lightning
/// projectile created from inside another chain's hitCreate.create().
#[derive(Default)]
pub(super) struct Lightning {
    random: Rand,
    hit: HashSet<EntityId>,
}
impl Lightning {
    pub(super) fn from_bullet(
        context: &mut CombatContext<'_, '_, '_, '_>,
        source: BulletSource<'_>,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) -> io::Result<()> {
        let bullet = source.get(context.combat);
        let team = bullet.team;
        let bullet_type = context.combat.bullet_types[bullet.type_id as usize]
            .lightning_type
            .unwrap_or_else(|| context.combat.special_bullets.unwrap().damage_lightning);
        Self::create(
            context, Some(source), bullet_type, team, color, damage, x, y, rotation, length,
        )
    }

    pub(super) fn create(
        context: &mut CombatContext<'_, '_, '_, '_>,
        hitter: Option<BulletSource<'_>>,
        bullet_type: ContentId,
        team: TeamId,
        color: Color,
        damage: f32,
        mut x: f32,
        mut y: f32,
        mut rotation: f32,
        length: i32,
    ) -> io::Result<()> {
        let seed = LAST_SEED.fetch_add(1, Ordering::Relaxed);
        context.combat.lightning.random.set_seed(seed as i64);
        context.combat.lightning.hit.clear();
        let mut lines = Vec::new();
        for _ in 0..length / 2 {
            let mut spawn = BulletSpawn::new(bullet_type, team, x, y, rotation);
            spawn.set_owner(
                hitter
                    .as_ref()
                    .and_then(|source| source.get(context.combat).owner.clone()),
            );
            // BulletType.create applies the owner's damage multiplier.
            spawn.damage = damage;
            context.create(spawn)?;
            lines.push(Vec2::new(
                x + context.world.rng.range(3.0),
                y + context.world.rng.range(3.0),
            ));
            if lines.len() > 1 {
                let from = lines[lines.len() - 2];
                let to = lines.last_mut().unwrap();
                let mut snapped = false;
                World::raycast_each_world(from.x, from.y, to.x, to.y, |tx, ty| {
                    if context.tile_building(tx, ty).is_some_and(|building| {
                        context.world.resolve_block(&building.block).insulated
                            && building.team != team
                    }) {
                        *to = Vec2::new(tx as f32 * 8.0, ty as f32 * 8.0);
                        snapped = true;
                    }
                    snapped
                });
                if snapped {
                    break;
                }
            }

            let definition = hitter.as_ref().map(|source| {
                &context.combat.bullet_types[source.get(context.combat).type_id as usize]
            });
            let hit = &context.combat.lightning.hit;
            let mut furthest = None;
            let mut distance = 0.0;
            if hit.len() < MAX_CHAIN {
                let rect = Rect::new(
                    x - HIT_RANGE / 2.0,
                    y - HIT_RANGE / 2.0,
                    HIT_RANGE,
                    HIT_RANGE,
                );
                for reference in context.units.enemy_units_in_rect(
                    context.world,
                    team,
                    rect,
                    context.detached.as_deref(),
                ) {
                    let unit = context.units.resolve_ref(
                        context.world,
                        &reference,
                        context.detached.as_deref(),
                    );
                    if hit.contains(&unit.id)
                        || definition
                            .is_some_and(|b| !unit.check_target(b.collides_air, b.collides_ground))
                    {
                        continue;
                    }
                    // Geometry.findFurthest retains the first unit at an equal distance.
                    let next = Mathf::dst2(unit.x, unit.y, x, y);
                    if furthest.is_none() || next > distance {
                        furthest = Some(unit);
                        distance = next;
                    }
                }
            }
            if definition.is_some_and(|b| b.pierce_cap > 0 && hit.len() as i32 >= b.pierce_cap) {
                break;
            }
            if let Some(target) = furthest.filter(|unit| unit.within(x, y, HIT_RANGE * 2.0)) {
                context.combat.lightning.hit.insert(target.id);
                x = target.x;
                y = target.y;
            } else {
                rotation += context.combat.lightning.random.range(20.0);
                x += Angles::trnsx(rotation, HIT_RANGE / 2.0);
                y += Angles::trnsy(rotation, HIT_RANGE / 2.0);
            }
        }
        context.frame.emit_effect_data(
            &context.world.timers,
            "lightning",
            x,
            y,
            rotation,
            color,
            Some(std::rc::Rc::new(lines)),
            None,
            None,
        );
        Ok(())
    }
}
