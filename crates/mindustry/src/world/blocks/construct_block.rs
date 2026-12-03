// Source: core/src/mindustry/world/blocks/ConstructBlock.java
use crate::{
    core::{runtime_context::UnitFrameContext, World, WorldEvent},
    entities::{CombatWorld, UnitCombatAccess},
    game::Rules,
    io::type_io::Object,
    world::{modules::ItemModule, Block, Building, BuildingRef},
    ContentId, EntityId, TeamId, TilePosition,
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub struct ConstructBlock {
    pub block: Block,
}
impl ConstructBlock {
    pub fn new(id: ContentId, size: i32) -> Self {
        let mut block = Block::new(id, format!("build{size}"));
        block.size = size;
        block.update = true;
        block.health = 10;
        block.consumes_tap = true;
        block.solidifes = true;
        block.generate_icons = false;
        block.in_editor = false;
        block.sync = true;
        block.subclass = Some("ConstructBlock".into());
        Self { block }
    }
    pub fn get(world: &World, size: i32) -> ContentId {
        world
            .blocks
            .iter()
            .find(|block| block.size == size && block.subclass.as_deref() == Some("ConstructBlock"))
            .unwrap()
            .id
    }
    pub fn is_hidden(&self) -> bool {
        true
    }
}
#[derive(Clone, Copy, Debug)]
pub struct ConstructActor {
    pub id: EntityId,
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
    pub current: ContentId,
    pub previous: ContentId,
    pub prev_build: Vec<BuildingRef>,
    pub progress: f32,
    pub build_cost: f32,
    pub last_config: Option<Rc<Object>>,
    pub last_builder: Option<EntityId>,
    pub was_constructing: bool,
    pub active_deconstruct: bool,
    pub construct_color: f32,
    pub accumulator: Option<Vec<f32>>,
    pub total_accumulator: Option<Vec<f32>>,
    pub items_left: Option<Vec<i32>>,
}
impl Default for ConstructState {
    fn default() -> Self {
        Self {
            current: 0,
            previous: 0,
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
    pub fn set_construct(&mut self, previous: ContentId, block: &Block, rules: &Rules) {
        self.construct_color = 0.0;
        self.was_constructing = true;
        self.current = block.id;
        self.previous = previous;
        self.build_cost = block.build_time * rules.build_cost_multiplier;
        self.items_left = Some(
            block
                .requirements
                .iter()
                .map(|stack| round(stack.amount as f32 * rules.build_cost_multiplier))
                .collect(),
        );
        self.accumulator = Some(vec![0.0; block.requirements.len()]);
        self.total_accumulator = Some(vec![0.0; block.requirements.len()]);
    }
    pub fn set_deconstruct(&mut self, previous: &Block, rules: &Rules) {
        self.construct_color = 1.0;
        self.was_constructing = false;
        self.previous = previous.id;
        self.progress = 1.0;
        self.current = previous.id;
        self.build_cost = previous.build_time * rules.build_cost_multiplier;
        self.items_left = Some(vec![0; previous.requirements.len()]);
        self.accumulator = Some(vec![0.0; previous.requirements.len()]);
        self.total_accumulator = Some(vec![0.0; previous.requirements.len()]);
    }
    pub fn check_solid(&self, blocks: &[Block]) -> bool {
        blocks[self.current as usize].solid || blocks[self.previous as usize].solid
    }
    pub fn sensed_progress(&self) -> f64 {
        self.progress.clamp(0.0, 1.0) as f64
    }
    pub fn sensed_breaking(&self) -> f64 {
        if self.active_deconstruct {
            1.0
        } else {
            0.0
        }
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
            if items_left[i] == 0 {
                continue;
            }
            let scaled = round(rules.build_cost_multiplier * stack.amount as f32);
            let required = accumulator[i] as i32;
            if inventory.get(stack.item) == 0 && scaled != 0 {
                max_progress = 0.0;
            } else if required > 0 {
                let max_use = required.min(inventory.get(stack.item));
                let fraction = max_use as f32 / required as f32;
                max_progress = max_progress.min(max_progress * fraction);
                accumulator[i] -= max_use as f32;
                if remove && !infinite {
                    inventory.remove(stack.item, max_use);
                    items_left[i] -= max_use;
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
            self.last_builder = Some(actor.id);
        }
        self.last_config = config;
        if block.requirements.len() != self.accumulator.as_ref().unwrap().len()
            || self.total_accumulator.as_ref().unwrap().len() != block.requirements.len()
        {
            self.set_construct(self.previous, block, rules);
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
                        match inventory.as_deref_mut() {
                            Some(inventory)
                                if inventory.get(block.requirements[i].item) >= *left =>
                            {
                                inventory.remove(block.requirements[i].item, *left);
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
                    self.last_builder = Some(actor.id);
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
            self.last_builder = Some(actor.id);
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
            let required = round(rules.build_cost_multiplier * stack.amount as f32) as f32;
            accumulator[i] += (clamped * refund * required).min(refund * required - total[i]);
            total[i] = (total[i] + required * clamped * refund).min(required);
            let accumulated = accumulator[i] as i32;
            if clamped > 0.0 && accumulated > 0 {
                if let Some(inventory) = inventory
                    .as_deref_mut()
                    .filter(|_| unlocked_items[stack.item as usize])
                {
                    let accepting = accumulated.min(storage_capacity - inventory.get(stack.item));
                    if !rules.infinite_resources {
                        inventory.add(stack.item, accepting);
                    }
                    items_left[i] += accepting;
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
                    let target = round(
                        stack.amount as f32
                            * rules.build_cost_multiplier
                            * rules.deconstruct_refund_multiplier,
                    );
                    let remaining = target - items_left[i];
                    if unlocked_items[stack.item as usize] {
                        inventory.add(
                            stack.item,
                            java_clamp_int(
                                remaining,
                                0,
                                storage_capacity - inventory.get(stack.item),
                            ),
                        );
                    }
                    items_left[i] = target;
                }
            }
            if self.last_builder.is_none() {
                self.last_builder = Some(actor.id);
            }
            return true;
        }
        false
    }
    pub fn write_state(&self, output: &mut impl Write) -> std::io::Result<()> {
        output.write_all(&self.progress.to_be_bytes())?;
        output.write_all(&self.previous.to_be_bytes())?;
        output.write_all(&self.current.to_be_bytes())?;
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
        blocks: &[Block],
        rules: &Rules,
    ) -> std::io::Result<()> {
        self.read_state_mapped(input, revision, blocks, rules, Some)
    }
    pub fn read_state_mapped(
        &mut self,
        input: &mut impl Read,
        revision: i8,
        blocks: &[Block],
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
            self.previous = map(previous).unwrap_or(0);
        }
        if current != -1 {
            self.current = map(current).unwrap_or(0);
        }
        self.build_cost = blocks[self.current as usize].build_time * rules.build_cost_multiplier;
        Ok(())
    }
}

pub enum ConstructEvent {
    BuildBegin {
        tile: TilePosition,
        team: TeamId,
        builder: Option<EntityId>,
        breaking: bool,
    },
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
        block: ContentId,
    },
    PathChanged(TilePosition),
    BuildEnd {
        tile: TilePosition,
        builder: Option<EntityId>,
        team: TeamId,
        breaking: bool,
        config: Option<Rc<Object>>,
    },
    HealthChanged(EntityId),
    PlayerPlaced {
        building: EntityId,
        config: Option<Rc<Object>>,
    },
    Placed(EntityId),
    PlaceEnded {
        tile: TilePosition,
        block: ContentId,
        builder: Option<EntityId>,
        rotation: i32,
        config: Option<Rc<Object>>,
    },
    VisualFinish {
        tile: TilePosition,
        block: ContentId,
        team: TeamId,
        breaking: bool,
    },
}
#[derive(Default)]
pub struct ConstructRuntime {
    pub states: BTreeMap<EntityId, ConstructState>,
    pub events: Vec<ConstructEvent>,
    pub local_player: Option<EntityId>,
    pub headless: bool,
    pub sounds: ConstructSounds,
}
impl ConstructRuntime {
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
        if state.current == 0 {
            return true;
        }
        let current = world.block(state.current);
        let previous = world.block(state.previous);
        if state.previous != state.current && state.previous != 0 {
            let mut content = previous.content.clone();
            content.load_icon(regions);
            let icon = content.full_icon.as_ref().unwrap();
            if regions.has_region(&icon.name) {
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
        block: ContentId,
        builder: Option<EntityId>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let Some(existing) = world.tile_at(tile) else {
            return Ok(());
        };
        let (x, y, entity) = (existing.x as i32, existing.y as i32, existing.build_id());
        let team = entity.map_or(0, |id| world.buildings[&id].team);
        world
            .construction
            .events
            .push(ConstructEvent::VisualFinish {
                tile,
                block,
                team,
                breaking: true,
            });
        world.construction.events.push(ConstructEvent::BuildEnd {
            tile,
            builder,
            team,
            breaking: true,
            config: None,
        });
        if let Some(id) = entity {
            world.remove_building_with_context(id, combat, access, frame, None)?;
        } else {
            world.set_block(x, y, 0, 0, 0, combat, access, frame)?;
        }
        Ok(())
    }

    pub fn begin_construct(
        world: &mut World,
        x: i32,
        y: i32,
        target: ContentId,
        team: TeamId,
        rotation: i32,
        previous: ContentId,
        prev_build: Vec<BuildingRef>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<EntityId> {
        let size = world.block(target).size;
        let construction = ConstructBlock::get(world, size);
        let id = world
            .set_block_with_detached(x, y, construction, team, rotation, combat, access, frame, detached)?
            .unwrap();
        let mut state = ConstructState::default();
        let previous = if world.block(previous).size == size {
            previous
        } else {
            0
        };
        state.set_construct(previous, world.block(target), &frame.state.rules);
        state.prev_build = prev_build;
        world.construction.states.insert(id, state);
        world
            .construction
            .events
            .push(ConstructEvent::PathChanged(world.buildings[&id].tile));
        Ok(id)
    }
    pub fn begin_deconstruct(
        world: &mut World,
        x: i32,
        y: i32,
        previous: ContentId,
        team: TeamId,
        rotation: i32,
        prev_build: Vec<BuildingRef>,
        health_fraction: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<EntityId> {
        let construction = ConstructBlock::get(world, world.block(previous).size);
        let id = world
            .set_block_with_detached(x, y, construction, team, rotation, combat, access, frame, detached)?
            .unwrap();
        let mut state = ConstructState::default();
        state.set_deconstruct(world.block(previous), &frame.state.rules);
        state.prev_build = prev_build;
        world.construction.states.insert(id, state);
        let build = world.buildings.get_mut(&id).unwrap();
        build.health = build.max_health * health_fraction;
        world
            .construction
            .events
            .push(ConstructEvent::PathChanged(build.tile));
        Ok(id)
    }
    pub fn update_one(
        world: &mut World,
        id: EntityId,
        delta: f32,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        if world.construction.states[&id].current == 0 {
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
        core: Option<EntityId>,
        amount: f32,
        config: Option<Rc<Object>>,
        over_placement_limit: bool,
        is_client: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let team = world.buildings[&id].team;
        let mut state = world.construction.states.remove(&id).unwrap();
        let block = &world.blocks[state.current as usize];
        let inventory = core.map(|id| {
            world
                .buildings
                .get_mut(&id)
                .unwrap()
                .items
                .as_mut()
                .unwrap()
        });
        let finished = state.construct(
            block,
            actor,
            team,
            inventory,
            amount,
            config.clone(),
            &frame.state.rules,
            over_placement_limit,
        );
        world.construction.states.insert(id, state);
        if finished && !is_client {
            Self::finish_construct(
                world,
                id,
                Some(actor),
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
        core: Option<EntityId>,
        core_capacity: i32,
        amount: f32,
        unlocked_items: &[bool],
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<bool> {
        let mut state = world.construction.states.remove(&id).unwrap();
        let block = &world.blocks[state.current as usize];
        let inventory = core.map(|id| {
            world
                .buildings
                .get_mut(&id)
                .unwrap()
                .items
                .as_mut()
                .unwrap()
        });
        let finished = state.deconstruct(
            block,
            actor,
            inventory,
            core_capacity,
            amount,
            &frame.state.rules,
            unlocked_items,
        );
        world.construction.states.insert(id, state);
        if finished {
            Self::finish_deconstruct(world, id, Some(actor.id), combat, access, frame, detached)?;
        }
        Ok(finished)
    }
    pub fn finish_deconstruct(
        world: &mut World,
        id: EntityId,
        builder: Option<EntityId>,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let state = &world.construction.states[&id];
        let building = &world.buildings[&id];
        let tile = building.tile;
        let team = building.team;
        world
            .construction
            .events
            .push(ConstructEvent::VisualFinish {
                tile,
                block: state.current,
                team,
                breaking: true,
            });
        world.construction.events.push(ConstructEvent::BuildEnd {
            tile,
            builder: state.last_builder.or(builder),
            team,
            breaking: true,
            config: None,
        });
        world.remove_building_with_context(id, combat, access, frame, detached)?;
        Ok(())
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
        detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let state = &world.construction.states[&id];
        let building = &world.buildings[&id];
        let tile = building.tile;
        let (x, y, rotation, health_fraction) = (
            building.tile_x(),
            building.tile_y(),
            building.rotation,
            building.healthf(),
        );
        let block = state.current;
        let last_builder = state.last_builder.or(builder.map(|actor| actor.id));
        let player_placed = !world.construction.headless
            && world.construction.local_player == last_builder
            && last_builder.is_some();
        // Keep the original ConstructState in its owner until tile replacement
        // retires the complete object. These are references to the old objects,
        // not copies of their Building bodies or subclass state.
        let previous = state.prev_build.clone();
        let new_id = Self::finish_at(
            world,
            x,
            y,
            block,
            team,
            rotation,
            health_fraction,
            last_builder,
            config.clone(),
            Some(&previous),
            player_placed,
            combat,
            access,
            frame,
            detached,
        )?;
        if call_placed {
            if let Some(id) = new_id {
                world.defense.turrets.placed(&world.buildings[&id]);
                world.construction.events.push(ConstructEvent::Placed(id));
            }
        }
        world
            .construction
            .events
            .push(ConstructEvent::PathChanged(tile));
        Ok(new_id)
    }
    pub fn finish_at(
        world: &mut World,
        x: i32,
        y: i32,
        block: ContentId,
        team: TeamId,
        rotation: i32,
        health_fraction: f32,
        builder: Option<EntityId>,
        config: Option<Rc<Object>>,
        previous: Option<&[BuildingRef]>,
        player_placed: bool,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        // Retain the actual builder across tile lifecycle callbacks. The
        // current update owner may be temporarily outside UnitWorld.units.
        let builder_ref = builder.and_then(|id| {
            detached.as_deref().filter(|unit| unit.id == id)
                .map(crate::entities::Unit::unit_ref)
                .or_else(|| access.unit_ref(id))
        });
        let kind = world.block(block).kind;
        let new_id = match kind {
            crate::world::BlockKind::OverlayFloor | crate::world::BlockKind::OreBlock => {
                world.set_overlay(x, y, block);
                None
            }
            crate::world::BlockKind::Floor => {
                world.set_floor(x, y, block);
                let overlay = world.tile(x, y).unwrap().overlay;
                if !world.block(overlay).is_overlay() && !world.floors[&block].supports_overlay {
                    world.set_overlay(x, y, 0);
                }
                None
            }
            crate::world::BlockKind::Block => {
                world.set_block_with_detached(x, y, block, team, rotation, combat, access, frame, detached.as_deref_mut())?
            }
        };
        if let Some(id) = world.tile(x, y).unwrap().build_id()
            .filter(|id| world.buildings[id].block == block)
        {
            let health = world.block(block).health as f32 * health_fraction;
            world.buildings.get_mut(&id).unwrap().health = health;
            if let Some(config) = &config {
                let receiver = world.buildings[&id].object_ref();
                crate::world::building_configuration::configured_parts_detached(
                    world, access.world, combat, frame, &receiver,
                    builder_ref.as_ref(), config, detached.as_deref_mut(),
                )?;
            }
            if let Some(previous) = previous.filter(|previous| !previous.is_empty()) {
                let receiver = world.buildings[&world.tile(x, y).unwrap().build_id().unwrap()].object_ref();
                super::construct_overwrite::overwrote(
                    world, &receiver, previous, combat, access, frame, detached.as_deref_mut(),
                )?;
            }
            world
                .construction
                .events
                .push(ConstructEvent::HealthChanged(id));
            if player_placed {
                world
                    .construction
                    .events
                    .push(ConstructEvent::PlayerPlaced {
                        building: id,
                        config: config.clone(),
                    });
            }
        }
        let tile = world.tile(x, y).unwrap().pos();
        world
            .construction
            .events
            .push(ConstructEvent::VisualFinish {
                tile,
                block,
                team,
                breaking: false,
            });
        if let Some(id) = new_id {
            world.defense.turrets.place_ended(&world.buildings[&id]);
        }
        world.construction.events.push(ConstructEvent::PlaceEnded {
            tile,
            block,
            builder,
            rotation,
            config: config.clone(),
        });
        world.construction.events.push(ConstructEvent::BuildEnd {
            tile,
            builder,
            team,
            breaking: false,
            config,
        });
        world.events.push(WorldEvent::TileChanged(tile));
        Ok(new_id)
    }
}
fn round(value: f32) -> i32 {
    (value + 0.5).floor() as i32
}
fn java_clamp_int(value: i32, min: i32, max: i32) -> i32 {
    value.max(min).min(max)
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
