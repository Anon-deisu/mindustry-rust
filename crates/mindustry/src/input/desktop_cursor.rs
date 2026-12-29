// Source: core/src/mindustry/input/DesktopInput.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/ConstructBlock.java
// Source: core/src/mindustry/world/blocks/defense/Door.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java
// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java

use super::{DesktopInput, PlaceMode, command_selection_queries::selected_enemy_unit};
use crate::{
    entities::comp::Player,
    game::Teams,
    ui::fonts::Cursor,
    world::{
        BlockClass, Building,
        blocks::{
            campaign::LandingPadBuild,
            defense::runtime::DefenseBlock,
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::{LogicBlock, MessageBlock, runtime::LogicDefinition},
            payloads::{PayloadDefinition, PayloadState},
            units::{UnitDefinition, UnitState},
        },
        build::BuildContext,
    },
};

impl DesktopInput {
    /// DesktopInput.pollInputPlayer: later cursor assignments override earlier
    /// ones. Selection acts on the offset tile, targeting on raw mouse position.
    pub fn world_cursor(
        &self,
        player: &Player,
        context: &BuildContext<'_>,
        network_client: bool,
    ) -> Cursor {
        let (world, units, state) = (context.world, context.units, context.state);
        if player.dead(world, units) {
            return Cursor::Arrow;
        }
        let mouse = self.raw_cursor_world;
        let (x, y) =
            self.handler
                .tile_position(world, mouse.x, mouse.y, self.mode == PlaceMode::Breaking);
        let Some(tile) = world.tile(x, y) else {
            return Cursor::Arrow;
        };
        let build = world.build(x, y);
        let mut cursor = Cursor::Arrow;
        if let Some(build) = build.filter(|b| Teams::can_interact(player.team, b.team)) {
            if building_hand_cursor(build, context, network_client) {
                cursor = Cursor::Hand;
            }
        }
        let builder = player.is_builder(world, units);
        if builder
            && self
                .handler
                .can_repair_derelict(tile.pos(), player, context, network_client)
        {
            cursor = Cursor::Repair;
        }
        let placing = self.handler.is_placing();
        if (placing && builder) || !self.handler.select_plans.is_empty() {
            cursor = Cursor::Hand;
        }
        if !placing
            && self.handler.can_mine(
                Some(tile.pos()),
                player,
                world,
                units,
                false,
                self.double_tap_mine,
            )
        {
            cursor = Cursor::Drill;
        }
        if self.handler.command_mode && !self.handler.command_units.borrow().is_empty() {
            let enemy_build = build.is_some_and(|b| {
                b.team != player.team
                    && !context.fog.building_in_fog(
                        b,
                        player.team,
                        world,
                        &state.rules,
                        state.is_campaign(),
                    )
            });
            if enemy_build
                || selected_enemy_unit(
                    world,
                    units,
                    player.team,
                    mouse.x,
                    mouse.y,
                    context.fog,
                    state,
                )
                .is_some_and(|target| {
                    let target = units.resolve_ref(world, &target, None);
                    self.handler.command_units.borrow().iter().any(|selected| {
                        let unit = units.resolve_ref(world, selected, None);
                        let ty = units.unit_type(unit.type_id);
                        target.check_target(ty.target_air, ty.target_ground)
                    })
                })
            {
                cursor = Cursor::Target;
            }
        }
        if self.mode == PlaceMode::None
            && self
                .handler
                .plan_at(player, units, world, x, y, 1)
                .is_some()
        {
            cursor = Cursor::Hand;
        }
        if self
            .handler
            .can_tap_player(mouse.x, mouse.y, player, world, units)
        {
            cursor = Cursor::Unload;
        }
        cursor
    }
}

fn building_hand_cursor(
    build: &Building,
    context: &BuildContext<'_>,
    network_client: bool,
) -> bool {
    let (world, state) = (context.world, context.state);
    let block = world.resolve_block(&build.block);
    // Vanilla content uses anonymous classes. Resolve their actual runtime
    // definitions rather than the mutable subclass strings in a data patch.
    let id = build.block.object_id();
    if world.blocks.class(&build.block) == BlockClass::ConstructBlock {
        return true;
    }
    if let Some(definition) = world.defense.blocks.get(&id) {
        return matches!(&*definition.borrow(), DefenseBlock::Door(_)) || block.configurable;
    }
    if let Some(definition) = world.processors.definitions.get(&id) {
        return block.configurable
            && match &*definition.borrow() {
                LogicDefinition::Message(_) => MessageBlock::accessible(block, &state.rules),
                LogicDefinition::Processor(_) => LogicBlock::accessible(block, &state.rules),
                _ => true,
            };
    }
    if let Some(definition) = world.logistics.definitions.get(&id) {
        return match &*definition.borrow() {
            LogisticsBlock::LandingPad(_) => {
                block.configurable && LandingPadBuild::accessible(build, state)
            }
            LogisticsBlock::LaunchPad(_) => {
                block.configurable && state.is_campaign() && !network_client
            }
            LogisticsBlock::Accelerator(config) => {
                let LogisticsState::Accelerator(accelerator) =
                    world.logistics.states.get_ref(&build.reference).unwrap()
                else {
                    unreachable!()
                };
                accelerator.can_launch(config, world, build, state, network_client)
                    || block.configurable
            }
            _ => block.configurable,
        };
    }
    if let Some(definition) = world.payloads.definitions.get(&id) {
        if let PayloadDefinition::Units(UnitDefinition::Reconstructor(config)) =
            &*definition.borrow()
        {
            let PayloadState::Units(UnitState::Reconstructor(reconstructor)) =
                &world.payloads.states[&build.id]
            else {
                unreachable!()
            };
            return block.configurable
                && reconstructor.can_set_command(config, build.team, context.units, state);
        }
    }
    block.configurable
}
