// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
use super::{UnitAssemblerBuild, UnitDefinition, UnitState};
use crate::{
    ContentId, EntityId, TeamId,
    core::World,
    entities::unit_world::UnitWorld,
    world::{
        Block, Building, BuildingRef, TILE_SIZE,
        blocks::payloads::{PayloadBlock, PayloadBlockState, PayloadDefinition, PayloadState},
        building_ref::{self, BuildingRefTarget},
    },
};
#[derive(Clone, Debug)]
pub struct UnitAssemblerModule {
    pub payload: PayloadBlock,
    pub tier: i32,
}
impl UnitAssemblerModule {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
        block.rotate = true;
        block.rotate_draw = false;
        block.accepts_payload = true;
        Self { payload, tier: 1 }
    }
    pub fn get_link(
        &self,
        world: &World,
        base: &Block,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: i32,
    ) -> Option<BuildingRef> {
        world
            .block_indexer
            .flagged(team, crate::world::meta::BlockFlag::UnitAssembler)
            .iter()
            .copied()
            .find_map(|id| {
                let build = &world.buildings[&id];
                if build.team != team {
                    return None;
                }
                let definition = world.payloads.definitions.get(&build.block.object_id())?;
                let config = definition.borrow();
                match &*config {
                    PayloadDefinition::Units(UnitDefinition::Assembler(config))
                        if config.module_fits(
                            world.resolve_block(&build.block),
                            build,
                            base,
                            x,
                            y,
                            rotation,
                        ) =>
                    {
                        Some(build.reference.clone())
                    }
                    _ => None,
                }
            })
    }
    pub fn can_place_on(
        &self,
        base: &Block,
        world: &World,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
    ) -> bool {
        self.get_link(
            world,
            base,
            team,
            x as f32 * TILE_SIZE + base.offset,
            y as f32 * TILE_SIZE + base.offset,
            rotation,
        )
        .is_some()
    }
}
pub struct UnitAssemblerModuleBuild {
    pub payload: PayloadBlockState,
    pub link: Option<BuildingRef>,
    pub last_change: i32,
}
impl Default for UnitAssemblerModuleBuild {
    fn default() -> Self {
        Self {
            payload: PayloadBlockState::default(),
            link: None,
            last_change: -2,
        }
    }
}
impl UnitAssemblerModuleBuild {
    pub fn find_link(
        &mut self,
        config: &UnitAssemblerModule,
        world: &mut World,
        units: &mut UnitWorld,
        id: EntityId,
    ) {
        let module = world.buildings[&id].reference.clone();
        if let Some(link) = &self.link {
            remove_module(world, units, link, &module);
        }
        let building = &world.buildings[&id];
        self.link = config.get_link(
            world,
            world.resolve_block(&building.block),
            building.team,
            building.tile_ref().x() as f32 * TILE_SIZE
                + world.resolve_block(&building.block).offset,
            building.tile_ref().y() as f32 * TILE_SIZE
                + world.resolve_block(&building.block).offset,
            building.rotation,
        );
        if let Some(link) = &self.link {
            with_assembler(world, units, link, |_, state| {
                if !state.modules.contains(&module) {
                    state.modules.push(module);
                }
            });
            check_tier(world, units, link);
        }
    }
}
pub(super) fn assembler_state<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> (&'a Building, &'a UnitAssemblerBuild) {
    assembler_state_with_detached(world, units, reference, None)
}
pub(super) fn assembler_state_with_detached<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
    detached: Option<&'a crate::entities::Unit>,
) -> (&'a Building, &'a UnitAssemblerBuild) {
    if let Some(building) = world
        .buildings
        .get(&reference.id())
        .filter(|building| building.reference == *reference)
    {
        let PayloadState::Units(UnitState::Assembler(state)) = &world.payloads.states[&building.id]
        else {
            unreachable!("assembler reference points to assembler");
        };
        return (building, state);
    }
    let payload = detached
        .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
        .or_else(|| world.building_ref_parts(units).find_payload(reference))
        .unwrap();
    let PayloadState::Units(UnitState::Assembler(state)) = payload.payloads.as_deref().unwrap()
    else {
        unreachable!("assembler reference points to assembler");
    };
    (&payload.build, state)
}
pub(super) fn with_assembler<R>(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &BuildingRef,
    action: impl FnOnce(&Building, &mut UnitAssemblerBuild) -> R,
) -> R {
    building_ref::with_building_ref(
        world,
        units,
        reference,
        |target, world, _units| match target {
            BuildingRefTarget::Live(id) => {
                let PayloadState::Units(UnitState::Assembler(state)) =
                    world.payloads.states.get_mut(&id).unwrap()
                else {
                    unreachable!("assembler reference points to assembler");
                };
                action(&world.buildings[&id], state)
            }
            BuildingRefTarget::Payload(payload) => {
                let PayloadState::Units(UnitState::Assembler(state)) =
                    payload.payloads.as_deref_mut().unwrap()
                else {
                    unreachable!("assembler reference points to assembler");
                };
                action(&payload.build, state)
            }
        },
    )
}
pub(super) fn remove_module(
    world: &mut World,
    units: &mut UnitWorld,
    link: &BuildingRef,
    module: &BuildingRef,
) {
    remove_module_access(
        world,
        &mut crate::entities::unit_combat_access::UnitCombatAccess::new(units),
        link,
        module,
        None,
    );
}
pub(super) fn remove_module_access(
    world: &mut World,
    units: &mut crate::entities::unit_combat_access::UnitCombatAccess<'_>,
    link: &BuildingRef,
    module: &BuildingRef,
    mut detached: Option<&mut crate::entities::Unit>,
) {
    with_assembler_access(world, units, link, detached.as_deref_mut(), |state| {
        state.modules.retain(|reference| reference != module)
    });
    check_tier_access(world, units, link, detached);
}
fn with_assembler_access<R>(
    world: &mut World,
    units: &mut crate::entities::unit_combat_access::UnitCombatAccess<'_>,
    reference: &BuildingRef,
    detached: Option<&mut crate::entities::Unit>,
    action: impl FnOnce(&mut UnitAssemblerBuild) -> R,
) -> R {
    if world
        .buildings
        .get(&reference.id())
        .is_some_and(|building| building.reference == *reference)
    {
        let PayloadState::Units(UnitState::Assembler(state)) =
            world.payloads.states.get_mut(&reference.id()).unwrap()
        else {
            unreachable!("assembler reference points to assembler");
        };
        return action(state);
    }
    let payload = crate::world::building_ref::BuildingRefPartsMut {
        buildings: &mut world.buildings,
        retired_buildings: &mut world.retired_buildings,
        payloads: &mut world.payloads.states,
        units: &mut units.world.units,
        block_units: &mut units.world.block_units,
        retired_units: &mut units.world.retired_units,
    }
    .find_payload(reference, detached, None)
    .unwrap();
    let PayloadState::Units(UnitState::Assembler(state)) = payload.payloads.as_deref_mut().unwrap()
    else {
        unreachable!("assembler reference points to assembler");
    };
    action(state)
}
pub(super) fn check_tier(world: &mut World, units: &mut UnitWorld, link: &BuildingRef) {
    check_tier_access(
        world,
        &mut crate::entities::unit_combat_access::UnitCombatAccess::new(units),
        link,
        None,
    );
}
pub(super) fn check_tier_access(
    world: &mut World,
    units: &mut crate::entities::unit_combat_access::UnitCombatAccess<'_>,
    link: &BuildingRef,
    mut detached: Option<&mut crate::entities::Unit>,
) {
    let modules = with_assembler_access(world, units, link, detached.as_deref_mut(), |state| {
        state.modules.clone()
    });
    let parts = crate::world::building_ref::BuildingRefParts {
        buildings: &world.buildings,
        retired_buildings: &world.retired_buildings,
        payloads: &world.payloads.states,
        units: &units.world.units,
        block_units: &units.world.block_units,
        retired_units: &units.world.retired_units,
    };
    let mut ordered: Vec<_> = modules
        .into_iter()
        .map(|reference| {
            let building = parts.resolve(&reference, &[], detached.as_deref().as_slice(), &[]);
            let definition = world.payloads.definitions[&building.block.object_id()].borrow();
            let PayloadDefinition::Units(UnitDefinition::AssemblerModule(config)) = &*definition
            else {
                unreachable!("assembler owns module list");
            };
            (config.tier, reference)
        })
        .collect();
    ordered.sort_by_key(|(tier, _)| *tier);
    let tiers = ordered.iter().map(|(tier, _)| *tier).collect();
    with_assembler_access(world, units, link, detached, |state| {
        state.modules = ordered
            .into_iter()
            .map(|(_, reference)| reference)
            .collect();
        state.check_tier(tiers);
    });
}
