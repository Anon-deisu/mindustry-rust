// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::math::{Mathf, Vec2, geom::Rect},
    core::World,
    ctype::ContentType,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules},
    io::data::{Reads, Writes},
    type_::{ItemStack, LiquidStack, PayloadSeq, PayloadStack},
    world::{
        Block, Building, TILE_SIZE, Tile,
        blocks::payloads::{
            Payload, PayloadBlock, PayloadBlockState, PayloadContent, PayloadDefinition,
        },
        consumers::ConsumeItems,
        meta::{BlockFlag, BlockGroup},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct AssemblerUnitPlan {
    pub unit: ContentId,
    pub requirements: crate::world::consumers::RequirementArray<PayloadStack>,
    pub item_req: crate::world::consumers::RequirementArray<ItemStack>,
    pub liquid_req: crate::world::consumers::RequirementArray<LiquidStack>,
    pub time: f32,
}
impl AssemblerUnitPlan {
    pub fn new(unit: ContentId, time: f32, requirements: Vec<PayloadStack>) -> Self {
        Self {
            unit,
            time,
            requirements: requirements.into(),
            item_req: crate::world::consumers::empty_item_requirements(),
            liquid_req: crate::world::consumers::empty_liquid_requirements(),
        }
    }
}
#[derive(Clone, Debug)]
pub struct UnitAssembler {
    pub payload: PayloadBlock,
    pub area_size: i32,
    pub drone_type: ContentId,
    pub drones_created: i32,
    pub drone_construct_time: f32,
    pub capacities: Vec<i32>,
    pub plans: Vec<AssemblerUnitPlan>,
    pub create_sound: String,
    pub create_sound_volume: f32,
}
impl UnitAssembler {
    pub fn new(block: &mut Block) -> Self {
        let payload = PayloadBlock::new(block);
        block.update = true;
        block.solid = true;
        block.rotate = true;
        block.rotate_draw = false;
        block.accepts_payload = true;
        block.has_items = true;
        block.accepts_items = true;
        block.has_liquids = true;
        block.flags = vec![BlockFlag::UnitAssembler];
        block.region_rotated1 = 1;
        block.sync = true;
        block.group = BlockGroup::Units;
        block.commandable = true;
        block.quick_rotate = false;
        block.ambient_sound = "loopUnitBuilding".into();
        block.ambient_sound_volume = 0.13;
        block.add_consumer(crate::world::consumers::Consumer::PayloadDynamic(
            crate::world::consumers::ConsumePayloadDynamic::default(),
        ));
        block.add_consumer(crate::world::consumers::Consumer::ItemDynamic(
            crate::world::consumers::ConsumeItemDynamic::default(),
        ));
        block.add_consumer(crate::world::consumers::Consumer::LiquidsDynamic(
            crate::world::consumers::ConsumeLiquidsDynamic::default(),
        ));
        Self {
            payload,
            area_size: 11,
            drone_type: crate::content::UnitTypes::ASSEMBLY_DRONE,
            drones_created: 4,
            drone_construct_time: 240.0,
            capacities: Vec::new(),
            plans: Vec::with_capacity(4),
            create_sound: "unitCreateBig".into(),
            create_sound_volume: 1.0,
        }
    }
    pub fn spawn_position(&self, base: &Block, building: &Building) -> Vec2 {
        let distance = TILE_SIZE * (self.area_size + base.size) as f32 / 2.0;
        let (dx, dy) =
            [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][building.rotation as usize];
        Vec2::new(building.x + dx * distance, building.y + dy * distance)
    }
    pub fn get_rect(&self, base: &Block, x: f32, y: f32, rotation: i32) -> Rect {
        let distance = TILE_SIZE * (self.area_size + base.size) as f32 / 2.0;
        let (dx, dy) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][rotation as usize];
        let size = self.area_size as f32 * TILE_SIZE;
        Rect::new(
            x + dx * distance - size / 2.0,
            y + dy * distance - size / 2.0,
            size,
            size,
        )
    }
    pub fn module_fits(
        &self,
        base: &Block,
        building: &Building,
        other: &Block,
        x: f32,
        y: f32,
        rotation: i32,
    ) -> bool {
        let spawn = self.spawn_position(base, building);
        if Tile::relative_float(x, y, spawn.x, spawn.y) as i32 != rotation {
            return false;
        }
        let distance = (other.size as f32 / 2.0 + 0.5) * TILE_SIZE;
        let (dx, dy) = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)][rotation as usize];
        let distance = (x + dx * distance - spawn.x)
            .abs()
            .max((y + dy * distance - spawn.y).abs());
        Mathf::equal(
            distance,
            TILE_SIZE * self.area_size as f32 / 2.0 - TILE_SIZE / 2.0,
        )
    }
    pub fn can_place_on(
        &self,
        base: &Block,
        world: &World,
        team: TeamId,
        x: f32,
        y: f32,
        rotation: i32,
        replacing: Option<EntityId>,
    ) -> bool {
        let mut rect = self.get_rect(base, x, y, rotation);
        rect.grow(0.1);
        let overlaps = |building: &Building, target: &crate::ctype::ContentRef| {
            world
                .payloads
                .definitions
                .get(&target.object_id())
                .is_some_and(|definition| match &*definition.borrow() {
                    PayloadDefinition::Units(super::UnitDefinition::Assembler(config)) => config
                        .get_rect(
                            world.resolve_block(target),
                            building.x,
                            building.y,
                            building.rotation,
                        )
                        .overlaps(rect),
                    _ => false,
                })
        };
        if world
            .block_indexer
            .flagged(team, BlockFlag::UnitAssembler)
            .iter()
            .any(|id| {
                let building = &world.buildings[id];
                replacing != Some(building.id) && overlaps(building, &building.block)
            })
        {
            return false;
        }
        let constructing =
            crate::world::blocks::construct_block::ConstructBlock::get(world, base.size);
        !world.buildings.values().any(|building| {
            building.team == team
                && replacing != Some(building.id)
                && building.block == constructing
                && overlaps(building, &world.construction.states[&building.id].current)
        })
    }

    pub fn prepare_init(&mut self, block: &mut Block) {
        block.clip_size = block
            .clip_size
            .max(block.size as f32 * TILE_SIZE + (self.area_size + 1) as f32 * TILE_SIZE * 2.0);
        block.has_consumers = true;
        block.has_liquids = true;
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        self.capacities.resize(items, 0);
    }
    pub fn init_capacities(&mut self, block: &mut Block, item_count: usize) {
        self.capacities = vec![0; item_count];
        block.item_capacity = 10;
        for plan in &self.plans {
            for stack in plan.item_req.borrow().iter() {
                let stack = stack.borrow();
                self.capacities[stack.item as usize] =
                    self.capacities[stack.item as usize].max(stack.amount * 2);
                block.item_capacity = block.item_capacity.max(stack.amount * 2);
            }
            for stack in plan.liquid_req.borrow().iter() {
                let stack = stack.borrow();
                if (stack.liquid as usize) < block.liquid_filter.len() {
                    block.liquid_filter[stack.liquid as usize] = true;
                }
            }
        }
    }
    pub fn maximum_accepted(&self, item: ContentId, team: TeamId, rules: &Rules) -> i32 {
        Mathf::round(self.capacities[item as usize] as f32 * rules.unit_cost(team))
    }
    pub fn consumption_inputs(
        &self,
        state: &UnitAssemblerBuild,
        rules: &Rules,
        team: TeamId,
    ) -> crate::world::consumers::ConsumptionInputs {
        let plan = state.plan(self);
        crate::world::consumers::ConsumptionInputs {
            items: Some(plan.item_req.clone()),
            liquids: Some(plan.liquid_req.clone()),
            payloads: Some(plan.requirements.clone()),
            fixed_payloads: Vec::new(),
            payload_inventory: Some(state.blocks.clone()),
            payload_filters: Vec::new(),
            item_multiplier: None,
            liquid_multiplier: None,
            payload_multiplier: None,
            multiplier: Some(rules.unit_cost(team)),
        }
    }
}

