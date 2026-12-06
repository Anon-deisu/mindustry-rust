// Source: core/src/mindustry/entities/comp/TankComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::{Mathf, Vec2, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitWorld, unit_combat_access::UnitCombatAccess},
    graphics::minimap_renderer::block_color,
    type_::UnitType,
    world::{
        TILE_SIZE,
        blocks::{construct_block::ConstructRuntime, defense::block_unit_world::damage_building_ref},
    },
};
use std::io;

impl Unit {
    pub fn update_tank(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        if (self.walked || (frame.services.net.client() && self.hitbox.delta_len() >= 0.01))
            && !frame.services.headless
            && !self.tank_in_fog_to_player(frame)
        {
            self.tread_effect_time += delta;
            let definition = units.resolve_unit_type(self.type_ref());
            if self.tread_effect_time >= 6.0 && !definition.tread_rects.is_empty() {
                let rect = &definition.tread_rects[0];
                let x_offset = -(rect.x + rect.width / 2.0) / 4.0;
                let y_offset = -(rect.y + rect.height / 2.0) / 4.0;
                for sign in [-1.0, 1.0] {
                    let mut offset = Vec2::new(x_offset * sign, y_offset - rect.height / 2.0 / 4.0);
                    offset.rotate(self.rotation - 90.0);
                    let (x, y) = (self.x + offset.x, self.y + offset.y);
                    // Effect.floorDustAngle reads the actual floor's tile color.
                    if let Some(tile) = world.tile_world(x, y) {
                        frame.emit_plain_effect(
                            &world.timers,
                            definition.tread_effect.as_deref().unwrap(),
                            x,
                            y,
                            self.rotation + 180.0,
                            block_color(world, tile, &tile.floor),
                        );
                    }
                }
                self.tread_effect_time = 0.0;
            }
            frame.services.sound_loop_at(
                &definition.tank_move_sound,
                self.x,
                self.y,
                definition.tank_move_volume,
                1.0,
            );
        }

        self.last_tank_deep_floor = None;
        let mut any_non_deep = false;
        if units.resolve_unit_type(self.type_ref()).crush_fragile && !self.disarmed {
            for offset in Geometry::D8 {
                let target = world
                    .tile_world(
                        self.x + offset.x as f32 * TILE_SIZE,
                        self.y + offset.y as f32 * TILE_SIZE,
                    )
                    .and_then(|tile| tile.build.as_ref())
                    .and_then(|reference| {
                        let other = world.resolve_building_ref_with_detached(
                            units, reference, &[], &[&*self], &[],
                        );
                        (other.team != self.team && world.resolve_block(&other.block).crush_fragile)
                            .then(|| reference.clone())
                    });
                if let Some(target) = target {
                    damage_building_ref(
                        world,
                        combat,
                        &mut UnitCombatAccess::new(units),
                        frame,
                        &target,
                        Some(self.team),
                        None,
                        999999999.0,
                        Some(self),
                        None,
                        None,
                    )?;
                }
            }
        }

        let radius = ((self.hit_size * 0.75 / TILE_SIZE) as i32).max(0);
        let total = (radius * 2 + 1) * (radius * 2 + 1);
        let mut solids = 0;
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let tile = world.tile_world(
                    self.x + dx as f32 * TILE_SIZE,
                    self.y + dy as f32 * TILE_SIZE,
                );
                if tile.is_none_or(|tile| world.solid(tile.x as i32, tile.y as i32)) {
                    solids += 1;
                }
                if let Some(tile) = tile.filter(|tile| world.floor(&tile.floor).unwrap().is_deep()) {
                    self.last_tank_deep_floor = Some(tile.floor.clone());
                } else {
                    any_non_deep = true;
                }
                let Some(tile) = tile else {
                    continue;
                };
                if units.resolve_unit_type(self.type_ref()).crush_damage > 0.0
                    && !self.disarmed
                    && (self.walked || self.hitbox.delta_len() >= 0.01)
                    && dx.abs().max(dy.abs()) <= radius - 1
                {
                    let target = tile.build.as_ref().and_then(|reference| {
                        let building = world.resolve_building_ref_with_detached(
                            units, reference, &[], &[&*self], &[],
                        );
                        (building.team != self.team).then(|| reference.clone())
                    });
                    if let Some(target) = target {
                        let damage = units.resolve_unit_type(self.type_ref()).crush_damage
                            * delta
                            * world.resolve_block(&tile.block).crush_damage_multiplier
                            * frame.state.rules.borrow().unit_damage(self.team)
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
                    } else if world.resolve_block(&tile.block).unit_move_breakable {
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
            self.last_tank_deep_floor = None;
        }
        let definition = units.resolve_unit_type(self.type_ref());
        self.last_tank_slowdown = Mathf::lerp(
            1.0,
            definition.crawl_slowdown,
            Mathf::clamp(solids as f32 / total as f32 / definition.crawl_slowdown_frac),
        );

        if self.walked || frame.services.net.client() {
            self.tread_time += self.hitbox.delta_len();
            self.walked = false;
        }
        Ok(())
    }

    pub fn tank_drown_floor(&self, definition: &UnitType) -> Option<ContentRef> {
        if self.is_grounded() && definition.can_drown {
            self.last_tank_deep_floor.clone()
        } else {
            None
        }
    }

    // UnitComp.inFogTo(player.team()) reads current visibility, not sync-hidden state.
    fn tank_in_fog_to_player(&self, frame: &UnitFrameContext<'_, '_>) -> bool {
        let viewer = frame.players.player(frame.services.local_player_id.unwrap()).team;
        if self.team == viewer || !frame.state.rules.borrow().fog {
            return false;
        }
        let visible = |x, y| {
            frame.fog.is_visible(
                Some(viewer), x, y, &frame.state.rules.borrow(), frame.state.is_campaign(),
            )
        };
        if self.hit_size <= 16.0 {
            !visible(self.x, self.y)
        } else {
            let distance = self.hit_size / 2.0;
            !Geometry::D8.into_iter().any(|offset| {
                visible(
                    self.x + offset.x as f32 * distance,
                    self.y + offset.y as f32 * distance,
                )
            })
        }
    }
}
