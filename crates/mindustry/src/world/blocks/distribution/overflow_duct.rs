// Source: core/src/mindustry/world/blocks/distribution/OverflowDuct.java
use super::ItemWorld;
use super::ItemWorldView;
use crate::world::ItemContext;
use crate::{
    TilePosition,
    world::{Block, meta::BlockGroup},
};
#[derive(Clone, Debug)]
pub struct OverflowDuct {
    pub speed: f32,
    pub invert: bool,
}
impl Default for OverflowDuct {
    fn default() -> Self {
        Self {
            speed: 5.0,
            invert: false,
        }
    }
}
impl OverflowDuct {
    pub fn apply(&self, block: &mut Block) {
        block.group = BlockGroup::Transportation;
        block.update = true;
        block.solid = false;
        block.has_items = true;
        block.conveyor_placement = true;
        block.unloadable = false;
        block.item_capacity = 1;
        block.no_update_disabled = true;
        block.rotate = true;
        block.under_bullets = true;
        block.priority = -1.0;
        block.env_enabled = 7;
        block.region_rotated1 = 1;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }
}
#[derive(Clone, Debug, Default)]
pub struct OverflowDuctBuild {
    pub progress: f32,
    pub current: Option<crate::ctype::ContentRef>,
}
impl OverflowDuctBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Some(reference) = &self.current { visit(reference); }
    }

    pub fn update(
        &mut self,
        config: &OverflowDuct,
        world: &mut impl ItemWorld,
        position: TilePosition,
        delta: f32,
        item_context: ItemContext<'_>,
    ) {
        self.progress += world.building(position).edelta(delta) / config.speed * 2.0;
        if let Some(item) = self.current.clone() {
            let item = &item;
            if self.progress >= 1.0 - 1.0 / config.speed {
                if let Some(target) = self.target(config, world, position, item_context) {
                    world.handle_item(target, position, item, item_context);
                    let b = world.building_mut(position);
                    b.cdump = if b.cdump == 0 { 2 } else { 0 };
                    b.items.as_mut().unwrap().remove(item, 1);
                    self.current = None;
                    self.progress %= 1.0 - 1.0 / config.speed;
                }
            }
        } else {
            self.progress = 0.0;
        }
        if self.current.is_none() && world.building(position).items.as_ref().unwrap().total() > 0 {
            self.current = world.building(position).items.as_ref().unwrap().first(world.items());
        }
    }
    pub fn target(
        &self,
        config: &OverflowDuct,
        world: &impl ItemWorld,
        position: TilePosition,
        item_context: ItemContext<'_>,
    ) -> Option<TilePosition> {
        let item = self.current.as_ref()?;
        let b = world.building(position);
        let rotation = b.rotation;
        let accepts = |id| {
            world.building(id).team == b.team && world.accept_item(id, position, item, item_context)
        };
        if config.invert {
            let left = world.nearby(position, (rotation + 1) % 4);
            let right = world.nearby(position, (rotation + 3) % 4);
            match (left.is_some_and(accepts), right.is_some_and(accepts)) {
                (true, false) => return left,
                (false, true) => return right,
                (true, true) => return if b.cdump == 0 { left } else { right },
                (false, false) => {}
            }
        }
        let front = world.nearby(position, rotation);
        if front.is_some_and(accepts) {
            return front;
        }
        if config.invert {
            return None;
        }
        for i in -1..=1 {
            let direction = (rotation + ((i + b.cdump + 1) % 3) - 1).rem_euclid(4);
            if direction == rotation {
                continue;
            }
            if let Some(other) = world.nearby(position, direction) {
                if accepts(other) {
                    return Some(other);
                }
            }
        }
        None
    }
    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        self.current.is_none()
            && world.building(position).items.as_ref().unwrap().total() == 0
            && world.facing_direction(source, position) == world.building(position).rotation
    }
    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        item: &crate::ctype::ContentRef,
    ) {
        self.handle_item_building(world.building_mut(position), item);
    }
    pub fn handle_item_building(&mut self, building: &mut crate::world::Building, item: &crate::ctype::ContentRef) {
        self.current = Some(item.clone());
        self.progress = -1.0;
        let b = building;
        b.items.as_mut().unwrap().add(item, 1);
        b.no_sleep();
    }
    pub fn remove_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) -> i32 {
        self.remove_stack_from_building(world.building_mut(position), item, amount)
    }
    pub fn remove_stack_from_building(
        &mut self,
        building: &mut crate::world::Building,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) -> i32 {
        let removed = building.remove_stack(item, amount);
        if self.current.as_ref() == Some(item) {
            self.current = None;
        }
        removed
    }
    pub fn handle_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) {
        world.building_mut(position).handle_stack(item, amount);
        self.current = Some(item.clone());
    }
}
