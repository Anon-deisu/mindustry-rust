// Source: core/src/mindustry/entities/comp/BuildingComp.java (AmbientSource)
// Source: core/src/mindustry/audio/SoundControl.java (AudioThread.doLoop)
//! Called by the ambient collector while borrowing the original object owners.
use crate::{
    audio::SoundId,
    core::World,
    entities::UnitWorld,
    game::GameState,
    world::{Building, BuildingRef, blocks::{
        defense::runtime::{DefenseBlock, DefenseState},
        distribution::runtime::{LogisticsBlock, LogisticsState},
        payloads::BuildingOwnedState,
        production::runtime::{ProductionBlock, ProductionState},
    }},
};

pub enum AmbientReading {
    Invalid,
    Silent,
    Playing { sound: SoundId, x: f32, y: f32, volume: f32 },
}

/// Resolve the retained allocation, not the current occupant of its entity ID.
/// The body and every subclass state remain in their canonical owner throughout.
pub fn read_source(
    world: &World,
    units: &UnitWorld,
    game: &GameState,
    reference: &BuildingRef,
) -> AmbientReading {
    let owners = world.building_ref_parts(units);
    let building = owners.resolve(reference, &[], &[], &[]);
    if !world.building_is_valid(building) {
        return AmbientReading::Invalid;
    }
    let payload = owners.find_payload(reference);
    if !should_ambient_sound(world, units, game, building, payload) {
        return AmbientReading::Silent;
    }
    let block = world.resolve_block(&building.block);
    let volume = ambient_volume(world, building, payload) * block.ambient_sound_volume;
    if volume > 0.00001 {
        AmbientReading::Playing {
            sound: world.declared_sounds.loaded_sound_id(&block.ambient_sound).unwrap(),
            x: building.x,
            y: building.y,
            volume,
        }
    } else {
        AmbientReading::Silent
    }
}

fn production_state<'a>(world: &'a World, building: &Building, payload: Option<&'a BuildingOwnedState>) -> &'a ProductionState {
    match payload {
        Some(payload) => &payload.production.as_ref().unwrap().state,
        None => &world.production.states[&building.id],
    }
}

fn defense_state<'a>(world: &'a World, building: &Building, payload: Option<&'a BuildingOwnedState>) -> &'a DefenseState {
    match payload {
        Some(payload) => payload.defense.as_ref().unwrap().defense.as_ref().unwrap(),
        None => &world.defense.states[&building.id],
    }
}

fn logistics_state<'a>(world: &'a World, building: &Building, payload: Option<&'a BuildingOwnedState>) -> &'a LogisticsState {
    match payload {
        Some(payload) => payload.logistics.as_deref().unwrap(),
        None => world.logistics.states.get_ref(&building.reference).unwrap(),
    }
}

fn should_ambient_sound(world: &World, units: &UnitWorld, game: &GameState, building: &Building, payload: Option<&BuildingOwnedState>) -> bool {
    if let Some(definition) = world.production.blocks.get(&building.block.object_id()) {
        match &*definition.borrow() {
            ProductionBlock::Crafter(_) | ProductionBlock::AttributeCrafter(_)
            | ProductionBlock::HeatCrafter(_) | ProductionBlock::HeatProducer(_)
            | ProductionBlock::Separator(_) => return building.efficiency > 0.0,
            ProductionBlock::Drill(_) | ProductionBlock::BurstDrill(_) => {
                return building.efficiency > 0.01
                    && building.items.as_ref().unwrap().total() < world.resolve_block(&building.block).item_capacity;
            }
            _ => {}
        }
    }
    if let Some(definition) = world.defense.blocks.get(&building.block.object_id()) {
        match &*definition.borrow() {
            DefenseBlock::RepairTurret(_) => {
                let DefenseState::RepairTurret(state) = defense_state(world, building, payload) else { unreachable!() };
                return state.should_ambient_sound(building);
            }
            DefenseBlock::Force(config) => {
                let DefenseState::Force { broken, phase_heat, radscl, .. } = defense_state(world, building, payload) else { unreachable!() };
                return !*broken && (config.radius + *phase_heat * config.phase_radius_boost) * *radscl > 1.0;
            }
            _ => {}
        }
    }
    if let Some(definition) = world.logistics.definition(&building.block) {
        match &*definition {
            LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => {
                let LogisticsState::Conveyor(state) = logistics_state(world, building, payload) else { unreachable!() };
                return state.should_ambient_sound();
            }
            LogisticsBlock::StackConveyor(_) => {
                let LogisticsState::StackConveyor(state) = logistics_state(world, building, payload) else { unreachable!() };
                return state.should_ambient_sound();
            }
            _ => {}
        }
    }
    should_consume(world, units, game, building, payload)
}

