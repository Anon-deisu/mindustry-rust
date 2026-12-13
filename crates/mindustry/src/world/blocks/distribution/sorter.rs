// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
use super::ItemWorldView;
use crate::world::ItemContext;

use super::ItemWorld;

impl crate::core::World {
    /// Canonical configure entry shared by scene UI and logic control.
    pub fn configure_sorter(&mut self, position: TilePosition, item: Option<crate::ctype::ContentRef>) -> bool {
        match self.logistics.states.get_mut(&position) {
            Some(super::runtime::LogisticsState::Sorter(state)) => state.configure(item),
            Some(super::runtime::LogisticsState::DuctRouter(state)) => state.configure(item),
            Some(super::runtime::LogisticsState::StackRouter(state)) => {
                state.router.configure(item)
            }
            Some(super::runtime::LogisticsState::Unloader(state)) => state.sort_item = item,
            Some(super::runtime::LogisticsState::DirectionalUnloader(state)) => {
                state.unload_item = item
            }
            _ => return false,
        }
        self.tile_changes = self.tile_changes.wrapping_add(1);
        self.events
            .push(crate::core::WorldEvent::TileChanged(position));
        true
    }
}
use crate::{ContentId, TilePosition};
use std::io::{self, Read, Write};

#[derive(Debug, Clone, Copy, Default)]
pub struct Sorter {
    pub invert: bool,
}

#[derive(Debug, Clone, Default)]
pub struct SorterBuild {
    pub sort_item: Option<crate::ctype::ContentRef>,
}

impl SorterBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Some(reference) = &self.sort_item { visit(reference); }
    }

    pub const VERSION: u8 = 2;

    pub fn configure(&mut self, item: Option<crate::ctype::ContentRef>) {
        self.sort_item = item;
    }

    pub fn tile_target<K: Copy + Eq>(
        &self,
        block: &Sorter,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
        rotation: &mut i32,
        flip: bool,
        item_context: ItemContext<'_>,
    ) -> Option<K> {
        let direction = world.relative_direction(source, position);
        if direction == -1 {
            return None;
        }
        let instant = |id: K| world.block(&world.building(id).block).instant_transfer;
        if ((Some(item) == self.sort_item.as_ref()) != block.invert) == world.building(position).enabled {
            let target = world.nearby(position, direction);
            if instant(source) && target.is_some_and(instant) {
                None
            } else {
                target
            }
        } else {
            let a = world.nearby(position, (direction - 1).rem_euclid(4));
            let b = world.nearby(position, (direction + 1).rem_euclid(4));
            let accepts = |id: K| {
                !(instant(id) && instant(source))
                    && world.accept_item(id, position, item, item_context)
            };
            let accepts_a = a.is_some_and(accepts);
            let accepts_b = b.is_some_and(accepts);
            match (accepts_a, accepts_b) {
                (true, false) => a,
                (false, true) => b,
                (false, false) => None,
                (true, true) => {
                    let result = if *rotation & (1 << direction) == 0 {
                        a
                    } else {
                        b
                    };
                    if flip {
                        *rotation ^= 1 << direction;
                    }
                    result
                }
            }
        }
    }

    pub fn accept_item<K: Copy + Eq>(
        &self,
        block: &Sorter,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
        item_context: ItemContext<'_>,
    ) -> bool {
        let mut rotation = world.building(position).rotation;
        self.tile_target(
            block,
            world,
            position,
            source,
            item,
            &mut rotation,
            false,
            item_context,
        )
        .is_some_and(|target| {
            world.accept_item(target, position, item, item_context)
                && world.building(target).team == world.building(position).team
        })
    }

    pub fn handle_item<K: Copy + Eq>(
        &self,
        block: &Sorter,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
        item_context: ItemContext<'_>,
    ) {
        let mut rotation = world.building(position).rotation;
        let target = self
            .tile_target(
                block,
                world,
                position,
                source,
                item,
                &mut rotation,
                true,
                item_context,
            )
            .unwrap();
        world.building_mut(position).rotation = rotation;
        world.handle_item(target, position, item, item_context);
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.sort_item.as_ref().map_or(-1, crate::ctype::ContentRef::id).to_be_bytes())
    }

    /// Reads the current (revision 2) subclass payload after Building data.
    pub fn read_current(&mut self, input: &mut impl Read, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        let mut bytes = [0; 2];
        input.read_exact(&mut bytes)?;
        let id = i16::from_be_bytes(bytes);
        self.sort_item = if id == -1 { None } else { map_item(id) };
        Ok(())
    }
}
