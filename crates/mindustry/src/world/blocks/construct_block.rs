// Source: core/src/mindustry/world/blocks/ConstructBlock.java
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess, unit_ref::UnitRef},
    game::Rules,
    io::type_io::Object,
    world::{Block, BlockStore, Building, BuildingRef, modules::ItemModule},
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub struct ConstructBlock {}
impl ConstructBlock {
    pub fn new(block: &mut Block, size: i32) -> Self {
        block.size = size;
        block.update = true;
        block.health = 10;
        block.consumes_tap = true;
        block.solidifes = true;
        block.generate_icons = false;
        block.in_editor = false;
        block.sync = true;
        block.subclass = Some("ConstructBlock".into());
        Self {}
    }
    pub fn get(world: &World, size: i32) -> ContentRef {
        world.construction.blocks[size as usize - 1]
            .as_ref()
            .unwrap()
            .clone()
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
}
#[derive(Clone, Debug)]
pub struct ConstructActor {
    pub id: EntityId,
    pub unit: UnitRef,
    pub team: TeamId,
    pub is_player: bool,
}

/// Shared rate limit and ascending/descending pitch sequence used by build,
/// deconstruct, and derelict-repair sounds. `now` is the application's millis.
#[derive(Default)]
pub struct ConstructSounds {
    pub last_time: i64,
    pub pitch_sequence: i32,
    pub last_played: i64,
}
impl ConstructSounds {
    pub fn should_play(&mut self, now: i64) -> bool {
        if now.wrapping_sub(self.last_played) >= 32 {
            self.last_played = now;
            true
        } else {
            false
        }
    }
    pub fn calculate_pitch(
        &mut self,
        now: i64,
        up: bool,
        random: &mut crate::arc::math::Rand,
    ) -> f32 {
        if now.wrapping_sub(self.last_time) < 16 * 30 {
            self.last_time = now;
            self.pitch_sequence += 1;
            if self.pitch_sequence > 30 {
                self.pitch_sequence = 0;
            }
            1.0 + (self.pitch_sequence as f32 / 30.0).clamp(0.0, 1.0) * if up { 1.9 } else { -0.4 }
        } else {
            self.pitch_sequence = 0;
            self.last_time = now;
            random.random(0.7, 1.3)
        }
    }
}

pub struct ConstructState {
    pub current: ContentRef,
    pub previous: ContentRef,
    pub prev_build: Vec<BuildingRef>,
    pub progress: f32,
    pub build_cost: f32,
    pub last_config: Option<Rc<Object>>,
    pub last_builder: Option<UnitRef>,
    pub was_constructing: bool,
    pub active_deconstruct: bool,
    pub construct_color: f32,
    pub accumulator: Option<Vec<f32>>,
    pub total_accumulator: Option<Vec<f32>>,
    pub items_left: Option<Vec<i32>>,
}
impl ConstructState {
    pub fn new(air: ContentRef) -> Self {
        Self {
            current: air.clone(),
            previous: air,
            prev_build: Vec::new(),
            progress: 0.0,
            build_cost: 0.0,
            last_config: None,
            last_builder: None,
            was_constructing: false,
            active_deconstruct: false,
            construct_color: 0.0,
            accumulator: None,
            total_accumulator: None,
            items_left: None,
        }
    }
}
impl ConstructState {
    pub fn set_construct(&mut self, previous: ContentRef, block: &Block, rules: &Rules) {
        self.construct_color = 0.0;
        self.was_constructing = true;
        self.current = block.reference();
        self.previous = previous;
        self.build_cost = block.build_time * rules.build_cost_multiplier;
        self.items_left = Some(
            block
                .requirements
                .iter()
                .map(|stack| crate::arc::math::Mathf::round(stack.amount() as f32 * rules.build_cost_multiplier))
                .collect(),
        );
        self.accumulator = Some(vec![0.0; block.requirements.len()]);
        self.total_accumulator = Some(vec![0.0; block.requirements.len()]);
    }
    pub fn set_deconstruct(&mut self, previous: &Block, rules: &Rules) {
        self.construct_color = 1.0;
        self.was_constructing = false;
        self.previous = previous.reference();
        self.progress = 1.0;
        self.current = previous.reference();
        self.build_cost = previous.build_time * rules.build_cost_multiplier;
        self.items_left = Some(vec![0; previous.requirements.len()]);
        self.accumulator = Some(vec![0.0; previous.requirements.len()]);
        self.total_accumulator = Some(vec![0.0; previous.requirements.len()]);
    }
    pub fn check_solid(&self, blocks: &BlockStore) -> bool {
        blocks.resolve(&self.current).solid || blocks.resolve(&self.previous).solid
    }
    pub fn sensed_progress(&self) -> f64 {
        self.progress.clamp(0.0, 1.0) as f64
    }
    pub fn sensed_breaking(&self) -> f64 {
        if self.active_deconstruct { 1.0 } else { 0.0 }
    }
    pub fn update_tile(&mut self, delta: f32) {
        self.construct_color += (if self.active_deconstruct { 1.0 } else { 0.0 }
            - self.construct_color)
            * (0.2 * delta).clamp(0.0, 1.0);
        self.active_deconstruct = false;
    }

