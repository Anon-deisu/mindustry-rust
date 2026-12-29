// Source: core/src/mindustry/async/PhysicsProcess.java
use super::physics_quadtree::PhysicsQuadTree;
use crate::{
    arc::math::{Mathf, Rand, Rect, Vec2},
    core::{PerfCounter, PerfCounters},
    entities::unit_ref::UnitRef,
};
use std::any::Any;
use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Instant;

pub const LAYERS: usize = 4;
pub const LAYER_GROUND: i32 = 0;
pub const LAYER_LEGS: i32 = 1;
pub const LAYER_FLYING: i32 = 2;
pub const LAYER_UNDERWATER: i32 = 3;

#[derive(Debug, Clone, Copy)]
pub struct PhysicsBody {
    pub object_id: u64,
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub mass: f32,
    pub collided: bool,
    pub local: bool,
}

impl PhysicsBody {
    pub fn hitbox(&self) -> Rect {
        Rect::new(
            self.x - self.radius,
            self.y - self.radius,
            self.radius * 2.0,
            self.radius * 2.0,
        )
    }
}

pub struct PhysicsWorld {
    pub bodies: Vec<PhysicsBody>,
    tree: PhysicsQuadTree,
    candidates: Vec<usize>,
    random: Rand,
    pub elapsed_nanos: u64,
}

impl PhysicsWorld {
    pub fn new(bounds: Rect, seed: i64) -> Self {
        Self {
            bodies: Vec::new(),
            tree: PhysicsQuadTree::new(bounds),
            candidates: Vec::new(),
            random: Rand::new(seed),
            elapsed_nanos: 0,
        }
    }
    pub fn add(&mut self, body: PhysicsBody) {
        self.bodies.push(body);
    }
    pub fn remove(&mut self, object_id: u64) {
        if let Some(index) = self
            .bodies
            .iter()
            .position(|body| body.object_id == object_id)
        {
            self.bodies.swap_remove(index);
        }
    }
    pub fn body(&self, object_id: u64) -> &PhysicsBody {
        self.bodies
            .iter()
            .find(|body| body.object_id == object_id)
            .unwrap()
    }
    pub fn body_mut(&mut self, object_id: u64) -> &mut PhysicsBody {
        self.bodies
            .iter_mut()
            .find(|body| body.object_id == object_id)
            .unwrap()
    }

    pub fn update(&mut self) {
        let begin = Instant::now();
        // Both mobileIterations and desktopIterations are one in the pinned source.
        self.tree.fill(&self.bodies);
        for body in &mut self.bodies {
            body.collided = false;
        }
        for index in 0..self.bodies.len() {
            if !self.bodies[index].local {
                continue;
            }
            self.candidates.clear();
            self.tree.intersect(
                self.bodies[index].hitbox(),
                &self.bodies,
                &mut self.candidates,
            );
            for &other_index in &self.candidates {
                if index == other_index || self.bodies[other_index].collided {
                    continue;
                }
                let body = self.bodies[index];
                let other = self.bodies[other_index];
                let radius_sum = body.radius + other.radius;
                let dx = body.x - other.x;
                let dy = body.y - other.y;
                let distance_squared = dx * dx + dy * dy;
                if distance_squared < radius_sum * radius_sum {
                    let distance = Mathf::sqrt(distance_squared);
                    let mut movement = Vec2::new(dx, dy);
                    if movement.is_zero() {
                        movement.trns(self.random.random_max(360.0), radius_sum - distance);
                    } else {
                        movement.set_length(radius_sum - distance);
                    }
                    let mass_sum = body.mass + other.mass;
                    let first_mass_fraction = other.mass / mass_sum;
                    let second_mass_fraction = body.mass / mass_sum;
                    self.bodies[index].x += movement.x * first_mass_fraction / 1.25;
                    self.bodies[index].y += movement.y * first_mass_fraction / 1.25;
                    if other.local {
                        self.bodies[other_index].x -= movement.x * second_mass_fraction / 1.25;
                        self.bodies[other_index].y -= movement.y * second_mass_fraction / 1.25;
                    }
                }
            }
            self.bodies[index].collided = true;
        }
        self.elapsed_nanos = begin.elapsed().as_nanos() as u64;
    }
}

