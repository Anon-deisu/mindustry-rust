// Source: core/src/mindustry/input/InputHandler.java (takeItems, transferItemTo)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    ctype::ContentRef,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld, comp::miner_comp::MiningTask,
        simulation_timers::SimulationTask,
    },
    io::player_serialization,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{BuildingRef, blocks::distribution::stack_refs},
};
use std::io;

pub fn handles(id: RpcId) -> bool {
    matches!(id, RpcId::TakeItems | RpcId::TransferItemTo)
}

fn take_body(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: Option<&BuildingRef>,
    item: Option<ContentRef>,
    amount: i32,
    to: Option<&UnitRef>,
    mut detached: Option<&mut Unit>,
) {
    let (Some(building), Some(to)) = (building, to) else {
        return;
    };
    // The Java body does not add an item-null check to takeItems.
    let item = item.unwrap();
    let target = units.resolve_ref(world, to, detached.as_deref());
    let definition = units.resolve_unit_type(target.type_ref());
    let amount = target.max_accepted(&item, &definition).min(amount);
    let removed = stack_refs::remove_stack_ref(
        world,
        &mut UnitCombatAccess::new(units),
        frame,
        building,
        &item,
        amount,
        detached.as_deref_mut(),
        None,
    );
    if removed == 0 {
        return;
    }
    units.with_unit_type_mut(world, to, detached.as_deref_mut(), |target, definition| {
        target.add_item(item.clone(), removed, definition);
    });
    for index in 0..(removed / 3).clamp(1, 8) {
        world.timers.run(
            index as f32 * 3.0,
            SimulationTask::Mining(MiningTask::TakeEffect {
                building: building.clone(),
                unit: to.clone(),
                item: item.clone(),
            }),
        );
    }
}

fn transfer_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: Option<&UnitRef>,
    item: Option<ContentRef>,
    amount: i32,
    x: f32,
    y: f32,
    building: Option<&BuildingRef>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let Some(building) = building else {
        return Ok(());
    };
    if world
        .resolve_building_ref_with_detached(
            units,
            building,
            &[],
            detached.as_deref().as_slice(),
            &[],
        )
        .items
        .is_none()
    {
        return Ok(());
    }
    let Some(item) = item else {
        return Ok(());
    };
    let source_team = unit.map(|reference| {
        let source = units.resolve_ref_mut(world, reference, detached.as_deref_mut());
        if source.stack.borrow().item.as_ref() == Some(&item) {
            let mut stack = source.stack.borrow_mut();
            stack.amount = (stack.amount - amount).max(0);
        }
        source.team
    });
    for index in 0..(amount / 3).clamp(1, 8) {
        world.timers.run(
            index as f32 * 3.0,
            SimulationTask::Mining(MiningTask::DepositEffect {
                building: building.clone(),
                item: item.clone(),
                amount,
                x,
                y,
            }),
        );
    }
    if amount > 0 {
        stack_refs::handle_stack_ref(
            world,
            combat,
            &mut UnitCombatAccess::new(units),
            frame,
            building,
            &item,
            amount,
            source_team,
            detached,
            None,
        )?;
    }
    Ok(())
}

/// Generated Call executes its local body before serializing the same objects.
pub fn take_items(
    world: &mut World,
    units: &mut UnitWorld,
    _combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &BuildingRef,
    item: ContentRef,
    amount: i32,
    unit: &mut Unit,
) -> io::Result<()> {
    take_items_ref(world, units, frame, building, item, amount, &unit.unit_ref(), Some(unit))
}

pub(super) fn take_items_ref(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &BuildingRef,
    item: ContentRef,
    amount: i32,
    reference: &UnitRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::TakeItems) {
        take_body(
            world,
            units,
            frame,
            Some(building),
            Some(item.clone()),
            amount,
            Some(reference),
            detached.as_deref_mut(),
        );
    }
    if frame.services.net.transmits(RpcId::TakeItems) {
        let packet = RpcPacket::new(RpcId::TakeItems, |output| {
            output.write_i32(
                world
                    .resolve_building_ref_with_detached(units, building, &[], detached.as_deref().as_slice(), &[])
                    .tile,
            )?;
            output.write_i16(world.items.resolve(&item).id())?;
            output.write_i32(amount)?;
            player_serialization::write_unit_reference_with_detached(
                output,
                Some(reference),
                world,
                units,
                frame.services.player_units,
                detached.as_deref(),
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

pub fn transfer_item_to(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: &mut Unit,
    item: ContentRef,
    amount: i32,
    x: f32,
    y: f32,
    building: &BuildingRef,
) -> io::Result<()> {
    transfer_item_to_ref(
        world, units, combat, frame, &unit.unit_ref(), item, amount, x, y, building, Some(unit),
    )
}

pub(super) fn transfer_item_to_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &UnitRef,
    item: ContentRef,
    amount: i32,
    x: f32,
    y: f32,
    building: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    if frame.services.net.invokes_locally(RpcId::TransferItemTo) {
        transfer_body(
            world,
            units,
            combat,
            frame,
            Some(reference),
            Some(item.clone()),
            amount,
            x,
            y,
            Some(building),
            detached.as_deref_mut(),
        )?;
    }
    if frame.services.net.transmits(RpcId::TransferItemTo) {
        let packet = RpcPacket::new(RpcId::TransferItemTo, |output| {
            player_serialization::write_unit_reference_with_detached(
                output,
                Some(reference),
                world,
                units,
                frame.services.player_units,
                detached.as_deref(),
            )?;
            output.write_i16(world.items.resolve(&item).id())?;
            output.write_i32(amount)?;
            output.write_f32(x)?;
            output.write_f32(y)?;
            output.write_i32(
                world
                    .resolve_building_ref_with_detached(units, building, &[], detached.as_deref().as_slice(), &[])
                    .tile,
            )
        })?;
        frame.services.net.send_rpc(&packet)?;
    }
    Ok(())
}

/// Receiver dispatch calls the original body, not the generated sending wrapper.
pub fn read_call(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    match packet.id {
        RpcId::TakeItems => {
            let (building, item, amount, unit) = packet.read(|input| {
                let building = world
                    .build_at(input.read_i32()?)
                    .map(|build| build.object_ref());
                let item = world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.reference());
                let amount = input.read_i32()?;
                let unit = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
                Ok((building, item, amount, unit))
            })?;
            take_body(
                world,
                units,
                frame,
                building.as_ref(),
                item,
                amount,
                unit.as_ref(),
                None,
            );
            Ok(())
        }
        RpcId::TransferItemTo => {
            let (unit, item, amount, x, y, building) = packet.read(|input| {
                let unit = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules.borrow(),
                    frame.services.player_units,
                )?;
                let item = world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.reference());
                let amount = input.read_i32()?;
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                let building = world
                    .build_at(input.read_i32()?)
                    .map(|build| build.object_ref());
                Ok((unit, item, amount, x, y, building))
            })?;
            transfer_body(
                world,
                units,
                combat,
                frame,
                unit.as_ref(),
                item,
                amount,
                x,
                y,
                building.as_ref(),
                None,
            )
        }
        _ => unreachable!("item-transfer receiver only handles its two RPCs"),
    }
}
