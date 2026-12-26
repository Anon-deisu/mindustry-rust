// Source: core/src/mindustry/world/blocks/defense/AutoDoor.java
use super::{runtime::DefenseBlock, wall::Wall};
use crate::{
    TeamId,
    arc::math::Rand,
    graphics::draw::{DrawList, TextureRegion},
    world::{Block, Building, Definition},
};
use std::io::{Read, Write};

#[derive(Debug)]
pub struct AutoDoor {
    pub wall: Wall,
    pub timer_toggle: i32,
    pub check_interval: f32,
    pub openfx: String,
    pub closefx: String,
    pub door_sound: String,
    pub trigger_margin: f32,
}
impl AutoDoor {
    pub fn new(block: &mut Block) -> Self {
        let wall = Wall::new(block);
        let timer_toggle = block.timers;
        block.timers += 1;
        block.solid = false;
        block.solidifes = true;
        block.update = true;
        block.team_passable = true;
        block.no_update_disabled = true;
        block.draw_disabled = true;
        Self {
            wall,
            timer_toggle,
            check_interval: 20.0,
            openfx: "dooropen".into(),
            closefx: "doorclose".into(),
            door_sound: "door".into(),
            trigger_margin: 12.0,
        }
    }
}
pub trait AutoDoorContext {
    fn client(&self) -> bool;
    fn time(&self) -> f32;
    fn block_size(&self, building: &Building) -> i32;
    /// Team tree rectangle query with grounded && !type.allowLegStep predicate.
    fn ground_units_in_rect(&self, team: TeamId, x: f32, y: f32, width: f32, height: f32) -> bool;
    fn toggle(
        &mut self,
        building: &Building,
        definition: &Definition<DefenseBlock>,
        state: &mut AutoDoorBuild,
        open: bool,
    ) -> std::io::Result<()>;
    fn update_pathfinder(&mut self, building: &Building, solid: bool);
    fn effect(&mut self, building: &Building, name: &str, size: i32);
    fn sound(&mut self, building: &Building, name: &str);
    fn recache(&mut self, building: &Building);
}
#[derive(Clone, Debug, Default)]
pub struct AutoDoorBuild {
    pub open: bool,
}
impl AutoDoorBuild {
    pub fn new(building: &mut Building, block: &AutoDoor, time: f32, random: &mut Rand) -> Self {
        building.timers[block.timer_toggle as usize] =
            time - random.random_max(block.check_interval);
        Self::default()
    }
    pub fn update_tile(
        &mut self,
        building: &mut Building,
        definition: &Definition<DefenseBlock>,
        context: &mut impl AutoDoorContext,
    ) -> std::io::Result<()> {
        let (timer_toggle, check_interval) = {
            let config = definition.borrow();
            let DefenseBlock::AutoDoor(config) = &*config else {
                unreachable!()
            };
            (config.timer_toggle, config.check_interval)
        };
        if building.timer(timer_toggle as usize, check_interval, context.time())
            && !context.client()
        {
            let trigger_margin = {
                let config = definition.borrow();
                let DefenseBlock::AutoDoor(config) = &*config else {
                    unreachable!()
                };
                config.trigger_margin
            };
            let side = context.block_size(building) as f32 * 8.0 + trigger_margin * 2.0;
            let should_open = context.ground_units_in_rect(
                building.team,
                building.x - side / 2.0,
                building.y - side / 2.0,
                side,
                side,
            );
            if self.open != should_open {
                context.toggle(building, definition, self, should_open)?;
            }
        }
        Ok(())
    }
    pub fn set_open(
        &mut self,
        building: &Building,
        definition: &Definition<DefenseBlock>,
        open: bool,
        context: &mut impl AutoDoorContext,
    ) {
        self.open = open;
        context.update_pathfinder(building, self.check_solid());
        if building.was_visible {
            let effect = {
                let config = definition.borrow();
                let DefenseBlock::AutoDoor(config) = &*config else {
                    unreachable!()
                };
                if open {
                    config.openfx.clone()
                } else {
                    config.closefx.clone()
                }
            };
            let size = context.block_size(building);
            context.effect(building, &effect, size);
            let sound = {
                let config = definition.borrow();
                let DefenseBlock::AutoDoor(config) = &*config else {
                    unreachable!()
                };
                config.door_sound.clone()
            };
            context.sound(building, &sound);
        }
        context.recache(building);
    }
    pub fn check_solid(&self) -> bool {
        !self.open
    }
    pub fn sense_enabled(&self) -> f64 {
        if self.open { 1.0 } else { 0.0 }
    }
    pub fn draw(
        &self,
        building: &Building,
        region: &TextureRegion,
        open_region: &TextureRegion,
        draw: &mut DrawList,
    ) {
        let region = if self.open { open_region } else { region };
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            0.0,
        );
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&[self.open as u8])
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        let mut byte = [0];
        read.read_exact(&mut byte)?;
        self.open = byte[0] != 0;
        Ok(())
    }
}
