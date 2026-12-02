// Source: core/src/mindustry/entities/units/AIController.java
use super::{unit_controller::UnitController, weapon_mount::WeaponTargetId};
use crate::{
    EntityId,
    ai::types::AiContext,
    arc::math::{Angles, Mathf, Rand, Vec2},
    entities::{comp::unit_comp::Unit, predict::Predict},
    type_::{UnitType, unit_type::UnitEntityKind},
};

pub const ROTATE_BACK_TIMER: f32 = 300.0;

#[derive(Clone, Debug)]
pub struct AIController {
    pub unit_id: Option<EntityId>,
    pub timers: [f32; 4],
    pub no_target_time: f32,
    pub target: Option<WeaponTargetId>,
    pub bomber_target: Option<WeaponTargetId>,
    pub turning_away: bool,
}
impl AIController {
    pub fn new(unit: EntityId, time: f32, random: &mut Rand) -> Self {
        Self {
            unit_id: Some(unit),
            timers: [
                time - random.random_max(40.0),
                time - random.random_max(60.0),
                0.0,
                0.0,
            ],
            no_target_time: 0.0,
            target: None,
            bomber_target: None,
            turning_away: false,
        }
    }
    pub fn keep_state(&self) -> bool {
        false
    }
    pub fn stop_shooting(&self, unit: &mut Unit) {
        for mount in &mut unit.mounts {
            mount.shoot = false;
        }
    }
    pub fn target_invalidated(&mut self, time: f32) {
        self.timers[0] = time + 1.0;
    }
    pub fn retarget(&mut self, time: f32) -> bool {
        let interval = if self.target.is_none() { 40.0 } else { 90.0 };
        if time - self.timers[0] >= interval || time < self.timers[0] {
            self.timers[0] = time;
            true
        } else {
            false
        }
    }
    pub fn update_visuals(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if unit.is_flying() {
            if definition.wobble {
                unit.wobble(context.time, context.delta);
            }
            unit.look_at(unit.pref_rotation(definition), definition, context.delta);
        }
    }
    pub fn update_targeting(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        if !definition.weapons.is_empty() {
            self.update_weapons(unit, definition, context);
        }
    }
    pub fn update_weapons(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) {
        let rotation = unit.rotation - 90.0;
        let retarget = self.retarget(context.time);
        if retarget {
            self.target = context.find_target(
                unit.team,
                unit.x,
                unit.y,
                definition.range,
                definition.target_air,
                definition.target_ground,
                definition.target_under_blocks,
            );
        }
        self.no_target_time += context.delta;
        if context.invalid(self.target, unit.team, unit.x, unit.y, f32::MAX) {
            if self
                .target
                .is_some_and(|id| context.target(id).is_none_or(|target| !target.valid))
            {
                self.target_invalidated(context.time);
            }
            self.target = None;
        } else {
            self.no_target_time = 0.0;
        }
        unit.is_shooting = false;
        for index in 0..unit.mounts.len() {
            let weapon = &definition.weapons[unit.mounts[index].weapon_index];
            let bullet = &context.combat.bullet_types[weapon.bullet as usize];
            let range = weapon.range(&context.combat.bullet_types);
            if !weapon.controllable || weapon.no_attack {
                continue;
            }
            if !weapon.ai_controllable {
                unit.mounts[index].rotate = false;
                continue;
            }
            let mount_x = unit.x + Angles::trnsx_xy(rotation, weapon.x, weapon.y);
            let mount_y = unit.y + Angles::trnsy_xy(rotation, weapon.x, weapon.y);
            let mount = &mut unit.mounts[index];
            if definition.single_target {
                mount.target = self.target;
            } else {
                if retarget {
                    mount.target = context.find_target(
                        unit.team,
                        mount_x,
                        mount_y,
                        range,
                        bullet.collides_air,
                        bullet.collides_ground,
                        definition.target_under_blocks,
                    );
                }
                if context.invalid(mount.target, unit.team, mount_x, mount_y, range) {
                    mount.target = None;
                }
            }
            let mut shoot = false;
            if let Some(target) = mount.target.and_then(|id| context.target(id)) {
                shoot = Mathf::within(
                    target.position.x,
                    target.position.y,
                    mount_x,
                    mount_y,
                    range + target.hit_size / 2.0,
                );
                if definition.auto_drop_bombs && !shoot {
                    if self
                        .bomber_target
                        .and_then(|id| context.target(id))
                        .is_none_or(|target| {
                            !target.valid
                                || !Mathf::within(
                                    target.position.x,
                                    target.position.y,
                                    unit.x,
                                    unit.y,
                                    unit.hit_size / 2.0 + target.hit_size / 2.0,
                                )
                        })
                    {
                        self.bomber_target = context.find_target(
                            unit.team,
                            unit.x,
                            unit.y,
                            unit.hit_size,
                            false,
                            true,
                            true,
                        );
                    }
                    shoot = self.bomber_target.is_some();
                }
                let aim = Predict::intercept_moving(
                    Vec2::new(unit.x, unit.y),
                    Vec2::new(unit.delta_x, unit.delta_y),
                    target.position,
                    target.delta,
                    Vec2::new(0.0, 0.0),
                    bullet.keep_velocity,
                    bullet.speed,
                    context.delta,
                );
                mount.aim_x = aim.x;
                mount.aim_y = aim.y;
            }
            mount.shoot = shoot;
            mount.rotate = shoot;
            unit.is_shooting |= mount.shoot;
            if mount.target.is_none()
                && !shoot
                && !Angles::within(mount.rotation, weapon.base_rotation, 0.01)
                && self.no_target_time >= ROTATE_BACK_TIMER
            {
                mount.rotate = true;
                mount.aim_x = mount_x + Angles::trnsx(unit.rotation + weapon.base_rotation, 5.0);
                mount.aim_y = mount_y + Angles::trnsy(unit.rotation + weapon.base_rotation, 5.0);
            }
            if shoot {
                unit.aim_x = mount.aim_x;
                unit.aim_y = mount.aim_y;
            }
        }
    }
    pub fn face_target(&self, unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        if definition.omni_movement || definition.constructor == UnitEntityKind::Mech {
            if !context.invalid(self.target, unit.team, unit.x, unit.y, definition.range)
                && definition.face_target
                && !definition.weapons.is_empty()
            {
                let target = context.target(self.target.unwrap()).unwrap();
                let bullet = &context.combat.bullet_types[definition.weapons[0].bullet as usize];
                let aim = Predict::intercept_moving(
                    Vec2::new(unit.x, unit.y),
                    Vec2::new(unit.delta_x, unit.delta_y),
                    target.position,
                    target.delta,
                    Vec2::new(0.0, 0.0),
                    bullet.keep_velocity,
                    bullet.speed,
                    context.delta,
                );
                unit.look_at(
                    Angles::angle_between(unit.x, unit.y, aim.x, aim.y),
                    definition,
                    context.delta,
                );
            } else if unit.moving() {
                unit.look_at(unit.vel.angle(), definition, context.delta);
            }
        }
    }
    pub fn face_movement(&self, unit: &mut Unit, definition: &UnitType, delta: f32) {
        if (definition.omni_movement || definition.constructor == UnitEntityKind::Mech)
            && unit.moving()
        {
            unit.look_at(unit.vel.angle(), definition, delta);
        }
    }
    pub fn pref_speed(&self, unit: &Unit, definition: &UnitType, context: &AiContext<'_>) -> f32 {
        unit.speed(
            definition,
            unit.floor_speed_multiplier(definition, context.world),
        )
    }
    pub fn pathfind(
        &self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        field: u8,
        stop_at_target_tile: bool,
        avoidance: bool,
    ) {
        let Some(tile) = context.world.tile_world(unit.x, unit.y) else {
            return;
        };
        let cost = crate::ai::types::path_cost(definition.flowfield_path_type);
        let status_damage = |id: crate::ContentId| context.units.status_effects[id as usize].damage;
        let building_solid =
            |building: &crate::world::Building| context.world.block(building.block).solid;
        let adapter = crate::ai::WorldPathAdapter {
            world: context.world,
            rules: &context.state.rules,
            status_damage: &status_damage,
            building_solid: &building_solid,
        };
        let avoid = if avoidance
            && unit.collision_layer(definition) == crate::asyncs::physics_process::LAYER_GROUND
        {
            context.avoidance.map(|grid| (grid, unit.id as i32))
        } else {
            None
        };
        let next = adapter.next_tile(
            &context.paths.pathfinder,
            unit.team,
            cost,
            field,
            tile,
            true,
            avoid,
        );
        if (tile.pos() == next.pos() && stop_at_target_tile)
            || !unit.can_pass(next.x as i32, next.y as i32, definition, context.world)
        {
            return;
        }
        let angle = Angles::angle_between(unit.x, unit.y, next.worldx(), next.worldy());
        let speed = self.pref_speed(unit, definition, context);
        unit.move_pref(
            Vec2::new(Angles::trnsx(angle, speed), Angles::trnsy(angle, speed)),
            definition,
            context.delta,
        );
    }
    pub fn circle(
        &self,
        unit: &mut Unit,
        definition: &UnitType,
        target: Vec2,
        circle_length: f32,
        speed: f32,
        delta: f32,
    ) {
        let mut vector = Vec2::new(target.x - unit.x, target.y - unit.y);
        if vector.len() < circle_length {
            vector.rotate((circle_length - vector.len()) / circle_length * 180.0);
        }
        vector.set_length(speed);
        unit.move_pref(vector, definition, delta);
    }
    pub fn circle_attack(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        circle_length: f32,
    ) {
        let Some(target) = self.target.and_then(|id| context.target(id)) else {
            return;
        };
        let mut vector = Vec2::new(target.position.x - unit.x, target.position.y - unit.y);
        let angle = Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y);
        let difference = Angles::angle_dist(angle, unit.rotation);
        if let WeaponTargetId::Unit(id) = target.id {
            let other = &context.units.units[&id];
            if other.collision_layer(context.units.unit_type(other.type_id))
                == unit.collision_layer(definition)
            {
                if self.turning_away {
                    vector
                        .set_length(self.pref_speed(unit, definition, context))
                        .scl(-1.0);
                    unit.move_pref(vector, definition, context.delta);
                    if !unit.within(
                        other.x,
                        other.y,
                        definition.circle_target_radius * 0.5 + other.physic_size(),
                    ) {
                        self.turning_away = false;
                    }
                    return;
                } else if unit.within(other.x, other.y, other.physic_size() + 30.0) {
                    self.turning_away = true;
                }
            }
        }
        if difference > 70.0 && vector.len() < circle_length {
            vector.set_angle(unit.vel.angle());
        } else if definition.omni_movement {
            vector.set_angle(Angles::move_toward(unit.vel.angle(), vector.angle(), 6.0));
        }
        vector.set_length(self.pref_speed(unit, definition, context));
        unit.move_pref(vector, definition, context.delta);
    }
    pub fn move_to(
        &self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        target: Vec2,
        circle_length: f32,
        smooth: f32,
        keep_distance: bool,
        offset: Option<Vec2>,
        arrive: bool,
    ) {
        let speed = self.pref_speed(unit, definition, context);
        let mut vector = Vec2::new(target.x - unit.x, target.y - unit.y);
        let length = if circle_length <= 0.001 {
            1.0
        } else {
            ((vector.len() - circle_length) / smooth).clamp(-1.0, 1.0)
        };
        vector.set_length(speed * length);
        if arrive && length > 0.0 {
            let mut arrival = Vec2::new(
                -unit.vel.x / definition.accel * 2.0 + target.x - unit.x,
                -unit.vel.y / definition.accel * 2.0 + target.y - unit.y,
            );
            if definition.omni_movement || definition.rotate_move_first {
                vector.add(arrival).limit(speed * length);
            } else {
                arrival.limit(speed * length);
                unit.move_at(arrival, definition.accel, context.delta);
            }
        }
        if length < -0.5 {
            if keep_distance {
                vector.rotate(180.0);
            } else {
                vector.set_zero();
            }
        } else if length < 0.0 {
            vector.set_zero();
        }
        if let Some(offset) = offset {
            vector.add(offset).set_length(speed * length);
        }
        if !vector.x.is_finite() || !vector.y.is_finite() || vector.len2() == 0.0 {
            return;
        }
        if !definition.omni_movement && definition.rotate_move_first {
            let angle = vector.angle();
            unit.look_at(angle, definition, context.delta);
            if Angles::within(unit.rotation, angle, 3.0) {
                unit.move_pref(vector, definition, context.delta);
            }
        } else {
            unit.move_pref(vector, definition, context.delta);
        }
    }
}
impl UnitController for AIController {
    fn unit(&self) -> Option<EntityId> {
        self.unit_id
    }
    fn set_unit(&mut self, unit: EntityId) {
        self.unit_id = Some(unit);
    }
    fn is_logic_controllable(&self) -> bool {
        true
    }
}
