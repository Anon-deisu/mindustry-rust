// Source: core/src/mindustry/entities/units/BuildPlan.java
use crate::{
    TeamId,
    arc::math::geom::{Point2, Rect},
    core::World,
    ctype::ContentRef,
    game::{Rules, team::DERELICT},
    io::type_io::Object,
    world::{
        Block, Building, TILE_SIZE, Tile,
        build::{Build, BuildContext},
        building_ref::world_owned_building,
    },
};
use std::cell::{Ref, RefCell, RefMut};
use std::collections::VecDeque;
use std::rc::Rc;

/// Nullable Java `Queue<BuildPlan>`; queue entries independently use nullable refs.
#[derive(Clone, Debug)]
pub struct BuildPlanQueue(Option<VecDeque<BuildPlanRef>>);

impl BuildPlanQueue {
    pub fn new() -> Self {
        Self(Some(VecDeque::new()))
    }
    pub fn null() -> Self {
        Self(None)
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn as_option(&self) -> Option<&VecDeque<BuildPlanRef>> {
        self.0.as_ref()
    }
    pub fn len(&self) -> usize {
        self.0.as_ref().map_or(0, VecDeque::len)
    }
    pub fn is_empty(&self) -> bool {
        self.0.as_ref().is_none_or(VecDeque::is_empty)
    }
    pub fn front(&self) -> Option<&BuildPlanRef> {
        self.0.as_ref().and_then(VecDeque::front)
    }
    pub fn iter(&self) -> Box<dyn Iterator<Item = &BuildPlanRef> + '_> {
        match &self.0 {
            Some(queue) => Box::new(queue.iter()),
            None => Box::new(std::iter::empty()),
        }
    }
    pub fn iter_mut(&mut self) -> Box<dyn Iterator<Item = &mut BuildPlanRef> + '_> {
        match &mut self.0 {
            Some(queue) => Box::new(queue.iter_mut()),
            None => Box::new(std::iter::empty()),
        }
    }
    pub fn clear(&mut self) {
        if let Some(queue) = &mut self.0 {
            queue.clear();
        }
    }
    pub fn push_back(&mut self, plan: BuildPlanRef) {
        self.0.get_or_insert_with(VecDeque::new).push_back(plan);
    }
    pub fn push_front(&mut self, plan: BuildPlanRef) {
        self.0.get_or_insert_with(VecDeque::new).push_front(plan);
    }
    pub fn pop_front(&mut self) -> Option<BuildPlanRef> {
        self.0.as_mut().and_then(VecDeque::pop_front)
    }
    pub fn remove(&mut self, index: usize) -> Option<BuildPlanRef> {
        self.0.as_mut().and_then(|queue| queue.remove(index))
    }
    /// Arc Queue.remove(plan, true) removes only the first occurrence.
    pub fn remove_ref(&mut self, plan: &BuildPlanRef) -> Option<BuildPlanRef> {
        let index = self.iter().position(|entry| entry.ptr_eq(plan))?;
        self.remove(index)
    }
    pub fn rotate_left(&mut self, mid: usize) {
        if let Some(queue) = &mut self.0 {
            queue.rotate_left(mid);
        }
    }
    pub fn retain(&mut self, mut keep: impl FnMut(&BuildPlanRef) -> bool) {
        if let Some(queue) = &mut self.0 {
            queue.retain(|plan| keep(plan));
        }
    }
    pub fn extend<I: IntoIterator<Item = BuildPlanRef>>(&mut self, plans: I) {
        self.0.get_or_insert_with(VecDeque::new).extend(plans);
    }
    /// BuilderComp.afterRead replaces a null plans queue with a new empty queue.
    pub fn after_read(&mut self) {
        if self.0.is_none() {
            self.0 = Some(VecDeque::new());
        }
    }
}

impl Default for BuildPlanQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl From<VecDeque<BuildPlanRef>> for BuildPlanQueue {
    fn from(queue: VecDeque<BuildPlanRef>) -> Self {
        Self(Some(queue))
    }
}

