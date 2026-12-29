// Source: core/src/mindustry/core/World.java (addMapLoader, loadMap, loadGenerator)
use super::World;
use crate::{
    core::{Logic, runtime_context::UnitFrameContext, sector_loader::with_frame},
    entities::{CombatWorld, UnitCombatAccess},
    game::event_type::WorldLoadBeginEvent,
    io::save_runtime::{SaveRuntime, SaveRuntimeHooks},
    maps::Map,
};
use std::{io, rc::Rc};

pub type MapGenerator<'a> = dyn FnMut(
        &mut World,
        &mut CombatWorld,
        &mut UnitCombatAccess<'_>,
        &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()>
    + 'a;

/// A loader can change state directly or generate tiles with the same frame
/// and WorldLoad listeners used by the sector and file loaders.
pub trait MapLoadContext {
    fn logic(&mut self) -> &mut Logic;
    fn load_generator(
        &mut self,
        width: i32,
        height: i32,
        generator: &mut MapGenerator<'_>,
    ) -> io::Result<()>;
}

pub type CustomMapLoader = dyn Fn(&mut dyn MapLoadContext) -> io::Result<()>;

impl<H: SaveRuntimeHooks> MapLoadContext for SaveRuntime<'_, H> {
    fn logic(&mut self) -> &mut Logic {
        self.logic
    }
    fn load_generator(
        &mut self,
        width: i32,
        height: i32,
        generator: &mut MapGenerator<'_>,
    ) -> io::Result<()> {
        World::load_generator(self, width, height, |runtime| with_frame(runtime, generator))
    }
}

impl World {
    pub fn add_map_loader(
        &mut self,
        map: &Map,
        loader: impl Fn(&mut dyn MapLoadContext) -> io::Result<()> + 'static,
    ) {
        self.custom_map_loaders.insert(map.reference(), Rc::new(loader));
    }

    /// Retain the Runnable while it executes: it may replace its own entry or
    /// register another Map object with the same file.
    pub fn map_loader(&self, map: &Map) -> Option<Rc<CustomMapLoader>> {
        self.custom_map_loaders.get(&map.reference()).cloned()
    }

    pub fn load_generator<'a, H: SaveRuntimeHooks>(
        runtime: &mut SaveRuntime<'a, H>,
        width: i32,
        height: i32,
        generate: impl FnOnce(&mut SaveRuntime<'a, H>) -> io::Result<()>,
    ) -> io::Result<()> {
        runtime.logic.world.begin_map_load();
        with_frame(runtime, |world, _, access, frame| {
            frame.fire_event(world, access, &mut WorldLoadBeginEvent, None, None)
        })?;
        runtime.logic.world.resize(width, height);
        generate(runtime)?;
        runtime.finish_world_load()
    }
}
