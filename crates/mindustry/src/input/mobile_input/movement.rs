// Source: core/src/mindustry/input/MobileInput.java:checkTargets,updateMovement
use super::MobileInput;
use crate::{
    ai::types::AiContext,
    arc::math::{Angles, Mathf, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitRef, UnitWorld, comp::Player, entity_pool::EntityHandle,
        predict::Predict, units::weapon_mount::WeaponTargetRef},
    input::remote_payload,
    type_::UnitEntityKind,
    world::BuildingRef,
};
use std::io;

pub type MobileTarget = WeaponTargetRef;

#[derive(Clone, Debug)]
pub enum MobilePayloadTarget {
    Position(Vec2),
    Unit(UnitRef),
    Building(BuildingRef),
}
impl MobilePayloadTarget {
    pub fn position(&self, world: &World, units: &UnitWorld) -> Vec2 {
        match self {
            Self::Position(position) => *position,
            Self::Unit(reference) => {
                let unit = units.resolve_ref(world, reference, None);
                Vec2::new(unit.x, unit.y)
            }
            Self::Building(reference) => {
                let building = world.resolve_building_ref(units, reference, None);
                Vec2::new(building.x, building.y)
            }
        }
    }
    fn valid(&self, world: &World, units: &UnitWorld) -> bool {
        match self {
            Self::Position(_) => true,
            Self::Unit(reference) => units.resolve_ref(world, reference, None).is_valid(),
            Self::Building(reference) => world.building_is_valid(world.resolve_building_ref(units, reference, None)),
        }
    }
}

fn context<'a>(world: &'a World, units: &'a UnitWorld, combat: &'a CombatWorld, frame: &'a UnitFrameContext<'_, '_>, delta: f32) -> AiContext<'a> {
    AiContext { world, units, state: frame.state, paths: frame.paths, combat, fog: frame.fog,
        // Target queries do not consult wave spawn locations or path avoidance.
        spawns: &[], avoidance: None, time: world.time, delta }
}

impl MobileInput {
    pub fn check_targets(&mut self, x: f32, y: f32, player: &Player, world: &mut World, units: &mut UnitWorld, combat: &CombatWorld, frame: &UnitFrameContext<'_, '_>) {
        if player.dead(world, units) { return; }
        let reference = player.unit.as_ref().unwrap().clone();
        let own = units.resolve_ref(world, &reference, None);
        let definition = units.resolve_unit_type(own.type_ref());
        let enemy = context(world, units, combat, frame, 1.0).closest_enemy(player.team, x, y, 20.0, |unit, _| !unit.dead);
        let selected = if definition.can_attack && enemy.is_some() {
            enemy
        } else if let Some(building) = world.build_world(x, y) {
            let attack = player.team != building.team && (building.team != 0 || frame.state.rules.borrow().core_capture) && definition.can_attack;
            let heal = definition.can_heal && building.team == player.team && building.damaged();
            (attack || heal).then(|| MobileTarget::Building(building.object_ref()))
        } else { None };
        if let Some(selected) = selected {
            units.with_unit_ref_mut_access(world, &reference, |unit, _, _| unit.mine_tile = None);
            self.target = Some(selected);
        }
    }