fn ambient_volume(world: &World, building: &Building, payload: Option<&BuildingOwnedState>) -> f32 {
    if let Some(definition) = world.production.blocks.get(&building.block.object_id()) {
        match &*definition.borrow() {
            ProductionBlock::Drill(_) => {
                let size = world.resolve_block(&building.block).size;
                return building.efficiency * (size * size) as f32 / 4.0;
            }
            ProductionBlock::BurstDrill(config) => {
                let ProductionState::BurstDrill { progress, dominant_item, .. } = production_state(world, building, payload) else { unreachable!() };
                let fraction = match dominant_item {
                    Some(item) => (*progress / config.drill.get_drill_time(item, world.items.resolve(item).hardness)).clamp(0.0, 1.0),
                    None => 0.0,
                };
                let size = world.resolve_block(&building.block).size;
                return building.efficiency * (size * size) as f32 / 4.0
                    * crate::arc::math::Mathf::pow(fraction, 4.0);
            }
            _ => {}
        }
    }
    if let Some(definition) = world.logistics.definition(&building.block) {
        match &*definition {
            LogisticsBlock::SolarGenerator(_) | LogisticsBlock::ThermalGenerator(_)
            | LogisticsBlock::ConsumeGenerator(_) | LogisticsBlock::HeaterGenerator(_)
            | LogisticsBlock::NuclearReactor(_) | LogisticsBlock::ImpactReactor(_)
            | LogisticsBlock::VariableReactor(_) => return match logistics_state(world, building, payload) {
                LogisticsState::SolarGenerator(state) => state.ambient_volume(),
                LogisticsState::ThermalGenerator(state) => state.generator.ambient_volume(),
                LogisticsState::ConsumeGenerator(state) => state.generator.ambient_volume(),
                LogisticsState::HeaterGenerator(state) => state.consumer.generator.ambient_volume(),
                LogisticsState::NuclearReactor(state) => state.generator.ambient_volume(),
                LogisticsState::ImpactReactor(state) => state.ambient_volume(),
                LogisticsState::VariableReactor(state) => state.base.ambient_volume(),
                _ => unreachable!(),
            },
            _ => {}
        }
    }
    // BuildingComp.ambientVolume's actual inherited implementation.
    building.efficiency
}

fn should_consume(world: &World, units: &UnitWorld, game: &GameState, building: &Building, payload: Option<&BuildingOwnedState>) -> bool {
    if let Some(definition) = world.production.blocks.get(&building.block.object_id()) {
        let definition = definition.borrow();
        let block = world.resolve_block(&building.block);
        return match &*definition {
            ProductionBlock::Pump(_) => {
                let ProductionState::Pump { liquid_drop, .. } = production_state(world, building, payload) else { unreachable!() };
                liquid_drop.as_ref().is_some_and(|liquid| building.enabled
                    && building.liquids.as_ref().unwrap().get(liquid) < block.liquid_capacity - 0.01)
            }
            ProductionBlock::SolidPump(config) => building.liquids.as_ref().unwrap().get(&config.result) < block.liquid_capacity - 0.01,
            ProductionBlock::Fracker(config) => building.liquids.as_ref().unwrap().get(&config.pump.result) < block.liquid_capacity - 0.01,
            ProductionBlock::BeamDrill(_) => {
                let ProductionState::BeamDrill(state) = production_state(world, building, payload) else { unreachable!() };
                building.enabled && state.facing.facing_amount > 0 && building.items.as_ref().unwrap().total() < block.item_capacity
            }
            ProductionBlock::WallCrafter(config) => building.items.as_ref().unwrap().get(&config.output) < block.item_capacity,
            ProductionBlock::Incinerator(_) | ProductionBlock::ItemIncinerator(_) | ProductionBlock::HeatConductor(_) => building.should_consume(),
            _ => unreachable!("these production classes override shouldAmbientSound"),
        };
    }
    if world.cargo.definitions.contains_key(&building.block.object_id()) {
        return match payload {
            Some(payload) => payload.cargo.as_ref().unwrap().borrow().should_consume(building),
            None => world.cargo.state_ref(&building.reference).borrow().should_consume(building),
        };
    }
    if world.payloads.definitions.contains_key(&building.block.object_id()) {
        let state = match payload {
            Some(payload) => payload.payloads.as_deref().unwrap(),
            None => &world.payloads.states[&building.id],
        };
        return world.payloads.payload_should_consume(world, building, state, units, game);
    }
    if let Some(definition) = world.logistics.definition(&building.block) {
        return match &*definition {
            LogisticsBlock::LaunchPad(config) => {
                let LogisticsState::LaunchPad(state) = logistics_state(world, building, payload) else { unreachable!() };
                state.should_consume(config)
            }
            LogisticsBlock::ItemBridge(_) | LogisticsBlock::LiquidBridge(_) => {
                let (LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state)) = logistics_state(world, building, payload) else { unreachable!() };
                state.had_valid_link && building.enabled
            }
            LogisticsBlock::BufferedItemBridge(_) => {
                let LogisticsState::BufferedItemBridge(state) = logistics_state(world, building, payload) else { unreachable!() };
                state.bridge.had_valid_link && building.enabled
            }
            _ => building.should_consume(),
        };
    }
    if let Some(payload) = payload {
        if let Some(defense) = &payload.defense {
            return defense.should_consume(world, units, building);
        }
    }
    if world.defense.blocks.contains_key(&building.block.object_id()) {
        return match defense_state(world, building, payload) {
            DefenseState::BuildTurret(state) => !units.resolve_ref(world, &state.unit, None).plans.is_empty()
                && !building.is_heal_suppressed(world.resolve_block(&building.block).suppressable, world.time),
            DefenseState::RepairTurret(state) => state.should_consume(building),
            DefenseState::RepairTower(state) => state.should_consume(),
            DefenseState::Regen(state) => state.should_consume(),
            DefenseState::Shockwave(state) => {
                let definition = world.defense.blocks[&building.block.object_id()].borrow();
                let DefenseBlock::Shockwave(config) = &*definition else { unreachable!() };
                state.should_consume(config)
            }
            _ => building.should_consume(),
        };
    }
    if let Some(definition) = world.defense.turrets.blocks.get(&building.block.object_id()) {
        return world.defense.turrets.states[&building.id].should_consume(&definition.borrow(), building);
    }
    if world.defense.turrets.point_blocks.contains_key(&building.block.object_id()) {
        return world.defense.turrets.point_states[&building.id].should_consume(building);
    }
    if world.defense.turrets.tractor_blocks.contains_key(&building.block.object_id()) {
        return world.defense.turrets.tractor_states[&building.id].should_consume(building);
    }
    building.should_consume()
}
