// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
use super::{
    runtime::{LogisticsBlock, LogisticsState},
};
use crate::{
    ContentId, TilePosition,
    core::World,
    world::{Block, TILE_SIZE, meta::BlockGroup},
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct ItemBridge {
    /// Original block-definition field shared by all instances of this bridge.
    pub last_build: Option<crate::world::BuildingRef>,
    pub range: i32,
    pub transport_time: f32,
    pub fade_in: bool,
    pub move_arrows: bool,
    pub pulse: bool,
    pub link_same_type: bool,
    pub arrow_spacing: f32,
    pub arrow_offset: f32,
    pub arrow_period: f32,
    pub arrow_time_scale: f32,
    pub bridge_width: f32,
    pub no_accept_disabled: bool,
}
impl Default for ItemBridge {
    fn default() -> Self {
        Self {
            last_build: None,
            range: 0,
            transport_time: 0.0,
            fade_in: true,
            move_arrows: true,
            pulse: false,
            link_same_type: true,
            arrow_spacing: 4.0,
            arrow_offset: 2.0,
            arrow_period: 0.4,
            arrow_time_scale: 6.2,
            bridge_width: 6.5,
            no_accept_disabled: false,
        }
    }
}
impl ItemBridge {
    pub const TIMER_CHECK_MOVED: usize = 1;
    pub fn apply(&self, block: &mut Block) {
        block.timers += 1;
        block.update = true;
        block.solid = true;
        block.under_bullets = true;
        block.has_power = true;
        block.item_capacity = 10;
        block.configurable = true;
        block.has_items = true;
        block.unloadable = false;
        block.group = BlockGroup::Transportation;
        block.no_update_disabled = true;
        block.allow_diagonal = false;
        block.copy_config = false;
        block.ignore_resize_config = true;
        block.diagonal_config_inventory = true;
        block.priority = -1.0;
        block.delay_landing_config = true;
    }
    pub fn init(&self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.range as f32 + 0.5) * TILE_SIZE * 2.0);
    }
    pub fn positions_valid(x: i32, y: i32, other_x: i32, other_y: i32, range: i32) -> bool {
        if x == other_x {
            (y - other_y).abs() <= range
        } else if y == other_y {
            (x - other_x).abs() <= range
        } else {
            false
        }
    }
    pub fn definition(world: &World, position: TilePosition) -> Option<std::cell::Ref<'_, Self>> {
        let building = world.build_at(position)?;
        let definition = world.logistics.definition(&building.block)?;
        std::cell::Ref::filter_map(definition, |definition| match definition {
            LogisticsBlock::ItemBridge(config) => Some(config),
            LogisticsBlock::BufferedItemBridge(config) => Some(&config.bridge),
            LogisticsBlock::LiquidBridge(config) => Some(&config.bridge),
            _ => None,
        }).ok()
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&ItemBridgeBuild> {
        match world.logistics.states.get(&position)? {
            LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => Some(state),
            LogisticsState::BufferedItemBridge(state) => Some(&state.bridge),
            _ => None,
        }
    }
    pub fn state_mut(world: &mut World, position: TilePosition) -> Option<&mut ItemBridgeBuild> {
        match world.logistics.states.get_mut(&position)? {
            LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => Some(state),
            LogisticsState::BufferedItemBridge(state) => Some(&mut state.bridge),
            _ => None,
        }
    }
    pub fn link_valid(
        &self,
        world: &World,
        position: TilePosition,
        link: TilePosition,
        check_double: bool,
    ) -> bool {
        world.build_at(position).is_some()
            && self.link_valid_view(world, position, link, check_double)
    }
    pub fn link_valid_view<K: Copy + Eq>(
        &self,
        world: &impl BridgeWorldView<K>,
        position: K,
        link: TilePosition,
        check_double: bool,
    ) -> bool {
        let a = world.building(position);
        let Some(target) = world.bridge_at(link) else {
            return false;
        };
        let b = world.building(target);
        let (Some(this), Some(other)) = (
            world.bridge_definition(position),
            world.bridge_definition(target),
        ) else {
            return false;
        };
        let range = if self.link_same_type {
            self.range
        } else {
            this.range.max(other.range)
        };
        if !Self::positions_valid(a.tile_x(), a.tile_y(), b.tile_x(), b.tile_y(), range) {
            return false;
        }
        let block_a = world.block(&a.block);
        let block_b = world.block(&b.block);
        if !self.link_same_type
            && !(block_a.has_items && block_b.has_items)
            && !(block_a.has_liquids && block_b.has_liquids)
        {
            return false;
        }
        (!self.link_same_type || a.block == b.block)
            && a.team == b.team
            && (!check_double || world.bridge_state(target).unwrap().link != a.tile)
    }
}
#[derive(Clone, Debug)]
pub struct ItemBridgeBuild {
    pub link: TilePosition,
    pub incoming: Vec<TilePosition>,
    pub warmup: f32,
    pub time: f32,
    pub time_speed: f32,
    pub was_moved: bool,
    pub moved: bool,
    pub had_valid_link: bool,
    pub transport_counter: f32,
}
impl Default for ItemBridgeBuild {
    fn default() -> Self {
        Self {
            link: -1,
            incoming: Vec::new(),
            warmup: 0.0,
            time: -8.0,
            time_speed: 0.0,
            was_moved: false,
            moved: false,
            had_valid_link: false,
            transport_counter: 0.0,
        }
    }
}
impl ItemBridgeBuild {
    pub const VERSION: u8 = 1;
    pub fn picked_up(&mut self) {
        self.link = -1;
    }
    pub fn check_accept<K: Copy + Eq>(
        &self,
        config: &ItemBridge,
        world: &impl BridgeWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        if let Some(state) = world.bridge_state(source) {
            if config.link_valid_view(world, source, world.building(position).tile, true)
                && state.link == world.building(position).tile
            {
                return true;
            }
        }
        if config.link_valid_view(world, position, self.link, true) {
            let link_direction = relative(world, position, world.bridge_at(self.link).unwrap());
            let incoming = crate::world::blocks::distribution::TransportWorldView::facing_direction(
                world, source, position,
            );
            let source_direction = if incoming == -1 {
                -1
            } else {
                (incoming + 2) % 4
            };
            return link_direction != source_direction;
        }
        false
    }
    pub fn accept_item<K: Copy + Eq>(
        &self,
        config: &ItemBridge,
        world: &impl BridgeWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let b = world.building(position);
        let block = world.block(&b.block);
        block.has_items
            && b.team == world.building(source).team
            && b.items.as_ref().unwrap().total() < block.item_capacity
            && self.check_accept(config, world, position, source)
            && (!config.no_accept_disabled || b.enabled)
    }
    pub fn accept_liquid<K: Copy + Eq>(
        &self,
        config: &ItemBridge,
        world: &impl BridgeWorldView<K>,
        position: K,
        source: K,
        liquid: ContentId,
    ) -> bool {
        let b = world.building(position);
        let liquids = b.liquids.as_ref().unwrap();
        world.block(&b.block).has_liquids
            && b.team == world.building(source).team
            && (!config.no_accept_disabled || b.enabled)
            && (liquids.current() == liquid || liquids.current_amount() < 0.2)
            && self.check_accept(config, world, position, source)
    }
    pub fn check_dump<K: Copy + Eq>(
        &self,
        config: &ItemBridge,
        world: &impl BridgeWorldView<K>,
        position: K,
        to: K,
    ) -> bool {
        if !config.link_valid_view(world, position, self.link, true) {
            let incoming = crate::world::blocks::distribution::TransportWorldView::facing_direction(
                world, to, position,
            );
            let direction = if incoming == -1 {
                -1
            } else {
                (incoming + 2) % 4
            };
            !self.incoming.iter().any(|&other| {
                relative_coordinates(
                    world,
                    position,
                    (other >> 16) as i16 as i32,
                    other as i16 as i32,
                ) == direction
            })
        } else {
            relative(world, position, world.bridge_at(self.link).unwrap())
                != relative(world, position, to)
        }
    }
    pub fn update_base(
        &mut self,
        config: &ItemBridge,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) -> Option<TilePosition> {
        let time = world.time;
        if world
            .build_at_mut(position)
            .unwrap()
            .timer(ItemBridge::TIMER_CHECK_MOVED, 30.0, time)
        {
            self.was_moved = self.moved;
            self.moved = false;
        }
        self.time_speed = approach(
            self.time_speed,
            if self.was_moved { 1.0 } else { 0.0 },
            delta / 60.0,
        );
        self.time += self.time_speed * world.build_at(position).unwrap().delta(delta);
        let mut i = 0;
        while i < self.incoming.len() {
            let other = self.incoming[i];
            if !config.link_valid(world, position, other, false)
                || ItemBridge::state(world, other).unwrap().link != position
            {
                self.incoming.swap_remove(i);
            } else {
                i += 1;
            }
        }
        self.had_valid_link = config.link_valid(world, position, self.link, true);
        if self.had_valid_link {
            let incoming = &mut ItemBridge::state_mut(world, self.link).unwrap().incoming;
            if !incoming.contains(&position) {
                incoming.push(position);
            }
            self.warmup = approach(
                self.warmup,
                world.build_at(position).unwrap().efficiency,
                delta / 30.0,
            );
            Some(self.link)
        } else {
            self.warmup = 0.0;
            None
        }
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.link.to_be_bytes())?;
        out.write_all(&self.warmup.to_be_bytes())?;
        out.write_all(&[self.incoming.len() as u8])?;
        for incoming in &self.incoming {
            out.write_all(&incoming.to_be_bytes())?;
        }
        out.write_all(&[u8::from(self.was_moved || self.moved)])
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.link = i32::from_be_bytes(bytes);
        input.read_exact(&mut bytes)?;
        self.warmup = f32::from_be_bytes(bytes);
        let mut count = [0];
        input.read_exact(&mut count)?;
        for _ in 0..count[0] as i8 {
            input.read_exact(&mut bytes)?;
            self.incoming.push(i32::from_be_bytes(bytes));
        }
        if revision >= 1 {
            input.read_exact(&mut count)?;
            self.was_moved = count[0] != 0;
            self.moved = self.was_moved;
        }
        Ok(())
    }
}
fn relative<K: Copy + Eq>(world: &impl BridgeWorldView<K>, position: K, target: K) -> i32 {
    let other = world.building(target);
    relative_coordinates(world, position, other.tile_x(), other.tile_y())
}
fn relative_coordinates<K: Copy + Eq>(
    world: &impl super::TransportWorldView<K>,
    position: K,
    x: i32,
    y: i32,
) -> i32 {
    let building = world.building(position);
    let offset = if world.block(&building.block).size % 2 == 1 {
        0.0
    } else {
        0.5
    };
    crate::world::Tile::relative_float(
        building.tile_x() as f32 + offset,
        building.tile_y() as f32 + offset,
        x as f32,
        y as f32,
    ) as i32
}

fn approach(value: f32, target: f32, amount: f32) -> f32 {
    if value < target {
        (value + amount).min(target)
    } else {
        (value - amount).max(target)
    }
}

/// Read access for links whose stored wire/save representation is a tile position.
pub trait BridgeWorldView<K: Copy + Eq>: super::TransportWorldView<K> {
    fn bridge_definition(&self, key: K) -> Option<std::cell::Ref<'_, ItemBridge>>;
    fn bridge_state(&self, key: K) -> Option<&ItemBridgeBuild>;
    fn bridge_at(&self, tile: TilePosition) -> Option<K>;
}
impl BridgeWorldView<TilePosition> for World {
    fn bridge_definition(&self, key: TilePosition) -> Option<std::cell::Ref<'_, ItemBridge>> {
        ItemBridge::definition(self, key)
    }
    fn bridge_state(&self, key: TilePosition) -> Option<&ItemBridgeBuild> {
        ItemBridge::state(self, key)
    }
    fn bridge_at(&self, tile: TilePosition) -> Option<TilePosition> {
        self.build_at(tile).map(|building| building.tile)
    }
}
