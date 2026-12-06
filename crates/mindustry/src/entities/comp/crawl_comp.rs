// Source: core/src/mindustry/entities/comp/CrawlComp.java
use super::unit_comp::Unit;
use crate::{
    ctype::ContentRef,
    arc::math::{Angles, Mathf, Rand},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld, unit_combat_access::UnitCombatAccess},
    graphics::minimap_renderer::block_color,
    type_::UnitType,
    world::{TILE_SIZE, blocks::defense::block_unit_world::damage_building_ref},
};
use std::io;

#[derive(Clone, Debug)]
pub struct CrawlComp {
    pub last_deep_floor: Option<ContentRef>,
    pub last_crawl_slowdown: f32,
    pub segment_rot: f32,
    pub crawl_time: f32,
}

impl CrawlComp {
    pub fn new(random: &mut Rand) -> Self {
        Self {
            last_deep_floor: None,
            last_crawl_slowdown: 1.0,
            segment_rot: 0.0,
            crawl_time: random.random_max(100.0),
        }
    }

    pub fn add(&mut self, rotation: f32) {
        self.segment_rot = rotation;
    }

    pub fn floor_speed_multiplier(&self, unit: &Unit, def: &UnitType, world: &World) -> f32 {
        let air = world.block_ref(crate::content::Blocks::AIR);
        let floor_ref = if unit.is_flying() {
            air.clone()
        } else {
            world
                .tile_world(unit.x, unit.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone())
        };
        let floor = world.floor(&floor_ref).unwrap();
        Mathf::pow(
            if floor.is_deep() {
                0.45
            } else {
                floor.speed_multiplier
            },
            def.floor_multiplier,
        ) * unit.speed_multiplier
            * self.last_crawl_slowdown
    }

    pub fn update(
        unit: &mut Unit,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        if unit.moving() {
            let def = units.resolve_unit_type(unit.type_ref());
            unit.crawl.as_mut().unwrap().segment_rot = Angles::move_toward(
                unit.crawl.as_ref().unwrap().segment_rot,
                unit.rotation,
                def.segment_rot_speed * delta,
            );
            let radius = (unit.hit_size / TILE_SIZE * 2.0).max(0.0) as i32;
            let mut count = 0;
            let mut solids = 0;
            let mut deeps = 0;
            unit.crawl.as_mut().unwrap().last_deep_floor = None;
            for cx in -radius..=radius {
                for cy in -radius..=radius {
                    // Source compares squared offsets with radius, not radius squared.
                    if cx * cx + cy * cy <= radius {
                        count += 1;
                        let Some(tile) = world.tile_world(
                            unit.x + cx as f32 * TILE_SIZE,
                            unit.y + cy as f32 * TILE_SIZE,
                        ) else {
                            solids += 1;
                            continue;
                        };
                        let position = tile.pos();
                        if world.solid(tile.x as i32, tile.y as i32) {
                            solids += 1;
                        }
                        if world.floor(&tile.floor).unwrap().is_deep() {
                            deeps += 1;
                            unit.crawl.as_mut().unwrap().last_deep_floor = Some(tile.floor.clone());
                        }
                        let target = tile.build.as_ref().and_then(|reference| {
                            let building = world.resolve_building_ref_with_detached(
                                units,
                                reference,
                                &[],
                                &[&*unit],
                                &[],
                            );
                            (building.team != unit.team).then(|| reference.clone())
                        });
                        if let Some(target) = target {
                            let damage = units.resolve_unit_type(unit.type_ref()).crush_damage
                                * delta * frame.state.rules.unit_damage(unit.team);
                            damage_building_ref(
                                world,
                                combat,
                                &mut UnitCombatAccess::new(units),
                                frame,
                                &target,
                                Some(unit.team),
                                None,
                                damage,
                                Some(unit),
                                None,
                                None,
                            )?;
                        }
                        if Mathf::chance_delta(&mut world.rng, 0.025, delta) {
                            let tile = world.tile_at(position).unwrap();
                            frame.emit_position_effect(
                                world,
                                "crawlDust",
                                tile.worldx(),
                                tile.worldy(),
                                0.0,
                                block_color(world, tile, &tile.floor),
                            );
                        }
                    }
                }
            }
            if (deeps as f32 / count as f32) < 0.75 {
                unit.crawl.as_mut().unwrap().last_deep_floor = None;
            }
            let def = units.resolve_unit_type(unit.type_ref());
            unit.crawl.as_mut().unwrap().last_crawl_slowdown = Mathf::lerp_delta(
                1.0,
                def.crawl_slowdown,
                Mathf::clamp(solids as f32 / count as f32 / def.crawl_slowdown_frac),
                delta,
            );
        }
        let def = units.resolve_unit_type(unit.type_ref());
        let crawl = unit.crawl.as_mut().unwrap();
        crawl.segment_rot =
            Angles::clamp_range(crawl.segment_rot, unit.rotation, def.segment_max_rot);
        crawl.crawl_time += unit.hitbox.delta_len();
        Ok(())
    }
}
