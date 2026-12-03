// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
use super::unit_block::{UnitBlock, UnitBuild};
use crate::{
    ContentId, TeamId,
    ai::UnitCommand,
    arc::math::{Mathf, Vec2},
    core::World,
    entities::unit_world::UnitWorld,
    game::Rules,
    type_::ItemStack,
    world::{
        Block, Building, BuildingCreateContext,
        consumers::{ConsumeItems, ConsumeMultiplier, Consumer},
    },
};
use std::{
    collections::BTreeMap,
    io::{self, Read, Write},
    sync::Arc,
};

#[derive(Clone, Debug)]
pub struct UnitPlan {
    pub unit: ContentId,
    pub requirements: Vec<ItemStack>,
    pub time: f32,
}
impl UnitPlan {
    pub fn new(unit: ContentId, time: f32, requirements: Vec<ItemStack>) -> Self {
        Self {
            unit,
            requirements,
            time,
        }
    }
}

#[derive(Clone, Debug)]
pub struct UnitFactory {
    pub unit: UnitBlock,
    pub capacities: Vec<i32>,
    pub plans: Vec<UnitPlan>,
    pub create_sound: String,
    pub create_sound_volume: f32,
}
impl UnitFactory {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut unit = UnitBlock::new(id, name);
        let block = &mut unit.payload.block;
        block.update = true;
        block.has_power = true;
        block.has_items = true;
        block.accepts_items = true;
        block.solid = true;
        block.configurable = true;
        block.clear_on_double_tap = true;
        block.outputs_payload = true;
        block.rotate = true;
        block.region_rotated1 = 1;
        block.commandable = true;
        block.ambient_sound = "loopUnitBuilding".into();
        block.ambient_sound_volume = 0.09;
        Self {
            unit,
            capacities: Vec::new(),
            plans: Vec::with_capacity(4),
            create_sound: "unitCreate".into(),
            create_sound_volume: 1.0,
        }
    }
    pub fn init_capacities(&mut self, item_count: usize) {
        self.capacities = vec![0; item_count];
        let block = &mut self.unit.payload.block;
        block.item_capacity = 10;
        for plan in &self.plans {
            for stack in &plan.requirements {
                self.capacities[stack.item as usize] =
                    self.capacities[stack.item as usize].max(stack.amount * 2);
                block.item_capacity = block.item_capacity.max(stack.amount * 2);
            }
        }
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        self.capacities.resize(items, 0);
    }
    pub fn outputs_items(&self) -> bool {
        false
    }
    pub fn plan_configs<'a>(&'a self, rules: &'a Rules) -> impl Iterator<Item = ContentId> + 'a {
        self.plans
            .iter()
            .filter(|plan| !rules.is_unit_banned(plan.unit))
            .map(|plan| plan.unit)
    }
    /// ConsumeItemDynamic reads the live plan on every efficiency/trigger call.
    /// UnitFactory.initCapacities overrides every consumer multiplier with unitCost(team).
    pub fn consumption_block(
        &self,
        state: &UnitFactoryBuild,
        rules: &Rules,
        team: TeamId,
    ) -> Block {
        let mut block = self.unit.payload.block.clone();
        let requirements = if state.current_plan == -1 {
            Vec::new()
        } else {
            self.plans[state.current_plan.min((self.plans.len() - 1) as i32) as usize]
                .requirements
                .clone()
        };
        block
            .consumers
            .push(Consumer::Items(ConsumeItems::new(requirements)));
        for consumer in &mut block.consumers {
            consumer.base_mut().multiplier = ConsumeMultiplier::Constant(rules.unit_cost(team));
        }
        block.has_consumers = true;
        block
    }
    pub fn maximum_accepted(&self, item: ContentId, team: TeamId, rules: &Rules) -> i32 {
        (self.capacities[item as usize] as f32 * rules.unit_cost(team) + 0.5).floor() as i32
    }
}

