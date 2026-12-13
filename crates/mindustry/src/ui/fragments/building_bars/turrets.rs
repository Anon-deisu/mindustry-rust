// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java (setBars)
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java (setBars)
use super::{BarKind, put};
use crate::{
    arc::math::Mathf,
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar},
    world::{Block, Building},
};

#[derive(Clone, Copy)]
pub(super) enum TurretBarKind {
    Activation,
    PointActivation,
    TractorActivation,
    Heat,
}

pub(super) fn append(kinds: &mut Vec<(String, BarKind)>, world: &World, building: &Building) {
    let id = building.block.object_id();
    let turrets = &world.defense.turrets;
    if let Some(handle) = turrets.blocks.get(&id) {
        let config = handle.borrow();
        if config.activation_time > 0.0 {
            put(kinds, "activationtimer".into(), BarKind::Turret(TurretBarKind::Activation));
        }
        if config.heat_requirement > 0.0 {
            put(kinds, "heat".into(), BarKind::Turret(TurretBarKind::Heat));
        }
    } else if let Some(handle) = turrets.point_blocks.get(&id) {
        if handle.borrow().activation_time > 0.0 {
            put(kinds, "activationtimer".into(), BarKind::Turret(TurretBarKind::PointActivation));
        }
    } else if let Some(handle) = turrets.tractor_blocks.get(&id) {
        if handle.borrow().activation_time > 0.0 {
            put(kinds, "activationtimer".into(), BarKind::Turret(TurretBarKind::TractorActivation));
        }
    }
}

fn activation(remaining: f32, duration: f32, bundle: &Bundle) -> Bar {
    let name = if remaining > 0.0 {
        bundle.format("bar.activationtimer", &[&((remaining / 60.0).ceil() as i32).to_string()])
    } else {
        bundle.get("bar.activated").unwrap().to_owned()
    };
    Bar::new(
        name,
        if remaining > 0.0 { Pal::LIGHT_ORANGE } else { Pal::TECH_BLUE },
        1.0 - remaining / duration,
    )
}

pub(super) fn sample(
    kind: TurretBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    _block: &Block,
    bundle: &Bundle,
) -> Bar {
    let id = building.block.object_id();
    let turrets = &world.defense.turrets;
    let payload = world.building_ref_parts(units).find_payload(&building.reference);
    match kind {
        TurretBarKind::Activation | TurretBarKind::Heat => {
            let config = turrets.blocks[&id].borrow();
            let state = if let Some(payload) = payload {
                payload.defense.as_deref().unwrap().turret.as_ref().unwrap()
            } else {
                &turrets.states[&building.id]
            };
            match kind {
                TurretBarKind::Activation => activation(state.activation_timer, config.activation_time, bundle),
                TurretBarKind::Heat => {
                    let fraction = state.heat_req / config.heat_requirement;
                    Bar::new(
                        bundle.format("bar.heatpercent", &[
                            &(state.heat_req as i32).to_string(),
                            &((Mathf::min(fraction, config.max_heat_efficiency) * 100.0) as i32).to_string(),
                        ]),
                        Pal::LIGHT_ORANGE,
                        fraction,
                    )
                }
                _ => unreachable!(),
            }
        }
        TurretBarKind::PointActivation => {
            let config = turrets.point_blocks[&id].borrow();
            let state = if let Some(payload) = payload {
                payload.defense.as_deref().unwrap().point.as_ref().unwrap()
            } else {
                &turrets.point_states[&building.id]
            };
            activation(state.activation_timer, config.activation_time, bundle)
        }
        TurretBarKind::TractorActivation => {
            let config = turrets.tractor_blocks[&id].borrow();
            let state = if let Some(payload) = payload {
                payload.defense.as_deref().unwrap().tractor.as_ref().unwrap()
            } else {
                &turrets.tractor_states[&building.id]
            };
            activation(state.activation_timer, config.activation_time, bundle)
        }
    }
}
