// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java:307-317
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitWorld},
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::blocks::{payloads::update::PayloadEvent, units::UnitDefinition},
};
use std::io;

pub fn read_client(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    packet: &RpcPacket,
) -> io::Result<()> {
    packet.read(|input| {
        let position = input.read_i32()?;
        let tile = (position != -1).then_some(position);
        match packet.id {
            RpcId::AssemblerDroneSpawned => {
                UnitDefinition::assembler_drone_spawned(world, frame, tile, input.read_i32()?);
            }
            RpcId::AssemblerUnitSpawned => {
                let delta = units.last_delta;
                if let Some(event) = UnitDefinition::assembler_unit_spawned(
                    world, units, combat, frame, tile, delta, None,
                )
                .map_err(io::Error::other)?
                {
                    world.payloads.events.push(PayloadEvent::UnitCreated(event));
                }
            }
            _ => unreachable!(),
        }
        Ok(())
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::settings::Settings,
        core::{
            Logic,
            net_client::NetClient,
            net_server::NetServer,
            runtime_context::{RuntimePlayerUnitResolver, RuntimeServices},
        },
        game::{Universe, team::SHARDED},
        net::{Net, administration::Administration},
        service::AchievementContext,
        type_::UnitType,
        world::{
            Block, BlockClass, BlockStore, Building, Definition,
            blocks::{
                payloads::{PayloadContent, PayloadDefinition, PayloadState},
                units::{
                    AssemblerUnitPlan, UnitAssembler, UnitAssemblerBuild, UnitBlock, UnitState,
                },
            },
        },
    };

    fn assembler(world: &World) -> &UnitAssemblerBuild {
        let id = world.build(1, 2).unwrap().id;
        let PayloadState::Units(UnitState::Assembler(state)) = &world.payloads.states[&id] else {
            panic!("expected assembler at (1, 2)")
        };
        state
    }

    fn deliver(packet: RpcPacket) -> io::Result<Logic> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut base = Block::new(1, "assembler");
        let mut config = UnitAssembler::new(&mut base);
        config.plans.push(AssemblerUnitPlan::new(0, 60.0, vec![]));
        let block = blocks.declare(base, BlockClass::UnitAssembler);
        let mut other = Block::new(2, "unit-block");
        let other_config = UnitBlock::new(&mut other);
        let other = blocks.declare(other, BlockClass::UnitBlock);
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 1);
        logic
            .units
            .unit_types
            .insert(0, UnitType::new(0, "dagger").into());
        let world = &mut logic.world;
        world.resize(3, 3);
        for (block, definition, pos) in [
            (block, UnitDefinition::Assembler(config), (1, 2)),
            (other, UnitDefinition::Block(other_config), (0, 0)),
        ] {
            world.payloads.definitions.insert(
                block.object_id(),
                Definition::new(block.clone(), PayloadDefinition::Units(definition)),
            );
            let mut building = Building::new(world.resolve_block(&block), SHARDED, (0, 0), 0);
            building.set_id(block.id() as i32);
            let tile = world.tiles.getn_mut(pos.0, pos.1);
            tile.block = block.clone();
            tile.build = Some(building.object_ref());
            building.bind_tile_ref(tile.object_ref());
            world.payloads.install_new_state(building.id, &block, 0);
            world.buildings.insert(building.id, building);
        }
        let id = world.build(1, 2).unwrap().id;
        let Some(PayloadState::Units(UnitState::Assembler(state))) =
            world.payloads.states.get_mut(&id)
        else {
            unreachable!()
        };
        state.progress = 0.75;
        state.drone_progress = 0.5;
        state.blocks.add_one(PayloadContent::Unit(0));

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
            headless: true,
            effect_viewport: None,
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
        // Null, out of bounds, empty tile, and a different UnitBuild.
        for position in [-1_i32, 3 << 16, 1, 0] {
            let mut stale = packet.clone();
            stale.data[..4].copy_from_slice(&position.to_be_bytes());
            read_client(world, &mut logic.units, &mut logic.combat, &mut frame, &stale)?;
        }
        let state = assembler(world);
        assert_eq!(state.progress, 0.75);
        assert_eq!(state.drone_progress, 0.5);
        assert!(state.when_synced_units.is_empty());
        assert_eq!(state.blocks.total(), 1);
        read_client(world, &mut logic.units, &mut logic.combat, &mut frame, &packet)?;
        Ok(logic)
    }

    #[test]
    fn drone_spawn_reads_tile_then_id_and_queues_until_sync() -> io::Result<()> {
        let logic = deliver(RpcPacket {
            id: RpcId::AssemblerDroneSpawned,
            data: vec![0, 1, 0, 2, 0x12, 0x34, 0x56, 0x78],
        })?;
        let state = assembler(&logic.world);
        assert_eq!(state.drone_progress, 0.0);
        assert_eq!(state.when_synced_units, [0x1234_5678]);
        assert_eq!(state.progress, 0.75);
        assert_eq!(state.blocks.total(), 1);
        Ok(())
    }

    #[test]
    fn unit_spawn_reads_only_tile_and_does_not_add_client_unit() -> io::Result<()> {
        let logic = deliver(RpcPacket {
            id: RpcId::AssemblerUnitSpawned,
            data: vec![0, 1, 0, 2],
        })?;
        let state = assembler(&logic.world);
        assert_eq!(state.progress, 0.0);
        assert!(state.blocks.is_empty());
        assert_eq!(state.drone_progress, 0.5);
        assert!(logic.units.units.is_empty());
        assert_eq!(logic.units.count_type(SHARDED, 0), 0);
        Ok(())
    }
}
