// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
use super::ItemWorldView;

use super::ItemWorld;
use crate::{ContentId, TilePosition, arc::math::Mathf, world::Building};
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
    pub ids: [ContentId; CAPACITY],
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

    pub(super) fn begin_update(&mut self, building: &mut Building, delta: f32) -> ConveyorActivity {
        self.min_item = 1.0;
        self.mid = 0;
        if self.len == 0 && Mathf::equal(building.time_scale, 1.0) {
            self.clog_heat = 0.0;
            building.sleep(delta);
            ConveyorActivity::Sleep
        } else {
            ConveyorActivity::Awake
        }
    }

    pub(super) fn advance_item(&mut self, i: usize, moved: f32, next_max: f32) {
        let next_pos = if i == self.len - 1 { 100.0 } else { self.ys[i + 1] } - ITEM_SPACE;
        self.ys[i] += Mathf::clamp_range(next_pos - self.ys[i], 0.0, moved);
        if self.ys[i] > next_max {
            self.ys[i] = next_max;
        }
        if self.ys[i] > 0.5 && i > 0 {
            self.mid = i - 1;
        }
        self.xs[i] = Mathf::approach(self.xs[i], 0.0, moved * 2.0);
    }

    pub(super) fn finish_update(&mut self, building: &mut Building, delta: f32) {
        if self.min_item < ITEM_SPACE + if self.blend_bits == 1 { 0.3 } else { 0.0 } {
            self.clog_heat = Mathf::approach_delta(self.clog_heat, 1.0, 1.0 / 60.0, delta);
        } else {
            self.clog_heat = 0.0;
        }
        building.no_sleep();
    }

    /// ConveyorBuild.read calls updateTile even on a newly decoded BuildPayload.
    /// Its emptyTile has no cached successor, so pass() cannot transfer an item.
    pub(crate) fn after_payload_read(
        &mut self,
        world: &crate::core::World,
        building: &mut Building,
        delta: f32,
    ) {
        use super::runtime::LogisticsBlock;
        if self.begin_update(building, delta) == ConveyorActivity::Sleep {
            return;
        }
        let definition = world.logistics.definition(&building.block).unwrap();
        let (LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config)) =
            &*definition
        else {
            unreachable!()
        };
        let moved = config.speed * building.edelta(delta);
        for i in (0..self.len).rev() {
            self.advance_item(i, moved, 1.0);
            if self.ys[i] < self.min_item {
                self.min_item = self.ys[i];
            }
        }
        self.finish_update(building, delta);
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
        self.accept_direction(
            world.facing_direction(source, position),
            world.building(position).rotation,
        ) && !(world.block(&world.building(source).block).rotate
            && self
                .next
                .as_ref()
                .is_some_and(|next| world.building(source).reference == *next))
    }

    pub(super) fn accept_direction(&self, facing: i32, rotation: i32) -> bool {
        // A real facing tile may still have relativeTo == -1 (including source == this).
        let direction = (facing - rotation).abs();
        self.len < CAPACITY
            && ((direction == 0 && self.min_item >= ITEM_SPACE)
                || (direction % 2 == 1 && self.min_item > 0.7))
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
        // ConveyorBuild.handleItem wakes the building before inserting the item.
        building.no_sleep();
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
        self.handle_stack_building(world.building_mut(position), item, amount);
    }

    pub(super) fn handle_stack_building(
        &mut self,
        building: &mut crate::world::Building,
        item: ContentId,
        amount: i32,
    ) {
        let amount = amount.min((CAPACITY - self.len) as i32);
        for i in (0..amount).rev() {
            self.add(0);
            self.xs[0] = 0.0;
            self.ys[0] = i as f32 * ITEM_SPACE;
            self.ids[0] = item;
            building.items.as_mut().unwrap().add(item, 1);
        }
        // The Java override calls noSleep() after accepting a stack.
        building.no_sleep();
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
        // This override removes from the conveyor's parallel arrays directly,
        // so it must perform the wake-up that Building.removeStack normally
        // performs.
        building.no_sleep();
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
        self.set_item_amount_building(world.building_mut(position), item, value);
    }

    /// ConveyorBuild.setProp bypasses acceptStack's spacing limit.
    pub(crate) fn set_item_amount_building(
        &mut self,
        building: &mut crate::world::Building,
        item: ContentId,
        value: f64,
    ) {
        let amount = (value as i32).min(CAPACITY as i32);
        let current = building.items.as_ref().unwrap().get(item);
        if current < amount {
            self.handle_stack_building(building, item, amount - current);
        } else if amount >= 0 && current != amount {
            self.remove_stack_from_building(building, item, current - amount);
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

    /// Decode both conveyor layouts, including excess records beyond capacity.
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        let amount = i32::from_be_bytes(bytes);
        self.len = 0;
        for i in 0..amount {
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
            let i = i as usize;
            if i < CAPACITY {
                self.ids[i] = id;
                self.xs[i] = x;
                self.ys[i] = y;
                self.len += 1;
            }
        }
        // ConveyorBuild.read calls updateTile. Restore the insertion state even
        // when decoding a carried conveyor, before its first world update.
        self.min_item = 1.0;
        self.mid = 0;
        for i in (0..self.len).rev() {
            self.min_item = self.min_item.min(self.ys[i]);
            if self.ys[i] > 0.5 && i > 0 {
                self.mid = i - 1;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Block, Building, blocks::distribution::runtime::LogisticsBlock};
    use std::io::Cursor;

    #[test]
    fn set_prop_bypasses_spacing_without_desynchronizing_items() {
        let mut block = Block::new(1, "belt");
        LogisticsBlock::Conveyor(Default::default()).apply(&mut block);
        let mut building = Building::new(&block, 1, (1, 0), 0);
        let mut state = ConveyorBuild {
            min_item: 0.0,
            ..Default::default()
        };
        assert_eq!(state.accept_stack(3), 0);
        state.set_item_amount_building(&mut building, 0, 20.0);
        assert_eq!(state.len, 3);
        assert_eq!(building.items.as_ref().unwrap().get(0), 3);
        assert_eq!(state.ys, [0.0, 0.4, 0.8]);
        state.set_item_amount_building(&mut building, 0, 1.0);
        assert_eq!(state.len, 1);
        assert_eq!(building.items.as_ref().unwrap().get(0), 1);
        building.sleep(60.0);
        state.set_item_amount_building(&mut building, 0, 1.0);
        state.set_item_amount_building(&mut building, 0, -1.0);
        assert!(building.sleeping);
        assert_eq!(state.len, 1);
    }

    #[test]
    fn ordinary_and_armored_belts_cannot_replace_stack_conveyors() {
        use crate::{
            core::World,
            world::{BlockClass, BlockStore, build::Build},
        };
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let belt = blocks.declare(Block::new(1, "belt"), BlockClass::Conveyor);
        let armored = blocks.declare(Block::new(2, "armored"), BlockClass::ArmoredConveyor);
        let stack = blocks.declare(Block::new(3, "stack"), BlockClass::StackConveyor);
        let mut world = World::new(blocks, 1, 0);
        world.register_logistics_block(&belt, LogisticsBlock::Conveyor(Default::default()));
        world.register_logistics_block(
            &armored,
            LogisticsBlock::ArmoredConveyor(Default::default()),
        );
        world.register_logistics_block(&stack, LogisticsBlock::StackConveyor(Default::default()));
        let stack = world.resolve_block(&stack);
        for reference in [belt, armored] {
            let block = world.resolve_block(&reference);
            assert!(!Build::can_replace(&world, block, stack));
            assert!(Build::can_replace(&world, stack, block));
        }
    }

    #[test]
    fn negative_saved_length_does_not_consume_item_records() {
        let mut bytes = Vec::from((-1_i32).to_be_bytes());
        bytes.extend_from_slice(&[1, 2, 3, 4]);
        let mut input = Cursor::new(bytes);
        let mut conveyor = ConveyorBuild::default();

        conveyor.read(&mut input, 1).unwrap();

        assert_eq!(conveyor.len, 0);
        assert_eq!(input.position(), 4);
    }

    #[test]
    fn read_restores_back_spacing_and_side_insertion_before_first_tick() {
        let saved = ConveyorBuild {
            len: 3,
            ids: [2, 0, 1],
            ys: [0.0, 0.4, 0.8],
            ..Default::default()
        };
        let mut bytes = Vec::new();
        saved.write(&mut bytes).unwrap();
        let mut loaded = ConveyorBuild::default();
        loaded
            .read(&mut bytes.as_slice(), ConveyorBuild::VERSION)
            .unwrap();
        assert_eq!(loaded.accept_stack(3), 0);
        assert_eq!(loaded.mid, 1);

        loaded.read(&mut 0_i32.to_be_bytes().as_slice(), 0).unwrap();
        assert_eq!(loaded.accept_stack(3), 2);
        assert_eq!(loaded.mid, 0);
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
        let Some(definition) = world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .cloned()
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
