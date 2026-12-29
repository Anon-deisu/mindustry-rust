// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/entities/comp/UnitComp.java
// Source: core/src/mindustry/world/Build.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidVoid.java
//! Original synchronous construction virtual callbacks.
use crate::{
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, Unit, UnitCombatAccess, unit_ref::UnitRef},
    io::type_io::Object,
    world::{
        BuildingRef, TileRef,
        blocks::{
            defense::block_unit_world::{resolve_building, resolve_building_mut},
            distribution::{
                ItemBridge, ItemBridgeBuild, runtime::LogisticsBlock, state_refs,
                transfer_refs::TransferView,
            },
        },
    },
};
use std::{cell::RefMut, io};

/// CoreBlock.beforePlaceBegan saves the network inventory before the old core
/// and its linked storage are removed. Other blocks have no before-place hook.
pub(crate) fn before_place_began(
    world: &World,
    state: &crate::game::GameState,
    tile: &TileRef,
    block: &ContentRef,
) -> Option<crate::world::modules::ItemModule> {
    if !matches!(world.logistics.definition(block).as_deref(), Some(LogisticsBlock::Core(_))) {
        return None;
    }
    let previous = &world.buildings[&world.resolve_tile(tile).build_id()?];
    if !matches!(world.logistics.definition(&previous.block).as_deref(), Some(LogisticsBlock::Core(_))) {
        return None;
    }
    let mut items = previous.items.as_ref().unwrap().copy();
    if !state.rules.infinite_resources {
        items.remove_stacks(&crate::type_::ItemStack::mult(
            &world.resolve_block(block).requirements,
            state.rules.build_cost_multiplier,
        ));
    }
    Some(items)
}

/// Core upgrades finish immediately on both ends of the BeginPlace RPC.
pub(crate) fn place_began(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    tile: &TileRef,
    block: &ContentRef,
    previous: &ContentRef,
    next_items: Option<crate::world::modules::ItemModule>,
    builder: Option<&UnitRef>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    use crate::{arc::graphics::Color, entities::effect::BlockEffectData};
    if !matches!(world.logistics.definition(block).as_deref(), Some(LogisticsBlock::Core(_)))
        || !matches!(world.logistics.definition(previous).as_deref(), Some(LogisticsBlock::Core(_)))
    {
        return Ok(());
    }
    let team = world.tile_build_ref(tile).map_or(crate::game::team::DERELICT, |receiver| {
        resolve_building(world, access, &receiver, detached.as_deref(), None).team
    });
    world.set_block_on_tile(
        tile, block.clone(), team, 0, combat, access, frame, detached.as_deref_mut(),
    )?;
    let target = world.resolve_tile(tile);
    let current = world.resolve_block(&target.block);
    let (x, y) = (target.drawx(current), target.drawy(current));
    frame.emit_position_effect(world, &current.place_effect, x, y, current.size as f32, Color::WHITE);
    frame.emit_effect_data(
        &world.timers, "upgradeCore", x, y, 0.0, Color::WHITE,
        Some(std::rc::Rc::new(BlockEffectData { block: target.block.clone() })),
        None, None,
    );
    frame.emit_position_effect(world, "upgradeCoreBloom", x, y, current.size as f32, Color::WHITE);
    let team = world.buildings[&target.build_id().unwrap()].team;
    if let Some(items) = next_items {
        if let Some(core) = frame.state.teams.cores(team).first() {
            resolve_building_mut(world, access, core, detached.as_deref_mut(), None)
                .items.as_mut().unwrap().copy_from(&items);
        }
    }
    frame.fire_combat_event(
        world,
        access,
        combat,
        &mut crate::game::event_type::BlockBuildEndEvent {
            tile: tile.clone(),
            team,
            unit: builder.cloned(),
            breaking: false,
            config: Object::Null,
        },
        detached,
        None,
        None,
    )
}