pub struct UnitFactoryBuild {
    pub unit: UnitBuild,
    pub command_position: Option<Vec2>,
    pub command: Option<ContentId>,
    pub current_plan: i32,
}
impl Default for UnitFactoryBuild {
    fn default() -> Self {
        Self {
            unit: UnitBuild::default(),
            command_position: None,
            command: None,
            current_plan: -1,
        }
    }
}
impl UnitFactoryBuild {
    pub const VERSION: u8 = 3;
    pub fn fraction(&self, factory: &UnitFactory) -> f32 {
        if self.current_plan == -1 {
            0.0
        } else {
            self.unit.progress / factory.plans[self.current_plan as usize].time
        }
    }
    pub fn unit_type(&self, factory: &UnitFactory) -> Option<ContentId> {
        (self.current_plan != -1).then(|| factory.plans[self.current_plan as usize].unit)
    }
    pub fn can_set_command(&self, factory: &UnitFactory, units: &UnitWorld) -> bool {
        self.unit_type(factory).is_some_and(|id| {
            let unit = units.unit_type(id);
            unit.commands.len() > 1 && unit.allow_change_commands
        })
    }
    /// Must be called synchronously at the original created() lifecycle point,
    /// before placement configuration or saved subclass data is applied.
    pub fn created(&mut self, factory: &UnitFactory, context: BuildingCreateContext<'_>) {
        if self.current_plan == -1 {
            self.current_plan = factory
                .plans
                .iter()
                .position(|plan| {
                    context.unit_types[&plan.unit]
                        .unlockable
                        .unlocked_now_rules(
                            context.state.is_campaign(),
                            context.network_client,
                            &context.state.rules.researched,
                        )
                })
                .map_or(-1, |index| index as i32);
        }
    }
    pub fn configure_plan(
        &mut self,
        factory: &UnitFactory,
        unit_types: &BTreeMap<ContentId, Arc<crate::type_::UnitType>>,
        plan: i32,
    ) {
        if !factory.unit.payload.block.configurable || self.current_plan == plan {
            return;
        }
        self.current_plan = if plan < 0 || plan >= factory.plans.len() as i32 {
            -1
        } else {
            plan
        };
        self.unit.progress = 0.0;
        if let Some(command) = self.command {
            if self
                .unit_type(factory)
                .is_none_or(|unit| !unit_types[&unit].commands.contains(&command))
            {
                self.command = None;
            }
        }
    }
    pub fn configure_unit(
        &mut self,
        factory: &UnitFactory,
        unit_types: &BTreeMap<ContentId, Arc<crate::type_::UnitType>>,
        unit: ContentId,
    ) {
        if !factory.unit.payload.block.configurable {
            return;
        }
        let next = factory
            .plans
            .iter()
            .position(|plan| plan.unit == unit)
            .map_or(-1, |index| index as i32);
        if self.current_plan == next {
            return;
        }
        self.current_plan = next;
        self.unit.progress = 0.0;
        if self
            .command
            .is_some_and(|command| !unit_types[&unit].commands.contains(&command))
        {
            self.command = None;
        }
    }
    pub fn configure_command(&mut self, command: Option<ContentId>) {
        self.command = command;
    }
    pub fn on_command(
        &mut self,
        world: &World,
        building: &Building,
        commands: &[UnitCommand],
        target: Vec2,
    ) {
        self.command_position = Some(target);
        if self
            .command
            .is_some_and(|command| commands[command as usize].snap_to_building)
        {
            if let Some(other) = world.build_world(target.x, target.y) {
                if other.team == building.team {
                    self.command_position = Some(Vec2::new(other.x, other.y));
                }
            }
        }
    }
    pub fn should_consume(&self, building: &Building, rules: &Rules, tick: f64) -> bool {
        self.current_plan != -1
            && building.enabled
            && self.unit.payload.payload.is_none()
            && tick >= f64::from(rules.unit_activation_delay(building.team))
    }
    pub fn accept_item(
        &self,
        factory: &UnitFactory,
        building: &Building,
        item: ContentId,
        rules: &Rules,
    ) -> bool {
        self.current_plan != -1
            && building.items.as_ref().unwrap().get(item)
                < factory.maximum_accepted(item, building.team, rules)
            && factory.plans[self.current_plan as usize]
                .requirements
                .iter()
                .any(|stack| stack.item == item)
    }
    /// First half of updateTile, before the shared moveOutPayload operation.
    pub fn advance(
        &mut self,
        factory: &UnitFactory,
        building: &Building,
        rules: &Rules,
        delta: f32,
    ) {
        if !factory.unit.payload.block.configurable {
            self.current_plan = 0;
        }
        if self.current_plan < 0 || self.current_plan >= factory.plans.len() as i32 {
            self.current_plan = -1;
        }
        if building.efficiency > 0.0 && self.current_plan != -1 {
            self.unit.time += building.edelta(delta)
                * self.unit.speed_scale
                * rules.unit_build_speed(building.team);
            self.unit.progress += building.edelta(delta) * rules.unit_build_speed(building.team);
            self.unit.speed_scale = Mathf::lerp_delta(self.unit.speed_scale, 1.0, 0.05, delta);
        } else {
            self.unit.speed_scale = Mathf::lerp_delta(self.unit.speed_scale, 0.0, 0.05, delta);
        }
    }
    /// Subclass fields only: PayloadRuntime writes PayloadBlock state first.
    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.unit.progress.to_be_bytes())?;
        output.write_all(&(self.current_plan as i16).to_be_bytes())?;
        let position = self
            .command_position
            .unwrap_or(Vec2::new(f32::NAN, f32::NAN));
        output.write_all(&position.x.to_be_bytes())?;
        output.write_all(&position.y.to_be_bytes())?;
        output.write_all(&[self.command.map_or(255, |command| command as u8)])
    }
    pub fn read_extra(
        &mut self,
        input: &mut dyn Read,
        revision: u8,
        map_command: &mut dyn FnMut(ContentId) -> Option<ContentId>,
    ) -> io::Result<()> {
        let mut number = [0; 4];
        input.read_exact(&mut number)?;
        self.unit.progress = f32::from_be_bytes(number);
        let mut plan = [0; 2];
        input.read_exact(&mut plan)?;
        self.current_plan = i16::from_be_bytes(plan) as i32;
        if revision >= 2 {
            input.read_exact(&mut number)?;
            let x = f32::from_be_bytes(number);
            input.read_exact(&mut number)?;
            let y = f32::from_be_bytes(number);
            self.command_position = if x.is_nan() || y.is_nan() {
                None
            } else {
                Some(Vec2::new(x, y))
            };
        }
        if revision >= 3 {
            let mut command = [0];
            input.read_exact(&mut command)?;
            self.command = if command[0] == 255 {
                None
            } else {
                map_command(command[0] as ContentId)
            };
        }
        Ok(())
    }
}
