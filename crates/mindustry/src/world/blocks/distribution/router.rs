// Source: core/src/mindustry/world/blocks/distribution/Router.java
use super::ItemWorldView;
use crate::world::{ItemContext, TileRef};

use super::{ItemWorld, TransportKind};
use crate::{ContentId, TilePosition};

#[derive(Debug, Clone, Copy)]
pub struct Router {
    pub speed: f32,
}
impl Default for Router {
    fn default() -> Self {
        Self { speed: 8.0 }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct RouterControl {
    pub aim_x: f32,
    pub aim_y: f32,
    pub shooting: bool,
}

#[derive(Debug, Clone)]
pub struct RouterBuild {
    pub control_unit_id: Option<crate::EntityId>,
    pub cycles: Vec<i8>,
    pub last_item: Option<ContentId>,
    pub last_input: Option<TileRef>,
    pub time: f32,
}

impl RouterBuild {
    pub fn new(item_count: usize) -> Self {
        Self {
            control_unit_id: None,
            cycles: vec![0; item_count],
            last_item: None,
            last_input: None,
            time: 0.0,
        }
    }

    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let b = world.building(position);
        b.team == world.building(source).team
            && self.last_item.is_none()
            && b.items.as_ref().unwrap().total() == 0
    }

    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: ContentId,
    ) {
        let source_tile = world.building(source).tile_ref_opt().cloned();
        self.handle_item_building(world.building_mut(position), source_tile, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        source_tile: Option<TileRef>,
        item: ContentId,
    ) {
        building.items.as_mut().unwrap().add(item, 1);
        self.last_item = Some(item);
        self.time = 0.0;
        self.last_input = source_tile;
    }

    pub fn remove_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        self.remove_stack_from_building(world.building_mut(position), item, amount)
    }
    pub fn remove_stack_from_building(
        &mut self,
        building: &mut crate::world::Building,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        let removed = building.remove_stack(item, amount);
        if removed != 0 && self.last_item == Some(item) {
            self.last_item = None;
        }
        removed
    }

    pub fn tile_target(
        &mut self,
        world: &impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        set: bool,
        control: Option<RouterControl>,
        item_context: ItemContext<'_>,
    ) -> Option<TilePosition> {
        if let Some(control) = control {
            let b = world.building(position);
            let angle =
                crate::arc::math::Angles::angle_between(b.x, b.y, control.aim_x, control.aim_y);
            let direction = (((angle + 45.0) / 90.0) as i32).rem_euclid(4);
            return if control.shooting {
                world
                    .nearby(position, direction)
                    .filter(|&other| world.accept_item(other, position, item, item_context))
            } else {
                None
            };
        }
        let proximity = world.proximity(position);
        let counter = self.cycles[item as usize] as usize;
        for i in 0..proximity.len() {
            let other = proximity[(i + counter) % proximity.len()];
            if set {
                self.cycles[item as usize] =
                    ((self.cycles[item as usize] as usize + 1) % proximity.len()) as i8;
            }
            let other_building = world.building(other);
            if self
                .last_input
                .as_ref()
                .is_some_and(|input| other_building.tile_ref_opt() == Some(input))
                && world.block(&other_building.block).id == crate::content::Blocks::OVERFLOW_GATE
            {
                continue;
            }
            if world.accept_item(other, position, item, item_context) {
                return Some(other);
            }
        }
        None
    }

    pub fn update(
        &mut self,
        block: &Router,
        world: &mut impl ItemWorld,
        position: TilePosition,
        delta: f32,
        control: Option<RouterControl>,
        item_context: ItemContext<'_>,
    ) {
        if self.last_item.is_none() {
            let items = world.building(position).items.as_ref().unwrap();
            if items.total() > 0 {
                self.last_item = items.first();
            }
        }
        if let Some(item) = self.last_item {
            self.time += 1.0 / block.speed * world.building(position).delta(delta);
            if let Some(target) =
                self.tile_target(world, position, item, false, control, item_context)
            {
                if self.time >= 1.0
                    || !(world.kind(target) == TransportKind::Router
                        || world.block(&world.building(target).block).instant_transfer)
                {
                    self.tile_target(world, position, item, true, control, item_context);
                    world.handle_item(target, position, item, item_context);
                    world
                        .building_mut(position)
                        .items
                        .as_mut()
                        .unwrap()
                        .remove(item, 1);
                    self.last_item = None;
                }
            }
        }
    }

    pub fn accept_stack(&self) -> i32 {
        0
    }
    pub fn can_control(size: i32) -> bool {
        size == 1
    }
    pub fn should_auto_target() -> bool {
        false
    }
}

impl crate::world::blocks::control_block::ControlBlock for RouterBuild {
    fn unit_id(&self) -> Option<crate::EntityId> {
        self.control_unit_id
    }

    fn can_control(&self) -> bool {
        // RouterBuild::can_control(size) is the content-size predicate.  The
        // state itself is already attached to a concrete one-tile Router.
        true
    }

    fn should_auto_target(&self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Block, Building, Tile};

    #[test]
    fn router_retains_the_input_tile_and_wakes_only_for_stack_removal() {
        let mut block = Block::new(1, "router");
        block.has_items = true;
        let input = Tile::new(1, 2, block.reference());
        let replacement = Tile::new(1, 2, block.reference());
        let mut building = Building::new(&block, 1, (1, 0), 0);
        let mut state = RouterBuild::new(1);
        building.sleep(60.0);
        state.handle_item_building(&mut building, Some(input.object_ref()), 0);
        assert!(building.sleeping);
        assert_eq!(state.last_input, Some(input.object_ref()));
        assert_ne!(state.last_input, Some(replacement.object_ref()));
        assert_eq!(state.remove_stack_from_building(&mut building, 0, 1), 1);
        assert!(!building.sleeping);
        assert_eq!(state.last_item, None);
    }
}