/// Read-only values taken from the actual entity, not an alternative entity type.
#[derive(Debug, Clone, Copy)]
pub struct PhysicsEntitySnapshot {
    pub x: f32,
    pub y: f32,
    pub mass: f32,
    pub hit_size: f32,
    pub collision_layer: i32,
    pub physics: bool,
    pub has_physics_ref: bool,
    pub is_added: bool,
    pub is_local: bool,
}

pub trait PhysicsContext {
    fn entity(&self, reference: &UnitRef) -> PhysicsEntitySnapshot;
    fn set_has_physics_ref(&mut self, reference: &UnitRef, value: bool);
    fn move_entity(&mut self, reference: &UnitRef, x: f32, y: f32);
    fn is_client(&self) -> bool;
    fn collision_radius_scale(&self) -> f32;
    fn quad_bounds(&self) -> Rect;
}

#[derive(Debug)]
pub struct PhysicRef {
    pub entity: UnitRef,
    pub body: PhysicsBody,
    pub start_x: f32,
    pub start_y: f32,
    pub last_layer: i32,
}

pub struct PhysicsProcess {
    physics: [Option<PhysicsWorld>; LAYERS],
    refs: Vec<PhysicRef>,
    workers: Vec<PhysicsWorker>,
    pending: Vec<usize>,
    pending_adds: Vec<u64>,
    pub max_physics_time: u64,
    initialized: bool,
    seeds: [i64; LAYERS],
}

struct PhysicsWorker {
    sender: mpsc::Sender<Option<PhysicsWorld>>,
    completed: mpsc::Receiver<Result<PhysicsWorld, Box<dyn Any + Send>>>,
    thread: Option<JoinHandle<()>>,
}

impl PhysicsWorker {
    fn new(layer: usize) -> Self {
        let (sender, incoming) = mpsc::channel::<Option<PhysicsWorld>>();
        let (result, completed) = mpsc::channel();
        let thread = thread::Builder::new()
            .name(format!("UnitPhysics-{layer}"))
            .spawn(move || {
                while let Ok(Some(mut world)) = incoming.recv() {
                    let world = catch_unwind(AssertUnwindSafe(|| {
                        world.update();
                        world
                    }));
                    if result.send(world).is_err() {
                        break;
                    }
                }
            })
            .unwrap();
        Self {
            sender,
            completed,
            thread: Some(thread),
        }
    }
}

