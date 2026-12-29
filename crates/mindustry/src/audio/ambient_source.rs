// Source: core/src/mindustry/audio/AmbientSource.java
// Source: core/src/mindustry/audio/SoundControl.java (addAmbientSource)
use super::SoundId;
use crate::{
    arc::util::TaskQueue,
    entities::application_tasks::ApplicationTask,
    world::BuildingRef,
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
