// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
use super::ItemWorld;
use super::ItemWorldView;
use crate::world::ItemContext;
use crate::{
    ContentId, TilePosition,
    world::{Block, meta::BlockGroup},
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct DuctRouter {
    pub speed: f32,
}
impl Default for DuctRouter {
    fn default() -> Self {
        Self { speed: 5.0 }
    }
}
impl DuctRouter {
    pub fn apply(&self, block: &mut Block) {
        block.group = BlockGroup::Transportation;
        block.update = true;
        block.solid = false;
        block.has_items = true;
        block.unloadable = false;
        block.item_capacity = 1;
        block.no_update_disabled = true;
        block.configurable = true;
        block.save_config = true;
        block.rotate = true;
        block.clear_on_double_tap = true;
        block.under_bullets = true;
        block.priority = -1.0;
        block.env_enabled = 7;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }
}
#[derive(Clone, Debug, Default)]
pub struct DuctRouterBuild {
    pub sort_item: Option<crate::ctype::ContentRef>,
    pub progress: f32,
    pub current: Option<crate::ctype::ContentRef>,
}
impl DuctRouterBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Some(reference) = &self.sort_item { visit(reference); }
        if let Some(reference) = &self.current { visit(reference); }
    }

    pub const VERSION: u8 = 1;
    pub fn update(
        &mut self,
        config: &DuctRouter,
        world: &mut impl ItemWorld,
        position: TilePosition,
        delta: f32,
        item_context: ItemContext<'_>,
    ) {
        self.progress += world.building(position).edelta(delta) / config.speed * 2.0;
        if let Some(item) = self.current.clone() {
            let item = &item;
            if self.progress >= 1.0 - 1.0 / config.speed {
                if let Some(target) = self.target(world, position, item_context) {
                    world.handle_item(target, position, item, item_context);
                    world
                        .building_mut(position)
                        .items
                        .as_mut()
                        .unwrap()
                        .remove(item, 1);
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
        world: &mut impl ItemWorld,
        position: TilePosition,
        item_context: ItemContext<'_>,
    ) -> Option<TilePosition> {
        let item = self.current.as_ref()?;
        let b = world.building(position);
        let (x, y) = (b.x, b.y);
        let dump = b.cdump as usize;
        let rotation = b.rotation;
        let team = b.team;
        let proximity = world.proximity(position);
        for i in 0..proximity.len() {
            let other = proximity[(i + dump) % proximity.len()];
            let target = world.building(other);
            let relative = crate::world::Tile::relative_float(x, y, target.x, target.y) as i32;
            let accepted = !(self.sort_item.is_some()
                && (Some(item) == self.sort_item.as_ref()) != (relative == rotation))
                && relative != (rotation + 2) % 4
                && target.team == team
                && world.accept_item(other, position, item, item_context);
            let b = world.building_mut(position);
            b.cdump = (b.cdump + 1) % proximity.len() as i32;
            if accepted {
                return Some(other);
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
    pub fn configure(&mut self, item: Option<crate::ctype::ContentRef>) {
        self.sort_item = item;
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.sort_item.as_ref().map_or(-1, crate::ctype::ContentRef::id).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        if revision >= 1 {
            let mut bytes = [0; 2];
            input.read_exact(&mut bytes)?;
            let id = i16::from_be_bytes(bytes);
            self.sort_item = if id == -1 { None } else { map_item(id) };
        }
        Ok(())
    }
}
