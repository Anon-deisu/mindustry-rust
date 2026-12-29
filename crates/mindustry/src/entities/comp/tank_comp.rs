// Source: core/src/mindustry/entities/comp/TankComp.java
use super::unit_comp::{Unit, UnitEvent};
use crate::{
    arc::math::{Mathf, Vec2, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    graphics::minimap_renderer::block_color,
    type_::UnitType,
    world::{
        TILE_SIZE,
        blocks::{construct_block::ConstructRuntime, defense::block_unit_world::damage_building_ref},
    },
};
use std::io;

impl Unit {
    pub(crate) fn update_tank_state(
        &mut self,
        def: &UnitType,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        let client = frame.services.net.client();
        if (self.walked || (client && self.hitbox.delta_len() >= 0.01))
            && !frame.services.headless
            && !crate::input::command_selection_queries::unit_in_fog(
                self,
                frame.players.player(frame.services.local_player_id.unwrap()).team,
                frame.fog,
                &frame.state.rules,
                frame.state.is_campaign(),
            )
        {
            self.tread_effect_time += delta;
            if self.tread_effect_time >= 6.0 && !def.tread_rects.is_empty() {
                let rear = def.tread_rects[0];
                let x = -(rear.x + rear.width / 2.0) / 4.0;
                let y = -(rear.y + rear.height / 2.0) / 4.0;
                for side in [-1.0, 1.0] {
                    let mut point = Vec2::new(x * side, y - rear.height / 2.0 / 4.0);
                    point.rotate(self.rotation - 90.0).add_xy(self.x, self.y);
                    if let Some(tile) = world.tile_world(point.x, point.y) {
                        def.emit_tread_dust(
                            world,
                            frame,
                            point,
                            self.rotation + 180.0,
                            block_color(world, tile, &tile.floor),
                        );
                    }
                }
                self.tread_effect_time = 0.0;
            }
            self.events.push(UnitEvent::SoundLoop {
                name: def.tank_move_sound.clone(),
                x: self.x,
                y: self.y,
                volume: def.tank_move_volume,
                pitch: 1.0,
            });
        }

        self.tank_last_deep_floor = None;
        if def.crush_fragile && !self.disarmed {
            for offset in Geometry::D8 {
                let Some(other) = world.build_world(
                    self.x + offset.x as f32 * TILE_SIZE,
                    self.y + offset.y as f32 * TILE_SIZE,
                ) else {
                    continue;
                };
                if other.team != self.team && world.resolve_block(&other.block).crush_fragile {
                    let target = other.object_ref();
                    damage_building_ref(
                        world,
                        combat,
                        &mut UnitCombatAccess::new(units),
                        frame,
                        &target,
                        Some(self.team),
                        None,
                        999_999_999.0,
                        Some(self),
                        None,
                        None,
                    )?;
                }
            }
        }

        let radius = (self.hit_size * 0.75 / TILE_SIZE).max(0.0) as i32;
        let total = (radius * 2 + 1) * (radius * 2 + 1);
        let mut solids = 0;
        let mut any_non_deep = false;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let tile = world.tile_world(
                    self.x + dx as f32 * TILE_SIZE,
                    self.y + dy as f32 * TILE_SIZE,
                );
                let Some(tile) = tile else {
                    solids += 1;
                    any_non_deep = true;
                    continue;
                };
                if world.solid(tile.x as i32, tile.y as i32) {
                    solids += 1;
                }
                if world.floor(&tile.floor).unwrap().is_deep() {
                    self.tank_last_deep_floor = Some(tile.floor.clone());
                } else {
                    any_non_deep = true;
                }
                // Damage uses the inner square only, and each tile is visited
                // in source order even if a multi-tile building was hit before.
                if def.crush_damage > 0.0
                    && !self.disarmed
                    && (self.walked || self.hitbox.delta_len() >= 0.01)
                    && dx.abs().max(dy.abs()) < radius
                {
                    let block = world.resolve_block(&tile.block);
                    let target = tile.build.as_ref().filter(|reference| {
                        world
                            .resolve_building_ref_with_detached(units, reference, &[], &[&*self], &[])
                            .team != self.team
                    });
                    if let Some(target) = target.cloned() {
                        let damage = def.crush_damage
                            * delta
                            * block.crush_damage_multiplier
                            * frame.state.rules.unit_damage(self.team)
                            * ((self.speed_multiplier - 1.0) / 5.0 + 1.0);
                        damage_building_ref(
                            world,
                            combat,
                            &mut UnitCombatAccess::new(units),
                            frame,
                            &target,
                            Some(self.team),
                            None,
                            damage,
                            Some(self),
                            None,
                            None,
                        )?;
                    } else if block.unit_move_breakable {
                        let tile_ref = tile.object_ref();
                        let block = tile.block.clone();
                        ConstructRuntime::deconstruct_finish_ref(
                            world,
                            &tile_ref,
                            block,
                            Some(self.unit_ref()),
                            combat,
                            &mut UnitCombatAccess::new(units),
                            frame,
                            Some(self),
                        )?;
                    }
                }
            }
        }
        if any_non_deep {
            self.tank_last_deep_floor = None;
        }
        self.tank_last_slowdown = Mathf::lerp(
            1.0,
            def.crawl_slowdown,
            Mathf::clamp(solids as f32 / total as f32 / def.crawl_slowdown_frac),
        );
        if self.walked || client {
            self.tread_time += self.hitbox.delta_len();
            self.walked = false;
        }
        Ok(())
    }
}
