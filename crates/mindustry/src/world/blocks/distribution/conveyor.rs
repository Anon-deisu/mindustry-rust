// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
use super::ItemWorldView;

use super::ItemWorld;
use crate::{ContentId, TilePosition};
use std::io::{self, Read, Write};

pub const ITEM_SPACE: f32 = 0.4;
pub const CAPACITY: usize = 3;

#[derive(Debug, Clone)]
pub struct Conveyor {
    pub speed: f32,
    pub displayed_speed: f32,
    pub push_units: bool,
    pub junction_replacement: Option<crate::ctype::ContentRef>,
    pub bridge_replacement: Option<crate::ctype::ContentRef>,
}

impl Default for Conveyor {
    fn default() -> Self {
        Self {
            speed: 0.0,
            displayed_speed: 0.0,
            push_units: true,
            junction_replacement: None,
            bridge_replacement: None,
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
    pub ids: [Option<crate::ctype::ContentRef>; CAPACITY],
    pub xs: [f32; CAPACITY],
    pub ys: [f32; CAPACITY],
    pub len: usize,
    pub next: Option<crate::world::BuildingRef>,
    pub next_conveyor: Option<crate::world::BuildingRef>,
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
            ids: std::array::from_fn(|_| None),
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
    /// Java object-array references include slots beyond the active sequence length.
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        for reference in self.ids.iter().flatten() { visit(reference); }
    }

    pub const VERSION: u8 = 1;

    pub fn apply_proximity(
        &mut self,
        blending: [i32; 5],
        next: Option<crate::world::BuildingRef>,
        next_conveyor: Option<crate::world::BuildingRef>,
        aligned: bool,
    ) {
        self.blend_bits = blending[0];
        self.blend_scale_x = blending[1];
        self.blend_scale_y = blending[2];
        self.blending = blending[4];
        self.next = next;
        self.next_conveyor = next_conveyor;
        self.aligned = aligned;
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
            && !(world.block(&world.building(source).block).rotate
                && self.next.as_ref().is_some_and(|next| world.building(source).reference == *next))
    }

    pub fn handle_item<K: Copy + Eq>(
        &mut self,
        world: &mut impl ItemWorld<K>,
        position: K,
        source: K,
        item: &crate::ctype::ContentRef,
    ) {
        let facing = world.facing_direction(source, position);
        self.handle_item_building(world.building_mut(position), facing, item);
    }
    pub fn handle_item_building(
        &mut self,
        building: &mut crate::world::Building,
        facing: i32,
        item: &crate::ctype::ContentRef,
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
        building.no_sleep();
        building.items.as_mut().unwrap().add(item, 1);
        let index = if angle.abs() == 0 { 0 } else { self.mid };
        self.add(index);
        self.xs[index] = x;
        self.ys[index] = if angle.abs() == 0 { 0.0 } else { 0.5 };
        self.ids[index] = Some(item.clone());
    }

    pub fn accept_stack(&self, amount: i32) -> i32 {
        ((self.min_item / ITEM_SPACE) as i32).min(amount)
    }

    pub fn handle_stack(
        &mut self,
        world: &mut impl ItemWorld,
        position: TilePosition,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) {
        self.handle_stack_building(world.building_mut(position), item, amount);
    }

    pub(super) fn handle_stack_building(
        &mut self,
        building: &mut crate::world::Building,
        item: &crate::ctype::ContentRef,
        amount: i32,
    ) {
        let amount = amount.min((CAPACITY - self.len) as i32);
        for i in (0..amount).rev() {
            self.add(0);
            self.xs[0] = 0.0;
            self.ys[0] = i as f32 * ITEM_SPACE;
            self.ids[0] = Some(item.clone());
            building.items.as_mut().unwrap().add(item, 1);
        }
        building.no_sleep();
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
        building.no_sleep();
        let mut removed = 0;
        for _ in 0..amount {
            for i in 0..self.len {
                if self.ids[i].as_ref() == Some(item) {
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
        item: &crate::ctype::ContentRef,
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
    pub fn first_item(&self) -> Option<crate::ctype::ContentRef> {
        if self.len == 0 {
            None
        } else {
            self.ids[self.len - 1].clone()
        }
    }

    pub fn add(&mut self, offset: usize) {
        for i in ((offset + 1)..=self.len.max(offset + 1)).rev() {
            self.ids[i] = self.ids[i - 1].clone();
            self.xs[i] = self.xs[i - 1];
            self.ys[i] = self.ys[i - 1];
        }
        self.len += 1;
    }

    pub fn remove(&mut self, offset: usize) {
        for i in offset..self.len - 1 {
            self.ids[i] = self.ids[i + 1].clone();
            self.xs[i] = self.xs[i + 1];
            self.ys[i] = self.ys[i + 1];
        }
        self.len -= 1;
    }

    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&(self.len as i32).to_be_bytes())?;
        for i in 0..self.len {
            output.write_all(&self.ids[i].as_ref().unwrap().id().to_be_bytes())?;
            output.write_all(&[
                (self.xs[i] * 127.0) as i8 as u8,
                (self.ys[i] * 255.0 - 128.0) as i8 as u8,
            ])?;
        }
        Ok(())
    }

    /// Reads both saved conveyor layouts. Building.readAll immediately runs
    /// update_tile with the active frame after this decode completes.
    pub fn read(&mut self, input: &mut impl Read, revision: u8, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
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
                self.ids[i] = map_item(id);
                self.xs[i] = x;
                self.ys[i] = y;
            }
        }
        Ok(())
    }

    pub fn unit_impulse(
        &self,
        block: &Conveyor,
        building: &mut crate::world::Building,
        unit_x: f32,
        unit_y: f32,
        tile_size: f32,
        delta: f32,
    ) -> Option<(f32, f32)> {
        let b = building;
        if !block.push_units || self.clog_heat > 0.5 || !b.enabled {
            return None;
        }
        b.no_sleep();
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

impl super::runtime::LogisticsRuntime {
    pub fn unit_on(
        world: &mut crate::core::World,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        receiver: &crate::world::BuildingRef,
        unit: &mut crate::entities::Unit,
        delta: f32,
    ) {
        use super::runtime::{LogisticsBlock, LogisticsState};
        use crate::world::blocks::defense::block_unit_world::resolve_building;

        let building = resolve_building(world, access, receiver, Some(&*unit), None);
        let Some(definition) = world.logistics.definitions.get(&building.block.object_id()).cloned()
        else {
            return;
        };
        let definition = definition.borrow();
        let (LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) =
            &*definition
        else {
            return;
        };
        let (x, y) = (unit.x, unit.y);
        let impulse = super::state_refs::with_build_state(
            world,
            access,
            receiver,
            Some(&mut *unit),
            None,
            |building, state| {
                let LogisticsState::Conveyor(state) = state.unwrap() else {
                    unreachable!("Conveyor definition owns ConveyorBuild");
                };
                state.unit_impulse(config, building, x, y, crate::world::TILE_SIZE, delta)
            },
        );
        if let Some((x, y)) = impulse {
            unit.impulse(crate::arc::math::Vec2::new(x, y));
        }
    }
}

