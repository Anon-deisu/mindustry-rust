// Source: core/src/mindustry/entities/comp/{EntityComp,PosComp,PlayerComp,TimerComp}.java
// Source: Arc/arc-core/src/arc/util/Interval.java
use super::{EventObject, GameHost, HostError, HostHandle, HostReference, HostValue, number_arg};
use crate::entities::{
    comp::{pos_comp::PosComp, timer_comp},
    draw_group::DrawEntity,
};

impl HostHandle {
    pub(super) fn is_position(&self) -> bool {
        matches!(
            self.key().split_once(':'),
            Some(("unit" | "building" | "player" | "bullet" | "entity", _))
        )
    }
}

impl GameHost<'_> {
    /// The host keeps the allocation, never coordinates copied out of a group.
    pub(super) fn with_position<R>(&self, object: &HostHandle, read: impl FnOnce(&dyn PosComp) -> R) -> R {
        let logic = &self.logic;
        let world = &*logic.world;
        match object.reference.as_ref().unwrap() {
            HostReference::Unit(unit) => read(logic.units.resolve_ref(world, unit, None)),
            HostReference::Building(build) => read(world.resolve_building_ref(logic.units, build, None)),
            HostReference::Player(player) => read(logic.players.resolve_handle(player)),
            HostReference::EventObject(EventObject::Bullet(bullet)) => {
                read(logic.combat.captured_bullet_ref(bullet))
            }
            HostReference::Entity(entity) => match entity {
                DrawEntity::Effect(id) => read(logic.effects.resolve(id)),
                DrawEntity::Weather(id) => read(logic.weather.resolve(id)),
                DrawEntity::Fire(id) => read(world.fires.resolve(id)),
                DrawEntity::Puddle(id) => read(world.puddles.resolve(id)),
                DrawEntity::WorldLabel(id) => read(world.world_labels.resolve(id)),
                DrawEntity::Decal(id) => read(world.decals.resolve(id)),
                DrawEntity::LaunchCore(core) => read(&*core.borrow()),
                DrawEntity::LaunchPayload(id) => read(world.launch_payload_ref(id)),
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    pub(super) fn edit_position(&mut self, object: &HostHandle, edit: impl FnOnce(&mut dyn PosComp)) {
        let logic = &mut self.logic;
        let world = &mut *logic.world;
        match object.reference.as_ref().unwrap() {
            HostReference::Unit(unit) => edit(logic.units.resolve_ref_mut(world, unit, None)),
            HostReference::Building(build) => edit(world.resolve_building_ref_mut(logic.units, build, None)),
            HostReference::Player(player) => edit(logic.players.resolve_handle_mut(player)),
            HostReference::EventObject(EventObject::Bullet(bullet)) => {
                edit(logic.combat.captured_bullet_mut(bullet))
            }
            HostReference::Entity(entity) => match entity {
                DrawEntity::Effect(id) => edit(logic.effects.resolve_mut(id)),
                DrawEntity::Weather(id) => edit(logic.weather.resolve_mut(id)),
                DrawEntity::Fire(id) => edit(world.fires.resolve_mut(id)),
                DrawEntity::Puddle(id) => edit(world.puddles.resolve_mut(id)),
                DrawEntity::WorldLabel(id) => edit(world.world_labels.resolve_mut(id)),
                DrawEntity::Decal(id) => edit(world.decals.resolve_mut(id)),
                DrawEntity::LaunchCore(core) => edit(&mut *core.borrow_mut()),
                DrawEntity::LaunchPayload(id) => edit(world.launch_payload_ref_mut(id)),
                _ => unreachable!(),
            },
            _ => unreachable!(),
        }
    }

    pub(super) fn position_method(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Undefined};
        if matches!(name, "set" | "trns") {
            let x = number_arg(args, 0)? as f32;
            let y = number_arg(args, 1)? as f32;
            self.edit_position(object, |pos| match name {
                "set" => pos.set_position(x, y),
                "trns" => pos.trns(x, y),
                _ => unreachable!(),
            });
            return Ok(Undefined);
        }
        let world = &*self.logic.world;
        self.with_position(object, |pos| Ok(match (name, args) {
            ("getX", []) => Number(pos.position().x.into()),
            ("getY", []) => Number(pos.position().y.into()),
            ("tileX", []) => Number(pos.tile_x().into()),
            ("tileY", []) => Number(pos.tile_y().into()),
            ("tileOn", []) => pos.tile_on(world).map_or(Null, |tile| Self::tile_value(tile.object_ref())),
            ("blockOn", []) => Self::block_value(&pos.block_on(world)),
            ("floorOn", []) => Self::block_value(&pos.floor_on(world)),
            ("buildOn", []) => pos.build_on(world).map_or(Null, |build| Self::building_value(&build.reference)),
            ("onSolid", []) => Bool(pos.on_solid(world)),
            _ => return Err(HostError::new(format!("No matching Posc method '{name}'"))),
        }))
    }

    pub(super) fn timer_method(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number, Undefined};
        let logic = &mut self.logic;
        let now = logic.time.time;
        let times: &mut [f32] = match object.reference.as_ref().unwrap() {
            HostReference::Player(player) => &mut logic.players.resolve_handle_mut(player).timers,
            HostReference::EventObject(EventObject::Bullet(bullet)) => {
                &mut logic.combat.captured_bullet_mut(bullet).timers
            }
            HostReference::Building(build) => {
                &mut logic.world.resolve_building_ref_mut(logic.units, build, None).timers
            }
            _ => return Err(HostError::new("Expected Timerc")),
        };
        match (name, args) {
            ("__timerClear", []) => {
                times.fill(0.0);
                return Ok(Undefined);
            }
            ("__timerLength", []) => return Ok(Number(times.len() as f64)),
            ("timer", [Number(_), Number(interval)]) if (*interval as f32).is_infinite() => {
                return Ok(Bool(false));
            }
            _ => {}
        }
        let index = number_arg(args, 0)? as i32;
        if index < 0 || index as usize >= times.len() {
            let len = times.len();
            let message = if index >= 0 && matches!(name, "timer" | "__timerGet") {
                format!("Out of bounds! Max timer size is {len}!")
            } else {
                format!("Index {index} out of bounds for length {len}")
            };
            return Err(HostError::new(message));
        }
        let index = index as usize;
        Ok(match (name, args) {
            ("timer" | "__timerGet", [_, Number(t)]) => {
                Bool(timer_comp::interval_get(times, index, *t as f32, now))
            }
            ("__timerCheck", [_, Number(t)]) => {
                Bool(timer_comp::interval_check(times, index, *t as f32, now))
            }
            ("__timerReset", [_, Number(t)]) => {
                times[index] = now - *t as f32;
                Undefined
            }
            ("__timerGetTime", [_]) => Number((now - times[index]).into()),
            ("__timerSlot", [_]) => Number(times[index].into()),
            ("__timerSlot", [_, Number(value)]) => {
                times[index] = *value as f32;
                Undefined
            }
            _ => return Err(HostError::new(format!("No matching Interval method '{name}'"))),
        })
    }
}
