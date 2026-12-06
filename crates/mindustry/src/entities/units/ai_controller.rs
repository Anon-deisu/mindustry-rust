// Source: core/src/mindustry/entities/units/AIController.java
use super::{unit_controller::UnitController, weapon_mount::WeaponTargetRef};
use crate::{
    EntityId,
    ai::types::AiContext,
    arc::math::{Angles, Mathf, Rand, Vec2},
    entities::{comp::unit_comp::Unit, predict::Predict},
    type_::{UnitType, unit_type::UnitEntityKind},
};

pub const ROTATE_BACK_TIMER: f32 = 300.0;

/// The virtual targeting hooks in AIController, shared by concrete controller states.
pub trait AITargeting {
    fn find_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        context.find_target(
            unit.team,
            x,
            y,
            range,
            air,
            ground,
            definition.target_under_blocks,
        )
    }
    fn find_main_target(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        x: f32,
        y: f32,
        range: f32,
        air: bool,
        ground: bool,
    ) -> Option<WeaponTargetRef> {
        self.find_target(unit, definition, context, x, y, range, air, ground)
    }
    fn retarget_interval(&self, target: Option<&WeaponTargetRef>) -> f32 {
        if target.is_none() { 40.0 } else { 90.0 }
    }
    fn retarget_override(&self) -> Option<bool> {
        None
    }
    fn invalid(
        &self,
        context: &AiContext<'_>,
        target: Option<&WeaponTargetRef>,
        unit: &Unit,
    ) -> bool {
        context.invalid_with_detached(target, unit.team, unit.x, unit.y, f32::MAX, Some(unit))
    }
    fn should_shoot(&self) -> bool {
        true
    }
    fn should_fire(&self) -> bool {
        true
    }
    fn check_target(
        &self,
        context: &AiContext<'_>,
        target: Option<&WeaponTargetRef>,
        unit: &Unit,
        x: f32,
        y: f32,
        range: f32,
    ) -> bool {
        context.invalid_with_detached(target, unit.team, x, y, range, Some(unit))
    }
}
pub struct DefaultTargeting;
impl AITargeting for DefaultTargeting {}

