// Source: core/src/mindustry/ui/fragments/PlacementFragment.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java (flowItems)
use crate::{
    core::{World, simulation_events::SimulationEventBus},
    entities::UnitWorld,
    game::event_type::Trigger,
    world::{
        BuildingRef,
        blocks::distribution::runtime::LogisticsState,
        building_ref::{BuildingRefTarget, with_building_ref},
    },
};
use std::{cell::RefCell, rc::Rc};

/// The scene's original two references are shared with its Update listener.
#[derive(Clone, Default)]
pub struct PlacementFlow(Rc<RefCell<FlowSelection>>);
#[derive(Default)]
struct FlowSelection {
    last: Option<BuildingRef>,
    next: Option<BuildingRef>,
}
impl PlacementFlow {
    /// hovered() only assigns this on an actual building hit. Other hover
    /// branches do not clear nextFlowBuild in the original implementation.
    pub fn observe(&self, building: BuildingRef) {
        self.0.borrow_mut().next = Some(building);
    }
    pub fn register(&self, events: &SimulationEventBus) {
        let owner = self.clone();
        events.run(Trigger::Update, move |_, context| {
            owner.update(context.world, context.units.world);
            Ok(())
        });
    }
    fn update(&self, world: &mut World, units: &mut UnitWorld) {
        let (last, next) = {
            let selection = self.0.borrow();
            (selection.last.clone(), selection.next.clone())
        };
        if last != next {
            if let Some(last) = last {
                sample(world, units, &last, false);
            }
        }
        self.0.borrow_mut().last = next.clone();
        if let Some(next) = next {
            sample(world, units, &next, true);
        }
    }
}

fn sample(world: &mut World, units: &mut UnitWorld, reference: &BuildingRef, enabled: bool) {
    let time = world.time as f32;
    let item_count = world.items.len();
    let liquid_count = world.liquids.len();
    with_building_ref(world, units, reference, |target, world, _| {
        let (building, state) = match target {
            BuildingRefTarget::Live(id) => (
                world.buildings.get_mut(&id).unwrap(),
                world.logistics.states.get_ref_mut(reference),
            ),
            BuildingRefTarget::Payload(payload) => {
                (&mut payload.build, payload.logistics.as_deref_mut())
            }
        };
        let items = match state {
            Some(LogisticsState::ItemVoid(state)) => Some(&mut state.flow_items),
            _ => building.items.as_mut(),
        };
        if let Some(items) = items {
            if enabled {
                items.update_flow_with_count(time, item_count);
            } else {
                items.stop_flow();
            }
        }
        if let Some(liquids) = building.liquids.as_mut() {
            if enabled {
                liquids.update_flow_with_count(time, liquid_count);
            } else {
                liquids.stop_flow();
            }
        }
    });
}
