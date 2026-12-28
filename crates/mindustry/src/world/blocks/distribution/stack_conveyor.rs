// Source: core/src/mindustry/world/blocks/distribution/StackConveyor.java
use super::runtime::{LogisticsBlock, LogisticsState};
use crate::{
    ContentId, TilePosition,
    arc::{
        graphics::Color,
        math::{
            Mathf, Vec2,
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
        let block = world.resolve_block(&other.block);
        let other_stack = matches!(
            world.logistics.definition(&other.block).as_deref(),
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
    /// Retains the original receiver through recursive neighbour callbacks.
    pub fn on_proximity_update(
        world: &mut World,
        position: TilePosition,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        let receiver = world.build_at(position).unwrap().object_ref();
        Self::on_proximity_update_ref(world, &receiver, access, frame);
    }
    pub fn on_proximity_update_ref(
        world: &mut World,
        receiver: &crate::world::BuildingRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
    ) {
        use super::state_refs;
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        let building = resolve_building(world, access, receiver, None, None);
        frame.recache_building(world, building);
        let previous = Self::state_ref(world, access, receiver).unwrap().state;
        let LogisticsState::StackConveyor(current) =
            state_refs::state_mut(world, access, receiver, None, None).unwrap()
        else {
            unreachable!()
        };
        current.state = StackConveyorState::Move;
        let building = resolve_building(world, access, receiver, None, None);
        let definition = world.logistics.definition(&building.block).unwrap();
        let LogisticsBlock::StackConveyor(config) = &*definition else {
            unreachable!()
        };
        let rotation = building.rotation;
        let output_router = config.output_router;
        drop(definition);
        let straight = Self::build_blending_ref(world, access, receiver)[0] == 0;
        let back = Self::end_ref(world, building, rotation + 2);
        if straight
            && Self::connects_ref(world, access, receiver, 0)
            && (!Self::connects_ref(world, access, receiver, 2)
                || back.as_ref().is_some_and(|reference| {
                    Self::state_ref(world, access, reference)
                        .is_some_and(|state| state.state == StackConveyorState::Unload)
                }))
        {
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.state = StackConveyorState::Load;
        }
        if output_router
            && straight
            && !Self::connects_ref(world, access, receiver, 0)
            && Self::connects_ref(world, access, receiver, 2)
        {
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.state = StackConveyorState::Unload;
        }
        let building = resolve_building(world, access, receiver, None, None);
        let front = Self::end_ref(world, building, rotation);
        if !output_router
            && !front
                .as_ref()
                .is_some_and(|reference| Self::state_ref(world, access, reference).is_some())
        {
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.state = StackConveyorState::Unload;
        }
        let mut next = Self::state_ref(world, access, receiver).unwrap().state;
        if !frame.services.headless {
            let building = resolve_building(world, access, receiver, None, None);
            let definition = world.logistics.definition(&building.block).unwrap();
            let LogisticsBlock::StackConveyor(config) = &*definition else {
                unreachable!()
            };
            let mut bits = 0;
            for relative in 0..4 {
                if let Some(other_ref) = Self::nearby_ref(world, building, rotation - relative) {
                    let other = resolve_building(world, access, &other_ref, None, None);
                    if other.team == Self::tile_team(world, access, building)
                        && config.blends_ref(world, access, building, rotation, other)
                        && (next != StackConveyorState::Unload
                            || output_router
                            || relative == 0
                            || Self::state_ref(world, access, &other_ref).is_some())
                    {
                        bits |= 1 << relative;
                    }
                }
            }
            drop(definition);
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.blend_proximity = bits;
        }
        if next == StackConveyorState::Load {
            for other_ref in &resolve_building(world, access, receiver, None, None).proximity {
                if Self::state_ref(world, access, other_ref).is_some() {
                    let other = resolve_building(world, access, other_ref, None, None);
                    if Self::end_ref(world, other, other.rotation).as_ref() == Some(receiver) {
                        next = StackConveyorState::Move;
                        break;
                    }
                }
            }
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.state = next;
        }
        if next != previous {
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.proximity_updating = true;
            let mut index = 0;
            loop {
                let Some(other) = resolve_building(world, access, receiver, None, None)
                    .proximity
                    .get(index)
                    .cloned()
                else {
                    break;
                };
                index += 1;
                if !Self::state_ref(world, access, &other).is_some_and(|state| {
                    state.proximity_updating && state.state != StackConveyorState::Unload
                }) {
                    world.building_proximity_updated_ref(&other, access, frame);
                }
            }
            let LogisticsState::StackConveyor(current) =
                state_refs::state_mut(world, access, receiver, None, None).unwrap()
            else {
                unreachable!()
            };
            current.proximity_updating = false;
        }
    }
    fn connects_ref(
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        receiver: &crate::world::BuildingRef,
        relative: i32,
    ) -> bool {
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        let building = resolve_building(world, access, receiver, None, None);
        let definition = world.logistics.definition(&building.block).unwrap();
        let LogisticsBlock::StackConveyor(config) = &*definition else {
            unreachable!()
        };
        Self::nearby_ref(world, building, building.rotation - relative).is_some_and(|reference| {
            let other = resolve_building(world, access, &reference, None, None);
            other.team == Self::tile_team(world, access, building)
                && config.blends_ref(world, access, building, building.rotation, other)
        })
    }
    fn build_blending_ref(
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        receiver: &crate::world::BuildingRef,
    ) -> [i32; 5] {
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        let blends = |direction| Self::connects_ref(world, access, receiver, direction);
        let number = if blends(2) && blends(1) && blends(3) {
            0
        } else if blends(1) && blends(3) {
            1
        } else if blends(1) && blends(2) {
            2
        } else if blends(3) && blends(2) {
            3
        } else if blends(1) {
            4
        } else if blends(3) {
            5
        } else {
            -1
        };
        let mut bits = [0, 1, 1, 0, 0];
        autotiler::transform_case(number, &mut bits);
        for direction in 0..4 {
            if blends(direction) {
                bits[3] |= 1 << direction;
            }
        }
        for direction in 0..4 {
            if blends(direction) {
                let building = resolve_building(world, access, receiver, None, None);
                if let Some(other) =
                    Self::nearby_ref(world, building, building.rotation - direction)
                {
                    if !world
                        .resolve_block(&resolve_building(world, access, &other, None, None).block)
                        .square_sprite
                    {
                        bits[4] |= 1 << direction;
                    }
                }
            }
        }
        bits
    }
    fn end_ref(
        world: &World,
        building: &Building,
        direction: i32,
    ) -> Option<crate::world::BuildingRef> {
        let [dx, dy] = autotiler::direction(direction);
        let distance = world.resolve_block(&building.block).size / 2 + 1;
        world.current_build_ref(crate::arc::math::geom::Point2::pack(
            building.tile_x() + dx * distance,
            building.tile_y() + dy * distance,
        ))
    }
    fn tile_team(
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        building: &Building,
    ) -> crate::TeamId {
        use crate::world::blocks::defense::block_unit_world::resolve_building;
        world
            .resolve_tile(building.tile_ref())
            .build
            .as_ref()
            .map_or(crate::game::team::DERELICT, |reference| {
                resolve_building(world, access, reference, None, None).team
            })
    }
    fn state_ref<'a>(
        world: &'a World,
        access: &'a crate::entities::UnitCombatAccess<'_>,
        reference: &crate::world::BuildingRef,
    ) -> Option<&'a StackConveyorBuild> {
        match super::state_refs::state(world, access, reference, None, None) {
            Some(LogisticsState::StackConveyor(state)) => Some(state),
            _ => None,
        }
    }
    fn nearby_ref(
        world: &World,
        building: &Building,
        direction: i32,
    ) -> Option<crate::world::BuildingRef> {
        let [dx, dy] = autotiler::direction(direction);
        world.current_build_ref(crate::arc::math::geom::Point2::pack(
            building.tile_x() + dx,
            building.tile_y() + dy,
        ))
    }
    fn blends_ref(
        &self,
        world: &World,
        access: &crate::entities::UnitCombatAccess<'_>,
        source: &Building,
        rotation: i32,
        other: &Building,
    ) -> bool {
        let own_tile = world.resolve_tile(source.tile_ref());
        let state = own_tile
            .build
            .as_ref()
            .and_then(|reference| Self::state_ref(world, access, reference))
            .map(|state| state.state);
        let block = world.resolve_block(&other.block);
        let other_stack = matches!(
            world.logistics.definition(&other.block).as_deref(),
            Some(LogisticsBlock::StackConveyor(_))
        );
        if state == Some(StackConveyorState::Load) {
            return autotiler::outputs_items(world, block)
                && autotiler::looking_at_either(world, source, rotation, other);
        }
        if state == Some(StackConveyorState::Unload) && !self.output_router {
            let points_back = autotiler::facing(
                other.tile_x(),
                other.tile_y(),
                other.rotation,
                source.tile_x(),
                source.tile_y(),
            );
            let other_state = Self::state_ref(world, access, &other.object_ref());
            return block.accepts_items
                && (!block.no_side_blend
                    || autotiler::looking_at_either(world, source, rotation, other))
                && (!autotiler::rotated_output_to(
                    world,
                    block,
                    other.tile_x(),
                    other.tile_y(),
                    own_tile,
                ) || !points_back
                    || (other_stack && points_back))
                && !other_state.is_some_and(|state| state.state == StackConveyorState::Unload)
                && !other_state
                    .is_some_and(|state| state.state == StackConveyorState::Move && !points_back);
        }
        autotiler::outputs_items(world, block)
            && autotiler::blends_armored(world, source, rotation, other, other_stack)
            && other_stack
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
            return items.total() < world.block(&building.block).item_capacity
                && (!items.any() || items.has(item));
        }
        if self.cooldown > config.recharge - 1.0 {
            return false;
        }
        self.state == StackConveyorState::Load
            && (!items.any() || items.has(item))
            && items.total() < world.block(&building.block).item_capacity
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
    pub fn handle_item(
        &mut self,
        building: &mut Building,
        item: ContentId,
        effect: impl FnOnce(&Building),
    ) {
        let poof = building.items.as_ref().unwrap().empty();
        if poof {
            self.link = building.tile;
            effect(building);
        }
        building.items.as_mut().unwrap().add(item, 1);
        self.last_item = Some(item);
    }
    pub fn handle_stack(
        &mut self,
        building: &mut Building,
        item: ContentId,
        amount: i32,
        effect: impl FnOnce(&Building),
    ) {
        if amount <= 0 {
            return;
        }
        let poof = building.items.as_ref().unwrap().empty();
        if poof {
            self.link = building.tile;
            effect(building);
        }
        building.handle_stack(item, amount);
        self.last_item = Some(item);
    }
    pub fn item_taken(&mut self, building: &Building, effect: impl FnOnce(&Building)) {
        if building.items.as_ref().unwrap().empty() {
            effect(building);
            self.link = -1;
        }
    }
    pub fn remove_stack(
        &mut self,
        building: &mut Building,
        item: ContentId,
        amount: i32,
        effect: impl FnOnce(&Building),
    ) -> i32 {
        let removed = building.remove_stack(item, amount);
        self.item_taken(building, effect);
        removed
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
        let block = world.resolve_block(&building.block);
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
                    .is_some_and(|p| {
                        !world
                            .resolve_block(&world.build_at(p).unwrap().block)
                            .square_sprite
                    })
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
            .is_some_and(|p| {
                !world
                    .resolve_block(&world.build_at(p).unwrap().block)
                    .square_sprite
            })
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
        let block = world.resolve_block(&building.block);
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
        let mut position = Vec2::new(from.worldx(), from.worldy());
        position.interpolate(
            Vec2::new(building.x, building.y),
            1.0 - self.cooldown,
            Interp::LINEAR,
        );
        let (x, y) = (position.x, position.y);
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
        let size = super::render::ITEM_SIZE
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{BlockClass, BlockStore};

    #[test]
    fn world_read_restores_in_transit_stack_before_cooldown_expires() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let block = blocks.declare(Block::new(1, "stack-conveyor"), BlockClass::StackConveyor);
        let mut world = World::new(blocks, 2, 0);
        world.register_logistics_block(&block, LogisticsBlock::StackConveyor(Default::default()));
        let mut building = Building::new(world.resolve_block(&block), 1, (2, 0), 0);
        building.items.as_mut().unwrap().add(1, 4);
        let reference = building.object_ref();
        world.buildings.insert(building.id, building);
        world.initialize_new_logistics_state_for(reference.id());

        let mut data = Vec::new();
        StackConveyorBuild {
            link: 12,
            cooldown: 0.75,
            ..Default::default()
        }
        .write(&mut data)
        .unwrap();
        world
            .logistics
            .read_state_for(&reference, &block, &mut data.as_slice(), 0)
            .unwrap();
        world.finish_logistics_read_for(&reference);
        let stack = StackConveyor::state(&world, 0).unwrap();
        assert_eq!(stack.last_item, Some(1));
        assert_eq!(stack.cooldown, 0.75);
        assert_eq!(stack.link, 12);

        world
            .buildings
            .get_mut(&reference.id())
            .unwrap()
            .items
            .as_mut()
            .unwrap()
            .clear();
        world.finish_logistics_read_for(&reference);
        assert_eq!(StackConveyor::state(&world, 0).unwrap().last_item, None);
    }
}
