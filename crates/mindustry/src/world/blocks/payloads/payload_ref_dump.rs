// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java:dump
// Source: core/src/mindustry/world/blocks/payloads/Payload.java:dump
use super::{Payload, PayloadRef};
use crate::{
    arc::math::{Angles, Rect},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess, unit_creation::UnitCreateContext},
    world::Building,
};
use std::io;

impl PayloadRef {
    pub fn dump(
        &self,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached_unit: Option<&mut Unit>,
        _detached_building: Option<&mut Building>,
    ) -> io::Result<bool> {
        self.dump_unit(world, combat, access, frame, detached_unit)
    }

    pub(crate) fn dump_unit(
        &self, world: &mut World, combat: &mut CombatWorld, access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>, mut detached_unit: Option<&mut Unit>,
    ) -> io::Result<bool> {
        let Some(reference) = self.unit_ref() else {
            return Ok(false);
        };
        let unit = access.world.resolve_ref(world, &reference, detached_unit.as_deref());
        let Some(type_ref) = &unit.type_ref else {
            return Ok(true);
        };
        if !access.world.can_create_payload_unit_ref(frame.state, unit.team, type_ref) {
            let payload = self.borrow();
            let Payload::Unit(payload) = &*payload else {
                unreachable!();
            };
            let mut overlay = payload.overlay.borrow_mut();
            overlay.time = 1.0;
            overlay.region = None;
            return Ok(false);
        }
        let definition = access.world.resolve_unit_type(type_ref);
        if crate::entities::comp::vel_comp::solid_for(
            unit,
            definition,
            world,
            World::to_tile(unit.x + Angles::trnsx(unit.rotation, 1.0)),
            World::to_tile(unit.y + Angles::trnsy(unit.rotation, 1.0)),
        ) {
            return Ok(false);
        }
        if !definition.flying {
            let size = unit.physic_size() * 1.05;
            let area = Rect::new(unit.x - size / 2.0, unit.y - size / 2.0, size, size);
            let allow_leg_step = definition.allow_leg_step;
            if access.world.units_in_rect_with_detached(
                world, None, area, detached_unit.as_deref().as_slice(),
            ).iter().any(|other| {
                let other = access.world.resolve_ref(world, other, detached_unit.as_deref());
                other.is_grounded()
                    && access.world.resolve_unit_type(other.type_ref()).allow_leg_step == allow_leg_step
            }) {
                return Ok(false);
            }
        }
        if frame.services.net.client() {
            return Ok(true);
        }
        let (x, y) = (world.rng.range(0.5), world.rng.range(0.5));
        access.world.resolve_ref_mut(world, &reference, detached_unit.as_deref_mut())
            .vel.add_xy(x, y);
        access.world.add_ref(
            &reference,
            &mut UnitCreateContext { world, frame },
            detached_unit.as_deref_mut(),
        )?;
        let reference = self.unit_ref().unwrap();
        {
            let type_ref = access.world.resolve_ref(world, &reference, detached_unit.as_deref())
                .type_ref().clone();
            let definition = access.world.unit_types.resolve(&type_ref);
            let unit = crate::entities::unit_ref::resolve_parts_mut(
                &mut access.world.units,
                &mut access.world.block_units,
                &mut access.world.retired_units,
                &mut world.payloads.states,
                &mut world.retired_buildings,
                &reference,
                detached_unit.as_deref_mut(),
            );
            unit.unloaded(definition, &mut world.rng);
        }
        frame.fire_event(
            world,
            access.world,
            combat,
            &mut crate::game::event_type::UnitUnloadEvent::new(reference.clone()),
            detached_unit.as_deref_mut(),
            None,
        )?;
        let reference = self.unit_ref().unwrap();
        crate::net::call::unit_spawn_from_parts(
            frame.services.net,
            world,
            access,
            frame.state.rules.borrow().fog,
            access.world.resolve_ref(world, &reference, detached_unit.as_deref()),
            frame.services.registry,
            access.world.controller_ref_with_detached(world, &reference, detached_unit.as_deref()),
        )?;
        Ok(true)
    }
}
