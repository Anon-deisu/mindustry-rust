// Source: core/src/mindustry/world/blocks/units/Reconstructor.java
use super::unit_block::{UnitBlock, UnitBuild};
use crate::{
    ContentId, TeamId,
    ai::UnitCommand,
    arc::math::{Mathf, Vec2},
    core::World,
    ctype::ContentRef,
    entities::unit_world::UnitWorld,
    game::{GameState, Rules, Team},
    world::{
        Block, Building,
        blocks::payloads::{Payload, UnitPayload},
        consumers::{ConsumeMultiplier, Consumer},
    },
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct Reconstructor {
    pub unit: UnitBlock,
    pub construct_time: f32,
    pub upgrades: Vec<[ContentRef; 2]>,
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
    pub fn init_capacities(&mut self, block: &mut Block, item_store: &crate::type_::ItemStore) {
        self.capacities = vec![0; item_store.len()];
        block.item_capacity = 10;
        if let Some(consumer) = block.find_consumer(|consumer| matches!(consumer, Consumer::Items(_))) {
            let items = {
                let consumer = consumer.borrow();
                let Consumer::Items(consumer) = &*consumer else { unreachable!() };
                consumer.items.clone()
            };
            for stack in items.iter() {
                let stack = stack.borrow();
                self.capacities[item_store.resolve(stack.item.as_ref().unwrap()).id() as usize] =
                    self.capacities[item_store.resolve(stack.item.as_ref().unwrap()).id() as usize].max(stack.amount * 2);
                block.item_capacity = block.item_capacity.max(stack.amount * 2);
            }
        }
    }
    pub fn check_content_array_capacity(&mut self, items: usize) {
        self.capacities.resize(items, 0);
    }
    pub fn add_upgrade(&mut self, from: ContentRef, to: ContentRef) {
        self.upgrades.push([from, to]);
    }
    pub fn upgrade(&self, unit: &ContentRef) -> Option<ContentRef> {
        self.upgrades
            .iter()
            .find(|upgrade| &upgrade[0] == unit)
            .map(|upgrade| upgrade[1].clone())
    }

    pub fn maximum_accepted(&self, item: &ContentRef, team: TeamId, rules: &Rules, item_store: &crate::type_::ItemStore) -> i32 {
        Mathf::round(
            self.capacities[item_store.resolve(item).id() as usize] as f32 * rules.unit_cost(team),
        )
    }
    pub fn accept_item(&self, base: &Block, building: &Building, item: &ContentRef, rules: &Rules, item_store: &crate::type_::ItemStore) -> bool {
        base.consumes_item(item)
            && building.items.as_ref().unwrap().get(item)
                < self.maximum_accepted(item, building.team, rules, item_store)
    }
    pub fn has_upgrade(
        &self,
        unit: &ContentRef,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.upgrade(unit).is_some_and(|upgrade| {
            (unlocked_host(&upgrade, units, game)
                || Team::get(team.into()).is_ai(&game.rules.borrow(), game.is_campaign()))
                && !game.rules.borrow().is_unit_banned(unit)
        })
    }
    pub fn needs_upgrade_warning(
        upgrade: &ContentRef,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        !unlocked_host(&upgrade, units, game)
            && !Team::get(team.into()).is_ai(&game.rules.borrow(), game.is_campaign())
    }
    pub fn can_accept_target(
        upgrade: &ContentRef,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        (Team::get(team.into()).is_ai(&game.rules.borrow(), game.is_campaign())
            || unlocked_host(&upgrade, units, game))
            && !game.rules.borrow().is_unit_banned(&upgrade)
    }
    pub fn can_accept_upgrade(
        &self,
        unit: &ContentRef,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.upgrade(unit)
            .is_some_and(|upgrade| Self::can_accept_target(&upgrade, team, units, game))
    }
    pub fn accept_unit_payload(
        &self,
        unit: &ContentRef,
        team: TeamId,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.has_upgrade(unit, team, units, game)
            && !game.rules.borrow().is_unit_banned(&self.upgrade(unit).unwrap())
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
        world: &World,
        units: &UnitWorld,
        game: &GameState,
    ) -> Option<ContentRef> {
        let reference = {
            let payload = self.unit.payload.payload.as_ref()?.borrow();
            let Payload::Unit(payload) = &*payload else {
                unreachable!("Reconstructor accepts UnitPayload only");
            };
            payload.unit.clone()
        };
        config.upgrade(units.resolve_ref(world, &reference, None).type_ref()).filter(|unit| {
            unlocked_host(unit, units, game)
                || Team::get(team.into()).is_ai(&game.rules.borrow(), game.is_campaign())
        })
    }
    pub fn can_set_command(
        &self,
        config: &Reconstructor,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        let output = self.output_unit(config, team, world, units, game);
        if config.show_all_commands {
            output.is_none_or(|unit| units.resolve_unit_type(&unit).allow_change_commands)
        } else {
            output.is_some_and(|unit| units.resolve_unit_type(&unit).commands.len() > 1)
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
        crate::world::command_building::snap_to_building(world, units, building.team, self.command, target);
    }
    pub fn is_constructing(
        &self,
        config: &Reconstructor,
        team: TeamId,
        world: &World,
        units: &UnitWorld,
        game: &GameState,
    ) -> bool {
        self.unit.payload.payload.as_ref().is_some_and(|payload| {
            let reference = {
                let payload = payload.borrow();
                let Payload::Unit(payload) = &*payload else {
                    unreachable!("Reconstructor accepts UnitPayload only");
                };
                payload.unit.clone()
            };
            config.has_upgrade(units.resolve_ref(world, &reference, None).type_ref(), team, units, game)
        })
    }
    pub fn should_consume(&self, building: &Building, rules: &Rules, tick: f64) -> bool {
        self.constructing
            && building.enabled
            && tick >= f64::from(rules.unit_activation_delay(building.team))
    }
    pub(super) fn can_receive_from(&self, building: &Building, source: &Building) -> bool {
        // Building.relativeTo(Building) compares centers, including multiblock offsets.
        self.unit.payload.payload.is_none()
            && (building.enabled || source.reference == building.reference)
            && crate::world::Tile::relative_float(building.x, building.y, source.x, source.y) as i32
                != building.rotation
    }
    /// AcceptPayload changes the incoming UnitPayload overlay immediately.
    /// The event callback is the original Trigger.cannotUpgrade, not a replacement store.
    pub fn accept_payload(
        &self,
        config: &Reconstructor,
        building: &Building,
        source: &Building,
        payload: &UnitPayload,
        world: &World,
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
            &payload.unit,
            world,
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
    pub fn check_payload_accept(
        &self,
        config: &Reconstructor,
        building: &Building,
        source: &Building,
        payload: &crate::entities::UnitRef,
        world: &World,
        units: &UnitWorld,
        game: &GameState,
        mut show_overlay: impl FnMut(&'static str),
        mut cannot_upgrade: impl FnMut(),
    ) -> bool {
        if !self.can_receive_from(building, source) {
            return false;
        }
        let upgrade = config.upgrade(units.resolve_ref(world, payload, None).type_ref());
        if let Some(upgrade) = upgrade {
            let ai = Team::get(building.team.into()).is_ai(&game.rules.borrow(), game.is_campaign());
            if !unlocked_host(&upgrade, units, game) && !ai {
                show_overlay("tree");
                cannot_upgrade();
                // World resumes the ban check and admission after the synchronous trigger.
                return false;
            }
            if game.rules.borrow().is_unit_banned(&upgrade) {
                show_overlay("cancel");
            }
            (ai || unlocked_host(&upgrade, units, game)) && !game.rules.borrow().is_unit_banned(&upgrade)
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
fn unlocked_host(unit: &ContentRef, units: &UnitWorld, game: &GameState) -> bool {
    units.resolve_unit_type(&unit).unlockable.unlocked_now_host_rules(
        game.is_campaign(),
        units.network_client,
        &game.rules.borrow().researched,
    )
}
