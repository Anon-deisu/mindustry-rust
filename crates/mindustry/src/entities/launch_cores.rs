// Source: core/src/mindustry/entities/comp/LaunchCoreComp.java
// Source: core/src/mindustry/entities/comp/TimedComp.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use std::collections::HashMap;

use crate::{
    arc::graphics::Color,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        all_group::AllEntity,
        comp::launch_core_comp::LaunchCore,
        draw_group::DrawEntity,
        entity_pool::EntityHandle,
    },
};

/// One allocation store, shared by the non-mapped Groups.all and Groups.draw.
/// Removing an entity does not reset its interval, block, position, or lifetime.
#[derive(Default)]
pub struct LaunchCores {
    entities: HashMap<EntityHandle, LaunchCore>,
}

impl LaunchCores {
    pub fn insert(&mut self, core: LaunchCore) -> EntityHandle {
        let reference = core.identity.clone();
        self.entities.insert(reference.clone(), core);
        reference
    }

    pub fn create(&mut self) -> EntityHandle {
        self.insert(LaunchCore::create())
    }

    pub fn resolve(&self, reference: &EntityHandle) -> &LaunchCore {
        &self.entities[reference]
    }

    pub fn resolve_mut(&mut self, reference: &EntityHandle) -> &mut LaunchCore {
        self.entities.get_mut(reference).unwrap()
    }

    pub fn add(world: &mut World, core: LaunchCore) -> EntityHandle {
        let reference = world.launch_cores.insert(core);
        Self::add_existing(world, &reference);
        reference
    }

    pub fn add_existing(world: &mut World, reference: &EntityHandle) {
        if world.launch_cores.resolve(reference).added {
            return;
        }
        world.all_entities.add(AllEntity::LaunchCore(reference.clone()));
        world.draw_entities.add(DrawEntity::LaunchCore(reference.clone()));
        world.launch_cores.resolve_mut(reference).added = true;
    }

    pub fn remove_ref(world: &mut World, reference: &EntityHandle) {
        if !world.launch_cores.resolve(reference).added {
            return;
        }
        world.all_entities.remove(&AllEntity::LaunchCore(reference.clone()));
        world.draw_entities.remove(&DrawEntity::LaunchCore(reference.clone()));
        world.launch_cores.resolve_mut(reference).added = false;
    }

    pub fn collect_unreferenced(&mut self) {
        // The map key and body.identity hold the two store-owned handles.
        self.entities.retain(|reference, _| reference.reference_count() > 2);
    }

    pub fn update_ref(
        world: &mut World,
        reference: &EntityHandle,
        delta: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let core = world.launch_cores.resolve_mut(reference);
        let fin = core.timed.fin();
        if core.interval.get_first(3.0 - fin * 2.0, world.time) {
            let x = core.cx() + world.rng.range(4.0);
            let y = core.cy() + world.rng.range(4.0);
            frame.emit_plain_effect(&world.timers, "rocketSmokeLarge", x, y, fin, Color::WHITE);
        }
        // TimedComp has priority 100: smoke observes the pre-increment time.
        if core.timed.update(delta) {
            Self::remove_ref(world, reference);
        }
    }
}
