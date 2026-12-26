// Source: core/src/mindustry/world/blocks/distribution/Router.java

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
    pub cycles: Vec<i8>,
    pub last_item: Option<ContentId>,
    pub last_input: Option<TilePosition>,
    pub time: f32,
}

impl RouterBuild {
    pub fn new(item_count: usize) -> Self {
        Self {
            cycles: vec![0; item_count],
            last_item: None,
            last_input: None,
            time: 0.0,
        }
    }

    pub fn accept_item(
        &self,
        world: &impl ItemWorld,
        position: TilePosition,
        source: TilePosition,
    ) -> bool {
        let b = world.building(position);
        b.team == world.building(source).team
            && self.last_item.is_none()
            && b.items.as_ref().unwrap().total() == 0
    }

    pub fn handle_item(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        source: TilePosition,
        item: ContentId,
    ) {
        world
            .building_mut(position)
            .items
            .as_mut()
            .unwrap()
            .add(item, 1);
        self.last_item = Some(item);
        self.time = 0.0;
        self.last_input = Some(source);
    }

    pub fn remove_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        amount: i32,
    ) -> i32 {
        let items = world.building_mut(position).items.as_mut().unwrap();
        let removed = items.get(item).min(amount);
        items.remove(item, removed);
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
    ) -> Option<TilePosition> {
        if let Some(control) = control {
            let b = world.building(position);
            let mut angle = (control.aim_y - b.y)
                .atan2(control.aim_x - b.x)
                .to_degrees();
            if angle < 0.0 {
                angle += 360.0;
            }
            let direction = (((angle + 45.0) / 90.0) as i32).rem_euclid(4);
            return if control.shooting {
                world
                    .nearby(position, direction)
                    .filter(|&other| world.accept_item(other, position, item))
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
            if self.last_input == Some(other) && world.kind(other) == TransportKind::OverflowGate {
                continue;
            }
            if world.accept_item(other, position, item) {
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
    ) {
        if self.last_item.is_none() {
            let items = world.building(position).items.as_ref().unwrap();
            if items.total() > 0 {
                self.last_item = items.first();
            }
        }
        if let Some(item) = self.last_item {
            self.time += 1.0 / block.speed * world.building(position).delta(delta);
            if let Some(target) = self.tile_target(world, position, item, false, control) {
                if self.time >= 1.0
                    || !(world.kind(target) == TransportKind::Router
                        || world.block(world.building(target).block).instant_transfer)
                {
                    self.tile_target(world, position, item, true, control);
                    world.handle_item(target, position, item);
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
