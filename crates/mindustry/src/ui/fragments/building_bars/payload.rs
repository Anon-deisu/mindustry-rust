// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoLoader.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadDeconstructor.java
// Source: core/src/mindustry/entities/Units.java (getStringCap)
use super::{BarKind, put, put_liquid};
use crate::{
    ContentId, TeamId,
    arc::util::strings::auto_fixed,
    core::{Logic, World},
    graphics::Pal,
    ui::{
        Bundle,
        bar::Bar,
        dialogs::building_view::payload_state,
        fonts::{ContentIcons, icon_code},
    },
    world::{
        Building,
        blocks::{
            payloads::{
                Payload, PayloadDefinition, PayloadExtraDefinition, PayloadExtraState, PayloadState,
            },
            units::{CargoDefinition, UnitDefinition, UnitState},
        },
    },
};

#[derive(Clone, Copy)]
pub(super) enum PayloadBar {
    Progress,
    Units,
    Cargo,
}

pub(super) fn register(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    let key = building.block.object_id();
    if let Some(handle) = world.cargo.definitions.get(&key) {
        if matches!(&*handle.borrow(), CargoDefinition::Loader(_)) {
            put(kinds, "units".into(), BarKind::Payload(PayloadBar::Cargo));
        }
        return;
    }
    let Some(handle) = world.payloads.definitions.get(&key) else {
        return;
    };
    let definition = handle.borrow();
    if let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = &*definition {
        let mut plan_liquids = false;
        for plan in &config.plans {
            for stack in plan.liquid_req.borrow().iter() {
                put_liquid(kinds, world, stack.borrow().liquid);
                plan_liquids = true;
            }
        }
        if plan_liquids {
            kinds.retain(|(key, _)| key != "liquid");
        }
    }
    let unit_output = match &*definition {
        PayloadDefinition::Units(
            UnitDefinition::Factory(_)
            | UnitDefinition::Reconstructor(_)
            | UnitDefinition::Assembler(_),
        ) => true,
        PayloadDefinition::Constructor(_)
        | PayloadDefinition::SingleBlockProducer(_)
        | PayloadDefinition::Loader(_)
        | PayloadDefinition::Unloader(_)
        | PayloadDefinition::Extra(PayloadExtraDefinition::Deconstructor(_)) => false,
        _ => return,
    };
    put(
        kinds,
        "progress".into(),
        BarKind::Payload(PayloadBar::Progress),
    );
    if unit_output {
        put(kinds, "units".into(), BarKind::Payload(PayloadBar::Units));
    }
}

impl PayloadBar {
    pub(super) fn sample(
        self,
        logic: &Logic,
        building: &Building,
        bundle: &Bundle,
        icons: &ContentIcons,
    ) -> Bar {
        let world = &logic.world;
        let key = building.block.object_id();
        if matches!(self, Self::Cargo) {
            let definition = world.cargo.definitions[&key].borrow();
            let CargoDefinition::Loader(loader) = &*definition else {
                unreachable!()
            };
            return unit_cap(logic, building.team, Some(loader.unit_type), bundle, icons);
        }
        let definition = world.payloads.definitions[&key].borrow();
        let state = payload_state(world, &logic.units, &building.reference);
        if matches!(self, Self::Units) {
            let output = match (&*definition, state) {
                (
                    PayloadDefinition::Units(UnitDefinition::Factory(config)),
                    PayloadState::Units(UnitState::Factory(state)),
                ) => state.unit_type(config),
                (
                    PayloadDefinition::Units(UnitDefinition::Reconstructor(config)),
                    PayloadState::Units(UnitState::Reconstructor(state)),
                ) => state.output_unit(config, building.team, &logic.units, &logic.state),
                (
                    PayloadDefinition::Units(UnitDefinition::Assembler(config)),
                    PayloadState::Units(UnitState::Assembler(state)),
                ) => Some(state.plan(config).unit),
                _ => unreachable!(),
            };
            return unit_cap(logic, building.team, output, bundle, icons);
        }
        let progress = match (&*definition, state) {
            (
                PayloadDefinition::Units(UnitDefinition::Factory(config)),
                PayloadState::Units(UnitState::Factory(state)),
            ) => state.fraction(config),
            (
                PayloadDefinition::Units(UnitDefinition::Reconstructor(config)),
                PayloadState::Units(UnitState::Reconstructor(state)),
            ) => state.fraction(config),
            (_, PayloadState::Units(UnitState::Assembler(state))) => state.progress,
            (PayloadDefinition::Constructor(_), PayloadState::Producer(state)) => state.fraction(
                state
                    .recipe
                    .as_ref()
                    .map(|block| world.resolve_block(block)),
            ),
            (PayloadDefinition::SingleBlockProducer(config), PayloadState::Producer(state)) => {
                state.fraction(Some(world.resolve_block(&config.result)))
            }
            (_, PayloadState::Extra(PayloadExtraState::Deconstructor(state))) => {
                return state.progress_bar(bundle);
            }
            (_, PayloadState::Loader(loader))
            | (
                _,
                PayloadState::Unloader(crate::world::blocks::payloads::PayloadUnloaderState {
                    loader,
                    ..
                }),
            ) => {
                let label = match &loader.base.payload {
                    Some(Payload::Build(payload))
                        if world.resolve_block(&payload.build.block).has_items =>
                    {
                        let count = payload.build.items.as_ref().unwrap().total().to_string();
                        bundle.format("bar.items", &[&count])
                    }
                    _ => bundle.format("bar.loadprogress", &["0"]),
                };
                return Bar::new(label, Pal::ITEMS, loader.fraction(&world.blocks));
            }
            _ => unreachable!(),
        };
        Bar::new(
            bundle.format("bar.progress", &[&auto_fixed(progress * 100.0, 0)]),
            Pal::AMMO,
            progress,
        )
    }
}

fn unit_cap(
    logic: &Logic,
    team: TeamId,
    output: Option<ContentId>,
    bundle: &Bundle,
    icons: &ContentIcons,
) -> Bar {
    let Some(id) = output else {
        return Bar::new(
            format!("[lightgray]{}", icon_code("cancel").unwrap()),
            Pal::POWER,
            0.0,
        );
    };
    let unit = logic.units.unit_type(id);
    let count = logic.units.count_type(team, id);
    let cap = logic.units.unit_payload_cap(&logic.state, team);
    let text = if !unit.use_unit_cap || cap >= i32::MAX - 1 {
        "∞".to_owned()
    } else {
        cap.to_string()
    };
    let label = bundle.format(
        "bar.unitcap",
        &[icons.unicode_str(&unit.name), &count.to_string(), &text],
    );
    let fraction = if unit.use_unit_cap {
        count as f32 / cap as f32
    } else {
        1.0
    };
    Bar::new(label, Pal::POWER, fraction)
}
