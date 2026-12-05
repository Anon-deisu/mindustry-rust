// Source: core/src/mindustry/entities/comp/MechComp.java
use super::unit_comp::Unit;
use crate::{
    arc::math::{Angles, Mathf, Vec2, geom::Geometry},
    core::{World, runtime_context::UnitFrameContext},
    entities::units::weapon_mount::WeaponEvent,
    type_::UnitType,
    ctype::ContentRef,
};

impl Unit {
    pub fn walk_extend(&self, definition: &UnitType, scaled: bool) -> f32 {
        let stride = definition.mech_stride;
        let mut raw = self.walk_time % (stride * 4.0);
        if scaled {
            return raw / stride;
        }
        if raw > stride * 3.0 {
            raw -= stride * 4.0;
        } else if raw > stride * 2.0 {
            raw = stride * 2.0 - raw;
        } else if raw > stride {
            raw = stride * 2.0 - raw;
        }
        raw
    }

    pub fn mech_rotate_move(&mut self, vector: Vec2, definition: &UnitType, delta: f32) {
        self.move_at(
            Vec2::new(
                Angles::trnsx(self.base_rotation, vector.len()),
                Angles::trnsy(self.base_rotation, vector.len()),
            ),
            definition.accel,
            delta,
        );
        if vector.len2() != 0.0 {
            self.base_rotation = Angles::move_toward(
                self.base_rotation,
                vector.angle(),
                definition.rotate_speed * delta.max(1.0),
            );
        }
    }

    pub fn approach(&mut self, vector: Vec2, definition: &UnitType, floor_speed: f32, delta: f32) {
        if (self.is_mech || self.entity_kind == crate::type_::UnitEntityKind::Tank)
            && !vector.is_zero_margin(0.001)
        {
            self.walked = true;
        }
        let acceleration = definition.accel * self.speed(definition, floor_speed);
        self.vel.approach_delta(vector, acceleration, delta);
    }

    pub fn update_mech(
        &mut self,
        definition: &UnitType,
        world: &mut World,
        client: bool,
        headless: bool,
        delta: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> Vec<WeaponEvent> {
        if self.walked || client || self.is_remote() {
            let length = self.hitbox.delta_len();
            self.base_rotation = Angles::move_toward(
                self.base_rotation,
                self.hitbox.delta_angle(),
                definition.base_rotate_speed
                    * Mathf::clamp(length / definition.speed / delta)
                    * delta,
            );
            self.walk_time += length;
            self.walked = false;
        }
        let extend = self.walk_extend(definition, false);
        let base = self.walk_extend(definition, true);
        let scaled = base % 1.0;
        let mut events = Vec::new();
        if !headless
            && scaled < self.walk_extension
            && base % 2.0 > 1.0
            && !self.is_flying()
            && !self.hidden_in_fog
        {
            let side = -Mathf::sign(extend);
            let width = self.hit_size / 2.0 * side as f32;
            let length = definition.mech_stride * 1.35;
            let x = self.x + Angles::trnsx_xy(self.base_rotation, length, width);
            let y = self.y + Angles::trnsy_xy(self.base_rotation, length, width);
            if definition.step_shake > 0.0 {
                events.push(WeaponEvent::Shake {
                    intensity: definition.step_shake,
                    duration: definition.step_shake,
                    x,
                    y,
                });
            }
            if definition.mech_step_particles {
                if let Some(tile) = world.tile_world(x, y) {
                    frame.emit_plain_effect(
                        &world.timers,
                        "unitLand",
                        x,
                        y,
                        self.hit_size / 8.0,
                        crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor),
                    );
                }
            }
            let pitch = definition.step_sound_pitch + world.rng.range(0.1);
            frame.services.sound_at(
                &mut world.rng,
                &definition.step_sound,
                x,
                y,
                pitch,
                definition.step_sound_volume,
            );
        }
        self.walk_extension = scaled;
        events
    }

    pub fn mech_drown_floor(
        &self,
        definition: &UnitType,
        world: &World,
    ) -> Option<ContentRef> {
        let air = world.block_ref(crate::content::Blocks::AIR);
        if self.hit_size >= 12.0 && self.is_grounded() && definition.can_drown {
            for offset in Geometry::D8 {
                let floor = world
                    .tile_world(
                        self.x + offset.x as f32 * 8.0,
                        self.y + offset.y as f32 * 8.0,
                    )
                    .map_or(&air, |tile| &tile.floor);
                if !world.floor(floor).unwrap().is_deep() {
                    return None;
                }
            }
        }
        Some(
            world
                .tile_world(self.x, self.y)
                .filter(|tile| tile.block == air)
                .map_or_else(|| air.clone(), |tile| tile.floor.clone()),
        )
    }
}
