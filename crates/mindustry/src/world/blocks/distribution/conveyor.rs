// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
use super::ItemWorldView;
use crate::world::ItemContext;

use super::{ItemWorld, TransportKind};
use crate::{ContentId, TilePosition};
use std::io::{self, Read, Write};

pub const ITEM_SPACE: f32 = 0.4;
pub const CAPACITY: usize = 3;

#[derive(Debug, Clone, Copy)]
pub struct Conveyor {
    pub speed: f32,
    pub displayed_speed: f32,
    pub push_units: bool,
}

impl Default for Conveyor {
    fn default() -> Self {
        Self {
            speed: 0.0,
            displayed_speed: 0.0,
            push_units: true,
        }
    }
}

pub trait ConveyorWorld: ItemWorld {
    fn conveyor_min_item(&self, position: TilePosition) -> f32;
    fn set_last_conveyor_x(&mut self, position: TilePosition, x: f32);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConveyorActivity {
    Awake,
    Sleep,
}

#[derive(Debug, Clone)]
pub struct ConveyorBuild {
    pub ids: [ContentId; CAPACITY],
    pub xs: [f32; CAPACITY],
    pub ys: [f32; CAPACITY],
    pub len: usize,
    pub next: Option<TilePosition>,
    pub next_conveyor: Option<TilePosition>,
    pub aligned: bool,
    pub last_inserted: usize,
    pub mid: usize,
    pub min_item: f32,
    pub blend_bits: i32,
    pub blending: i32,
    pub blend_scale_x: i32,
    pub blend_scale_y: i32,
    pub clog_heat: f32,
}

impl Default for ConveyorBuild {
    fn default() -> Self {
        Self {
            ids: [0; CAPACITY],
            xs: [0.0; CAPACITY],
            ys: [0.0; CAPACITY],
            len: 0,
            next: None,
            next_conveyor: None,
            aligned: false,
            last_inserted: 0,
            mid: 0,
            min_item: 1.0,
            blend_bits: 0,
            blending: 0,
            blend_scale_x: 1,
            blend_scale_y: 1,
            clog_heat: 0.0,
        }
    }
}

impl ConveyorBuild {
    pub const VERSION: u8 = 1;

    pub fn on_proximity_update(
        &mut self,
        world: &impl super::TransportWorldView,
        position: TilePosition,
        blending: [i32; 5],
    ) {
        self.blend_bits = blending[0];
        self.blend_scale_x = blending[1];
        self.blend_scale_y = blending[2];
        self.blending = blending[4];
        let b = world.building(position);
        self.next = world.nearby(position, b.rotation);
        self.next_conveyor = self.next.filter(|&id| {
            world.kind(id) == TransportKind::Conveyor && world.building(id).team == b.team
        });
        self.aligned = self
            .next_conveyor
            .is_some_and(|id| world.building(id).rotation == b.rotation);
    }

    pub fn should_ambient_sound(&self) -> bool {
        self.clog_heat <= 0.5
    }

    pub fn animation_frame(
        &self,
        block: &Conveyor,
        world: &impl super::TransportWorldView,
        position: TilePosition,
        time: f32,
        editor: bool,
    ) -> i32 {
        let b = world.building(position);
        if b.enabled && self.clog_heat <= 0.5 && !editor {
            ((time * block.speed * 8.0 * b.time_scale * b.efficiency) % 4.0) as i32
        } else {
            0
        }
    }