    fn check_required(
        &mut self,
        block: &Block,
        inventory: &mut ItemModule,
        amount: f32,
        remove: bool,
        rules: &Rules,
        team: TeamId,
    ) -> f32 {
        let mut max_progress = amount;
        let infinite = rules.is_infinite_resources(team);
        let accumulator = self.accumulator.as_mut().unwrap();
        let items_left = self.items_left.as_mut().unwrap();
        for (i, stack) in block.requirements.iter().enumerate() {
            let stack = stack.borrow();
            if items_left[i] == 0 {
                continue;
            }
            let scaled = round(rules.build_cost_multiplier * stack.amount as f32);
            let required = accumulator[i] as i32;
            if inventory.get(stack.item.as_ref().unwrap()) == 0 && scaled != 0 {
                max_progress = 0.0;
            } else if required > 0 {
                let max_use = required.min(inventory.get(stack.item.as_ref().unwrap()));
                let fraction = max_use as f32 / required as f32;
                max_progress = max_progress.min(max_progress * fraction);
                accumulator[i] -= max_use as f32;
                if remove && !infinite {
                    inventory.remove(stack.item.as_ref().unwrap(), max_use);
                    items_left[i] = items_left[i].wrapping_sub(max_use);
                }
            }
        }
        max_progress
    }
    pub fn construct(
        &mut self,
        block: &Block,
        actor: ConstructActor,
        team: TeamId,
        mut inventory: Option<&mut ItemModule>,
        amount: f32,
        config: Option<Rc<Object>>,
        rules: &Rules,
        over_placement_limit: bool,
    ) -> bool {
        if self.accumulator.is_none() || self.total_accumulator.is_none() {
            return false;
        }
        self.was_constructing = true;
        self.active_deconstruct = false;
        if actor.is_player {
            self.last_builder = Some(actor.unit.clone());
        }
        self.last_config = config;
        if block.requirements.len() != self.accumulator.as_ref().unwrap().len()
            || self.total_accumulator.as_ref().unwrap().len() != block.requirements.len()
        {
            self.set_construct(self.previous.clone(), block, rules);
        }
        let infinite = rules.is_infinite_resources(team);
        let team_infinite = rules.teams.get(team).infinite_resources;
        let mut max_progress = if inventory.is_none() || team_infinite {
            amount
        } else {
            self.check_required(
                block,
                inventory.as_deref_mut().unwrap(),
                amount,
                false,
                rules,
                team,
            )
        };
        let accumulator = self.accumulator.as_mut().unwrap();
        let total = self.total_accumulator.as_mut().unwrap();
        for (i, stack) in block.requirements.iter().enumerate() {
            let stack = stack.borrow();
            let required = round(rules.build_cost_multiplier * stack.amount as f32) as f32;
            accumulator[i] += (required * max_progress).min(required - total[i]);
            total[i] = (total[i] + required * max_progress).min(required);
        }
        if inventory.is_some() && !team_infinite {
            max_progress = self.check_required(
                block,
                inventory.as_deref_mut().unwrap(),
                max_progress,
                true,
                rules,
                team,
            );
        }
        self.progress = (self.progress + max_progress).clamp(0.0, 1.0);
        if self.progress >= 1.0 || rules.infinite_resources {
            let mut can_finish = !over_placement_limit;
            if !infinite {
                for (i, left) in self.items_left.as_mut().unwrap().iter_mut().enumerate() {
                    if *left > 0 {
                        let requirement = block.requirements.get(i).unwrap();
                        let requirement = requirement.borrow();
                        let item = requirement.item.as_ref().unwrap();
                        match inventory.as_deref_mut() {
                            Some(inventory)
                                if inventory.get(item) >= *left =>
                            {
                                inventory.remove(item, *left);
                                *left = 0;
                            }
                            _ => {
                                can_finish = false;
                                break;
                            }
                        }
                    }
                }
            }
            if can_finish {
                if self.last_builder.is_none() {
                    self.last_builder = Some(actor.unit.clone());
                }
                return true;
            }
        }
        false
    }
    pub fn deconstruct(
        &mut self,
        block: &Block,
        actor: ConstructActor,
        mut inventory: Option<&mut ItemModule>,
        storage_capacity: i32,
        amount: f32,
        rules: &Rules,
        items: &crate::type_::ItemStore,
        unlocked_items: &[bool],
    ) -> bool {
        if self.accumulator.is_none() || self.total_accumulator.is_none() {
            return false;
        }
        if self.was_constructing {
            self.accumulator.as_mut().unwrap().fill(0.0);
            self.total_accumulator.as_mut().unwrap().fill(0.0);
        }
        self.was_constructing = false;
        self.active_deconstruct = true;
        let refund = rules.deconstruct_refund_multiplier;
        if actor.is_player {
            self.last_builder = Some(actor.unit.clone());
        }
        if block.requirements.len() != self.accumulator.as_ref().unwrap().len()
            || self.total_accumulator.as_ref().unwrap().len() != block.requirements.len()
        {
            self.set_deconstruct(block, rules);
        }
        let clamped = amount.min(self.progress);
        let accumulator = self.accumulator.as_mut().unwrap();
        let total = self.total_accumulator.as_mut().unwrap();
        let items_left = self.items_left.as_mut().unwrap();
        for (i, stack) in block.requirements.iter().enumerate() {
            let stack = stack.borrow();
            let required = round(rules.build_cost_multiplier * stack.amount as f32) as f32;
            accumulator[i] += (clamped * refund * required).min(refund * required - total[i]);
            total[i] = (total[i] + required * clamped * refund).min(required);
            let accumulated = accumulator[i] as i32;
            if clamped > 0.0 && accumulated > 0 {
                if let Some(inventory) = inventory
                    .as_deref_mut()
                    .filter(|_| unlocked_items[items.resolve(stack.item.as_ref().unwrap()).id() as usize])
                {
                    let accepting = accumulated.min(storage_capacity - inventory.get(stack.item.as_ref().unwrap()));
                    if !rules.infinite_resources {
                        inventory.add(stack.item.as_ref().unwrap(), accepting);
                    }
                    items_left[i] = items_left[i].wrapping_add(accepting);
                    accumulator[i] -= accepting as f32;
                } else {
                    accumulator[i] -= accumulated as f32;
                }
            }
        }
        self.progress = (self.progress - amount).clamp(0.0, 1.0);
        if self.progress <= block.deconstruct_threshold || rules.infinite_resources {
            if let Some(inventory) = inventory.filter(|_| !rules.infinite_resources) {
                for (i, stack) in block.requirements.iter().enumerate() {
                    let stack = stack.borrow();
                    let target = crate::arc::math::Mathf::round(
                        stack.amount as f32
                            * rules.build_cost_multiplier
                            * rules.deconstruct_refund_multiplier,
                    );
                    let remaining = target.wrapping_sub(items_left[i]);
                    if unlocked_items[items.resolve(stack.item.as_ref().unwrap()).id() as usize] {
                        inventory.add(
                            stack.item.as_ref().unwrap(),
                            // Unlike the incremental transfer, the last refund has a
                            // zero lower bound even when fillItems exceeds capacity.
                            crate::arc::math::Mathf::clamp_int(
                                remaining,
                                0,
                                storage_capacity - inventory.get(stack.item.as_ref().unwrap()),
                            ),
                        );
                    }
                    items_left[i] = target;
                }
            }
            if self.last_builder.is_none() {
                self.last_builder = Some(actor.unit.clone());
            }
            return true;
        }
        false
    }
    pub fn write_state(&self, output: &mut impl Write) -> std::io::Result<()> {
        output.write_all(&self.progress.to_be_bytes())?;
        output.write_all(&self.previous.id().to_be_bytes())?;
        output.write_all(&self.current.id().to_be_bytes())?;
        match &self.accumulator {
            None => output.write_all(&[255])?,
            Some(accumulator) => {
                output.write_all(&[accumulator.len() as u8])?;
                for (i, value) in accumulator.iter().enumerate() {
                    output.write_all(&value.to_be_bytes())?;
                    output.write_all(&self.total_accumulator.as_ref().unwrap()[i].to_be_bytes())?;
                    output.write_all(&self.items_left.as_ref().unwrap()[i].to_be_bytes())?;
                }
            }
        }
        Ok(())
    }
    pub fn read_state(
        &mut self,
        input: &mut impl Read,
        revision: i8,
        blocks: &BlockStore,
        rules: &Rules,
    ) -> std::io::Result<()> {
        self.read_state_mapped(input, revision, blocks, rules, Some)
    }
    pub fn read_state_mapped(
        &mut self,
        input: &mut impl Read,
        revision: i8,
        blocks: &BlockStore,
        rules: &Rules,
        mut map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> std::io::Result<()> {
        self.progress = read_f32(input)?;
        let previous = read_i16(input)?;
        let current = read_i16(input)?;
        let mut byte = [0];
        input.read_exact(&mut byte)?;
        let size = byte[0] as i8;
        if size != -1 {
            let mut accumulator = vec![0.0; size as usize];
            let mut total = vec![0.0; size as usize];
            let mut items = vec![0; size as usize];
            for i in 0..size as usize {
                accumulator[i] = read_f32(input)?;
                total[i] = read_f32(input)?;
                if revision >= 1 {
                    let mut bytes = [0; 4];
                    input.read_exact(&mut bytes)?;
                    items[i] = i32::from_be_bytes(bytes);
                }
            }
            self.accumulator = Some(accumulator);
            self.total_accumulator = Some(total);
            self.items_left = Some(items);
        }
        if previous != -1 {
            self.previous = map(previous)
                .and_then(|id| blocks.get(id as usize))
                .map(|block| block.reference())
                .unwrap_or_else(|| blocks.current_ref(crate::content::Blocks::AIR));
        }
        if current != -1 {
            self.current = map(current)
                .and_then(|id| blocks.get(id as usize))
                .map(|block| block.reference())
                .unwrap_or_else(|| blocks.current_ref(crate::content::Blocks::AIR));
        }
        self.build_cost = blocks.resolve(&self.current).build_time * rules.build_cost_multiplier;
        Ok(())
    }
}

pub enum ConstructEvent {
    Rotated {
        building: EntityId,
        builder: Option<EntityId>,
        previous_rotation: i32,
    },
    Repaired {
        building: EntityId,
        builder: Option<EntityId>,
    },
    PropRemoved {
        tile: TilePosition,
        block: ContentRef,
    },
}
#[derive(Default)]
pub struct ConstructRuntime {
    /// ConstructBlock.consBlocks stores original definitions, not loader ordinals.
    pub blocks: [Option<ContentRef>; 16],
    pub states: BTreeMap<EntityId, ConstructState>,
    pub events: Vec<ConstructEvent>,
    pub sounds: ConstructSounds,
    /// CoreBlock.nextItems spans beforePlaceBegan, the tile change and placeBegan.
    pub(in crate::world) next_core_items: Option<ItemModule>,
}
impl ConstructRuntime {
    pub fn register_block(&mut self, block: &Block) {
        let index = block.size as usize - 1;
        self.blocks[index] = Some(block.reference());
    }
    pub fn draw(
        &self,
        world: &World,
        building: &Building,
        regions: &impl crate::graphics::draw::RegionSource,
        generated_icons: &[crate::graphics::draw::TextureRegion],
        draw: &mut crate::graphics::draw::DrawList,
    ) -> bool {
        use crate::{
            arc::graphics::Color,
            graphics::{layer::Layer, pal::Pal},
            world::draw::sprite,
        };
        let Some(state) = self.states.get(&building.id) else {
            return false;
        };
        if state.current == world.block_ref(crate::content::Blocks::AIR) {
            return true;
        }
        let current = world.resolve_block(&state.current);
        let previous = world.resolve_block(&state.previous);
        if state.previous != state.current
            && state.previous != world.block_ref(crate::content::Blocks::AIR)
        {
            let icon = previous.content.full_icon.as_ref().unwrap();
            if regions.is_found(icon) {
                sprite(
                    draw,
                    icon,
                    building.x,
                    building.y,
                    if previous.rotate {
                        building.rotation as f32 * 90.0
                    } else {
                        0.0
                    },
                );
            }
        }
        draw.z = Layer::BLOCK_BUILDING;
        draw.color = Pal::ACCENT;
        draw.color.lerp(Pal::REMOVE, state.construct_color);
        let no_overrides = current.region_rotated1 == -1 && current.region_rotated2 == -1;
        for (index, region) in generated_icons.iter().enumerate() {
            let rotation = if current.rotate
                && (no_overrides
                    || current.region_rotated2 == index as i32
                    || current.region_rotated1 == index as i32)
            {
                building.rotation as f32 * 90.0 + current.visual_rotation_offset
            } else {
                0.0
            };
            draw.block_build(
                &region.name,
                [building.x, building.y],
                [region.width * region.scale, region.height * region.scale],
                rotation,
                state.progress,
                world.time,
                1.0,
            );
        }
        draw.color = Color::WHITE;
        true
    }

