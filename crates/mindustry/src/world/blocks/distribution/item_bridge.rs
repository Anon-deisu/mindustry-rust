// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    ContentId, TilePosition,
    arc::math::{Mathf, geom::Point2},
    core::World,
    ctype::ContentRef,
    world::{Block, Building, BuildingRef, TILE_SIZE, Tile, edges, meta::BlockGroup},
};
use std::io::{self, Read, Write};

impl LogisticsBlock {
    pub fn item_bridge(&self) -> Option<&ItemBridge> {
        match self {
            Self::ItemBridge(config) => Some(config),
            Self::BufferedItemBridge(config) => Some(&config.bridge),
            Self::LiquidBridge(config) => Some(&config.bridge),
            _ => None,
        }
    }
}

impl LogisticsState {
    pub(crate) fn item_bridge(&self) -> Option<&ItemBridgeBuild> {
        match self {
            Self::ItemBridge(state) | Self::LiquidBridge(state) => Some(state),
            Self::BufferedItemBridge(state) => Some(&state.bridge),
            _ => None,
        }
    }
    pub(crate) fn item_bridge_mut(&mut self) -> Option<&mut ItemBridgeBuild> {
        match self {
            Self::ItemBridge(state) | Self::LiquidBridge(state) => Some(state),
            Self::BufferedItemBridge(state) => Some(&mut state.bridge),
            _ => None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ItemBridge {
    pub timer_check_moved: i32,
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
            // Block.timerDump owns slot 0 before ItemBridge's timers++.
            timer_check_moved: 1,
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
        Self::definition_for(world, &building.block)
    }
    pub(crate) fn definition_for<'a>(
        world: &'a World,
        block: &ContentRef,
    ) -> Option<std::cell::Ref<'a, Self>> {
        let definition = world.logistics.definition(block)?;
        std::cell::Ref::filter_map(definition, LogisticsBlock::item_bridge).ok()
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&ItemBridgeBuild> {
        let reference = world.tile_at(position)?.build.as_ref()?;
        world.logistics.states.get_ref(reference)?.item_bridge()
    }
    pub fn state_mut(world: &mut World, position: TilePosition) -> Option<&mut ItemBridgeBuild> {
        let reference = world.current_build_ref(position)?;
        world
            .logistics
            .states
            .get_ref_mut(&reference)?
            .item_bridge_mut()
    }
    pub fn link_valid(
        &self,
        world: &World,
        position: TilePosition,
        link: TilePosition,
        check_double: bool,
    ) -> bool {
        let (Some(a), Some(b)) = (world.tile_at(position), world.tile_at(link)) else {
            return false;
        };
        a.build.is_some() && self.link_valid_tiles(world, &a.block, a, b, check_double)
    }
    pub fn link_valid_view<K: Copy + Eq>(
        &self,
        view: &impl BridgeWorldView<K>,
        position: K,
        link: TilePosition,
        check_double: bool,
    ) -> bool {
        let world = view.bridge_world();
        let source = view.building(position);
        let (Some(tile), Some(other)) = (source.tile_ref_opt(), world.tile_at(link)) else {
            return false;
        };
        self.link_valid_tiles(
            view,
            &source.block,
            world.resolve_tile(tile),
            other,
            check_double,
        )
    }
    pub(crate) fn link_valid_buildings(
        &self,
        world: &World,
        units: &crate::entities::UnitWorld,
        source: &Building,
        other: &Building,
    ) -> bool {
        let (Some(a), Some(b)) = (source.tile_ref_opt(), other.tile_ref_opt()) else {
            return false;
        };
        let view = super::transfer_refs::TransferView::new(world, units, None, None);
        self.link_valid_tiles(
            &view,
            &source.block,
            world.resolve_tile(a),
            world.resolve_tile(b),
            true,
        )
    }
    /// The link names the original Tile, not the center of its building.
    pub(crate) fn link_valid_tiles<K: Copy + Eq>(
        &self,
        view: &impl BridgeWorldView<K>,
        owner: &ContentRef,
        a: &Tile,
        b: &Tile,
        check_double: bool,
    ) -> bool {
        let world = view.bridge_world();
        let this = Self::definition_for(world, &a.block);
        let other = Self::definition_for(world, &b.block);
        let range = if self.link_same_type {
            self.range
        } else {
            this.as_ref()
                .map_or(self.range, |d| d.range)
                .max(other.as_ref().map_or(self.range, |d| d.range))
        };
        if !Self::positions_valid(a.x as i32, a.y as i32, b.x as i32, b.y as i32, range) {
            return false;
        }
        let block_a = world.resolve_block(&a.block);
        let block_b = world.resolve_block(&b.block);
        if !self.link_same_type
            && !(block_a.has_items && block_b.has_items)
            && !(block_a.has_liquids && block_b.has_liquids)
        {
            return false;
        }
        let matching = if self.link_same_type {
            a.block == b.block && &a.block == owner
        } else {
            this.is_some() && other.is_some()
        };
        if !(matching || (this.is_none() && &b.block == owner)) {
            return false;
        }
        let team = |tile: &Tile| {
            tile.build
                .as_ref()
                .map_or(crate::game::team::DERELICT, |reference| {
                    view.building(view.bridge_key(reference)).team
                })
        };
        if &a.block == owner && team(a) != team(b) {
            return false;
        }
        !check_double
            || view
                .bridge_state(view.bridge_key(b.build.as_ref().unwrap()))
                .unwrap()
                .link
                != a.pos()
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
        view: &impl BridgeWorldView<K>,
        position: K,
        source: K,
    ) -> bool {
        let world = view.bridge_world();
        let receiver = view.building(position);
        let from = view.building(source);
        let Some(tile) = receiver.tile_ref_opt() else {
            return true;
        };
        if let Some(state) = view.bridge_state(source)
            && let Some(source_tile) = from.tile_ref_opt()
            && config.link_valid_tiles(
                view,
                &receiver.block,
                world.resolve_tile(source_tile),
                world.resolve_tile(tile),
                true,
            )
            && state.link == receiver.tile
        {
            return true;
        }
        if config.link_valid_view(view, position, self.link, true) {
            let facing = edges::get_facing_edge_building(world, from, receiver);
            return relative(world, receiver, self.link) != relative(world, receiver, facing.pos());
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
        view: &impl BridgeWorldView<K>,
        position: K,
        to: K,
    ) -> bool {
        let world = view.bridge_world();
        let receiver = view.building(position);
        let target = view.building(to);
        if !config.link_valid_view(view, position, self.link, true) {
            let direction = super::DirectionBridge::relative_to_edge(world, receiver, target);
            !self
                .incoming
                .iter()
                .any(|&other| relative(world, receiver, other) == direction)
        } else {
            relative(world, receiver, self.link) != relative(world, receiver, target.tile)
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
        if world.build_at_mut(position).unwrap().timer(
            config.timer_check_moved as usize,
            30.0,
            time,
        ) {
            self.was_moved = self.moved;
            self.moved = false;
        }
        self.time_speed = Mathf::approach_delta(
            self.time_speed,
            if self.was_moved { 1.0 } else { 0.0 },
            1.0 / 60.0,
            delta,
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
            self.warmup = Mathf::approach_delta(
                self.warmup,
                world.build_at(position).unwrap().efficiency,
                1.0 / 30.0,
                delta,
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
fn relative(world: &World, receiver: &Building, target: TilePosition) -> i32 {
    let tile = world.resolve_tile(receiver.tile_ref());
    let point = Point2::unpack(target);
    tile.absolute_relative_to(point.x, point.y, world.resolve_block(&tile.block).size) as i32
}

/// Read access for links whose stored wire/save representation is a tile position.
pub trait BridgeWorldView<K: Copy + Eq>: super::TransportWorldView<K> {
    fn bridge_world(&self) -> &World;
    fn bridge_key(&self, reference: &BuildingRef) -> K;
    fn bridge_definition(&self, key: K) -> Option<std::cell::Ref<'_, ItemBridge>> {
        ItemBridge::definition_for(self.bridge_world(), &self.building(key).block)
    }
    fn bridge_state(&self, key: K) -> Option<&ItemBridgeBuild>;
}
impl BridgeWorldView<TilePosition> for World {
    fn bridge_world(&self) -> &World {
        self
    }
    fn bridge_key(&self, reference: &BuildingRef) -> TilePosition {
        self.buildings[&reference.id()].tile
    }
    fn bridge_state(&self, key: TilePosition) -> Option<&ItemBridgeBuild> {
        ItemBridge::state(self, key)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{BlockClass, BlockStore};

    #[test]
    fn bridge_links_keep_the_addressed_tile_and_share_the_target_state() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "wide-bridge");
        block.size = 2;
        let bridge = blocks.declare(block, BlockClass::ItemBridge);
        let mut world = World::new(blocks, 1, 0);
        world.resize(6, 3);
        let config = ItemBridge {
            range: 4,
            ..Default::default()
        };
        world.register_logistics_block(&bridge, LogisticsBlock::ItemBridge(config.clone()));
        for (id, x, y) in [(1, 0, 1), (2, 4, 0)] {
            let block = world.blocks.resolve(&bridge);
            let mut building = Building::new(block, 1, (1, 0), 0);
            building.set_id(id);
            for dx in 0..2 {
                for dy in 0..2 {
                    let tile = world.tiles.getn_mut(x + dx, y + dy);
                    tile.block = bridge.clone();
                    tile.build = Some(building.object_ref());
                }
            }
            building.set_tile(world.raw_tile(x, y), block, 0);
            world.buildings.insert(id, building);
            world.initialize_new_logistics_state_for(id);
        }
        let source = Point2::pack(0, 1);
        let center = Point2::pack(4, 0);
        let edge = Point2::pack(4, 1);
        assert!(!config.link_valid(&world, source, center, true));
        assert!(config.link_valid(&world, source, edge, true));
        assert!(config.link_valid_view(&world, source, edge, true));
        assert!(world.configure_item_bridge(edge, source));
        assert_eq!(ItemBridge::state(&world, center).unwrap().link, source);
        assert!(!config.link_valid(&world, source, edge, true));
        assert!(config.link_valid(&world, source, edge, false));
    }
}