pub struct UnitAssemblerBuild {
    pub payload: PayloadBlockState,
    pub read_units: Vec<EntityId>,
    pub when_synced_units: Vec<EntityId>,
    pub command_position: Option<crate::world::command_building::CommandPositionRef>,
    pub units: Vec<crate::entities::unit_ref::UnitRef>,
    pub modules: Vec<crate::world::BuildingRef>,
    pub blocks: PayloadSeq,
    pub progress: f32,
    pub warmup: f32,
    pub drone_warmup: f32,
    pub power_warmup: f32,
    pub same_type_warmup: f32,
    pub invalid_warmup: f32,
    pub current_tier: i32,
    pub last_tier: i32,
    pub was_occupied: bool,
    pub drone_progress: f32,
    pub total_drone_progress: f32,
}
impl Default for UnitAssemblerBuild {
    fn default() -> Self {
        Self {
            payload: PayloadBlockState::default(),
            read_units: Vec::new(),
            when_synced_units: Vec::new(),
            command_position: None,
            units: Vec::new(),
            modules: Vec::new(),
            blocks: PayloadSeq::default(),
            progress: 0.0,
            warmup: 0.0,
            drone_warmup: 0.0,
            power_warmup: 0.0,
            same_type_warmup: 0.0,
            invalid_warmup: 0.0,
            current_tier: 0,
            last_tier: -2,
            was_occupied: false,
            drone_progress: 0.0,
            total_drone_progress: 0.0,
        }
    }
}
impl UnitAssemblerBuild {
    pub const VERSION: u8 = 1;
    pub fn plan<'a>(&self, config: &'a UnitAssembler) -> &'a AssemblerUnitPlan {
        &config.plans[self.current_tier.min(config.plans.len() as i32 - 1) as usize]
    }
    pub fn check_tier(&mut self, mut tiers: Vec<i32>) {
        tiers.sort();
        let mut max = 0;
        for tier in tiers {
            if tier == max || tier == max + 1 {
                max = tier;
            } else {
                break;
            }
        }
        self.current_tier = max;
    }
    pub fn payload_efficiency(&self, config: &UnitAssembler, team: TeamId, rules: &Rules) -> f32 {
        let cost = rules.unit_cost(team);
        if self.plan(config).requirements.borrow().iter().all(|stack| {
            let stack = stack.borrow();
            self.blocks.contains_amount(
                &stack.item,
                ConsumeItems::required_amount(stack.amount, cost),
            )
        }) {
            1.0
        } else {
            0.0
        }
    }
    pub fn should_consume(
        &self,
        config: &UnitAssembler,
        building: &Building,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        let plan = self.plan(config);
        let cost = game.rules.unit_cost(building.team);
        building.enabled
            && !self.was_occupied
            && units.can_create_payload_unit(game, building.team, plan.unit)
            && self.payload_efficiency(config, building.team, &game.rules) > 0.0
            && plan.item_req.borrow().iter().all(|stack| {
                let stack = stack.borrow();
                let items = building.items.as_ref().unwrap();
                (stack.item as usize) < items.length()
                    && items.has_amount(
                        stack.item,
                        ConsumeItems::required_amount(stack.amount, cost),
                    )
            })
            && game.tick >= f64::from(game.rules.unit_activation_delay(building.team))
    }
    pub fn accept_content(
        &self,
        config: &UnitAssembler,
        building: &Building,
        content: &PayloadContent,
        from_module: bool,
        rules: &Rules,
    ) -> bool {
        (self.payload.payload.is_none() || from_module)
            && self.plan(config).requirements.borrow().iter().any(|stack| {
                let stack = stack.borrow();
                &stack.item == content
                    && self.blocks.get(content)
                        < Mathf::round(stack.amount as f32 * rules.unit_cost(building.team))
                            - if from_module
                                && self
                                    .payload
                                    .payload
                                    .as_ref()
                                    .is_some_and(|payload| &payload_key(payload) == content)
                            {
                                1
                            } else {
                                0
                            }
            })
    }
    pub fn accept_item(
        &self,
        config: &UnitAssembler,
        building: &Building,
        item: ContentId,
        rules: &Rules,
    ) -> bool {
        building.items.as_ref().unwrap().get(item)
            < config.maximum_accepted(item, building.team, rules)
            && self
                .plan(config)
                .item_req
                .borrow()
                .iter()
                .any(|stack| stack.borrow().item == item)
    }
    pub fn ready(&self, building: &Building) -> bool {
        building.efficiency > 0.0 && !self.was_occupied
    }
    pub fn drone_spawned(&mut self, id: EntityId, network_client: bool) {
        self.drone_progress = 0.0;
        if network_client {
            self.when_synced_units.push(id);
        }
    }
    pub fn check_solid(
        &self,
        config: &UnitAssembler,
        building: &Building,
        world: &World,
        units: &UnitWorld,
        same: bool,
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        let output = units.unit_type(self.plan(config).unit);
        let spawn = config.spawn_position(world.resolve_block(&building.block), building);
        if !output.flying {
            let size = output.hit_size;
            let rect = Rect::new(spawn.x - size / 2.0, spawn.y - size / 2.0, size, size);
            if world
                .collisions
                .overlaps_tile(rect, Some(&mut |x, y| world.solid(x, y)))
            {
                return true;
            }
        }
        let size = output.hit_size * 1.4;
        let rect = Rect::new(spawn.x - size / 2.0, spawn.y - size / 2.0, size, size);
        units
            .units_in_rect_with(world, None, rect, detached)
            .iter()
            .any(|reference| {
                let unit = units.resolve_ref(world, reference, detached);
                (!same || unit.type_id != output.id)
                    && !unit.spawned_by_core
                    && ((units.unit_type(unit.type_id).allow_leg_step && output.allow_leg_step)
                        || (output.flying && unit.is_flying())
                        || (!output.flying && unit.is_grounded()))
                    && unit.hitbox.hitbox_tile(unit.x, unit.y).overlaps(rect)
            })
    }
    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        let mut output = Writes::new(output);
        output.write_f32(self.progress)?;
        output.write_u8(self.units.len() as u8)?;
        for unit in &self.units {
            output.write_i32(unit.id())?;
        }
        self.blocks.write(&mut output)?;
        let position = self
            .command_position
            .as_ref()
            .map_or(Vec2::new(f32::NAN, f32::NAN), |position| *position.borrow());
        output.write_f32(position.x)?;
        output.write_f32(position.y)
    }
    pub fn read_extra(
        &mut self,
        input: &mut dyn Read,
        revision: u8,
        map: &mut dyn FnMut(ContentType, ContentId) -> Option<PayloadContent>,
    ) -> io::Result<()> {
        let mut input = Reads::new(input);
        self.progress = input.read_f32()?;
        let count = input.read_i8()?;
        self.read_units.clear();
        for _ in 0..count {
            self.read_units.push(input.read_i32()?);
        }
        self.when_synced_units.clear();
        self.blocks.read(&mut input, map)?;
        if revision >= 1 {
            let x = input.read_f32()?;
            let y = input.read_f32()?;
            self.command_position = if x.is_nan() || y.is_nan() {
                None
            } else {
                Some(std::rc::Rc::new(std::cell::RefCell::new(Vec2::new(x, y))))
            };
        }
        Ok(())
    }
}
pub fn payload_key(payload: &Payload) -> PayloadContent {
    match payload {
        Payload::Unit(unit) => PayloadContent::Unit(unit.unit.type_id),
        Payload::Build(building) => PayloadContent::Block(building.build.block.clone()),
    }
}
