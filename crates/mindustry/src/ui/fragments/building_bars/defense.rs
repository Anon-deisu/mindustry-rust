// Source: core/src/mindustry/world/blocks/defense/ForceProjector.java
// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java
// Source: core/src/mindustry/world/blocks/defense/TargetDummy.java
// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ItemTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PayloadAmmoTurret.java
use crate::{
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::UnitWorld,
    graphics::Pal,
    ui::{Bundle, bar::Bar, dialogs::building_view::defense_state},
    world::{
        Building,
        blocks::defense::{
            runtime::{DefenseBlock, DefensePayloadState, DefenseState},
            turrets::{TurretBuild, TurretDefinition},
        },
    },
};

#[derive(Clone, Copy, Debug)]
pub(super) enum DefenseBarKind {
    Activation,
    Heat,
    Ammo,
    Boost,
    Shield,
    Dps,
}

impl DefenseBarKind {
    pub(super) fn clamp_initial(self) -> bool {
        !matches!(self, Self::Ammo | Self::Shield)
    }
}

pub(super) fn overrides(
    world: &World,
    building: &Building,
) -> Vec<(String, Option<DefenseBarKind>)> {
    let mut result = Vec::new();
    let key = building.block.object_id();
    if let Some(base) = world.defense.base_turret_config(&building.block) {
        if base.activation_time > 0.0 {
            result.push(("activationtimer".into(), Some(DefenseBarKind::Activation)));
        }
        if let Some(handle) = world.defense.turrets.blocks.get(&key) {
            let turret = handle.borrow();
            if turret.heat_requirement > 0.0 {
                result.push(("heat".into(), Some(DefenseBarKind::Heat)));
            }
            if matches!(
                &*turret,
                TurretDefinition::Item(_) | TurretDefinition::PayloadAmmo(_)
            ) {
                result.push(("ammo".into(), Some(DefenseBarKind::Ammo)));
            }
        }
    } else if let Some(handle) = world.defense.blocks.get(&key) {
        match &*handle.borrow() {
            DefenseBlock::Force(_) => result.push(("shield".into(), Some(DefenseBarKind::Shield))),
            DefenseBlock::Overdrive(_) => {
                result.push(("boost".into(), Some(DefenseBarKind::Boost)))
            }
            DefenseBlock::TargetDummy(_) => {
                result.push(("health".into(), None));
                result.push(("dps".into(), Some(DefenseBarKind::Dps)));
            }
            _ => {}
        }
    }
    result
}

fn carried<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    building: &Building,
) -> Option<&'a DefensePayloadState> {
    if world
        .buildings
        .get(&building.id)
        .is_some_and(|live| live.reference == building.reference)
    {
        return None;
    }
    let payload = world
        .building_ref_parts(units)
        .find_payload(&building.reference)
        .unwrap();
    Some(payload.defense.as_deref().unwrap())
}

fn turret<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a TurretBuild {
    if let Some(payload) = carried(world, units, building) {
        payload.turret.as_ref().unwrap()
    } else {
        &world.defense.turrets.states[&building.id]
    }
}

pub(super) fn ammo_fraction(world: &World, units: &UnitWorld, building: &Building) -> f32 {
    let config = world.defense.turrets.blocks[&building.block.object_id()].borrow();
    turret(world, units, building).total_ammo as f32 / config.max_ammo as f32
}

pub(super) fn shield_fraction(world: &World, units: &UnitWorld, building: &Building) -> f32 {
    let config = world.defense.blocks[&building.block.object_id()].borrow();
    let DefenseBlock::Force(config) = &*config else {
        unreachable!()
    };
    let DefenseState::Force {
        broken,
        buildup,
        phase_heat,
        ..
    } = defense_state(world, units, &building.reference)
    else {
        unreachable!()
    };
    if *broken {
        0.0
    } else {
        1.0 - buildup / (config.shield_health + config.phase_shield_boost * phase_heat)
    }
}

impl crate::world::blocks::defense::target_dummy::TargetDummyDisplay for Bundle {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.format(key, &values.iter().map(String::as_str).collect::<Vec<_>>())
    }
}