impl Drop for PhysicsWorker {
    fn drop(&mut self) {
        let _ = self.sender.send(None);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl PhysicsProcess {
    pub fn new(seeds: [i64; LAYERS]) -> Self {
        Self {
            physics: std::array::from_fn(|_| None),
            refs: Vec::new(),
            workers: Vec::new(),
            pending: Vec::new(),
            pending_adds: Vec::new(),
            max_physics_time: 0,
            initialized: false,
            seeds,
        }
    }

    pub fn init(&mut self, context: &impl PhysicsContext) {
        self.reset();
        self.physics = std::array::from_fn(|layer| {
            Some(PhysicsWorld::new(context.quad_bounds(), self.seeds[layer]))
        });
        self.workers = (0..LAYERS).map(PhysicsWorker::new).collect();
        self.initialized = true;
    }

    pub fn reset(&mut self) {
        self.complete();
        self.refs.clear();
        self.pending_adds.clear();
        self.physics = std::array::from_fn(|_| None);
        self.workers.clear();
        self.initialized = false;
    }

    pub fn should_process(&self) -> bool {
        false
    }

    pub fn add(&mut self, reference: UnitRef, context: &mut impl PhysicsContext) {
        let entity = context.entity(&reference);
        if !entity.physics || entity.has_physics_ref {
            return;
        }
        if !self.initialized {
            self.init(context);
        }
        context.set_has_physics_ref(&reference, true);
        let object_id = reference.object_id();
        let body = PhysicsBody {
            object_id,
            x: entity.x,
            y: entity.y,
            mass: entity.mass,
            radius: entity.hit_size * context.collision_radius_scale(),
            collided: false,
            local: true,
        };
        self.refs.push(PhysicRef {
            entity: reference,
            body,
            start_x: entity.x,
            start_y: entity.y,
            last_layer: entity.collision_layer,
        });
        self.pending_adds.push(object_id);
    }

    pub fn complete(&mut self) {
        for layer in self.pending.drain(..) {
            let world = match self.workers[layer].completed.recv().unwrap() {
                Ok(world) => world,
                Err(panic) => resume_unwind(panic),
            };
            self.max_physics_time = self.max_physics_time.max(world.elapsed_nanos);
            self.physics[layer] = Some(world);
        }
    }

    pub fn begin(&mut self, context: &mut impl PhysicsContext, perf: &mut PerfCounters) {
        if !self.initialized {
            return;
        }
        let local = !context.is_client();
        perf.begin(PerfCounter::UnitPhysicsWait);
        self.complete();
        perf.end(PerfCounter::UnitPhysicsWait);
        perf.add(PerfCounter::UnitPhysicsAsync, self.max_physics_time as i64);
        self.max_physics_time = 0;
        for object_id in self.pending_adds.drain(..) {
            let reference = self
                .refs
                .iter()
                .find(|reference| reference.entity.object_id() == object_id)
                .unwrap();
            if reference.last_layer >= 0 {
                self.physics[reference.last_layer as usize]
                    .as_mut()
                    .unwrap()
                    .add(reference.body);
            }
        }
        for reference in &mut self.refs {
            if reference.last_layer >= 0 {
                reference.body = *self.physics[reference.last_layer as usize]
                    .as_ref()
                    .unwrap()
                    .body(reference.entity.object_id());
            }
            context.move_entity(
                &reference.entity,
                reference.body.x - reference.start_x,
                reference.body.y - reference.start_y,
            );
        }
        let mut index = 0;
        while index < self.refs.len() {
            let reference = &mut self.refs[index];
            let entity = context.entity(&reference.entity);
            if !entity.is_added {
                context.set_has_physics_ref(&reference.entity, false);
                if reference.last_layer >= 0 {
                    self.physics[reference.last_layer as usize]
                        .as_mut()
                        .unwrap()
                        .remove(reference.entity.object_id());
                }
                self.refs.swap_remove(index);
                continue;
            }
            if entity.collision_layer != reference.last_layer {
                if reference.last_layer >= 0 {
                    self.physics[reference.last_layer as usize]
                        .as_mut()
                        .unwrap()
                        .remove(reference.entity.object_id());
                }
                reference.last_layer = entity.collision_layer;
                if reference.last_layer >= 0 {
                    self.physics[reference.last_layer as usize]
                        .as_mut()
                        .unwrap()
                        .add(reference.body);
                }
            }
            reference.start_x = entity.x;
            reference.start_y = entity.y;
            reference.body.x = entity.x;
            reference.body.y = entity.y;
            reference.body.local = local || entity.is_local;
            if reference.last_layer >= 0 {
                *self.physics[reference.last_layer as usize]
                    .as_mut()
                    .unwrap()
                    .body_mut(reference.entity.object_id()) = reference.body;
            }
            index += 1;
        }
        for layer in 0..LAYERS {
            let world = self.physics[layer].take().unwrap();
            self.workers[layer]
                .sender
                .send(Some(world))
                .unwrap_or_else(|_| panic!("physics worker disconnected"));
            self.pending.push(layer);
        }
    }
}
