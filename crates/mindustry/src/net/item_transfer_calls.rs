// Source: core/src/mindustry/input/InputHandler.java (item transfers)
// Source: core/src/mindustry/io/TypeIO.java (readItem, readEntity)
// Source: annotations/src/main/java/mindustry/annotations/remote/CallGenerator.java
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, Unit, UnitCombatAccess, UnitRef, UnitWorld,
        comp::miner_comp::{MiningTask, create_item_transfer},
        simulation_timers::SimulationTask,
        sync_group::SyncEntity,
    },
    io::player_serialization,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{BuildingRef, blocks::distribution::stack_refs},
};
use std::io;

pub fn handles(id: RpcId) -> bool {
    matches!(
        id,
        RpcId::TakeItems
            | RpcId::TransferItemEffect
            | RpcId::TransferItemTo
            | RpcId::TransferItemToUnit
    )
}

pub(crate) fn take_body(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: Option<&BuildingRef>,
    item: Option<ContentId>,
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
    let definition = units.unit_type_ref(target.type_id);
    let amount = target.max_accepted(item, &definition).min(amount);
    let removed = stack_refs::remove_stack_ref(
        world,
        &mut UnitCombatAccess::new(units),
        frame,
        building,
        item,
        amount,
        detached.as_deref_mut(),
        None,
    );
    if removed == 0 {
        return;
    }
    units
        .resolve_ref_mut(world, to, detached.as_deref_mut())
        .add_item(item, removed, &definition);
    for index in 0..(removed / 3).clamp(1, 8) {
        world.timers.run(
            index as f32 * 3.0,
            SimulationTask::Mining(MiningTask::TakeEffect {
                building: building.clone(),
                unit: to.clone(),
                item,
            }),
        );
    }
}