    pub fn update(
        &mut self,
        block: &Conveyor,
        world: &mut impl ConveyorWorld,
        position: TilePosition,
        delta: f32,
        item_context: ItemContext<'_>,
    ) -> ConveyorActivity {
        self.min_item = 1.0;
        self.mid = 0;
        if self.len == 0 && (world.building(position).time_scale - 1.0).abs() <= 0.000001 {
            self.clog_heat = 0.0;
            return ConveyorActivity::Sleep;
        }
        let next_max = if self.aligned {
            1.0 - (ITEM_SPACE - world.conveyor_min_item(self.next_conveyor.unwrap())).max(0.0)
        } else {
            1.0
        };
        let moved = block.speed * world.building(position).edelta(delta);
        for i in (0..self.len).rev() {
            let next_pos = if i == self.len - 1 {
                100.0
            } else {
                self.ys[i + 1]
            } - ITEM_SPACE;
            let movement = (next_pos - self.ys[i]).max(0.0).min(moved);
            self.ys[i] += movement;
            if self.ys[i] > next_max {
                self.ys[i] = next_max;
            }
            if self.ys[i] > 0.5 && i > 0 {
                self.mid = i - 1;
            }
            self.xs[i] = approach(self.xs[i], 0.0, moved * 2.0);
            if self.ys[i] >= 1.0 && self.pass(world, position, self.ids[i], item_context) {
                if self.aligned {
                    world.set_last_conveyor_x(self.next_conveyor.unwrap(), self.xs[i]);
                }
                world
                    .building_mut(position)
                    .items
                    .as_mut()
                    .unwrap()
                    .remove(self.ids[i], (self.len - i) as i32);
                self.len = i.min(self.len);
            } else if self.ys[i] < self.min_item {
                self.min_item = self.ys[i];
            }
        }
        if self.min_item < ITEM_SPACE + if self.blend_bits == 1 { 0.3 } else { 0.0 } {
            self.clog_heat = approach(self.clog_heat, 1.0, delta / 60.0);
        } else {
            self.clog_heat = 0.0;
        }
        ConveyorActivity::Awake
    }

    pub fn pass(
        &self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        item_context: ItemContext<'_>,
    ) -> bool {
        if item == -1 {
            return false;
        }
        if let Some(next) = self.next {
            if world.building(next).team == world.building(position).team
                && world.accept_item(next, position, item, item_context)
            {
                world.handle_item(next, position, item, item_context);
                return true;
            }
        }
        false
    }

    pub fn accept_item<K: Copy + Eq>(
        &self,
        world: &impl ItemWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        if self.len >= CAPACITY {
            return false;
        }
        let facing = world.facing_direction(source, position);
        if facing == -1 {
            return false;
        }
        let direction = (facing - world.building(position).rotation).abs();
        ((direction == 0 && self.min_item >= ITEM_SPACE)
            || (direction % 2 == 1 && self.min_item > 0.7))
            && !(world.block(world.building(source).block).rotate
                && self.next.is_some_and(|tile| world.same_at(source, tile)))
    }

    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: ContentId,
    ) {
        let facing = world.facing_direction(source, position);
        self.handle_item_building(world.building_mut(position), facing, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        facing: i32,
        item: ContentId,
    ) {
        if self.len >= CAPACITY {
            return;
        }
        let angle = facing - building.rotation;
        let x = if angle == -1 || angle == 3 {
            1.0
        } else if angle == 1 || angle == -3 {
            -1.0
        } else {
            0.0
        };
        building.items.as_mut().unwrap().add(item, 1);
        let index = if angle.abs() == 0 { 0 } else { self.mid };
        self.add(index);
        self.xs[index] = x;
        self.ys[index] = if angle.abs() == 0 { 0.0 } else { 0.5 };
        self.ids[index] = item;
    }

    pub fn accept_stack(&self, amount: i32) -> i32 {
        ((self.min_item / ITEM_SPACE) as i32).min(amount)
    }

    pub fn handle_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        amount: i32,
    ) {
        let amount = amount.min((CAPACITY - self.len) as i32);
        for i in (0..amount).rev() {
            self.add(0);
            self.xs[0] = 0.0;
            self.ys[0] = i as f32 * ITEM_SPACE;
            self.ids[0] = item;
            world
                .building_mut(position)
                .items
                .as_mut()
                .unwrap()
                .add(item, 1);
        }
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
        let mut removed = 0;
        for _ in 0..amount {
            for i in 0..self.len {
                if self.ids[i] == item {
                    self.remove(i);
                    removed += 1;
                    break;
                }
            }
        }
        building.items.as_mut().unwrap().remove(item, removed);
        removed
    }