pub(super) fn sample(
    kind: DefenseBarKind,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    bundle: &Bundle,
) -> Bar {
    let key = building.block.object_id();
    match kind {
        DefenseBarKind::Activation => {
            let config = world.defense.base_turret_config(&building.block).unwrap();
            let state = if let Some(payload) = carried(world, units, building) {
                payload.base_turret().unwrap()
            } else {
                world.defense.base_turret_state(building.id).unwrap()
            };
            let remaining = state.activation_timer;
            let (name, color) = if remaining > 0.0 {
                (
                    bundle.format(
                        "bar.activationtimer",
                        &[&((remaining / 60.0).ceil() as i32).to_string()],
                    ),
                    Pal::LIGHT_ORANGE,
                )
            } else {
                (
                    bundle.get("bar.activated").unwrap().to_owned(),
                    Pal::TECH_BLUE,
                )
            };
            Bar::new(name, color, 1.0 - remaining / config.activation_time)
        }
        DefenseBarKind::Heat => {
            let config = world.defense.turrets.blocks[&key].borrow();
            let heat = turret(world, units, building).heat_req;
            let fraction = heat / config.heat_requirement;
            let efficiency = Mathf::min(fraction, config.max_heat_efficiency) * 100.0;
            Bar::new(
                bundle.format(
                    "bar.heatpercent",
                    &[&(heat as i32).to_string(), &(efficiency as i32).to_string()],
                ),
                Pal::LIGHT_ORANGE,
                fraction,
            )
        }
        DefenseBarKind::Ammo => Bar::new(
            bundle.get("stat.ammo").unwrap(),
            Pal::AMMO,
            ammo_fraction(world, units, building),
        ),
        DefenseBarKind::Boost => {
            let config = world.defense.blocks[&key].borrow();
            let DefenseBlock::Overdrive(config) = &*config else {
                unreachable!()
            };
            let DefenseState::Overdrive { phase_heat, .. } =
                defense_state(world, units, &building.reference)
            else {
                unreachable!()
            };
            let boost =
                (config.speed_boost + phase_heat * config.speed_boost_phase) * building.efficiency;
            let maximum = if config.has_boost {
                config.speed_boost + config.speed_boost_phase
            } else {
                config.speed_boost
            };
            let percent = Mathf::round(Mathf::max(boost * 100.0 - 100.0, 0.0));
            Bar::new(
                bundle.format("bar.boost", &[&percent.to_string()]),
                Pal::ACCENT,
                boost / maximum,
            )
        }
        DefenseBarKind::Shield => {
            let mut bar = Bar::new(
                bundle.get("stat.shieldhealth").unwrap(),
                Pal::ACCENT,
                shield_fraction(world, units, building),
            );
            bar.blink_color(Color::WHITE);
            bar
        }
        DefenseBarKind::Dps => {
            let config = world.defense.blocks[&key].borrow();
            let DefenseBlock::TargetDummy(config) = &*config else {
                unreachable!()
            };
            let DefenseState::TargetDummy(state) = defense_state(world, units, &building.reference)
            else {
                unreachable!()
            };
            Bar::new(
                state.display_dps(config, false, bundle),
                Pal::AMMO,
                1.0 - state.reset / state.reset_time,
            )
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::Logic,
        graphics::DrawList,
        ui::{element::Bounds, fragments::building_bars::BuildingBars},
        world::{Block, BlockClass, BlockStore, blocks::defense::turrets::ItemTurret},
    };

    #[test]
    fn turret_bars_keep_inherited_order_and_update_the_same_hover_actors() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut base = Block::new(1, "heated-cannon");
        base.health = 100;
        let mut turret = ItemTurret::new(&mut base);
        turret.activation_time = 120.0;
        turret.heat_requirement = 10.0;
        turret.max_heat_efficiency = 1.25;
        turret.max_ammo = 20;
        let reference = blocks.declare(base, BlockClass::ItemTurret);
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 0);
        let world = &mut logic.world;
        world
            .defense
            .turrets
            .register(&reference, TurretDefinition::Item(turret));
        let mut building = Building::new(world.resolve_block(&reference), 1, (0, 0), 0);
        building.set_id(1);
        let selected = building.object_ref();
        world.buildings.insert(1, building);
        let mut state = TurretBuild::default();
        state.activation_timer = 61.0;
        state.heat_req = 20.9;
        state.total_ammo = 10;
        world.defense.turrets.states.insert(1, state);
        let bundle = Bundle::parse(
            "stat.health=HP\nbar.activationtimer=Ready in {0}\nbar.activated=Ready\nbar.heatpercent={0}:{1}%\nstat.ammo=Ammo",
        ).unwrap();
        let mut bars = BuildingBars::default();
        let icons = crate::ui::fonts::ContentIcons::default();
        bars.prepare(&logic, &selected, 1, &bundle, &icons);
        assert_eq!(
            bars.bars
                .iter()
                .map(|(_, bar)| bar.name.as_str())
                .collect::<Vec<_>>(),
            ["HP", "Ready in 2", "20:125%", "Ammo"]
        );
        assert_eq!(bars.bars[2].1.value, 1.0);
        assert_eq!(bars.bars[3].1.value, 0.5);
        let state = logic.world.defense.turrets.states.get_mut(&1).unwrap();
        state.activation_timer = 0.0;
        state.heat_req = 5.0;
        state.total_ammo = 0;
        bars.draw(
            &mut DrawList::new(),
            &logic,
            &selected,
            Bounds::new(0.0, 0.0, 160.0, 104.0),
            1.0,
            &bundle,
            &icons,
            24.0,
        );
        assert_eq!(bars.bars[1].1.name, "Ready");
        assert_eq!(bars.bars[1].1.color, Pal::TECH_BLUE);
        assert_eq!(bars.bars[2].1.name, "5:50%");
        assert_eq!(bars.bars[3].1.value, 0.425);
    }
}