    pub fn update_movement(&mut self, player_handle: &EntityHandle, world: &mut World, units: &mut UnitWorld, combat: &mut CombatWorld, frame: &mut UnitFrameContext<'_, '_>, camera: Vec2, cursor_world: Vec2, delta: f32, autotarget: bool) -> io::Result<()> {
        let reference = frame.players.resolve_handle(player_handle).unit.as_ref().unwrap().clone();
        let editor = frame.state.is_editor();
        {
            let unit = units.resolve_ref(world, &reference, None);
            let definition = units.resolve_unit_type(unit.type_ref());
            let heal = definition.can_heal && self.target.as_ref().is_some_and(|target| {
                if let MobileTarget::Building(building) = target {
                    let building = world.resolve_building_ref(units, building, None);
                    world.building_is_valid(building) && building.team == unit.team && building.damaged() && unit.within(building.x, building.y, definition.range)
                } else { false }
            });
            if (context(world, units, combat, frame, delta).invalid(self.target.as_ref(), unit.team, unit.x, unit.y, definition.range) && !heal) || editor { self.target = None; }
        }
        self.target_pos = camera;
        let (boosted, speed, range);
        {
            let player = frame.players.resolve_handle(player_handle);
            let shooting = player.shooting;
            (boosted, speed, range) = units.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
                let definition = units.resolve_unit_type(unit.type_ref());
                let boosted = definition.constructor == UnitEntityKind::Mech && unit.is_flying();
                let aim_cursor = definition.omni_movement && shooting && !definition.weapons.is_empty() && !boosted && definition.face_target;
                let angle = if aim_cursor { Angles::angle(unit.aim_x - unit.x, unit.aim_y - unit.y) } else { unit.pref_rotation(definition, world) };
                unit.look_at(angle, definition, delta);
                (boosted, unit.speed(definition, unit.floor_speed_multiplier(definition, world)), if definition.weapons.is_empty() { 0.0 } else { definition.max_range })
            });
        }
        if self.payload_target.as_ref().is_some_and(|target| !target.valid(world, units)) { self.payload_target = None; }
        let mut attract_distance = 15.0;
        if remote_payload::is_payload_unit(units.resolve_ref(world, &reference, None)) && self.payload_target.is_some() {
            let target = self.payload_target.as_ref().unwrap().clone();
            self.target_pos = target.position(world, units);
            attract_distance = 0.0;
            if units.resolve_ref(world, &reference, None).within(self.target_pos.x, self.target_pos.y, 3.0 * delta) {
                let has_payload = !units.resolve_ref(world, &reference, None).payloads.is_empty();
                let accepts = if has_payload {
                    match &target {
                        MobilePayloadTarget::Position(_) => true,
                        MobilePayloadTarget::Building(building) if world.resolve_building_ref(units, building, None).team == frame.players.resolve_handle(player_handle).team => {
                            let (mut unit, occupied) = units.take_group_unit(&reference);
                            let index = unit.payloads.len() - 1;
                            let result = world.accept_carrier_payload_ref(building, building, &mut unit, index, units, combat, frame);
                            units.restore_updated_unit(unit, occupied);
                            result.map_err(io::Error::other)?
                        }
                        _ => false,
                    }
                } else { false };
                if accepts {
                    remote_payload::try_drop_payload(frame, world, units, combat, player_handle.id())?;
                } else {
                    let unit = units.resolve_ref(world, &reference, None);
                    match target {
                        MobilePayloadTarget::Building(building) if world.resolve_building_ref(units, &building, None).team == unit.team => {
                            remote_payload::request_build_payload(frame, world, units, combat, player_handle.id(), building)?;
                        }
                        MobilePayloadTarget::Unit(other) if units.can_pickup_unit_payload(world, unit, units.resolve_unit_type(unit.type_ref()), units.resolve_ref(world, &other, None)) => {
                            remote_payload::request_unit_payload(frame, world, units, combat, player_handle.id(), other)?;
                        }
                        _ => {},
                    }
                }
                self.payload_target = None;
            }
        } else { self.payload_target = None; }
        let (px, py) = { let player = frame.players.resolve_handle(player_handle); (player.x, player.y) };
        let (boosting, shooting_allowed) = units.with_unit_ref_mut_access(world, &reference, |unit, world, units| {
            let definition = units.resolve_unit_type(unit.type_ref());
            self.movement.set(self.target_pos.x - px, self.target_pos.y - py).limit(speed);
            self.movement.set_angle(Mathf::slerp(self.movement.angle(), unit.vel.angle(), 0.05));
            if Mathf::within(px, py, self.target_pos.x, self.target_pos.y, attract_distance) {
                self.movement.set(0.0, 0.0);
                unit.vel.approach(Vec2::ZERO, speed * definition.accel / 2.0 * delta);
            }
            let mut rect = unit.hitbox.hitbox(unit.x, unit.y);
            rect.grow(4.0);
            let mut solid = |x, y| world.solid(x, y);
            let boosting = world.collisions.overlaps_tile(rect, Some(&mut solid)) || !unit.within(self.target_pos.x, self.target_pos.y, 85.0);
            unit.move_pref(self.movement, definition, delta);
            (boosting, !unit.actively_building(definition, world, &frame.state.rules.borrow(), editor) && unit.mine_tile.is_none() && !editor)
        });
        frame.players.resolve_handle_mut(player_handle).boosting = boosting;
        if shooting_allowed {
            let aim = if self.manual_shooting {
                let player = frame.players.resolve_handle_mut(player_handle);
                player.shooting = !boosted;
                player.mouse_x = cursor_world.x; player.mouse_y = cursor_world.y;
                cursor_world
            } else if self.target.is_none() {
                frame.players.resolve_handle_mut(player_handle).shooting = false;
                let unit = units.resolve_ref(world, &reference, None);
                let definition = units.resolve_unit_type(unit.type_ref());
                let control_allows = unit.entity_kind != UnitEntityKind::Block || {
                    let proxy = units.block_units.values().find(|proxy| proxy.unit.reference == reference).unwrap();
                    let building = world.resolve_building_ref(units, proxy.tile.as_ref().unwrap(), None);
                    world.resolve_block(&building.block).subclass.as_deref() != Some("Router")
                };
                if autotarget && control_allows {
                    if definition.can_attack {
                        self.target = context(world, units, combat, frame, delta).find_target_filtered(unit.team, unit.x, unit.y, range, |other, _| other.check_target(definition.target_air, definition.target_ground), |_| definition.target_ground && definition.target_buildings_mobile);
                    }
                    if definition.can_heal && self.target.is_none() {
                        // Geometry.findClosest retains the first equal-distance entry;
                        // BlockIndexer.find_damaged uses Seq.min and retains the last.
                        let mut closest = None;
                        let mut distance = 0.0;
                        for id in world.block_indexer.damaged(world, unit.team) {
                            let building = &world.buildings[&id];
                            let next = Mathf::dst2(unit.x, unit.y, building.x, building.y);
                            if closest.is_none() || next < distance {
                                closest = Some(MobileTarget::Building(building.object_ref()));
                                distance = next;
                            }
                        }
                        self.target = closest;
                        if self.target.as_ref().is_some_and(|target| { let view = target.view(world, units, combat, None); !unit.within(view.position.x, view.position.y, range) }) { self.target = None; }
                    }
                }
                cursor_world
            } else {
                let unit = units.resolve_ref(world, &reference, None);
                let definition = units.resolve_unit_type(unit.type_ref());
                let target = self.target.as_ref().unwrap().view(world, units, combat, None);
                let intercept = if definition.weapons.iter().any(|weapon| weapon.borrow().predict_target) {
                    let bullet = &combat.bullet_types[definition.weapons.get(0).borrow().bullet as usize];
                    Predict::intercept_moving(Vec2::new(unit.x, unit.y), Vec2::new(unit.delta_x, unit.delta_y), target.position, target.delta, Vec2::ZERO, bullet.keep_velocity, bullet.speed, delta)
                } else { target.position };
                let player = frame.players.resolve_handle_mut(player_handle);
                player.mouse_x = intercept.x; player.mouse_y = intercept.y; player.shooting = !boosted;
                intercept
            };
            units.with_unit_ref_mut_access(world, &reference, |unit, _, units| unit.aim(aim.x, aim.y, units.resolve_unit_type(unit.type_ref()), true));
        }
        let shooting = frame.players.resolve_handle(player_handle).shooting && !boosted;
        units.with_unit_ref_mut_access(world, &reference, |unit, _, units| unit.control_weapons(shooting, shooting, units.resolve_unit_type(unit.type_ref())));
        Ok(())
    }
}

