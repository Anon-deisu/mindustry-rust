// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
use super::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState};
use crate::{
    arc::math::Rand,
    core::World,
    game::Team,
    graphics::{BlockRenderer, DrawList, Lod, draw::RegionSource},
    world::Building,
};

#[derive(Clone, Copy)]
pub(crate) enum PayloadDrawPhase {
    Complete,
    Cached,
    Dynamic,
}
impl PayloadDrawPhase {
    pub(crate) fn cached(self) -> bool {
        matches!(self, Self::Complete | Self::Cached)
    }
    pub(crate) fn dynamic(self) -> bool {
        matches!(self, Self::Complete | Self::Dynamic)
    }
}
impl LogisticsState {
    pub(crate) fn uses_payload_icon(&self) -> bool {
        // ArmoredConveyor inherits ConveyorBuild and shares its state.
        matches!(self, Self::Conveyor(_) | Self::Duct(_) | Self::StackConveyor(_))
    }
}

impl LogisticsRuntime {
    pub(crate) fn draw_world_phase(
        world: &mut World,
        units: &mut crate::entities::UnitWorld,
        reference: &crate::world::BuildingRef,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: Lod,
        phase: PayloadDrawPhase,
        context: &crate::graphics::block_draw::BuildingDrawContext<'_>,
    ) -> bool {
        let building = world.resolve_building_ref(units, reference, None);
        let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) else {
            return false;
        };
        let definition = definition.clone();
        if matches!(&*definition.borrow(), LogisticsBlock::NuclearReactor(_)
            | LogisticsBlock::ImpactReactor(_) | LogisticsBlock::VariableReactor(_))
        {
            let tile = building.tile;
            let mut state = world.logistics.states.remove_ref(reference).unwrap();
            Self::draw_reactor_state(
                world, world.resolve_building_ref(units, reference, None), &mut state,
                context.delta, context.paused, regions, draw, random, &lod,
            );
            world.logistics.states.insert_for(reference, tile, state);
        } else {
            draw_immutable_phase(
                world,
                units,
                building,
                &definition.borrow(),
                world.logistics.states.get_ref(reference).unwrap(),
                regions,
                draw,
                random,
                &lod,
                context.laser_opacity,
                context.bridge_opacity,
                phase,
                false,
            );
        }
        true
    }

    pub fn draw_payload(
        world: &World,
        units: &crate::entities::UnitWorld,
        building: &mut Building,
        state: &mut LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        random: &mut Rand,
        lod: &Lod,
        laser_opacity: f32,
        bridge_opacity: f32,
        delta: f32,
        paused: bool,
    ) -> bool {
        let Some(definition) = world.logistics.definition(&building.block) else {
            return false;
        };
        let block = world.resolve_block(&building.block);
        // These concrete Java payloadDraw overrides deliberately use fullIcon.
        if state.uses_payload_icon() {
            let icon = block
                .full_icon
                .as_ref()
                .expect("Block icons loaded before payload rendering");
            crate::world::draw::sprite(draw, icon, building.x, building.y, 0.0);
            return true;
        }
        let z = draw.z;
        if block.draw_cached {
            draw.z = block.building_cache_layer.layer();
            draw_phase(
                world,
                units,
                building,
                &definition,
                state,
                regions,
                draw,
                random,
                lod,
                laser_opacity,
                bridge_opacity,
                delta,
                paused,
                PayloadDrawPhase::Cached,
                true,
            );
        }
        if block.draw_dynamic {
            draw.z = z;
            draw_phase(
                world,
                units,
                building,
                &definition,
                state,
                regions,
                draw,
                random,
                lod,
                laser_opacity,
                bridge_opacity,
                delta,
                paused,
                PayloadDrawPhase::Dynamic,
                true,
            );
        }
        true
    }
}
fn draw_phase(
    world: &World,
    units: &crate::entities::UnitWorld,
    building: &Building,
    definition: &LogisticsBlock,
    state: &mut LogisticsState,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    random: &mut Rand,
    lod: &Lod,
    laser_opacity: f32,
    bridge_opacity: f32,
    delta: f32,
    paused: bool,
    phase: PayloadDrawPhase,
    carried: bool,
) {
    if LogisticsRuntime::draw_reactor_state(
        world, building, state, delta, paused, regions, draw, random, lod,
    ) {
        return;
    }
    draw_immutable_phase(
        world, units, building, definition, state, regions, draw, random, lod,
        laser_opacity, bridge_opacity, phase, carried,
    );
}
fn draw_immutable_phase(
    world: &World,
    units: &crate::entities::UnitWorld,
    building: &Building,
    definition: &LogisticsBlock,
    state: &LogisticsState,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    random: &mut Rand,
    lod: &Lod,
    laser_opacity: f32,
    bridge_opacity: f32,
    phase: PayloadDrawPhase,
    carried: bool,
) {
    let handled = match (definition, state) {
        (LogisticsBlock::Core(config), LogisticsState::Core(state)) => {
            if state.thruster_time > 0.0 {
                crate::graphics::launch_renderer::draw_core_idle(
                    config,
                    state,
                    building,
                    world.resolve_block(&building.block),
                    regions,
                    draw,
                );
            } else {
                BlockRenderer::draw_building_default(
                    building,
                    world.resolve_block(&building.block),
                    regions,
                    draw,
                );
            }
            true
        }
        (LogisticsBlock::LandingPad(config), LogisticsState::LandingPad(state)) => {
            state.draw(config, world, building, regions, draw);
            true
        }
        (LogisticsBlock::Accelerator(config), LogisticsState::Accelerator(state)) => {
            let launch_block = world.resolve_block(&config.launch_block);
            let icons = BlockRenderer::generated_icons(world, &config.launch_block, regions);
            state.draw(
                config,
                world.resolve_block(&building.block),
                building,
                launch_block,
                launch_block
                    .full_icon
                    .as_ref()
                    .expect("Core icons loaded before payload rendering"),
                &icons,
                Team::get(building.team as i32).color,
                world.time,
                regions,
                draw,
            );
            true
        }
        _ => false,
    };
    if handled {
        return;
    }
    if LogisticsRuntime::draw_bridge_state(
        world,
        building,
        definition,
        state,
        regions,
        draw,
        lod,
        bridge_opacity,
        phase,
    ) {
        return;
    }
    if LogisticsRuntime::draw_power_state(
        world,
        units,
        building,
        definition,
        state,
        regions,
        draw,
        random,
        lod,
        laser_opacity,
        phase,
        carried,
    ) {
        return;
    }
    BlockRenderer::draw_building_default(building, world.resolve_block(&building.block), regions, draw);
}