pub(crate) fn update_last_access(
    world: &mut World,
    access: &mut UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    builder: Option<&UnitRef>,
    detached: Option<&mut Unit>,
) {
    use crate::entities::units::UnitControllerKind;
    let Some(builder) = builder else { return };
    let name = match &access.resolve_ref(world, builder, detached.as_deref()).controller {
        UnitControllerKind::Player(player) => Some(frame.players.player(*player).colored_name()),
        UnitControllerKind::Logic(Some(controller)) => {
            resolve_building(world, access, controller, detached.as_deref(), None)
                .last_accessed
                .clone()
        }
        _ => None,
    };
    if let Some(name) = name {
        resolve_building_mut(world, access, receiver, detached, None).last_accessed = Some(name);
    }
}

pub(crate) fn on_deconstructed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    use crate::entities::{PuddleContext, Puddles};
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let Some(module) = &building.liquids else {
        return Ok(());
    };
    let (liquid, amount) = (module.current(), module.current_amount());
    let block = world.resolve_block(&building.block);
    if amount <= 0.0 || (world.liquids[liquid as usize].incinerable && !block.deconstruct_drop_all_liquid) {
        return Ok(());
    }
    let (x, y) = (building.tile_x(), building.tile_y());
    let (size, offset) = (block.size, block.size_offset);
    let per_cell = amount / (size * size) as f32 * 2.0;
    let context = PuddleContext::from_state(
        frame.state,
        combat.environment.delta,
        frame.services.net.client(),
        frame.services.headless,
    );
    for dx in 0..size {
        for dy in 0..size {
            if let Some(tile) = world.tile(x + dx + offset, y + dy + offset) {
                let pos = tile.pos();
                Puddles::deposit(
                    world, combat, access, frame, pos, pos, liquid, per_cell, true, false,
                    context, detached.as_deref_mut(),
                )?;
            }
        }
    }
    Ok(())
}

pub(crate) fn repair(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    team: crate::TeamId,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    use super::defense::block_unit_world::{change_team, check_allow_update};
    change_team(
        world, combat, access.world, frame, receiver, team, true, detached.as_deref_mut(), None,
    )?;
    let building = resolve_building_mut(world, access, receiver, detached.as_deref_mut(), None);
    building.enabled = true;
    if let Some(power) = &mut building.power {
        power.links.clear();
        // powerGraphRemoved splits the connected branches, but the repaired
        // building itself remains present and retains its original graph.
        let id = power.graph;
        let mut graph = world.logistics.graphs.remove(&id).unwrap();
        for branch in graph.remove(world, receiver, combat.environment.delta) {
            world.logistics.graphs.insert(branch.id(), branch);
        }
        world.logistics.graphs.insert(id, graph);
    }
    check_allow_update(world, access, frame, receiver, detached.as_deref_mut(), None);
    world.update_building_proximity_ref(receiver, combat, access, frame)?;
    placed(world, combat, access, frame, receiver, detached.as_deref_mut())?;
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = world.resolve_block(&building.block);
    if block.flags.contains(&crate::world::meta::BlockFlag::HasFogRadius) {
        frame.force_fog_update(building, world.fog_radius(building.id));
    }
    world.tile_changes = world.tile_changes.wrapping_add(1);
    Ok(())
}

fn bridge_definition_mut<'a>(world: &'a World, block: &ContentRef) -> RefMut<'a, ItemBridge> {
    RefMut::map(
        world.logistics.definitions[&block.object_id()].borrow_mut(),
        |definition| match definition {
            LogisticsBlock::ItemBridge(v) => v,
            LogisticsBlock::BufferedItemBridge(v) => &mut v.bridge,
            LogisticsBlock::LiquidBridge(v) => &mut v.bridge,
            _ => unreachable!(),
        },
    )
}
fn bridge_state<'a>(
    world: &'a World,
    access: &'a UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached: Option<&'a Unit>,
) -> &'a ItemBridgeBuild {
    state_refs::state(world, access, reference, detached, None)
        .unwrap()
        .item_bridge()
        .unwrap()
}