impl<'a> IntoIterator for &'a BuildPlanQueue {
    type Item = &'a BuildPlanRef;
    type IntoIter = Box<dyn Iterator<Item = &'a BuildPlanRef> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a> IntoIterator for &'a mut BuildPlanQueue {
    type Item = &'a mut BuildPlanRef;
    type IntoIter = Box<dyn Iterator<Item = &'a mut BuildPlanRef> + 'a>;
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl IntoIterator for BuildPlanQueue {
    type Item = BuildPlanRef;
    type IntoIter = Box<dyn Iterator<Item = BuildPlanRef>>;
    fn into_iter(self) -> Self::IntoIter {
        match self.0 {
            Some(queue) => Box::new(queue.into_iter()),
            None => Box::new(std::iter::empty()),
        }
    }
}

/// Java BuildPlan reference identity, including null queue entries. Clone shares
/// one plan; copy dereferences it and applies the upstream copy() field-reset rules.
#[derive(Clone, Debug)]
pub struct BuildPlanRef(Option<Rc<RefCell<BuildPlan>>>);
impl From<BuildPlan> for BuildPlanRef {
    fn from(plan: BuildPlan) -> Self {
        Self(Some(Rc::new(RefCell::new(plan))))
    }
}
impl BuildPlanRef {
    pub fn new(plan: BuildPlan) -> Self {
        plan.into()
    }
    pub fn null() -> Self {
        Self(None)
    }
    pub fn is_null(&self) -> bool {
        self.0.is_none()
    }
    pub fn borrow(&self) -> Ref<'_, BuildPlan> {
        self.0.as_ref().unwrap().borrow()
    }
    pub fn borrow_mut(&self) -> RefMut<'_, BuildPlan> {
        self.0.as_ref().unwrap().borrow_mut()
    }
    pub fn ptr_eq(&self, other: &Self) -> bool {
        match (&self.0, &other.0) {
            (Some(left), Some(right)) => Rc::ptr_eq(left, right),
            (None, None) => true,
            _ => false,
        }
    }
    pub fn allocation_id(&self) -> usize {
        Rc::as_ptr(self.0.as_ref().unwrap()) as usize
    }
    pub fn reference_count(&self) -> usize {
        Rc::strong_count(self.0.as_ref().unwrap())
    }
    pub fn copy(&self) -> Self {
        self.borrow().copy().into()
    }
}

