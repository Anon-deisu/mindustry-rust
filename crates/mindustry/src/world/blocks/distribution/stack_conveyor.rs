// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{
            Mathf,
            interp::{Interp, Interpolation},
        },
    },
    core::World,
    graphics::{
        BlendMode, DrawList, Layer, Pal, building_cache_layer::BuildingCacheLayer,
        draw::RegionSource,
    },
    world::{Block, Building, ItemContext, TILE_SIZE, blocks::autotiler, meta::BlockGroup},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct StackConveyor {
    pub glow_alpha: f32,
    pub glow_color: Color,
    pub base_efficiency: f32,
    pub speed: f32,
    pub output_router: bool,
    pub recharge: f32,
    pub load_effect: String,
    pub unload_effect: String,
}
impl Default for StackConveyor {
    fn default() -> Self {
        Self {
            glow_alpha: 1.0,
            glow_color: Pal::RED_LIGHT,
            base_efficiency: 0.0,
            speed: 0.0,
            output_router: true,
            recharge: 2.0,
            load_effect: "conveyorPoof".into(),
            unload_effect: "conveyorPoof".into(),
        }
    }
}
impl StackConveyor {
    pub fn apply(&self, block: &mut Block) {
        block.rotate = true;
        block.update = true;
        block.group = BlockGroup::Transportation;
        block.has_items = true;
        block.item_capacity = 10;
        block.conveyor_placement = true;
        block.under_bullets = true;
        block.priority = -1.0;
        block.draw_cached = true;
        block.building_cache_layer = BuildingCacheLayer::Under;
        block.ambient_sound = "loopConveyor".into();
        block.ambient_sound_volume = 0.004;
    }
    pub fn state(world: &World, position: TilePosition) -> Option<&StackConveyorBuild> {
        match world.logistics.states.get(&position) {
            Some(LogisticsState::StackConveyor(state)) => Some(state),
            _ => None,
        }
    }
    pub fn state_mut(world: &mut World, position: TilePosition) -> Option<&mut StackConveyorBuild> {
        match world.logistics.states.get_mut(&position) {
            Some(LogisticsState::StackConveyor(state)) => Some(state),
            _ => None,
        }
    }
    pub fn blends(
        &self,
        world: &World,
        source: &Building,
        rotation: i32,
        other: &Building,
        state: StackConveyorState,
    ) -> bool {
        let block = world.block(other.block);
        let other_stack = matches!(
            world.logistics.definitions.get(&other.block),
            Some(LogisticsBlock::StackConveyor(_))
        );
        match state {
            StackConveyorState::Load => {
                return autotiler::outputs_items(world, block)
                    && autotiler::looking_at_either(world, source, rotation, other);
            }
            StackConveyorState::Unload if !self.output_router => {
                let points_back = autotiler::facing(
                    other.tile_x(),
                    other.tile_y(),
                    other.rotation,
                    source.tile_x(),
                    source.tile_y(),
                );
                return block.accepts_items
                    && (!block.no_side_blend
                        || autotiler::looking_at_either(world, source, rotation, other))
                    && (!autotiler::rotated_output_to(
                        world,
                        block,
                        other.tile_x(),
                        other.tile_y(),
                        world.tile_at(source.tile).unwrap(),
                    ) || !points_back
                        || (other_stack && points_back))
                    && !Self::state(world, other.tile)
                        .is_some_and(|s| s.state == StackConveyorState::Unload)
                    && !Self::state(world, other.tile)
                        .is_some_and(|s| s.state == StackConveyorState::Move && !points_back);
            }
            _ => {}
        }
        autotiler::outputs_items(world, block)
            && autotiler::blends_armored(world, source, rotation, other, other_stack)
            && other_stack
    }
    pub fn rotated_output(&self, world: &World, position: TilePosition) -> bool {
        Self::state(world, position).is_none_or(|s| s.state != StackConveyorState::Unload)
    }
    pub fn draw_plan_region(
        &self,
        block: &Block,
        x: f32,
        y: f32,
        rotation: i32,
        bits: [i32; 5],
        regions: &(impl RegionSource + ?Sized),
        draw: &mut DrawList,
    ) {
        draw_sprite(
            regions,
            draw,
            &format!("{}-0", block.name),
            x,
            y,
            rotation as f32 * 90.0,
        );
        for i in 0..4 {
            if bits[3] & (1 << i) == 0 {
                draw_sprite(
                    regions,
                    draw,
                    &format!("{}-edge", block.name),
                    x,
                    y,
                    (rotation - i) as f32 * 90.0,
                );
            }
        }
    }
    /// Updates the canonical state before recursively notifying neighbours, as
    /// neighbours must observe this conveyor's new docking mode during blending.
    pub fn on_proximity_update(
        world: &mut World,
        position: TilePosition,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        let building = world.build_at(position).unwrap();
        let LogisticsBlock::StackConveyor(config) =
            world.logistics.definitions[&building.block].clone()
        else {
            unreachable!()
        };
        let previous = Self::state(world, position).unwrap().state;
        Self::state_mut(world, position).unwrap().state = StackConveyorState::Move;
        let building = world.build_at(position).unwrap();
        let rotation = building.rotation;
        let connects = |state: StackConveyorState, relative: i32| {
            crate::world::blocks::distribution::TransportWorldView::nearby(
                world,
                position,
                (rotation - relative).rem_euclid(4),
            )
            .is_some_and(|p| {
                let other = world.build_at(p).unwrap();
                other.team == building.team
                    && config.blends(world, building, rotation, other, state)
            })
        };
        let front = crate::world::blocks::distribution::TransportWorldView::nearby(
            world, position, rotation,
        );
        let back = crate::world::blocks::distribution::TransportWorldView::nearby(
            world,
            position,
            (rotation + 2) % 4,
        );
        // buildBlending[0] == 0 iff neither side connects.
        let straight =
            !connects(StackConveyorState::Move, 1) && !connects(StackConveyorState::Move, 3);
        let mut state = StackConveyorState::Move;
        if straight
            && connects(StackConveyorState::Move, 0)
            && (!connects(StackConveyorState::Move, 2)
                || back.is_some_and(|p| {
                    Self::state(world, p).is_some_and(|s| s.state == StackConveyorState::Unload)
                }))
        {
            state = StackConveyorState::Load;
        }
        if config.output_router
            && straight
            && !connects(StackConveyorState::Move, 0)
            && connects(StackConveyorState::Move, 2)
        {
            state = StackConveyorState::Unload;
        }
        if !config.output_router && !front.is_some_and(|p| Self::state(world, p).is_some()) {
            state = StackConveyorState::Unload;
        }
        let mut blend_proximity = 0;
        for relative in 0..4 {
            if connects(state, relative)
                && (state != StackConveyorState::Unload
                    || config.output_router
                    || relative == 0
                    || crate::world::blocks::distribution::TransportWorldView::nearby(
                        world,
                        position,
                        (rotation - relative).rem_euclid(4),
                    )
                    .is_some_and(|p| Self::state(world, p).is_some()))
            {
                blend_proximity |= 1 << relative;
            }
        }
        let proximity = building.proximity.clone();
        if state == StackConveyorState::Load
            && proximity.iter().any(|&p| {
                Self::state(world, p).is_some()
                    && crate::world::blocks::distribution::TransportWorldView::nearby(
                        world,
                        p,
                        world.build_at(p).unwrap().rotation,
                    ) == Some(position)
            })
        {
            state = StackConveyorState::Move;
        }
        let current = Self::state_mut(world, position).unwrap();
        current.state = state;
        current.blend_proximity = blend_proximity;
        if state != previous {
            current.proximity_updating = true;
            for other in proximity {
                if !Self::state(world, other)
                    .is_some_and(|s| s.proximity_updating && s.state != StackConveyorState::Unload)
                {
                    world.building_proximity_updated_with_context(other, access, frame);
                }
            }
            Self::state_mut(world, position).unwrap().proximity_updating = false;
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum StackConveyorState {
    #[default]
    Move = 0,
    Load = 1,
    Unload = 2,
}

#[derive(Clone, Debug)]
pub struct StackConveyorBuild {
    pub state: StackConveyorState,
    pub blend_proximity: i32,
    pub link: TilePosition,
    pub cooldown: f32,
    pub last_item: Option<ContentId>,
    pub proximity_updating: bool,
}
impl Default for StackConveyorBuild {
    fn default() -> Self {
        Self {
            state: StackConveyorState::Move,
            blend_proximity: 0,
            link: -1,
            cooldown: 0.0,
            last_item: None,
            proximity_updating: false,
        }
    }
}
impl StackConveyorBuild {
    pub const VERSION: u8 = 0;
    pub fn can_unload(&self) -> bool {
        self.state != StackConveyorState::Load
    }
    pub fn should_ambient_sound(&self) -> bool {
        false
    }
    pub fn dropped(&mut self, building: &Building) {
        if building.items.as_ref().unwrap().any() {
            let [dx, dy] = autotiler::direction((building.rotation + 2) % 4);
            self.link = ((building.tile_x() + dx) as i16 as i32) << 16
                | (building.tile_y() + dy) as i16 as u16 as i32;
            self.cooldown = 0.0;
        } else {
            self.link = -1;
        }
    }
    pub fn accept_item<K: Copy + Eq>(
        &self,
        config: &StackConveyor,
        world: &impl super::ItemWorldView<K>,
        position: K,
        source: K,
        item: ContentId,
        _item_context: ItemContext<'_>,
    ) -> bool {
        let building = world.building(position);
        let items = building.items.as_ref().unwrap();
        if position == source {
            return items.total() < world.block(building.block).item_capacity
                && (!items.any() || items.has(item));
        }
        if self.cooldown > config.recharge - 1.0 {
            return false;
        }
        self.state == StackConveyorState::Load
            && (!items.any() || items.has(item))
            && items.total() < world.block(building.block).item_capacity
            && crate::world::blocks::distribution::TransportWorldView::nearby(
                world,
                position,
                building.rotation,
            ) != Some(source)
    }
    pub fn accepts_stack_item(&self, building: &Building, item: ContentId) -> bool {
        let items = building.items.as_ref().unwrap();
        !items.any() || items.has(item)
    }
    /// Returns whether the source's load effect fires.
    pub fn handle_item(&mut self, building: &mut Building, item: ContentId) -> bool {
        let poof = building.items.as_ref().unwrap().empty();
        if poof {
            self.link = building.tile;
        }
        building.items.as_mut().unwrap().add(item, 1);
        self.last_item = Some(item);
        poof
    }
    pub fn handle_stack(&mut self, building: &mut Building, item: ContentId, amount: i32) -> bool {
        if amount <= 0 {
            return false;
        }
        let poof = building.items.as_ref().unwrap().empty();
        if poof {
            self.link = building.tile;
        }
        building.handle_stack(item, amount);
        self.last_item = Some(item);
        poof
    }
    pub fn item_taken(&mut self, building: &Building) -> bool {
        if building.items.as_ref().unwrap().empty() {
            self.link = -1;
            true
        } else {
            false
        }
    }
    pub fn remove_stack(
        &mut self,
        building: &mut Building,
        item: ContentId,
        amount: i32,
    ) -> (i32, bool) {
        let removed = building.remove_stack(item, amount);
        (removed, self.item_taken(building))
    }
    pub fn write(&self, output: &mut impl Write) -> io::Result<()> {
        output.write_all(&self.link.to_be_bytes())?;
        output.write_all(&self.cooldown.to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read) -> io::Result<()> {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes)?;
        self.link = i32::from_be_bytes(bytes);
        input.read_exact(&mut bytes)?;
        self.cooldown = f32::from_be_bytes(bytes);
        Ok(())
    }
    pub fn after_read(&mut self, building: &Building) {
        self.last_item = building.items.as_ref().unwrap().first();
    }
    pub fn draw_cached(
        &self,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = world.block(building.block);
        draw_sprite(
            regions,
            draw,
            &format!("{}-{}", block.name, self.state as u8),
            building.x,
            building.y,
            building.rotation as f32 * 90.0,
        );
        for i in 0..4 {
            if self.blend_proximity & (1 << i) == 0 {
                draw_sprite(
                    regions,
                    draw,
                    &format!("{}-edge", block.name),
                    building.x,
                    building.y,
                    (building.rotation - i) as f32 * 90.0,
                );
            }
        }
        let region = regions.region(&format!("{}-0", block.name));
        if self.state == StackConveyorState::Load {
            for i in 1..4 {
                let direction = (building.rotation - i).rem_euclid(4);
                if self.blend_proximity & (1 << i) != 0
                    && crate::world::blocks::distribution::TransportWorldView::nearby(
                        world,
                        building.tile,
                        direction,
                    )
                    .is_some_and(|p| !world.block(world.build_at(p).unwrap().block).square_sprite)
                {
                    let [dx, dy] = autotiler::direction(direction);
                    super::render::sliced(
                        draw,
                        &region,
                        building.x + dx as f32 * TILE_SIZE * 0.75,
                        building.y + dy as f32 * TILE_SIZE * 0.75,
                        direction as f32 * 90.0,
                        true,
                    );
                }
            }
        } else if self.state == StackConveyorState::Unload
            && self.blend_proximity & 1 != 0
            && crate::world::blocks::distribution::TransportWorldView::nearby(
                world,
                building.tile,
                building.rotation,
            )
            .is_some_and(|p| !world.block(world.build_at(p).unwrap().block).square_sprite)
        {
            let [dx, dy] = autotiler::direction(building.rotation);
            super::render::sliced(
                draw,
                &region,
                building.x + dx as f32 * TILE_SIZE * 0.75,
                building.y + dy as f32 * TILE_SIZE * 0.75,
                building.rotation as f32 * 90.0,
                false,
            );
        }
    }
    pub fn draw(
        &self,
        config: &StackConveyor,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) {
        let block = world.block(building.block);
        let glow = format!("{}-glow", block.name);
        let has_glow = regions.has_region(&glow);
        draw.z = Layer::BLOCK - 0.1;
        if has_glow
            && building
                .power
                .as_ref()
                .is_some_and(|power| power.status > 0.0)
        {
            draw.z = Layer::BLOCK_ADDITIVE;
            draw.color = config.glow_color;
            draw.color.a = config.glow_alpha * building.power.as_ref().unwrap().status;
            draw.blend = BlendMode::Additive;
            let edge_glow = format!("{}-edge-glow", block.name);
            let name = if self.state == StackConveyorState::Load && regions.has_region(&edge_glow) {
                &edge_glow
            } else {
                &glow
            };
            draw_sprite(
                regions,
                draw,
                name,
                building.x,
                building.y,
                building.rotation as f32 * 90.0,
            );
            draw.blend = BlendMode::Normal;
            draw.color = Color::WHITE;
            draw.z = Layer::BLOCK - 0.1;
        }
        let from = world.tile_at(self.link);
        if self.link == -1 || from.is_none() || self.last_item.is_none() {
            return;
        }
        let from = from.unwrap();
        let rotation_from = world
            .build_at(self.link)
            .map_or(building.rotation, |b| b.rotation);
        let x = Mathf::lerp(from.x as f32 * TILE_SIZE, building.x, 1.0 - self.cooldown);
        let y = Mathf::lerp(from.y as f32 * TILE_SIZE, building.y, 1.0 - self.cooldown);
        let mut a = (rotation_from % 4) as f32 * 90.0;
        let b = (building.rotation % 4) as f32 * 90.0;
        if rotation_from % 4 == 3 && building.rotation % 4 == 0 {
            a = -90.0;
        }
        if rotation_from % 4 == 0 && building.rotation % 4 == 3 {
            a = 360.0;
        }
        if has_glow {
            draw.z = Layer::BLOCK_ADDITIVE + 0.01;
        }
        let rotation = Mathf::lerp(
            a,
            b,
            Interp::SMOOTH.apply(1.0 - Mathf::clamp(self.cooldown * 2.0)),
        );
        draw_sprite(
            regions,
            draw,
            &format!("{}-stack", block.name),
            x,
            y,
            rotation,
        );
        let size = 5.0
            * Mathf::lerp(
                Mathf::min(
                    building.items.as_ref().unwrap().total() as f32 / block.item_capacity as f32,
                    1.0,
                ),
                1.0,
                0.4,
            );
        let icon = super::render::item_icon(world, self.last_item.unwrap(), regions);
        draw.sprite(&icon.name, x, y, size, size, 0.0);
    }
}

fn draw_sprite(
    regions: &(impl RegionSource + ?Sized),
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    let region = regions.region(name);
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