    pub fn set_item_amount(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: ContentId,
        value: f64,
    ) {
        let amount = (value as i32).min(CAPACITY as i32);
        let current = world.building(position).items.as_ref().unwrap().get(item);
        if current < amount {
            self.handle_stack(world, position, item, amount - current);
        } else if amount >= 0 && current != amount {
            self.remove_stack(world, position, item, current - amount);
        }
    }

    pub fn progress(&self) -> f64 {
        if self.len == 0 {
            0.0
        } else {
            self.ys[self.len - 1] as f64
        }
    }
    pub fn first_item(&self) -> Option<ContentId> {
        if self.len == 0 || self.ids[self.len - 1] == -1 {
            None
        } else {
            Some(self.ids[self.len - 1])
        }
    }

    pub fn add(&mut self, offset: usize) {
        for i in ((offset + 1)..=self.len.max(offset + 1)).rev() {
            self.ids[i] = self.ids[i - 1];
            self.xs[i] = self.xs[i - 1];
            self.ys[i] = self.ys[i - 1];
        }
        self.len += 1;
    }

    pub fn remove(&mut self, offset: usize) {
        for i in offset..self.len - 1 {
            self.ids[i] = self.ids[i + 1];
            self.xs[i] = self.xs[i + 1];
            self.ys[i] = self.ys[i + 1];
        }
        self.len -= 1;
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&(self.len as i32).to_be_bytes())?;
        for i in 0..self.len {
            output.write_all(&self.ids[i].to_be_bytes())?;
            output.write_all(&[
                (self.xs[i] * 127.0) as i8 as u8,
                (self.ys[i] * 255.0 - 128.0) as i8 as u8,
            ])?;
        }
        Ok(())
    }

    /// Reads both saved conveyor layouts. The world calls update afterwards,
    /// after neighboring buildings have been restored.
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        let amount = i32::from_be_bytes(bytes);
        self.len = (amount as usize).min(CAPACITY);
        for i in 0..amount as usize {
            input.read_exact(&mut bytes)?;
            let (id, x, y) = if revision == 0 {
                (
                    bytes[0] as i16,
                    bytes[1] as i8 as f32 / 127.0,
                    (bytes[2] as i8 as f32 + 128.0) / 255.0,
                )
            } else {
                (
                    i16::from_be_bytes([bytes[0], bytes[1]]),
                    bytes[2] as i8 as f32 / 127.0,
                    (bytes[3] as i8 as f32 + 128.0) / 255.0,
                )
            };
            if i < CAPACITY {
                self.ids[i] = id;
                self.xs[i] = x;
                self.ys[i] = y;
            }
        }
        Ok(())
    }

    pub fn unit_impulse(
        &self,
        block: &Conveyor,
        world: &impl super::TransportWorldView,
        position: TilePosition,
        unit_x: f32,
        unit_y: f32,
        tile_size: f32,
        delta: f32,
    ) -> Option<(f32, f32)> {
        let b = world.building(position);
        if !block.push_units || self.clog_heat > 0.5 || !b.enabled {
            return None;
        }
        let (tx, ty) = match b.rotation.rem_euclid(4) {
            0 => (1.0f32, 0.0f32),
            1 => (0.0, 1.0),
            2 => (-1.0, 0.0),
            _ => (0.0, -1.0),
        };
        let (mut center_x, mut center_y) = (0.0, 0.0);
        if tx.abs() > ty.abs() {
            center_y = ((b.y - unit_y) / 3.0).clamp(-0.1, 0.1);
            if (b.y - unit_y).abs() < 1.0 {
                center_y = 0.0;
            }
        } else {
            center_x = ((b.x - unit_x) / 3.0).clamp(-0.1, 0.1);
            if (b.x - unit_x).abs() < 1.0 {
                center_x = 0.0;
            }
        }
        if self.len as f32 * ITEM_SPACE < 0.9 {
            let speed = block.speed * tile_size * 55.0;
            Some((
                (tx * speed + center_x) * b.delta(delta),
                (ty * speed + center_y) * b.delta(delta),
            ))
        } else {
            None
        }
    }
}

fn approach(value: f32, target: f32, amount: f32) -> f32 {
    if value < target {
        (value + amount).min(target)
    } else {
        (value - amount).max(target)
    }
}