#[derive(Clone, Debug)]
pub struct AIController {
    pub unit_id: Option<EntityId>,
    pub bound_object: Option<u64>,
    pub timers: [f32; 4],
    pub no_target_time: f32,
    pub target: Option<WeaponTargetRef>,
    pub bomber_target: Option<WeaponTargetRef>,
    pub turning_away: bool,
}
impl AIController {
    pub fn new(unit: EntityId, time: f32, random: &mut Rand) -> Self {
        Self {
            unit_id: Some(unit),
            bound_object: None,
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
    /// AIController.unit compares the Java object, not its mutable network ID.
    pub fn bind_unit_object(&mut self, unit: &Unit) -> bool {
        self.unit_id = Some(unit.id);
        if self.bound_object == Some(unit.object_id) {
            return false;
        }
        self.bound_object = Some(unit.object_id);
        true
    }
    pub fn keep_state(&self) -> bool {
        false
    }
    pub fn stop_shooting(&self, unit: &mut Unit) {
        for mount in &unit.mounts {
            mount.borrow_mut().shoot = false;
        }
    }
    pub fn should_unload_payload(
        &self,
        unit: &Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
    ) -> bool {
        matches!(
            unit.payloads.last(),
            Some(crate::world::blocks::payloads::Payload::Unit(_))
        ) && matches!(&self.target, Some(WeaponTargetRef::Building(_)))
            && self
                .target
                .as_ref()
                .map(|reference| context.target_with_detached(reference, Some(unit)))
                .is_some_and(|target| {
                    unit.within(
                        target.position.x,
                        target.position.y,
                        (definition.range + 1.0).max(75.0),
                    )
                })
    }
    pub fn target_invalidated(&mut self, time: f32) {
        self.timers[0] = time + 1.0;
    }
    pub fn retarget(&mut self, time: f32) -> bool {
        let interval = if self.target.is_none() { 40.0 } else { 90.0 };
        self.timer_get(0, time, interval)
    }
    pub fn timer_get(&mut self, index: usize, time: f32, interval: f32) -> bool {
        if time - self.timers[index] >= interval || time < self.timers[index] {
            self.timers[index] = time;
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
            unit.look_at(
                unit.pref_rotation(definition, context.world),
                definition,
                context.delta,
            );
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
        self.update_weapons_with(unit, definition, context, &DefaultTargeting);
    }
    pub fn update_weapons_with(
        &mut self,
        unit: &mut Unit,
        definition: &UnitType,
        context: &AiContext<'_>,
        targeting: &impl AITargeting,
    ) {
        let rotation = unit.rotation - 90.0;
        let retarget = match targeting.retarget_override() {
            Some(value) => value,
            None => self.timer_get(0, context.time, targeting.retarget_interval(self.target.as_ref())),
        };
        if retarget {
            self.target = targeting.find_main_target(
                unit,
                definition,
                context,
                unit.x,
                unit.y,
                definition.max_range,
                definition.target_air,
                definition.target_ground,
            );
        }
        self.no_target_time += context.delta;
        if targeting.invalid(context, self.target.as_ref(), unit) {
            if self
                .target
                .as_ref()
                .is_some_and(|reference| {
                    matches!(reference, WeaponTargetRef::Unit(_) | WeaponTargetRef::Building(_))
                        && !context.target_with_detached(reference, Some(unit)).valid
                })
            {
                self.target_invalidated(context.time);
            }
            self.target = None;
        } else {
            self.no_target_time = 0.0;
        }
        unit.is_shooting = false;
        let mounts = unit.mounts.clone();
        for mount in &mounts {
            let weapon = mount.borrow().weapon.clone();
            let bullet_id = weapon.borrow().bullet;
            let bullet = &context.combat.bullet_types[bullet_id as usize];
            let range = weapon.borrow().range(&context.combat.bullet_types);
            if !weapon.borrow().controllable || weapon.borrow().no_attack {
                continue;
            }
            if !weapon.borrow().ai_controllable {
                mount.borrow_mut().rotate = false;
                continue;
            }
            let mount_x = unit.x + Angles::trnsx_xy(rotation, weapon.borrow().x, weapon.borrow().y);
            let mount_y = unit.y + Angles::trnsy_xy(rotation, weapon.borrow().x, weapon.borrow().y);
            if definition.single_target {
                mount.borrow_mut().target = self.target.clone();
            } else {
                if retarget {
                    let target = targeting.find_target(
                        unit,
                        definition,
                        context,
                        mount_x,
                        mount_y,
                        range,
                        bullet.collides_air,
                        bullet.collides_ground,
                    );
                    mount.borrow_mut().target = target;
                }
                let target = mount.borrow().target.clone();
                if targeting.check_target(
                    context,
                    target.as_ref(),
                    unit,
                    mount_x,
                    mount_y,
                    range,
                ) {
                    mount.borrow_mut().target = None;
                }
            }
            let mut shoot = false;
            let target_ref = mount.borrow().target.clone();
            if let Some(reference) = target_ref.as_ref() {
                let target = context.target_with_detached(reference, Some(unit));
                shoot = Mathf::within(
                    target.position.x,
                    target.position.y,
                    mount_x,
                    mount_y,
                    range + target.hit_size / 2.0,
                ) && targeting.should_shoot();
                if definition.auto_drop_bombs && !shoot {
                    if self.bomber_target.as_ref().is_none_or(|reference| {
                        !context.target_is_added(reference, Some(unit)) || {
                            let target = context.target_with_detached(reference, Some(unit));
                            !Mathf::within(
                                target.position.x,
                                target.position.y,
                                unit.x,
                                unit.y,
                                unit.hit_size / 2.0 + target.hit_size / 2.0,
                            )
                        }
                    })
                    {
                        self.bomber_target = context.find_target_filtered(
                            unit.team,
                            unit.x,
                            unit.y,
                            unit.hit_size,
                            |candidate, _| !candidate.is_flying(),
                            |_| true,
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
                let mut mount = mount.borrow_mut();
                mount.aim_x = aim.x;
                mount.aim_y = aim.y;
            }
            {
                let mut mount = mount.borrow_mut();
                mount.shoot = shoot;
                mount.rotate = shoot;
            }
            if !targeting.should_fire() {
                mount.borrow_mut().shoot = false;
            }
            unit.is_shooting |= mount.borrow().shoot;
            let should_return = {
                let mount = mount.borrow();
                mount.target.is_none()
                    && !shoot
                    && !Angles::within(mount.rotation, weapon.borrow().base_rotation, 0.01)
                    && self.no_target_time >= ROTATE_BACK_TIMER
            };
            if should_return {
                let mut mount = mount.borrow_mut();
                mount.rotate = true;
                mount.aim_x = mount_x + Angles::trnsx(unit.rotation + weapon.borrow().base_rotation, 5.0);
                mount.aim_y = mount_y + Angles::trnsy(unit.rotation + weapon.borrow().base_rotation, 5.0);
            }
            if shoot {
                let mount = mount.borrow();
                unit.aim_x = mount.aim_x;
                unit.aim_y = mount.aim_y;
            }
        }
    }

    pub fn face_target(&self, unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        if definition.omni_movement || definition.constructor == UnitEntityKind::Mech {
            if !context.invalid_with_detached(
                self.target.as_ref(),
                unit.team,
                unit.x,
                unit.y,
                definition.max_range,
                Some(unit),
            )
                && definition.face_target
                && !definition.weapons.is_empty()
            {
                let target = context.target_with_detached(self.target.as_ref().unwrap(), Some(unit));
                let bullet_id = definition.weapons.get(0).borrow().bullet;
                let bullet = &context.combat.bullet_types[bullet_id as usize];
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
            |building: &crate::world::Building| context.world.resolve_block(&building.block).solid;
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
        let Some(reference) = self.target.as_ref() else {
            return;
        };
        let target = context.target_with_detached(reference, Some(unit));
        let mut vector = Vec2::new(target.position.x - unit.x, target.position.y - unit.y);
        let angle = Angles::angle_between(unit.x, unit.y, target.position.x, target.position.y);
        let difference = Angles::angle_dist(angle, unit.rotation);
        if let WeaponTargetRef::Unit(reference) = &target.reference {
            let other = context.units.resolve_ref(context.world, reference, Some(unit));
            if other.collision_layer(context.units.resolve_unit_type(other.type_ref()))
                == unit.collision_layer(definition)
            {
                if self.turning_away {
                    vector
                        .set_length(self.pref_speed(unit, definition, context))
                        .scl(-1.0);
                    unit.move_pref(vector, definition, context.delta);
                    let other = context.units.resolve_ref(context.world, reference, Some(unit));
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