impl ItemBridge {
    /// The placement preview and playerPlaced use the same lastBuild and original Tile.
    pub(crate) fn find_link(
        &self,
        world: &World,
        access: &UnitCombatAccess<'_>,
        block: &ContentRef,
        x: i32,
        y: i32,
        detached: Option<&Unit>,
    ) -> Option<TileRef> {
        let current = world.tile(x, y)?;
        let last = self.last_build.as_ref()?;
        let old = resolve_building(world, access, last, detached, None).tile_ref();
        let view = TransferView::new(world, access, detached, None);
        (self.link_valid_tiles(&view, block, current, world.resolve_tile(old), true)
            && *old != current.object_ref()
            && bridge_state(world, access, last, detached).link == -1)
            .then(|| old.clone())
    }
}

pub fn player_placed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    _config: Option<&Object>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    // Building.playerPlaced is empty in the original source.
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = building.block.clone();
    let own_tile = building.tile_ref().clone();
    let Some(definition) = ItemBridge::definition_for(world, &block) else {
        return Ok(());
    };
    let tile = world.resolve_tile(&own_tile);
    let link = definition.find_link(
        world,
        access,
        &block,
        tile.x as i32,
        tile.y as i32,
        detached.as_deref(),
    );
    let link = link.filter(|link| {
        let view = TransferView::new(world, access, detached.as_deref(), None);
        definition.link_valid_tiles(&view, &block, tile, world.resolve_tile(link), true)
    });
    drop(definition);
    if let Some(link) = link {
        let target = world.tile_build_ref(&link).unwrap();
        let link_pos = world.resolve_tile(&link).pos();
        let building = resolve_building(world, access, receiver, detached.as_deref(), None);
        if bridge_state(world, access, receiver, detached.as_deref()).link != link_pos
            && !building.proximity.contains(&target)
        {
            let value = Object::Integer(world.resolve_tile(&own_tile).pos());
            crate::net::input_calls::building_configure_detached(
                frame,
                world,
                access.world,
                combat,
                &target,
                &value,
                detached.as_deref_mut(),
            )?;
        }
    }
    bridge_definition_mut(world, &block).last_build = Some(receiver.clone());
    Ok(())
}

pub fn placed(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    crate::world::blocks::power::placement_callbacks::placed(
        world,
        combat,
        access,
        frame,
        receiver,
        detached.as_deref_mut(),
    )?;
    let building = resolve_building(world, access, receiver, detached.as_deref(), None);
    let block = building.block.clone();
    let is_core = world
        .logistics
        .definitions
        .get(&block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)));
    let team = building.team;
    if is_core {
        frame
            .state
            .teams
            .register_core(team, receiver.clone(), &frame.state.rules);
    }
    if world.resolve_block(&block).subclass.as_deref() == Some("LiquidVoid") {
        crate::world::blocks::sandbox::LiquidVoid::placed(resolve_building_mut(
            world,
            access,
            receiver,
            detached.as_deref_mut(),
            None,
        ));
    }
    crate::world::blocks::defense::turrets::runtime::TurretRuntime::placed_ref(
        world,
        receiver,
        access,
        detached.as_deref_mut(),
    );
    crate::world::blocks::defense::runtime::DefenseRuntime::build_turret_placed_ref(
        world,
        receiver,
        access,
        detached.as_deref_mut(),
    );
    Ok(())
}

pub fn place_ended(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    block: &ContentRef,
    tile: &TileRef,
    _builder: Option<&UnitRef>,
    rotation: i32,
    config: Option<&Object>,
    mut detached: Option<&mut Unit>,
) -> io::Result<()> {
    let value = match config {
        Some(Object::Integer(value)) => Some(*value),
        _ => None,
    };
    crate::world::blocks::environment::runtime::EnvironmentRuntime::place_ended_ref(
        world,
        block,
        tile,
        rotation,
        value,
        combat,
        access,
        frame,
        detached.as_deref_mut(),
    )?;
    crate::world::blocks::defense::turrets::runtime::TurretRuntime::place_ended_ref(
        world,
        block,
        tile,
        access,
        detached.as_deref_mut(),
    );
    Ok(())
}