    pub fn finish_deconstruct_at(
        world: &mut World,
        tile: TilePosition,
        block: ContentRef,
        builder: Option<EntityId>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let Some(tile) = world.tile_ref_at(tile) else {
            return Ok(());
        };
        let builder = builder.and_then(|id| access.unit_ref(id));
        Self::deconstruct_finish_ref(world, &tile, block, builder, combat, access, frame, None)
    }
    pub fn deconstruct_finish_ref(
        world: &mut World,
        tile: &crate::world::TileRef,
        block: ContentRef,
        builder: Option<UnitRef>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let team = world
            .tile_build_ref(tile)
            .map_or(crate::game::team::DERELICT, |reference| {
                super::defense::block_unit_world::resolve_building(
                    world,
                    access,
                    &reference,
                    detached.as_deref(),
                    None,
                )
                .team
            });
        super::construct_visual::finish(world, tile, &block, team, true, combat, frame)?;
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildEndEvent::new(tile.clone(), team, builder, true, Object::Null),
            detached.as_deref_mut(),
            None,
            None,
        )?;
        world.set_block_on_tile(
            tile,
            world.block_ref(crate::content::Blocks::AIR),
            crate::game::team::DERELICT,
            0,
            combat,
            access,
            frame,
            detached,
        )?;
        Ok(())
    }

