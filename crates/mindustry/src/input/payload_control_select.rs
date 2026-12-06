// Source: core/src/mindustry/entities/comp/BuildingComp.java:handleUnitPayload
// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java:onControlSelect
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java:onControlSelect
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java:onControlSelect
use crate::{
    arc::graphics::Color,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitRef, UnitWorld,
        application_tasks::ApplicationTask,
        comp::payload_comp::PayloadUnitIdTask,
        entity_group,
        units::unit_controller::UnitControllerKind,
    },
    world::{BuildingRef, blocks::payloads::{Payload, UnitPayload}},
};
use std::io;

/// PayloadBlock and PayloadConveyor share BuildingComp.handleUnitPayload.
pub fn on_control_select(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &BuildingRef,
    reference: &UnitRef,
) -> io::Result<()> {
    let unit = units.resolve_ref(world, reference, None);
    let source_position = (unit.x, unit.y);
    frame.emit_plain_effect(
        &world.timers, "spawn", unit.x, unit.y, 0.0, Color::WHITE,
    );
    let player = match &units.resolve_ref(world, reference, None).controller {
        UnitControllerKind::Player(player) => Some(player.clone()),
        _ => None,
    };
    if let Some(player) = player {
        frame.set_player_unit(world, units, &player, None)?;
    }
    units.remove_ref(world, combat, frame.services, reference, None);
    let mut controller = units.take_controller_ref(world, reference);
    let (mut unit, _) = units.take_group_unit(reference);
    if frame.services.net.client() {
        unit.set_id(entity_group::next_id());
        if let Some(controller) = &mut controller {
            controller.set_unit(unit.id);
        }
    } else {
        world.app_tasks.post(ApplicationTask::PayloadUnitId(PayloadUnitIdTask {
            unit: reference.clone(),
        }));
    }
    let mut payload = UnitPayload::new(unit);
    payload.controller_state = controller;
    world.control_select_unit_payload_ref(
        building, Payload::Unit(payload), source_position, units, frame,
    ).map_err(io::Error::other)
}
