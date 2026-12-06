// Source: core/src/mindustry/entities/comp/LegsComp.java
use crate::{
    ctype::ContentRef,
    arc::math::{Angles, Mathf, Rand, Vec2},
    type_::UnitType,
};
/// One original Leg Vec2 allocation, also retained by LegDestroyData.
#[derive(Clone, Debug, Default)]
pub struct LegPosition(std::rc::Rc<std::cell::Cell<Vec2>>);
impl LegPosition {
    pub fn new(position: Vec2) -> Self {
        Self(std::rc::Rc::new(std::cell::Cell::new(position)))
    }
    pub fn get(&self) -> Vec2 { self.0.get() }
    pub fn set(&self, position: Vec2) { self.0.set(position); }
    fn clamp_around(&self, origin: Vec2, min: f32, max: f32) {
        let mut position = self.get();
        clamp_around(&mut position, origin, min, max);
        self.set(position);
    }
    fn lerp_delta(&self, target: Vec2, alpha: f32, delta: f32) {
        let mut position = self.get();
        position.lerp_delta(target, alpha, delta);
        self.set(position);
    }
}

#[derive(Clone, Debug, Default)]
pub struct Leg {
    pub joint: LegPosition,
    pub base: LegPosition,
    pub group: i32,
    pub moving: bool,
    pub stage: f32,
}
#[derive(Clone, Debug, Default)]
pub struct LegsComp {
    pub legs: Vec<Leg>,
    pub total_length: f32,
    pub move_space: f32,
    pub base_rotation: f32,
    pub last_deep_floor: Option<ContentRef>,
    pub cur_move_offset: Vec2,
}
impl LegsComp {
    pub fn default_leg_angle(&self, index: usize) -> f32 {
        self.base_rotation
            + 360.0 / self.legs.len() as f32 * index as f32
            + 360.0 / self.legs.len() as f32 / 2.0
    }
    pub fn leg_angle(&self, index: usize, def: &UnitType) -> f32 {
        if def.leg_straightness > 0.0 {
            Mathf::slerp(
                self.default_leg_angle(index),
                (if index >= self.legs.len() / 2 {
                    -90.0
                } else {
                    90.0
                }) + self.base_rotation,
                def.leg_straightness,
            )
        } else {
            self.default_leg_angle(index)
        }
    }
    pub fn leg_offset(&self, index: usize, def: &UnitType) -> Vec2 {
        let angle = self.default_leg_angle(index);
        let mut out = Vec2::new(
            Angles::trnsx(angle, def.leg_base_offset),
            Angles::trnsy(angle, def.leg_base_offset),
        );
        if def.leg_straightness > 0.0 {
            let mut straight = Vec2::new(
                Angles::trnsx(angle - self.base_rotation, def.leg_base_offset),
                Angles::trnsy(angle - self.base_rotation, def.leg_base_offset),
            );
            straight.y =
                Mathf::sign(straight.y) as f32 * def.leg_base_offset * def.leg_straight_length;
            straight.rotate(self.base_rotation);
            out.x = Mathf::lerp(out.x, straight.x, def.base_leg_straightness);
            out.y = Mathf::lerp(out.y, straight.y, def.base_leg_straightness);
        }
        out
    }
    pub fn reset(
        &mut self,
        x: f32,
        y: f32,
        rotation: f32,
        def: &UnitType,
        length: f32,
        random: &mut Rand,
    ) {
        self.legs = (0..def.leg_count).map(|_| Leg::default()).collect();
        if def.lock_leg_base {
            self.base_rotation = rotation;
        }
        for index in 0..self.legs.len() {
            let angle = self.leg_angle(index, def);
            let offset = self.leg_offset(index, def);
            self.legs[index].joint.set(Vec2::new(
                Angles::trnsx(angle, length / 2.0) + offset.x + x,
                Angles::trnsy(angle, length / 2.0) + offset.y + y,
            ));
            self.legs[index].base.set(Vec2::new(
                Angles::trnsx(angle, length) + offset.x + x,
                Angles::trnsy(angle, length) + offset.y + y,
            ));
        }
        self.total_length = random.random_max(100.0);
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LegStep {
    pub x: f32,
    pub y: f32,
}
impl LegsComp {
    pub fn update(
        unit: &mut super::unit_comp::Unit,
        units: &mut crate::entities::UnitWorld,
        world: &mut crate::core::World,
        delta: f32,
        mut step: impl FnMut(
            &mut super::unit_comp::Unit,
            &mut crate::entities::UnitWorld,
            &mut crate::core::World,
            LegStep,
        ) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        let def = units.resolve_unit_type(unit.type_ref());
        let legs = unit.legs.as_mut().unwrap();
        let distance = Mathf::len(unit.delta_x, unit.delta_y);
        if distance > 0.001 {
            legs.base_rotation = Angles::move_toward(
                legs.base_rotation,
                Mathf::angle(unit.delta_x, unit.delta_y),
                def.rotate_speed,
            );
        }
        if def.lock_leg_base {
            legs.base_rotation = unit.rotation;
        }
        let length = def.leg_length;
        if legs.legs.len() != def.leg_count as usize {
            legs.reset(unit.x, unit.y, unit.rotation, def, length, &mut world.rng);
        }
        let div = (legs.legs.len() as i32 / def.leg_group_size).max(2);
        legs.move_space = length / 1.6 / (div as f32 / 2.0) * def.leg_move_space;
        legs.total_length += if def.leg_continuous_move {
            def.speed * unit.speed_multiplier * delta
        } else {
            distance
        };
        let trns = legs.move_space * 0.85 * def.leg_forward_scl;
        let moving = unit.moving();
        let movement = if moving {
            Vec2::new(
                Angles::trnsx(Mathf::angle(unit.delta_x, unit.delta_y), trns),
                Angles::trnsy(Mathf::angle(unit.delta_x, unit.delta_y), trns),
            )
        } else {
            Vec2::ZERO
        };
        let legs = unit.legs.as_mut().unwrap();
        legs.cur_move_offset.lerp_delta(movement, 0.1, delta);
        legs.last_deep_floor = None;
        let mut deeps = 0;
        let air = world.block_ref(crate::content::Blocks::AIR);
        let mut index = 0;
        while index < unit.legs.as_ref().unwrap().legs.len() {
            let def = units.resolve_unit_type(unit.type_ref());
            let legs = unit.legs.as_mut().unwrap();
            let angle = legs.leg_angle(index, def);
            let offset = legs.leg_offset(index, def);
            let base = Vec2::new(offset.x + unit.x, offset.y + unit.y);
            let len = legs.legs.len();
            let leg = &mut legs.legs[index];
            leg.joint.clamp_around(
                base,
                def.leg_min_length * length / 2.0,
                def.leg_max_length * length / 2.0,
            );
            leg.base.clamp_around(
                base,
                def.leg_min_length * length,
                def.leg_max_length * length,
            );
            let stage_f =
                (legs.total_length + index as f32 * def.leg_pair_offset) / legs.move_space;
            let stage = stage_f as i32;
            let group = stage % div;
            let move_leg = index as i32 % div == group;
            let mut side = index < len / 2;
            let back = ((index as f32 + 0.5) - len as f32 / 2.0).abs() <= 0.501;
            if back && def.flip_back_legs {
                side = !side;
            }
            if def.flip_leg_side {
                side = !side;
            }
            leg.moving = move_leg;
            leg.stage = if moving {
                stage_f % 1.0
            } else {
                Mathf::lerp_delta(leg.stage, 0.0, 0.1, delta)
            };
            if let Some(tile) = world.tile_world(leg.base.get().x, leg.base.get().y) {
                let floor = world.floor(&tile.floor).unwrap();
                if tile.block == air && floor.is_deep() {
                    deeps += 1;
                    legs.last_deep_floor = Some(tile.floor.clone());
                }
            }
            if leg.group != group {
                if !move_leg
                    && (moving || !def.leg_continuous_move)
                    && index as i32 % div == leg.group
                {
                    let contact = LegStep {
                        x: leg.base.get().x,
                        y: leg.base.get().y,
                    };
                    // This callback is the source contact phase: the original
                    // Unit still owns its legs, before group/joint updates and
                    // before the next leg reads its floor or allocates effects.
                    step(unit, units, world, contact)?;
                }
                unit.legs.as_mut().unwrap().legs[index].group = group;
            }
            let def = units.resolve_unit_type(unit.type_ref());
            let legs = unit.legs.as_mut().unwrap();
            let leg = &mut legs.legs[index];
            let destination = Vec2::new(
                Angles::trnsx(angle, length * def.leg_length_scl) + base.x + legs.cur_move_offset.x,
                Angles::trnsy(angle, length * def.leg_length_scl) + base.y + legs.cur_move_offset.y,
            );
            let mut joint = Vec2::ZERO;
            crate::graphics::inverse_kinematics::InverseKinematics::solve(
                length / 2.0,
                length / 2.0,
                Vec2::new(leg.base.get().x - base.x, leg.base.get().y - base.y),
                side,
                &mut joint,
            );
            joint.x += base.x;
            joint.y += base.y;
            if move_leg {
                let fraction = stage_f % 1.0;
                leg.base.lerp_delta(destination, fraction, delta);
                leg.joint.lerp_delta(joint, fraction / 2.0, delta);
            }
            leg.joint.lerp_delta(joint, def.leg_speed / 4.0, delta);
            leg.joint.clamp_around(
                base,
                def.leg_min_length * length / 2.0,
                def.leg_max_length * length / 2.0,
            );
            leg.base.clamp_around(
                base,
                def.leg_min_length * length,
                def.leg_max_length * length,
            );
            index += 1;
        }
        if deeps != unit.legs.as_ref().unwrap().legs.len()
            || !world
                .tile_world(unit.x, unit.y)
                .is_some_and(|tile| tile.block == air && world.floor(&tile.floor).unwrap().is_deep())
        {
            unit.legs.as_mut().unwrap().last_deep_floor = None;
        }
        Ok(())
    }
}
/// LegsComp.destroy runs before the PayloadComp and UnitComp destroy bodies.
pub(crate) fn destroy(
    world: &mut crate::core::World,
    units: &crate::entities::UnitWorld,
    combat: &mut crate::entities::CombatWorld,
    frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    reference: &crate::entities::UnitRef,
    detached: Option<&super::unit_comp::Unit>,
) {
    use crate::{arc::graphics::Color, entities::effect::LegDestroyData};
    let unit = units.resolve_ref(world, reference, detached);
    if unit.legs.is_none() || !unit.added || frame.services.headless {
        return;
    }
    let radius = units.resolve_unit_type(unit.type_ref()).leg_region.as_ref().unwrap().height
        / 4.0 / 1.45;
    let mut index = 0;
    while index < units.resolve_ref(world, reference, detached).legs.as_ref().unwrap().legs.len() {
        let unit = units.resolve_ref(world, reference, detached);
        let definition = units.resolve_unit_type(unit.type_ref());
        let legs = unit.legs.as_ref().unwrap();
        let mut origin = legs.leg_offset(index, definition);
        origin.add_xy(unit.x, unit.y);
        let joint = legs.legs[index].joint.clone();
        let foot = legs.legs[index].base.clone();
        let mut extension = foot.get();
        extension.sub(joint.get()).inv().set_length(definition.leg_extension);

        for endpoint in [LegPosition::new(origin), joint.clone(), foot.clone()] {
            let position = endpoint.get();
            let unit = units.resolve_ref(world, reference, detached);
            let team = unit.team;
            let effect = units.resolve_unit_type(unit.type_ref()).death_explosion_effect.clone();
            combat.dynamic_explosion(
                world, position.x, position.y, 0.0, 0.0, 0.0, radius,
                frame.state.rules.damage_explosions, false, Some(team), &effect, 3.0, frame,
            );
        }

        let unit = units.resolve_ref(world, reference, detached);
        let region = units.resolve_unit_type(unit.type_ref()).leg_region.as_ref().unwrap().clone();
        frame.emit_effect_data(
            &world.timers, "legDestroy", origin.x, origin.y, 0.0, Color::WHITE,
            Some(std::rc::Rc::new(LegDestroyData { region, a: origin, b: joint.clone() })),
            None, None,
        );
        let unit = units.resolve_ref(world, reference, detached);
        let region = units.resolve_unit_type(unit.type_ref()).leg_base_region.as_ref().unwrap().clone();
        let position = joint.get();
        let mut start = position;
        start.add(extension);
        frame.emit_effect_data(
            &world.timers, "legDestroy", position.x, position.y, 0.0, Color::WHITE,
            Some(std::rc::Rc::new(LegDestroyData { region, a: start, b: foot })),
            None, None,
        );
        index += 1;
    }
}

fn clamp_around(vector: &mut Vec2, base: Vec2, min: f32, max: f32) {
    vector.x -= base.x;
    vector.y -= base.y;
    vector.clamp_length(min, max);
    vector.x += base.x;
    vector.y += base.y;
}