    pub fn begin_construct(
        world: &mut World,
        x: i32,
        y: i32,
        target: ContentRef,
        team: TeamId,
        rotation: i32,
        previous: ContentRef,
        prev_build: Vec<BuildingRef>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<EntityId> {
        let size = world.resolve_block(&target).size;
        let construction = ConstructBlock::get(world, size);
        let id = world
            .set_block_with_detached(
                x,
                y,
                construction,
                team,
                rotation,
                combat,
                access,
                frame,
                detached,
            )?
            .unwrap();
        let mut state = ConstructState::new(world.block_ref(crate::content::Blocks::AIR));
        let previous = if world.resolve_block(&previous).size == size {
            previous
        } else {
            world.block_ref(crate::content::Blocks::AIR)
        };
        state.set_construct(previous, world.resolve_block(&target), &frame.state.rules.borrow());
        state.prev_build = prev_build;
        world.construction.states.insert(id, state);
        let tile = world.buildings[&id].tile_ref().clone();
        Self::update_path(world, &tile, access, frame);
        Ok(id)
    }
    pub fn begin_deconstruct(
        world: &mut World,
        x: i32,
        y: i32,
        previous: ContentRef,
        team: TeamId,
        rotation: i32,
        prev_build: Vec<BuildingRef>,
        health_fraction: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<EntityId> {
        let construction = ConstructBlock::get(world, world.resolve_block(&previous).size);
        let id = world
            .set_block_with_detached(
                x,
                y,
                construction,
                team,
                rotation,
                combat,
                access,
                frame,
                detached,
            )?
            .unwrap();
        let mut state = ConstructState::new(world.block_ref(crate::content::Blocks::AIR));
        state.set_deconstruct(world.resolve_block(&previous), &frame.state.rules.borrow());
        state.prev_build = prev_build;
        world.construction.states.insert(id, state);
        let build = world.buildings.get_mut(&id).unwrap();
        build.health = build.max_health * health_fraction;
        let tile = build.tile_ref().clone();
        Self::update_path(world, &tile, access, frame);
        Ok(id)
    }
    fn update_path(
        world: &World,
        tile: &crate::world::TileRef,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let status_damage = |reference: &crate::type_::StatusEffectRef| access.world.status_effects.resolve(reference).damage;
        let building_solid = |building: &Building| {
            world
                .defense
                .check_solid(building)
                .unwrap_or_else(|| building.check_solid())
        };
        let adapter = crate::ai::WorldPathAdapter {
            world,
            rules: &frame.state.rules,
            status_damage: &status_damage,
            building_solid: &building_solid,
        };
        frame.paths.update_tile(
            &adapter,
            world.resolve_tile(tile),
            &mut access.world.ai.control_pathfinder,
            frame.services.net.client(),
        );
    }
    pub fn update_one(
        world: &mut World,
        id: EntityId,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if world.construction.states[&id].current == world.block_ref(crate::content::Blocks::AIR) {
            world.remove_building_with_context(id, combat, access, frame, None)?;
            return Ok(());
        }
        world
            .construction
            .states
            .get_mut(&id)
            .unwrap()
            .update_tile(delta);
        Ok(())
    }
    pub fn construct(
        world: &mut World,
        id: EntityId,
        actor: ConstructActor,
        inventory: Option<&mut ItemModule>,
        amount: f32,
        config: Option<Rc<Object>>,
        is_client: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let team = world.buildings[&id].team;
        let mut state = world.construction.states.remove(&id).unwrap();
        let block = world.blocks.resolve(&state.current);
        let placed = frame.state.teams.get(team)
            .map_or(0, |data| data.get_count(&state.current));
        let over_placement_limit = block.is_over_placement_limit(
            team, &frame.state.rules.borrow(), frame.state.is_campaign(), placed,
        );
        let finished = state.construct(
            block,
            actor.clone(),
            team,
            inventory,
            amount,
            config.clone(),
            &frame.state.rules.borrow(),
            over_placement_limit,
        );
        world.construction.states.insert(id, state);
        if finished && !is_client {
            Self::finish_construct(
                world,
                id,
                Some(actor.clone()),
                actor.team,
                config,
                true,
                combat,
                access,
                frame,
                detached,
            )?;
        }
        Ok(finished)
    }
    pub fn deconstruct(
        world: &mut World,
        id: EntityId,
        actor: ConstructActor,
        inventory: Option<&mut ItemModule>,
        core_capacity: i32,
        amount: f32,
        unlocked_items: &[bool],
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let mut state = world.construction.states.remove(&id).unwrap();
        let block = world.blocks.resolve(&state.current);
        let finished = state.deconstruct(
            block,
            actor.clone(),
            inventory,
            core_capacity,
            amount,
            &frame.state.rules.borrow(),
            &world.items,
            unlocked_items,
        );
        world.construction.states.insert(id, state);
        if finished {
            Self::finish_deconstruct(world, id, Some(actor.unit), combat, access, frame, detached)?;
        }
        Ok(finished)
    }
    pub fn finish_deconstruct(
        world: &mut World,
        id: EntityId,
        builder: Option<UnitRef>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let state = &world.construction.states[&id];
        let tile = world.buildings[&id].tile_ref().clone();
        let block = state.current.clone();
        let builder = state.last_builder.clone().or(builder);
        crate::net::construction_calls::deconstruct_finish(
            world,
            access,
            combat,
            frame,
            Some(&tile),
            Some(block),
            builder.as_ref(),
            detached,
        )
    }
    pub fn finish_construct(
        world: &mut World,
        id: EntityId,
        builder: Option<ConstructActor>,
        team: TeamId,
        config: Option<Rc<Object>>,
        call_placed: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let state = &world.construction.states[&id];
        let building = &world.buildings[&id];
        let original_tile = building.tile_ref().clone();
        let rotation = building.rotation;
        let block = state.current.clone();
        let last_builder = state
            .last_builder
            .clone()
            .or(builder.map(|actor| actor.unit));
        if call_placed {
            crate::net::construction_calls::construct_finish(
                world,
                access,
                combat,
                frame,
                Some(&original_tile),
                Some(block),
                last_builder.as_ref(),
                rotation as i8,
                team,
                config,
                detached.as_deref_mut(),
            )?;
        } else {
            Self::construct_finish_ref(
                world,
                &original_tile,
                block,
                last_builder,
                rotation,
                team,
                config,
                combat,
                access,
                frame,
                detached.as_deref_mut(),
            )?;
        }
        if call_placed {
            if let Some(reference) = world.tile_build_ref(&original_tile) {
                super::construction_lifecycle::placed(
                    world,
                    combat,
                    access,
                    frame,
                    &reference,
                    detached.as_deref_mut(),
                )?;
            }
        }
        Ok(world
            .tile_build_ref(&original_tile)
            .map(|reference| reference.id()))
    }
    pub fn construct_finish_body(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<&crate::world::TileRef>,
        block: Option<ContentRef>,
        builder: Option<&UnitRef>,
        rotation: i8,
        team: TeamId,
        config: Option<Rc<Object>>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let Some(tile) = tile else {
            return Ok(());
        };
        Self::construct_finish_ref(
            world,
            tile,
            block.unwrap(),
            builder.cloned(),
            rotation as i32,
            team,
            config,
            combat,
            access,
            frame,
            detached,
        )?;
        Ok(())
    }
    pub fn deconstruct_finish_body(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<&crate::world::TileRef>,
        block: Option<ContentRef>,
        builder: Option<&UnitRef>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let Some(tile) = tile else {
            return Ok(());
        };
        Self::deconstruct_finish_ref(
            world,
            tile,
            block.unwrap(),
            builder.cloned(),
            combat,
            access,
            frame,
            detached,
        )
    }
    /// The actual remote body captures health and previous receivers at call entry.
    pub fn construct_finish_ref(
        world: &mut World,
        tile: &crate::world::TileRef,
        block: ContentRef,
        builder: Option<UnitRef>,
        rotation: i32,
        team: TeamId,
        config: Option<Rc<Object>>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let receiver = world.tile_build_ref(tile);
        let health = receiver.as_ref().map_or(1.0, |reference| {
            super::defense::block_unit_world::resolve_building(
                world,
                access,
                reference,
                detached.as_deref(),
                None,
            )
            .healthf()
        });
        let previous = receiver.as_ref().and_then(|reference| {
            let building = super::defense::block_unit_world::resolve_building(
                world,
                access,
                reference,
                detached.as_deref(),
                None,
            );
            if world.resolve_block(&building.block).subclass.as_deref() != Some("ConstructBlock") {
                return None;
            }
            world
                .construction
                .states
                .get(&building.id)
                .or_else(|| {
                    world
                        .building_ref_parts(access.world)
                        .find_payload(reference)
                        .and_then(|payload| payload.construction.as_deref())
                })
                .map(|state| state.prev_build.clone())
        });
        Self::finish_on_tile(
            world,
            tile,
            block,
            team,
            rotation,
            health,
            builder,
            config,
            previous.as_deref(),
            combat,
            access,
            frame,
            detached,
        )
    }
    fn finish_on_tile(
        world: &mut World,
        tile: &crate::world::TileRef,
        block: ContentRef,
        team: TeamId,
        rotation: i32,
        health_fraction: f32,
        builder: Option<UnitRef>,
        config: Option<Rc<Object>>,
        previous: Option<&[BuildingRef]>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let kind = world.resolve_block(&block).kind;
        match kind {
            crate::world::BlockKind::OverlayFloor | crate::world::BlockKind::OreBlock => {
                world.set_overlay_on_tile(tile, block.clone(), access, combat, frame, detached.as_deref_mut())?;
            }
            crate::world::BlockKind::Floor | crate::world::BlockKind::AirFloor => {
                world.set_floor_on_tile(tile, block.clone(), access, combat, frame, detached.as_deref_mut())?;
                let overlay = &world.resolve_tile(tile).overlay;
                if !world.resolve_block(overlay).is_overlay()
                    && !world.floor(&block).unwrap().supports_overlay
                {
                    world.set_overlay_on_tile(
                        tile, world.block_ref(crate::content::Blocks::AIR),
                        access, combat, frame, detached.as_deref_mut(),
                    )?;
                }
            }
            crate::world::BlockKind::Block => {
                world.set_block_on_tile(
                    tile,
                    block.clone(),
                    team,
                    rotation,
                    combat,
                    access,
                    frame,
                    detached.as_deref_mut(),
                )?;
            }
        }
        if let Some(receiver) = world.tile_build_ref(tile).filter(|reference| {
            super::defense::block_unit_world::resolve_building(
                world,
                access,
                reference,
                detached.as_deref(),
                None,
            )
            .block
                == block
        }) {
            let health = world.resolve_block(&block).health as f32 * health_fraction;
            world
                .resolve_building_ref_mut_with_detached(
                    access.world,
                    &receiver,
                    None,
                    detached.as_deref_mut(),
                    None,
                )
                .health = health;
            if let Some(config) = &config {
                crate::world::building_configuration::configured_parts_detached(
                    world,
                    access.world,
                    combat,
                    frame,
                    &receiver,
                    builder.as_ref(),
                    config,
                    detached.as_deref_mut(),
                )?;
            }
            if let Some(previous) = previous.filter(|previous| !previous.is_empty()) {
                let receiver = world.tile_build_ref(tile).unwrap();
                super::construct_overwrite::overwrote(
                    world,
                    &receiver,
                    previous,
                    combat,
                    access,
                    frame,
                    detached.as_deref_mut(),
                )?;
            }
            if let Some(builder) = &builder {
                use crate::entities::units::unit_controller::UnitControllerKind;
                let controller = &access
                    .world
                    .resolve_ref(world, builder, detached.as_deref())
                    .controller;
                let name = match controller {
                    UnitControllerKind::Player(player) => {
                        Some(frame.players.resolve_handle(player).colored_name())
                    }
                    UnitControllerKind::Logic(Some(controller)) => world
                        .resolve_building_ref_with_detached(
                            access.world,
                            controller,
                            &[],
                            detached.as_deref().as_slice(),
                            &[],
                        )
                        .last_accessed.clone(),
                    _ => None,
                };
                if let Some(name) = name {
                    let receiver = world.tile_build_ref(tile).unwrap();
                    world
                        .resolve_building_ref_mut_with_detached(
                            access.world,
                            &receiver,
                            None,
                            detached.as_deref_mut(),
                            None,
                        )
                        .last_accessed = Some(name);
                }
            }
            let receiver = world.tile_build_ref(tile).unwrap();
            let mut indexer = std::mem::take(&mut world.block_indexer);
            indexer.notify_health_changed(super::defense::block_unit_world::resolve_building(
                world,
                access,
                &receiver,
                detached.as_deref(),
                None,
            ));
            world.block_indexer = indexer;
            let player_placed = !frame.services.headless
                && builder.as_ref().is_some_and(|builder| {
                    frame
                        .services
                        .local_player_id
                        .and_then(|id| frame.players.players.get(&id))
                        .and_then(|player| player.unit.as_ref())
                        == Some(builder)
                });
            if player_placed {
                let receiver = world.tile_build_ref(tile).unwrap();
                super::construction_lifecycle::player_placed(
                    world,
                    combat,
                    access,
                    frame,
                    &receiver,
                    config.as_deref(),
                    detached.as_deref_mut(),
                )?;
            }
        }
        super::construct_visual::finish(world, tile, &block, team, false, combat, frame)?;
        super::construction_lifecycle::place_ended(
            world,
            combat,
            access,
            frame,
            &block,
            tile,
            builder.as_ref(),
            rotation,
            config.as_deref(),
            detached.as_deref_mut(),
        )?;
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildEndEvent::new(tile.clone(), team, builder, false, config.as_deref().cloned().unwrap_or(Object::Null)),
            detached,
            None,
            None,
        )?;
        Ok(world.tile_build_ref(tile).map(|reference| reference.id()))
    }
}
fn round(value: f32) -> i32 {
    (value as f64 + 0.5).floor() as i32
}
fn read_f32(input: &mut impl Read) -> std::io::Result<f32> {
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    Ok(f32::from_be_bytes(bytes))
}
fn read_i16(input: &mut impl Read) -> std::io::Result<i16> {
    let mut bytes = [0; 2];
    input.read_exact(&mut bytes)?;
    Ok(i16::from_be_bytes(bytes))
}
