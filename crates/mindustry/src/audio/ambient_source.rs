// Source: core/src/mindustry/audio/AmbientSource.java
// Source: core/src/mindustry/audio/SoundControl.java (addAmbientSource)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (shouldAmbientSound, getAmbientVolume)
use super::SoundId;
use crate::{
    arc::util::TaskQueue,
    core::World,
    entities::{UnitWorld, application_tasks::ApplicationTask},
    game::GameState,
    world::{
        Block, Building, BuildingRef,
        blocks::{distribution::runtime::LogisticsRuntime, power::demand},
    },
};
use std::{cell::Cell, rc::Rc};

pub trait AmbientSource {
    fn x(&self) -> f32;
    fn y(&self) -> f32;
    fn is_valid(&self) -> bool;
    fn should_ambient_sound(&self) -> bool;
    fn ambient_volume(&self) -> f32;
    fn ambient_sound(&self) -> SoundId;
}

/// Read subclass state while still on the world thread. Explicit overrides
/// such as RepairTurret and ForceProjector take precedence over shouldConsume.
pub fn building_volume(
    world: &World,
    units: &UnitWorld,
    game: &GameState,
    building: &Building,
    block: &Block,
) -> f32 {
    if let Some(volume) = world.production.ambient_volume(world, building, &game.env_attrs)
        .or_else(|| world.defense.repair_turret_ambient_volume(building, block))
        .or_else(|| world.defense.force_projector_ambient_volume(building, block))
        .or_else(|| world.defense.regen_projector_ambient_volume(building, block))
        .or_else(|| world.cargo.ambient_volume(world, building))
        .or_else(|| world.payloads.ambient_volume(world, building, units, game))
        .or_else(|| LogisticsRuntime::ambient_volume(world, building))
    {
        return volume;
    }

    let audible = if world.defense.handles(&building.block) {
        let context = demand::DemandContext { units, game, detached_unit: None };
        demand::defense_demand(world, building, None, Some(context))
    } else {
        let state = world.logistics.states.get_ref(&building.reference);
        demand::logistics_should_consume(world, building, state)
    };
    if audible {
        block.ambient_sound_volume * building.efficiency
    } else {
        0.0
    }
}

/// Building.init registrations, in call order. The bootstrap call in
/// SoundControl.addAmbientSource only creates the collector. Calls up to its
/// Core.app.post enter the initial buffer; later calls enter inputSources.
#[derive(Default)]
pub struct AmbientRegistrations {
    started: Option<Rc<Cell<bool>>>,
    initial: Vec<BuildingRef>,
    incoming: Vec<BuildingRef>,
}

impl AmbientRegistrations {
    pub(crate) fn add(&mut self, building: &BuildingRef, tasks: &TaskQueue<ApplicationTask>) {
        match &self.started {
            Some(started) if started.get() => self.incoming.push(building.clone()),
            Some(_) => self.initial.push(building.clone()),
            None => {
                let started = Rc::new(Cell::new(false));
                self.started = Some(started.clone());
                tasks.post(ApplicationTask::Runnable(Rc::new(move || started.set(true))));
            }
        }
    }

    pub fn take(&mut self) -> Option<(Vec<BuildingRef>, Vec<BuildingRef>)> {
        self.started.as_ref()?.get().then(|| (
            std::mem::take(&mut self.initial),
            std::mem::take(&mut self.incoming),
        ))
    }

    pub(crate) fn clear(&mut self) {
        // A runnable posted by the previous world only owns its old flag.
        *self = Self::default();
    }
}
