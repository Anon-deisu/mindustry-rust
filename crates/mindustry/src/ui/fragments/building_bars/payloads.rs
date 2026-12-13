// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java (setBars, fraction)
// Source: core/src/mindustry/world/blocks/payloads/PayloadDeconstructor.java (setBars)
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java (setBars)
// Source: core/src/mindustry/world/blocks/payloads/PayloadUnloader.java (inherited setBars)
use crate::{
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar, dialogs::building_view},
    world::{Building, blocks::payloads::{
        Payload, PayloadDefinition, PayloadExtraDefinition, PayloadExtraState, PayloadState,
    }},
};
use super::{BarKind, put};

pub(super) fn append(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    let Some(handle) = world.payloads.definitions.get(&building.block.object_id()) else {
        return;
    };
    if matches!(&*handle.borrow(),
        PayloadDefinition::Constructor(_) | PayloadDefinition::SingleBlockProducer(_)
        | PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(_))
        | PayloadDefinition::Loader(_) | PayloadDefinition::Unloader(_)
    ) {
        put(kinds, "progress".into(), BarKind::PayloadProgress);
    }
}

pub(super) fn sample(world: &World, units: &UnitWorld, building: &Building, bundle: &Bundle) -> Bar {
    let state = match building_view::payload_state(world, units, &building.reference) {
        PayloadState::Producer(state) => {
            let definition = world.payloads.definitions[&building.block.object_id()].borrow();
            let recipe = match &*definition {
                PayloadDefinition::Constructor(_) => state.recipe.as_ref(),
                PayloadDefinition::SingleBlockProducer(config) => Some(&config.result),
                _ => unreachable!(),
            };
            let fraction = state.fraction(recipe.map(|id| world.resolve_block(id)));
            return Bar::new(
                bundle.format("bar.progress", &[&crate::arc::util::strings::auto_fixed(fraction * 100.0, 0)]),
                Pal::AMMO,
                fraction,
            );
        }
        PayloadState::Extra(PayloadExtraState::Deconstructor(state)) => return state.progress_bar(bundle),
        PayloadState::Loader(state) => state,
        PayloadState::Unloader(state) => &state.loader,
        _ => unreachable!(),
    };
    let item_total = state.base.payload.as_ref().and_then(|reference| {
        let payload = reference.borrow();
        let Payload::Build(payload) = &*payload else { unreachable!() };
        let carried = world.resolve_building_ref(units, &payload.build, None);
        world.resolve_block(&carried.block).has_items
            .then(|| carried.items.as_ref().unwrap().total())
    });
    let name = match item_total {
        Some(total) => bundle.format("bar.items", &[&total.to_string()]),
        None => bundle.format("bar.loadprogress", &["0"]),
    };
    Bar::new(name, Pal::ITEMS, state.fraction(world, units, None))
}
