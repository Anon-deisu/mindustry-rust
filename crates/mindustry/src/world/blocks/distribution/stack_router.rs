// Source: core/src/mindustry/world/blocks/distribution/StackRouter.java
use super::ItemWorldView;
use super::{DuctRouter, DuctRouterBuild, ItemWorld};
use crate::world::ItemContext;
use crate::{TilePosition, arc::graphics::Color, graphics::Pal, world::Block};

#[derive(Clone, Debug)]
pub struct StackRouter {
    pub router: DuctRouter,
    pub base_efficiency: f32,
    pub glow_alpha: f32,
    pub glow_color: Color,
}
impl Default for StackRouter {
    fn default() -> Self {
        Self {
            router: DuctRouter::default(),
            base_efficiency: 0.0,
            glow_alpha: 1.0,
            glow_color: Pal::RED_LIGHT,
        }
    }
}
impl StackRouter {
    // Block.load binds region to the first variant when variants are declared.
    pub(super) fn base_region(block: &Block) -> std::borrow::Cow<'_, str> {
        if block.variants > 0 {
            format!("{}1", block.name).into()
        } else {
            block.name.as_str().into()
        }
    }

    pub fn apply(&self, block: &mut Block) {
        self.router.apply(block);
        block.item_capacity = 10;
        block.draw_dynamic = true;
    }
}

#[derive(Clone, Debug, Default)]
pub struct StackRouterBuild {
    pub router: DuctRouterBuild,
    pub unloading: bool,
}
impl StackRouterBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        self.router.visit_resource_refs(visit);
    }

    pub fn update(
        &mut self,
        config: &StackRouter,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item_context: ItemContext<'_>,
    ) {
        let build = world.building(position);
        let efficiency = if build.enabled {
            build.efficiency + config.base_efficiency
        } else {
            0.0
        };
        let capacity = config.router.speed;
        if !self.unloading
            && self.router.current.is_some()
            && build.items.as_ref().unwrap().total() >= world.block(&build.block).item_capacity
        {
            if self.router.progress < capacity {
                // StackRouter uses efficiency per tick, deliberately not edelta.
                self.router.progress += efficiency;
            }
            if self.router.progress >= capacity {
                self.unloading = true;
                self.router.progress %= capacity;
            }
        }
        if self.unloading {
            if let Some(item) = self.router.current.clone() {
            let item = &item;
                let mut target = self.router.target(world, position, item_context);
                while target.is_some()
                    && world.building(position).items.as_ref().unwrap().get(item) > 0
                {
                    world.handle_item(target.unwrap(), position, item, item_context);
                    world
                        .building_mut(position)
                        .items
                        .as_mut()
                        .unwrap()
                        .remove(item, 1);
                    target = self.router.target(world, position, item_context);
                }
                if world.building(position).items.as_ref().unwrap().get(item) == 0 {
                    self.router.current = None;
                    self.unloading = false;
                }
            }
        }
        let items = world.building(position).items.as_ref().unwrap();
        if (self.router.current.is_none()
            || self.router.current.as_ref().is_some_and(|item| items.get(item) == 0))
            && items.total() > 0
        {
            self.router.current = items.first(world.items());
        }
        if items.total() == 0 {
            self.unloading = false;
            self.router.current = None;
        }
    }

    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
    ) -> bool {
        let build = world.building(position);
        !self.unloading
            && (self.router.current.is_none() || self.router.current.as_ref() == Some(item))
            && build.items.as_ref().unwrap().total() < world.block(&build.block).item_capacity
            && world.facing_direction(source, position) == build.rotation
    }
}
