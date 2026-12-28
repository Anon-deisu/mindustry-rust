// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use super::unit_block::{UnitBlock, UnitBuild};
use crate::{
    ContentId, TeamId,
    ai::UnitCommand,
    arc::math::{Mathf, Vec2},
    core::World,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules, Team},
    world::{
        Block, Building, Tile,
        blocks::payloads::{Payload, UnitPayload},
        consumers::Consumer,
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct Reconstructor {
    pub unit: UnitBlock,
    pub construct_time: f32,
    pub upgrades: Vec<[ContentId; 2]>,
    pub capacities: Vec<i32>,
    pub create_sound: String,
    pub create_sound_volume: f32,
    pub show_all_commands: bool,
}
impl Reconstructor {
    pub fn new(block: &mut Block) -> Self {
        let unit = UnitBlock::new(block);
        block.region_rotated1 = 1;
        block.region_rotated2 = 2;
        block.commandable = true;
        block.ambient_sound = "loopUnitBuilding".into();
        block.configurable = true;
        Self {
            unit,
            construct_time: 120.0,
            upgrades: Vec::new(),
            capacities: Vec::new(),
            create_sound: "unitCreate".into(),
            create_sound_volume: 1.0,
            show_all_commands: true,
        }
    }
    pub fn init_capacities(&mut self, block: &mut Block, item_count: usize) {
        self.capacities = vec![0; item_count];
        block.item_capacity = 10;
        if let Some(consumer) =
            block.find_consumer(|consumer| matches!(consumer, Consumer::Items(_)))
        {
            let items = {
                let consumer = consumer.borrow();
                let Consumer::Items(consumer) = &*consumer else {
                    unreachable!()
                };
                consumer.items.clone()
            };
            for stack in items.borrow().iter() {
                let stack = stack.borrow();
                self.capacities[stack.item as usize] =
                    self.capacities[stack.item as usize].max(stack.amount * 2);
                block.item_capacity = block.item_capacity.max(stack.amount * 2);
            }
        }
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        self.capacities.resize(items, 0);
    }
    pub fn add_upgrade(&mut self, from: ContentId, to: ContentId) {
        self.upgrades.push([from, to]);
    }
    pub fn upgrade(&self, unit: ContentId) -> Option<ContentId> {
        self.upgrades
            .iter()
            .find(|upgrade| upgrade[0] == unit)
            .map(|upgrade| upgrade[1])
    }
    pub fn consumption_inputs(
        &self,
        rules: &Rules,
        team: TeamId,
    ) -> crate::world::consumers::ConsumptionInputs {
        crate::world::consumers::ConsumptionInputs {
            items: None,
            liquids: None,
            payloads: None,
            fixed_payloads: Vec::new(),
            payload_inventory: None,
            payload_filters: Vec::new(),
            item_multiplier: None,
            liquid_multiplier: None,
            payload_multiplier: None,
            multiplier: Some(rules.unit_cost(team)),
        }
    }
    pub fn maximum_accepted(&self, item: ContentId, team: TeamId, rules: &Rules) -> i32 {
        Mathf::round(self.capacities[item as usize] as f32 * rules.unit_cost(team))
    }
    pub fn accept_item(
        &self,
        base: &Block,
        building: &Building,
        item: ContentId,
        rules: &Rules,
    ) -> bool {
        base.consumes_item(item)
            && building.items.as_ref().unwrap().get(item)
                < self.maximum_accepted(item, building.team, rules)
    }
    pub fn has_upgrade(
        &self,
        unit: ContentId,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.upgrade(unit).is_some_and(|upgrade| {
            (unlocked_host(upgrade, units, game)
                || Team::get(team.into()).is_ai(&game.rules, game.is_campaign()))
                && !game.rules.is_unit_banned(unit)
        })
    }
    pub fn needs_upgrade_warning(
        upgrade: ContentId,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        !unlocked_host(upgrade, units, game)
            && !Team::get(team.into()).is_ai(&game.rules, game.is_campaign())
    }
    pub fn can_accept_target(
        upgrade: ContentId,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        (Team::get(team.into()).is_ai(&game.rules, game.is_campaign())
            || unlocked_host(upgrade, units, game))
            && !game.rules.is_unit_banned(upgrade)
    }
    pub fn can_accept_upgrade(
        &self,
        unit: ContentId,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.upgrade(unit)
            .is_some_and(|upgrade| Self::can_accept_target(upgrade, team, units, game))
    }
    pub fn accept_unit_payload(
        &self,
        unit: ContentId,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.has_upgrade(unit, team, units, game)
            && !game.rules.is_unit_banned(self.upgrade(unit).unwrap())
    }
}

#[derive(Default)]
pub struct ReconstructorBuild {
    pub unit: UnitBuild,
    pub command_position: Option<crate::world::command_building::CommandPositionRef>,
    pub command: Option<ContentId>,
    pub constructing: bool,
}
impl ReconstructorBuild {
    pub const VERSION: u8 = 3;
    pub fn fraction(&self, config: &Reconstructor) -> f32 {
        self.unit.progress / config.construct_time
    }
    pub fn output_unit(
        &self,
        config: &Reconstructor,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> Option<ContentId> {
        let Payload::Unit(payload) = self.unit.payload.payload.as_ref()? else {
            unreachable!("Reconstructor accepts UnitPayload only");
        };
        config.upgrade(payload.unit.type_id).filter(|&unit| {
            unlocked_host(unit, units, game)
                || Team::get(team.into()).is_ai(&game.rules, game.is_campaign())
        })
    }
    pub fn can_set_command(
        &self,
        config: &Reconstructor,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        let output = self.output_unit(config, team, units, game);
        if config.show_all_commands {
            output.is_none_or(|unit| units.unit_type(unit).allow_change_commands)
        } else {
            output.is_some_and(|unit| units.unit_type(unit).commands.len() > 1)
        }
    }
    pub fn on_command(
        &mut self,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        _commands: &[UnitCommand],
        target: &crate::world::command_building::CommandPositionRef,
    ) {
        self.command_position = Some(target.clone());
        crate::world::command_building::snap_to_building(
            world,
            units,
            building.team,
            self.command,
            target,
        );
    }
    pub fn is_constructing(
        &self,
        config: &Reconstructor,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.unit.payload.payload.as_ref().is_some_and(|payload| {
            let Payload::Unit(payload) = payload else {
                unreachable!("Reconstructor accepts UnitPayload only");
            };
            config.has_upgrade(payload.unit.type_id, team, units, game)
        })
    }
    pub fn should_consume(&self, building: &Building, rules: &Rules, tick: f64) -> bool {
        self.constructing
            && building.enabled
            && tick >= f64::from(rules.unit_activation_delay(building.team))
    }
    /// AcceptPayload changes the incoming UnitPayload overlay immediately.
    /// The event callback is the original Trigger.cannotUpgrade, not a replacement store.
    pub fn accept_payload(
        &self,
        config: &Reconstructor,
        building: &Building,
        source: &Building,
        payload: &mut UnitPayload,
        units: &UnitWorld,
        game: &GameState,
        mut cannot_upgrade: impl FnMut(),
    ) -> bool {
        let mut overlay = None;
        let mut warning = false;
        let accepted = self.check_payload_accept(
            config,
            building,
            source,
            payload,
            units,
            game,
            |region| overlay = Some(region),
            || warning = true,
        );
        if let Some(region) = overlay {
            payload.show_overlay(region);
        }
        if warning {
            cannot_upgrade();
        }
        accepted
    }
    pub(super) fn accepts_source(&self, building: &Building, source: &Building) -> bool {
        // BuildingComp.relativeTo(Building) compares centers, even for multiblocks.
        self.unit.payload.payload.is_none()
            && (building.enabled || source.reference == building.reference)
            && i32::from(Tile::relative_float(
                building.x, building.y, source.x, source.y,
            )) != building.rotation
    }
    pub fn check_payload_accept(
        &self,
        config: &Reconstructor,
        building: &Building,
        source: &Building,
        payload: &UnitPayload,
        units: &UnitWorld,
        game: &GameState,
        mut show_overlay: impl FnMut(&'static str),
        mut cannot_upgrade: impl FnMut(),
    ) -> bool {
        if !self.accepts_source(building, source) {
            return false;
        }
        let upgrade = config.upgrade(payload.unit.type_id);
        if let Some(upgrade) = upgrade {
            let ai = Team::get(building.team.into()).is_ai(&game.rules, game.is_campaign());
            if !unlocked_host(upgrade, units, game) && !ai {
                show_overlay("tree");
                cannot_upgrade();
                // Java continues through the banned overlay and final admission check
                // after the synchronous cannotUpgrade trigger.
            }
            if game.rules.is_unit_banned(upgrade) {
                show_overlay("cancel");
            }
            (ai || unlocked_host(upgrade, units, game)) && !game.rules.is_unit_banned(upgrade)
        } else {
            false
        }
    }
    pub fn write_extra(&self, output: &mut dyn Write) -> io::Result<()> {
        output.write_all(&self.unit.progress.to_be_bytes())?;
        let position = self
            .command_position
            .as_ref()
            .map_or(Vec2::new(f32::NAN, f32::NAN), |position| *position.borrow());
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
        if revision >= 1 {
            input.read_exact(&mut number)?;
            self.unit.progress = f32::from_be_bytes(number);
        }
        if revision >= 2 {
            input.read_exact(&mut number)?;
            let x = f32::from_be_bytes(number);
            input.read_exact(&mut number)?;
            let y = f32::from_be_bytes(number);
            self.command_position = if x.is_nan() || y.is_nan() {
                None
            } else {
                Some(std::rc::Rc::new(std::cell::RefCell::new(Vec2::new(x, y))))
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
fn unlocked_host(unit: ContentId, units: &UnitWorld, game: &GameState) -> bool {
    units.unit_type(unit).unlockable.unlocked_now_host_rules(
        game.is_campaign(),
        units.network_client,
        &game.rules.researched,
    )
}
