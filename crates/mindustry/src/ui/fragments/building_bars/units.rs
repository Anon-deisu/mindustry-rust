// Source: core/src/mindustry/world/blocks/units/UnitFactory.java (setBars)
// Source: core/src/mindustry/world/blocks/units/Reconstructor.java (setBars)
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java (setBars)
use crate::{
    arc::util::strings,
    core::World,
    entities::UnitWorld,
    game::GameState,
    graphics::Pal,
    ui::{Bundle, bar::Bar, fonts::{ContentIcons, icon_code}},
    world::{Building, blocks::{
        payloads::{PayloadDefinition, PayloadState},
        units::{UnitDefinition, UnitState},
    }},
};
use super::{BarKind, put, put_liquid};

#[derive(Clone, Copy)]
pub(super) enum UnitBarKind {
    Progress,
    Units,
}

pub(super) fn append(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    let Some(handle) = world.payloads.definitions.get(&building.block.object_id()) else {
        return;
    };
    let definition = handle.borrow();
    match &*definition {
        PayloadDefinition::Units(UnitDefinition::Factory(_) | UnitDefinition::Reconstructor(_)) => {}
        PayloadDefinition::Units(UnitDefinition::Assembler(config)) => {
            // UnitAssembler registers all plan liquids, replacing only the
            // inherited generic liquid bar when a plan supplies named ones.
            let mut plan_liquids = false;
            for plan in &config.plans {
                let requirements = plan.liquid_req.borrow();
                for stack in requirements.iter() {
                    put_liquid(kinds, world, stack.borrow().liquid.clone());
                    plan_liquids = true;
                }
            }
            if plan_liquids {
                kinds.retain(|(key, _)| key != "liquid");
            }
        }
        _ => return,
    }
    put(kinds, "progress".into(), BarKind::UnitProduction(UnitBarKind::Progress));
    put(kinds, "units".into(), BarKind::UnitProduction(UnitBarKind::Units));
}

pub(super) fn sample(
    kind: UnitBarKind,
    world: &World,
    units: &UnitWorld,
    game: &GameState,
    icons: &ContentIcons,
    building: &Building,
    bundle: &Bundle,
) -> Bar {
    let definition = world.payloads.definitions[&building.block.object_id()].borrow();
    let PayloadDefinition::Units(definition) = &*definition else { unreachable!() };
    let PayloadState::Units(state) = crate::ui::dialogs::building_view::payload_state(
        world, units, &building.reference,
    ) else { unreachable!() };
    match kind {
        UnitBarKind::Progress => {
            let fraction = match (definition, state) {
                (UnitDefinition::Factory(config), UnitState::Factory(state)) => state.fraction(config),
                (UnitDefinition::Reconstructor(config), UnitState::Reconstructor(state)) => state.fraction(config),
                (UnitDefinition::Assembler(_), UnitState::Assembler(state)) => state.progress,
                _ => unreachable!(),
            };
            Bar::new(
                bundle.format("bar.progress", &[&strings::auto_fixed(fraction * 100.0, 0)]),
                Pal::AMMO,
                fraction,
            )
        }
        UnitBarKind::Units => {
            let output = match (definition, state) {
                (UnitDefinition::Factory(config), UnitState::Factory(state)) => state.unit_type(config),
                (UnitDefinition::Reconstructor(config), UnitState::Reconstructor(state)) => {
                    state.output_unit(config, building.team, world, units, game)
                }
                (UnitDefinition::Assembler(config), UnitState::Assembler(state)) => Some(state.plan(config).unit.clone()),
                _ => unreachable!(),
            };
            let Some(output) = output else {
                return Bar::new(format!("[lightgray]{}", icon_code("cancel").unwrap()), Pal::POWER, 0.0);
            };
            let unit = units.resolve_unit_type(&output);
            let count = units.count_type(building.team, unit.id());
            let cap = units.unit_payload_cap(game, building.team);
            let cap_text = if !unit.use_unit_cap || cap >= i32::MAX - 1 {
                "\u{221e}".to_owned()
            } else {
                cap.to_string()
            };
            Bar::new(
                bundle.format("bar.unitcap", &[icons.unicode_str(&unit.name), &count.to_string(), &cap_text]),
                Pal::POWER,
                if unit.use_unit_cap { count as f32 / cap as f32 } else { 1.0 },
            )
        }
    }
}
