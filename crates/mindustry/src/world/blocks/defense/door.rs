// Source: core/src/mindustry/world/blocks/defense/Door.java
use super::wall::Wall;
use crate::{
    ContentId,
    graphics::draw::{DrawList, TextureRegion},
    world::{Building, BuildingRef},
};
use std::{
    cell::RefCell,
    collections::VecDeque,
    io::{Read, Write},
    rc::Rc,
};

#[derive(Clone, Debug)]
pub struct Door {
    pub wall: Wall,
    pub timer_toggle: i32,
    pub openfx: String,
    pub closefx: String,
    pub door_sound: String,
    pub chain_effect: bool,
}
impl Door {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut wall = Wall::new(id, name);
        let timer_toggle = wall.block.timers;
        wall.block.timers += 1;
        wall.block.solid = false;
        wall.block.solidifes = true;
        wall.block.consumes_tap = true;
        Self {
            wall,
            timer_toggle,
            openfx: "dooropen".into(),
            closefx: "doorclose".into(),
            door_sound: "door".into(),
            chain_effect: false,
        }
    }
    pub fn configure(&self, id: &BuildingRef, open: bool, context: &mut impl DoorContext) {
        if !context.generating() {
            context.door_sound(id, &self.door_sound);
            context.effect(id);
        }
        let chain = if context.door(id).chained.borrow().is_empty() {
            Rc::new(RefCell::new(vec![id.clone()]))
        } else {
            context.door(id).chained.clone()
        };
        let mut index = 0;
        while index < chain.borrow().len() {
            let other = chain.borrow()[index].clone();
            index += 1;
            if (!open && context.any_entities(&other)) || context.door(&other).open == open {
                continue;
            }
            if self.chain_effect {
                context.effect(&other);
            }
            context.door_mut(&other).open = open;
            context.recache(&other);
            if !context.generating() {
                context.update_pathfinder(&other);
            }
        }
    }
    pub fn control_enabled(
        &self,
        id: &BuildingRef,
        enabled: f64,
        context: &mut impl DoorContext,
    ) -> std::io::Result<()> {
        let open = !(enabled.abs() <= 0.000001_f32 as f64);
        if context.client() || context.door(id).open == open || (!open && context.any_entities(id))
        {
            return Ok(());
        }
        let origin = context.door(id).origin(id);
        if !context.timer(&origin, self.timer_toggle, 80.0) {
            return Ok(());
        }
        context.configure(id, open, true)
    }
    pub fn tapped(&self, id: &BuildingRef, context: &mut impl DoorContext) -> std::io::Result<()> {
        let open = context.door(id).open;
        if (open && context.any_entities(id))
            || !context.timer(&context.door(id).origin(id), self.timer_toggle, 60.0)
        {
            return Ok(());
        }
        context.configure(id, !open, false)
    }
}

pub trait DoorChainContext {
    fn door_mut(&mut self, id: &BuildingRef) -> &mut DoorBuild;
    /// Adjacent DoorBuild objects, in Building.proximity order, regardless of block ID/team.
    fn adjacent_doors(&self, id: &BuildingRef) -> Vec<BuildingRef>;
}
pub trait DoorContext: DoorChainContext {
    fn door(&self, id: &BuildingRef) -> &DoorBuild;
    fn any_entities(&self, id: &BuildingRef) -> bool;
    fn generating(&self) -> bool;
    fn client(&self) -> bool;
    fn timer(&mut self, id: &BuildingRef, timer: i32, interval: f32) -> bool;
    /// Select that door's own openfx/closefx and block size from its pre-toggle state.
    fn effect(&mut self, id: &BuildingRef);
    fn door_sound(&mut self, id: &BuildingRef, sound: &str);
    fn recache(&mut self, id: &BuildingRef);
    fn update_pathfinder(&mut self, id: &BuildingRef);
    /// Source configure/configureAny network route; `any` bypasses player ownership.
    fn configure(&mut self, id: &BuildingRef, open: bool, any: bool) -> std::io::Result<()>;
}

#[derive(Clone, Debug, Default)]
pub struct DoorBuild {
    pub open: bool,
    pub chained: Rc<RefCell<Vec<BuildingRef>>>,
}
impl DoorBuild {
    pub fn origin(&self, own: &BuildingRef) -> BuildingRef {
        self.chained.borrow().first().cloned().unwrap_or_else(|| own.clone())
    }
    pub fn check_solid(&self) -> bool {
        !self.open
    }
    pub fn sense_enabled(&self) -> f64 {
        if self.open { 1.0 } else { 0.0 }
    }
    pub fn config(&self) -> bool {
        self.open
    }
    pub fn hand_cursor(&self, interactable: bool) -> bool {
        interactable
    }
    pub fn update_chained(id: &BuildingRef, context: &mut impl DoorChainContext) {
        let chain = Rc::new(RefCell::new(Vec::new()));
        context.door_mut(id).chained = chain.clone();
        let mut queue = VecDeque::from([id.clone()]);
        while let Some(next) = queue.pop_back() {
            chain.borrow_mut().push(next.clone());
            for other in context.adjacent_doors(&next) {
                let door = context.door_mut(&other);
                if !Rc::ptr_eq(&door.chained, &chain) {
                    door.chained = chain.clone();
                    queue.push_front(other);
                }
            }
        }
    }
    pub fn on_proximity_removed(id: &BuildingRef, context: &mut impl DoorChainContext) {
        for other in context.adjacent_doors(id) {
            Self::update_chained(&other, context);
        }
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