pub(crate) fn transfer_body(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    unit: Option<&UnitRef>,
    item: Option<ContentId>,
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
        if source.stack.item == item {
            source.stack.amount = (source.stack.amount - amount).max(0);
        }
        source.team
    });
    for index in 0..(amount / 3).clamp(1, 8) {
        world.timers.run(
            index as f32 * 3.0,
            SimulationTask::Mining(MiningTask::DepositEffect {
                building: building.clone(),
                item,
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
            item,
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
    item: ContentId,
    amount: i32,
    unit: &mut Unit,
) -> io::Result<()> {
    let reference = unit.unit_ref();
    take_items_ref(world, units, frame, building, item, amount, &reference, Some(unit))
}

/// Player-controlled BlockUnits are owned by their building, not Groups.unit.
/// Only a caller already updating a detached unit supplies its borrowed body.
pub(crate) fn take_items_ref(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &BuildingRef,
    item: ContentId,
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
            Some(item),
            amount,
            Some(reference),
            detached.as_deref_mut(),
        );
    }
    if frame.services.net.transmits(RpcId::TakeItems) {
        let packet = RpcPacket::new(RpcId::TakeItems, |output| {
            output.write_i32(
                world
                    .resolve_building_ref_with_detached(
                        units, building, &[], detached.as_deref().as_slice(), &[],
                    )
                    .tile,
            )?;
            output.write_i16(item)?;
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
    item: ContentId,
    amount: i32,
    x: f32,
    y: f32,
    building: &BuildingRef,
) -> io::Result<()> {
    let reference = unit.unit_ref();
    transfer_item_to_ref(
        world, units, combat, frame, &reference, item, amount, x, y, building, Some(unit),
    )
}

pub(crate) fn transfer_item_to_ref(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &UnitRef,
    item: ContentId,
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
            Some(item),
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
            output.write_i16(item)?;
            output.write_i32(amount)?;
            output.write_f32(x)?;
            output.write_f32(y)?;
            output.write_i32(
                world
                    .resolve_building_ref_with_detached(
                        units, building, &[], detached.as_deref().as_slice(), &[],
                    )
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
        RpcId::TransferItemEffect | RpcId::TransferItemToUnit => packet.read(|input| {
            let item = world.items.get(input.read_i16()? as usize);
            let x = input.read_f32()?;
            let y = input.read_f32()?;
            // Both generated packets cast TypeIO.readEntity to Itemsc. Unlike
            // readUnit, this reads a Groups.sync ID without a unit type byte.
            let to = match world.sync_entities.get_by_id(input.read_i32()?) {
                None => return Ok(()),
                Some(SyncEntity::Unit(unit)) => unit,
                Some(_) => {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Groups.sync entity does not implement Itemsc",
                    ));
                }
            };
            let item = item.unwrap().id;
            let done = (packet.id == RpcId::TransferItemToUnit).then(|| MiningTask::AddItem {
                unit: to.clone(),
                item,
            });
            create_item_transfer(
                world,
                units,
                frame,
                item,
                1,
                x,
                y,
                std::rc::Rc::new(to),
                done,
                None,
            );
            Ok(())
        }),
        RpcId::TakeItems => {
            let (building, item, amount, unit) = packet.read(|input| {
                let building = world
                    .build_at(input.read_i32()?)
                    .map(|build| build.object_ref());
                let item = world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.id);
                let amount = input.read_i32()?;
                let unit = player_serialization::read_unit_reference(
                    input,
                    world,
                    units,
                    &frame.state.rules,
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
                    &frame.state.rules,
                    frame.services.player_units,
                )?;
                let item = world
                    .items
                    .get(input.read_i16()? as usize)
                    .map(|item| item.id);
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
        _ => unreachable!("not an item-transfer RPC"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::{graphics::Color, math::Vec2, settings::Settings},
        content::Fx,
        core::{
            Logic,
            net_client::NetClient,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        entities::comp::miner_comp,
        game::{Universe, team::SHARDED},
        graphics::Viewport,
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::{Item, UnitType},
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn itemsc_packets_resolve_at_delivery_and_only_credit_the_captured_unit_on_arrival()
    -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut logic = Logic::new(World::new(blocks, 2, 0), vec![], 1);
        Fx::load(&mut logic.effects);
        let (world, units, combat) = (&mut logic.world, &mut logic.units, &mut logic.combat);
        world.items.push(Item::new(0, "copper", Color::WHITE));
        world.items.push(Item::new(1, "lead", Color::RED));
        let mut definition = UnitType::new(0, "miner");
        definition.item_capacity = 10;
        units.unit_types.insert(0, definition.into());
        let id = 0x1234_5678;
        let mut unit = Unit::new(id, units.unit_type(0), SHARDED);
        unit.added = true;
        let original = unit.unit_ref();
        units.unit_group.add(original.clone());
        units.update_count(SHARDED, 0, 1);
        units.units.insert(id, unit);

        let mut settings = Settings::new();
        let mut net = Net::default();
        net.set_client_connected();
        let mut services = RuntimeServices {
            announcements: None,
            announcement_text: None,
            events: Default::default(),
            script_runtime: None,
            script_bundle: None,
            net: &mut net,
            net_server: &mut NetServer::new(Administration::load(&settings)?, false),
            net_client: Some(&mut NetClient::new()),
            planets: &mut [],
            presets: &[],
            universe: &mut Universe::new(&settings, 0),
            registry: &Default::default(),
            settings: &mut settings,
            service: None,
            achievement: AchievementContext {
                console_shown: false,
                username: "",
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: &mut RuntimePlayerUnitResolver::new(),
            local_player_id: None,
            command_selection: None,
            headless: false,
            effect_viewport: Some(Viewport {
                x: 0.0,
                y: 0.0,
                width: 100.0,
                height: 100.0,
            }),
        };
        let mut frame = UnitFrameContext {
            state: &mut logic.state,
            paths: &mut logic.pathfinder,
            fog: &mut logic.fog,
            players: &mut logic.players,
            effects: &mut logic.effects,
            spawner: &mut logic.spawner,
            unit_physics: &mut logic.physics,
            services: &mut services,
        };

        // Bytes written by both v160.8 CallPackets for (lead, 3.25, -7.5, unit).
        let effect = RpcPacket {
            id: RpcId::from_packet_id(151)?,
            data: vec![
                0, 1, 0x40, 0x50, 0, 0, 0xc0, 0xf0, 0, 0, 0x12, 0x34, 0x56, 0x78,
            ],
        };
        let transfer = RpcPacket {
            id: RpcId::from_packet_id(153)?,
            data: effect.data.clone(),
        };
        for packet in [&effect, &transfer] {
            assert!(handles(packet.id));
            // A Groups.unit entry alone is not an Itemsc wire target.
            read_call(world, units, combat, &mut frame, packet)?;
            let mut null = packet.clone();
            null.data[10..].copy_from_slice(&(-1_i32).to_be_bytes());
            read_call(world, units, combat, &mut frame, &null)?;
        }
        assert!(frame.effects.states.is_empty());
        assert!(world.timers.is_empty());

        world.sync_entities.add(SyncEntity::Unit(original.clone()));
        read_call(world, units, combat, &mut frame, &effect)?;
        assert_eq!(frame.effects.states.len(), 1);
        let state = frame.effects.states.values().next().unwrap();
        assert_eq!(state.effect, frame.effects.find("itemTransfer").unwrap().id);
        assert_eq!(state.position, Vec2::new(3.25, -7.5));
        assert_eq!(state.rotation, 1.0);
        assert_eq!(state.color.get(), Color::RED);
        assert_eq!(
            state.data.as_ref().unwrap().downcast_ref::<UnitRef>(),
            Some(&original)
        );
        assert!(world.timers.is_empty());
        assert_eq!(units.units[&id].stack.amount, 0);

        read_call(world, units, combat, &mut frame, &transfer)?;
        assert_eq!(frame.effects.states.len(), 2);
        assert_eq!(world.timers.len(), 1);
        assert_eq!(units.units[&id].stack.amount, 0);
        units.remove_ref_with_frame(world, combat, &mut frame, &original, None);
        let replacement = Unit::new(id, units.unit_type(0), SHARDED);
        world
            .sync_entities
            .add(SyncEntity::Unit(replacement.unit_ref()));
        units.units.insert(id, replacement);

        world.timers.begin_update(11.0);
        assert!(world.timers.next_due().is_none());
        world.timers.finish_update();
        assert_eq!(units.resolve_ref(world, &original, None).stack.amount, 0);
        world.timers.begin_update(1.0);
        let Some(SimulationTask::Mining(task)) = world.timers.next_due() else {
            panic!("item transfer must finish at tick 12");
        };
        miner_comp::run_task(world, units, &mut frame, task);
        world.timers.finish_task();
        world.timers.finish_update();
        let stack = &units.resolve_ref(world, &original, None).stack;
        assert_eq!((stack.item, stack.amount), (1, 1));
        assert_eq!(units.units[&id].stack.amount, 0);
        assert!(world.timers.is_empty());
        Ok(())
    }
}