/// A single construction/deconstruction order shared by input and a unit's builder queue.
#[derive(Clone, Debug)]
pub struct BuildPlan {
    pub x: i32,
    pub y: i32,
    pub rotation: i32,
    pub block: Option<ContentRef>,
    pub breaking: bool,
    pub config: Option<Rc<Object>>,
    pub progress: f32,
    pub initialized: bool,
    pub stuck: bool,
    pub cached_valid: bool,
    pub world_context: bool,
    pub anim_scale: f32,
}
impl Default for BuildPlan {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            rotation: 0,
            block: None,
            breaking: false,
            config: None,
            progress: 0.0,
            initialized: false,
            stuck: false,
            cached_valid: false,
            world_context: true,
            anim_scale: 0.0,
        }
    }
}
impl BuildPlan {
    pub fn new(x: i32, y: i32, rotation: i32, block: &Block) -> Self {
        let mut plan = Self::default();
        plan.set(x, y, rotation, block);
        plan
    }
    pub fn configured(
        x: i32,
        y: i32,
        rotation: i32,
        block: &Block,
        config: Option<Rc<Object>>,
    ) -> Self {
        Self {
            config,
            ..Self::new(x, y, rotation, block)
        }
    }
    pub fn breaking(x: i32, y: i32, world: &World) -> Self {
        Self {
            x,
            y,
            rotation: -1,
            block: Some(world.raw_tile(x, y).block.clone()),
            breaking: true,
            ..Self::default()
        }
    }
    pub fn set(&mut self, x: i32, y: i32, rotation: i32, block: &Block) -> &mut Self {
        self.x = x;
        self.y = y;
        self.rotation = if !block.rotate && block.lock_rotation {
            0
        } else {
            rotation
        };
        self.block = Some(block.reference());
        self.breaking = false;
        self
    }
    pub fn same_pos(&self, other: &Self) -> bool {
        self.x == other.x && self.y == other.y
    }
    /// Upstream `copy()` deliberately resets stuck/cached-valid/world-context.
    pub fn copy(&self) -> Self {
        Self {
            x: self.x,
            y: self.y,
            rotation: self.rotation,
            block: self.block.clone(),
            breaking: self.breaking,
            config: self.config.clone(),
            progress: self.progress,
            initialized: self.initialized,
            anim_scale: self.anim_scale,
            ..Self::default()
        }
    }
    pub fn placeable(&self, context: &BuildContext<'_>, team: TeamId) -> bool {
        self.block.as_ref().is_some_and(|block| {
            Build::valid_place(context, block, team, self.x, self.y, self.rotation, true, true)
        })
    }
    fn matching_building<'a>(&self, world: &'a World) -> Option<&'a Building> {
        let tile = self.tile(world)?;
        if self.block.as_ref() != Some(&tile.block) {
            return None;
        }
        Some(world_owned_building(world, tile.build.as_ref()?))
    }
    pub fn is_rotation(&self, team: TeamId, world: &World) -> bool {
        !self.breaking
            && self.matching_building(world).is_some_and(|build| {
                build.team == team && build.rotation != self.rotation
            })
    }
    pub fn is_derelict_repair(&self, world: &World, rules: &Rules) -> bool {
        !self.breaking
            && rules.derelict_repair
            && self.matching_building(world).is_some_and(|build| build.team == DERELICT)
    }
    pub fn tile<'a>(&self, world: &'a World) -> Option<&'a Tile> {
        world.tile(self.x, self.y)
    }
    pub fn build<'a>(&self, world: &'a World) -> Option<&'a Building> {
        Some(world_owned_building(world, self.tile(world)?.build.as_ref()?))
    }
    pub fn draw_x(&self, world: &World) -> f32 {
        self.x.wrapping_mul(TILE_SIZE as i32) as f32
            + self
                .block
                .as_ref()
                .map_or(0.0, |block| world.resolve_block(block).offset)
    }
    pub fn draw_y(&self, world: &World) -> f32 {
        self.y.wrapping_mul(TILE_SIZE as i32) as f32
            + self
                .block
                .as_ref()
                .map_or(0.0, |block| world.resolve_block(block).offset)
    }
    pub fn is_done(&self, world: &World) -> bool {
        let Some(tile) = self.tile(world) else {
            return true;
        };
        if self.breaking {
            tile.block == world.block_ref(crate::content::Blocks::AIR) || tile.block == tile.floor
        } else {
            self.block.as_ref() == Some(&tile.block)
                && self
                    .build(world)
                    .is_none_or(|b| b.rotation == self.rotation)
        }
    }
    pub fn bounds(&self, world: &World) -> Rect {
        if self.breaking {
            return Rect::new(-100.0, -100.0, 0.0, 0.0);
        }
        let block = world.resolve_block(self.block.as_ref().expect("Placement plans have a block"));
        let size = block.size.wrapping_mul(TILE_SIZE as i32) as f32;
        Rect::new(
            self.draw_x(world) - size / 2.0,
            self.draw_y(world) - size / 2.0,
            size,
            size,
        )
    }
    pub fn hitbox(&self, world: &World) -> Rect {
        let size = self.block.as_ref().map_or(TILE_SIZE, |block| {
            world.resolve_block(block).size.wrapping_mul(TILE_SIZE as i32) as f32
        });
        Rect::new(
            self.draw_x(world) - size / 2.0,
            self.draw_y(world) - size / 2.0,
            size,
            size,
        )
    }
    /// The original static pointConfig overload: non-positional values keep
    /// their object identity; point values and transformed processor data do not.
    pub fn point_config_shared(
        world: &World,
        block: &ContentRef,
        config: &Rc<Object>,
        mut transform: impl FnMut(&mut Point2),
    ) -> std::io::Result<Rc<Object>> {
        Ok(match config.as_ref() {
            Object::Point2(point) => {
                let mut point = *point;
                transform(&mut point);
                Rc::new(Object::Point2(point))
            }
            Object::Point2Array(points) => {
                let mut points = points.clone();
                for point in &mut points {
                    transform(point);
                }
                Rc::new(Object::Point2Array(points))
            }
            _ if world
                .processors
                .definitions
                .get(&block.object_id())
                .is_some_and(|definition| {
                    matches!(
                        &*definition.borrow(),
                        crate::world::blocks::logic::runtime::LogicDefinition::Processor(_)
                    )
                }) =>
            {
                crate::world::blocks::logic::LogicBlock::point_config_shared(config, &mut transform)
                    .map_err(std::io::Error::other)?
            }
            _ => config.clone(),
        })
    }

    /// Special block configs (for example processor link byte arrays) are
    /// transformed by the concrete block's handler, not treated as points.
    pub fn point_config(
        &mut self,
        transform: impl FnMut(&mut Point2),
        mut block_transform: impl FnMut(&ContentRef, &Object, &mut dyn FnMut(&mut Point2)) -> Object,
    ) {
        let result = self.try_point_config(transform, |block, value, transform| {
            Ok::<Object, std::convert::Infallible>(block_transform(block, value, transform))
        });
        match result {
            Ok(()) => {}
            Err(error) => match error {},
        }
    }

    pub fn try_point_config<E>(
        &mut self,
        mut transform: impl FnMut(&mut Point2),
        mut block_transform: impl FnMut(
            &ContentRef,
            &Object,
            &mut dyn FnMut(&mut Point2),
        ) -> Result<Object, E>,
    ) -> Result<(), E> {
        let Some(config) = &self.config else {
            return Ok(());
        };
        let transformed = match config.as_ref() {
            Object::Point2(point) => {
                let mut point = *point;
                transform(&mut point);
                Object::Point2(point)
            }
            Object::Point2Array(points) => {
                let mut points = points.clone();
                for point in &mut points {
                    transform(point);
                }
                Object::Point2Array(points)
            }
            value => match &self.block {
                Some(block) => block_transform(block, value, &mut transform)?,
                None => return Ok(()),
            },
        };
        self.config = Some(Rc::new(transformed));
        Ok(())
    }
}
