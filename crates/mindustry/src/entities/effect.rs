// Source: core/src/mindustry/entities/Effect.java
//! Effects are client render entities. Definitions and live states are separate,
//! retaining renderer-modified lifetimes and delayed creation.
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Vec2},
        util::time::DelayQueue,
    },
    entities::{
        comp::{ChildComp, ParentTransform, TimedComp},
        entity_pool::{EntityFreeQueue, EntityHandle, EntityPoolTask},
        simulation_timers::SimulationTask,
    },
    graphics::{
        DrawList, Layer, Viewport,
        light_renderer::{LightRenderer, Lighting},
    },
};
use std::{
    any::Any,
    collections::{BTreeMap, HashMap},
    rc::Rc,
};
pub mod effect_state;
pub mod explosion_effect;
pub use explosion_effect::ExplosionEffect;
pub mod particle_effect;
pub use particle_effect::ParticleEffect;
pub mod shockwave_dust;
pub mod triangle_effect;
pub use triangle_effect::TriangleEffect;
pub mod wave_effect;
pub use effect_state::EffectState;
pub use wave_effect::WaveEffect;

/// Renderer-owned source resources; nullable Fire.regions preserves its
/// original lazy initialization rather than testing atlas file existence.
pub trait EffectRenderAssets: crate::graphics::draw::RegionSource {
    fn bubbles(&self) -> &[crate::graphics::TextureRegion];
    fn fire_regions(&self) -> Option<&[crate::graphics::TextureRegion]>;
    fn warning_icon(&self) -> crate::graphics::TextureRegion;
    fn cancel_icon(&self) -> crate::graphics::TextureRegion;
    fn draw_scale(&self) -> f32;
}

pub type EffectData = Rc<dyn Any>;

/// Resolve the same Position object held in effect data, including retained or
/// carried owners. ChildComp's legacy numeric parent must not retarget these.
pub(crate) fn strong_position_parent(
    data: &EffectData,
    world: &crate::core::World,
    units: &crate::entities::UnitWorld,
    detached: Option<&crate::entities::Unit>,
) -> Option<ParentTransform> {
    if let Some(reference) = data.downcast_ref::<crate::entities::UnitRef>() {
        let unit = units.resolve_ref(world, reference, detached);
        return Some(ParentTransform {
            position: Vec2::new(unit.x, unit.y), rotation: Some(unit.rotation),
        });
    }
    if let Some(reference) = data.downcast_ref::<crate::world::BuildingRef>() {
        let building = world.resolve_building_ref_with_detached(units, reference, &[], detached.as_slice(), &[]);
        return Some(ParentTransform {
            position: Vec2::new(building.x, building.y), rotation: None,
        });
    }
    None
}

pub type EffectRenderer =
    for<'world> fn(&mut EffectContainer<'world>, &mut DrawList, &mut LightRenderer, &Lighting);

/// A content reference, resolved against the canonical World at render time.
#[derive(Clone, Copy, Debug)]
pub struct BlockEffectData {
    pub block: crate::ContentId,
}

#[derive(Clone, Copy, Debug)]
pub struct ItemEffectData {
    pub item: crate::ContentId,
}

#[derive(Clone)]
pub enum PayloadEffectContent {
    Block(crate::ContentId),
    UnitType(std::sync::Arc<crate::type_::UnitType>),
}
/// UnitAssembler.YeetData captures spawn.cpy(), but retains the actual content.
#[derive(Clone)]
pub struct PayloadDepositData {
    pub target: Vec2,
    pub item: PayloadEffectContent,
}

#[derive(Clone, Debug)]
pub struct LegDestroyData {
    pub region: crate::graphics::TextureRegion,
    pub a: Vec2,
    pub b: Vec2,
}

#[derive(Clone)]
pub struct Effect {
    pub id: i32,
    pub name: String,
    pub lifetime: f32,
    pub clip: f32,
    pub start_delay: f32,
    pub base_rotation: f32,
    pub follow_parent: bool,
    pub rot_with_parent: bool,
    pub layer: f32,
    pub layer_duration: f32,
    pub renderer: EffectRenderer,
    initialized: bool,
    pub initializer: Option<fn(&mut Effect)>,
    /// The concrete effect definition, separate from per-spawn Effect.data.
    pub definition_data: Option<EffectData>,
    pub is_none: bool,
}
impl Effect {
    pub fn new(
        name: impl Into<String>,
        lifetime: f32,
        clip: f32,
        renderer: EffectRenderer,
    ) -> Self {
        Self {
            id: -1,
            name: name.into(),
            lifetime,
            clip,
            start_delay: 0.0,
            base_rotation: 0.0,
            follow_parent: true,
            rot_with_parent: false,
            layer: Layer::EFFECT,
            layer_duration: 0.0,
            renderer,
            initialized: false,
            initializer: None,
            definition_data: None,
            is_none: false,
        }
    }
    /// Explicit init does not change the first-create initialization marker.
    pub fn init(&mut self) {
        if let Some(initialize) = self.initializer {
            initialize(self);
        }
    }
    pub fn render(
        &self,
        container: &mut EffectContainer,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) -> f32 {
        draw.z = self.layer;
        draw.reset();
        (self.renderer)(container, draw, lights, lighting);
        draw.reset();
        container.lifetime
    }
    pub fn decal(
        world: &mut crate::core::World,
        regions: &impl crate::graphics::draw::RegionSource,
        headless: bool,
        region: Option<crate::graphics::TextureRegion>,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> Option<EntityId> {
        crate::entities::decals::Decals::decal(
            world,
            regions,
            headless,
            region,
            x,
            y,
            rotation,
            3600.0,
            crate::graphics::Pal::RUBBLE,
        )
    }
    pub fn scorch(
        world: &mut crate::core::World,
        regions: &impl crate::graphics::draw::RegionSource,
        headless: bool,
        x: f32,
        y: f32,
        size: i32,
    ) -> Option<EntityId> {
        crate::entities::decals::Decals::scorch(world, regions, headless, x, y, size)
    }
    pub fn rubble(
        world: &mut crate::core::World,
        regions: &impl crate::graphics::draw::RegionSource,
        headless: bool,
        x: f32,
        y: f32,
        block_size: i32,
    ) -> Option<EntityId> {
        crate::entities::decals::Decals::rubble(world, regions, headless, x, y, block_size)
    }
    pub fn shockwave_dust(world: &crate::core::World, x: f32, y: f32, radius: f32, density: f32) {
        shockwave_dust::schedule(world, x, y, radius, density);
    }
    pub fn shake(intensity: f32, duration: f32, x: f32, y: f32, camera: Vec2) -> Shake {
        let distance = ((camera.x - x) * (camera.x - x) + (camera.y - y) * (camera.y - y)).sqrt();
        let distance = if distance < 1.0 { 1.0 } else { distance };
        Shake {
            intensity: (1.0 / (distance * distance / 10000.0)).clamp(0.0, 1.0) * intensity,
            duration,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Shake {
    pub intensity: f32,
    pub duration: f32,
}

#[derive(Clone)]
pub struct EffectContainer<'world> {
    pub world: &'world crate::core::World,
    pub units: &'world crate::entities::UnitWorld,
    pub assets: &'world dyn EffectRenderAssets,
    pub id: i32,
    pub x: f32,
    pub y: f32,
    pub time: f32,
    pub lifetime: f32,
    pub rotation: f32,
    pub color: Color,
    pub data: Option<EffectData>,
    pub definition_data: Option<EffectData>,
    pub definition: &'world Effect,
    pub delta: f32,
    pub paused: bool,
    pub animate_shields: bool,
}
impl EffectContainer<'_> {
    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
    pub fn fout(&self) -> f32 {
        1.0 - self.fin()
    }
    pub fn finpow(&self) -> f32 {
        let x = self.fin() - 1.0;
        x * x * x + 1.0
    }
    pub fn foutpow(&self) -> f32 {
        1.0 - self.finpow()
    }
    pub fn finpowdown(&self) -> f32 {
        let x = self.fin();
        x * x * x
    }
    pub fn foutpowdown(&self) -> f32 {
        1.0 - self.finpowdown()
    }
    pub fn fslope(&self) -> f32 {
        (0.5 - (self.fin() - 0.5).abs()) * 2.0
    }
    pub fn data<T: Any>(&self) -> Option<&T> {
        self.data.as_ref()?.downcast_ref()
    }
    pub fn definition_data<T: Any>(&self) -> Option<&T> {
        self.definition_data.as_ref()?.downcast_ref()
    }
    pub fn scaled(&self, lifetime: f32, render: impl FnOnce(&mut Self)) {
        if self.time <= lifetime {
            let mut inner = self.clone();
            inner.lifetime = lifetime;
            render(&mut inner);
        }
    }
}

#[derive(Clone)]
pub struct EffectSpawn {
    pub effect: i32,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
    pub data: Option<EffectData>,
    pub parent: Option<EntityId>,
}

// Source: core/src/mindustry/entities/effect/MultiEffect.java
// Source: core/src/mindustry/entities/effect/WrapEffect.java
// Source: core/src/mindustry/entities/effect/RadialEffect.java
#[derive(Clone)]
enum EffectCreation {
    Multi(Vec<i32>),
    Wrap {
        effect: i32,
        color: Color,
        rotation: f32,
    },
    Radial {
        effect: i32,
        amount: i32,
        rotation_spacing: f32,
        rotation_offset: f32,
        length_offset: f32,
        effect_rotation_offset: f32,
    },
}

#[derive(Default)]
pub struct EffectSystem {
    pub logic_fx: crate::logic::logic_fx::LogicFxRef,
    pub definitions: BTreeMap<i32, Effect>,
    names: HashMap<String, i32>,
    pub states: Vec<EffectState>,
    retired: BTreeMap<EntityId, EffectState>,
    free_states: Vec<EffectState>,
    overflow: Vec<EffectState>,
    next_effect: i32,
    creation: BTreeMap<i32, EffectCreation>,
}

impl EffectSystem {
    pub fn clear(&mut self, queue: &EntityFreeQueue<EntityPoolTask>) {
        // EntityGroup.clear removes in array order while its clearing flag
        // suppresses the usual swap-removal.
        for mut state in self.states.drain(..) {
            state.added = false;
            queue.queue_free(EntityPoolTask::Effect(state.identity.clone()));
            self.retired.insert(state.id, state);
        }
    }
    pub fn free_effect(&mut self, handle: EntityHandle) {
        let mut state = self.retired.remove(&handle.id()).unwrap();
        state.reset_generated();
        if self.free_states.len() < 5000 {
            self.free_states.push(state);
        } else {
            // Java callers may still hold the discarded Pool allocation (for
            // example WorldLabel.parent). Reset does not revoke that reference.
            self.overflow.push(state);
        }
    }
    pub fn resolve(&self, handle: &EntityHandle) -> &EffectState {
        self.states
            .iter()
            .chain(self.retired.values())
            .chain(self.free_states.iter())
            .chain(self.overflow.iter())
            .find(|state| state.identity.ptr_eq(handle))
            .unwrap()
    }
    pub fn new() -> Self {
        Self::default()
    }
    pub fn register(&mut self, mut effect: Effect) -> i32 {
        let id = self.next_effect;
        effect.id = id;
        self.register_at(id, effect);
        id
    }
    pub fn register_multi(&mut self, name: impl Into<String>, effects: Vec<i32>) -> i32 {
        let id = self.register(Effect::new(name, 50.0, 0.0, wrapper_renderer));
        self.creation.insert(id, EffectCreation::Multi(effects));
        id
    }
    pub fn register_wrap(
        &mut self,
        name: impl Into<String>,
        effect: i32,
        color: Color,
        rotation: f32,
    ) -> i32 {
        let child = &self.definitions[&effect];
        let id = self.register(Effect::new(
            name,
            child.lifetime,
            child.clip,
            wrapper_renderer,
        ));
        self.creation.insert(
            id,
            EffectCreation::Wrap {
                effect,
                color,
                rotation,
            },
        );
        id
    }
    pub fn register_radial(
        &mut self,
        name: impl Into<String>,
        effect: i32,
        amount: i32,
        rotation_spacing: f32,
        rotation_offset: f32,
        length_offset: f32,
        effect_rotation_offset: f32,
    ) -> i32 {
        let id = self.register(Effect::new(name, 50.0, 100.0, wrapper_renderer));
        self.creation.insert(
            id,
            EffectCreation::Radial {
                effect,
                amount,
                rotation_spacing,
                rotation_offset,
                length_offset,
                effect_rotation_offset,
            },
        );
        id
    }
    /// Keep unported built-in IDs vacant rather than renumbering network effects.
    pub fn reserve_ids(&mut self, count: i32) {
        self.next_effect = self.next_effect.max(count);
    }
    pub fn register_at(&mut self, id: i32, mut effect: Effect) {
        effect.id = id;
        self.next_effect = self.next_effect.max(id + 1);
        self.names.insert(effect.name.clone(), id);
        self.definitions.insert(id, effect);
    }
    pub fn get(&self, id: i32) -> Option<&Effect> {
        self.definitions.get(&id)
    }
    pub fn find(&self, name: &str) -> Option<&Effect> {
        self.names.get(name).map(|id| &self.definitions[id])
    }
    pub fn create(
        &mut self,
        spawn: EffectSpawn,
        camera: Viewport,
        headless: bool,
        enable_effects: bool,
        timers: &DelayQueue<SimulationTask>,
        parent: impl Fn(EntityId) -> Option<ParentTransform>,
    ) -> bool {
        self.create_inner(spawn, camera, headless, enable_effects, timers, &parent)
    }
    fn create_inner(
        &mut self,
        spawn: EffectSpawn,
        camera: Viewport,
        headless: bool,
        enable_effects: bool,
        timers: &DelayQueue<SimulationTask>,
        parent: &dyn Fn(EntityId) -> Option<ParentTransform>,
    ) -> bool {
        let effect = &self.definitions[&spawn.effect];
        if headless || !enable_effects || effect.is_none {
            return false;
        }
        match self.creation.get(&spawn.effect).cloned() {
            Some(EffectCreation::Radial {
                effect,
                amount,
                rotation_spacing,
                rotation_offset,
                length_offset,
                effect_rotation_offset,
            }) => {
                let mut rotation = spawn.rotation + rotation_offset;
                let mut created = false;
                for _ in 0..amount {
                    created |= self.create_inner(
                        EffectSpawn {
                            effect,
                            x: spawn.x + Angles::trnsx(rotation, length_offset),
                            y: spawn.y + Angles::trnsy(rotation, length_offset),
                            rotation: rotation + effect_rotation_offset,
                            ..spawn.clone()
                        },
                        camera,
                        headless,
                        enable_effects,
                        timers,
                        parent,
                    );
                    rotation += rotation_spacing;
                }
                return created;
            }
            Some(EffectCreation::Multi(effects)) => {
                let mut created = false;
                for effect in effects {
                    created |= self.create_inner(
                        EffectSpawn {
                            effect,
                            ..spawn.clone()
                        },
                        camera,
                        headless,
                        enable_effects,
                        timers,
                        parent,
                    );
                }
                return created;
            }
            Some(EffectCreation::Wrap {
                effect,
                color,
                rotation,
            }) => {
                return self.create_inner(
                    EffectSpawn {
                        effect,
                        color,
                        rotation,
                        ..spawn
                    },
                    camera,
                    headless,
                    enable_effects,
                    timers,
                    parent,
                );
            }
            None => {}
        }
        let half = effect.clip / 2.0;
        if spawn.x + half <= camera.x - camera.width / 2.0
            || spawn.x - half >= camera.x + camera.width / 2.0
            || spawn.y + half <= camera.y - camera.height / 2.0
            || spawn.y - half >= camera.y + camera.height / 2.0
        {
            return false;
        }
        let effect = self.definitions.get_mut(&spawn.effect).unwrap();
        if !effect.initialized {
            effect.initialized = true;
            effect.init();
        }
        if effect.start_delay <= 0.0 {
            self.add(spawn, parent);
        } else {
            timers.run(effect.start_delay, SimulationTask::Effect(spawn));
        }
        true
    }
    fn add(&mut self, spawn: EffectSpawn, parent: &dyn Fn(EntityId) -> Option<ParentTransform>) {
        let effect = &self.definitions[&spawn.effect];
        let mut child = ChildComp {
            parent: if effect.follow_parent {
                spawn.parent
            } else {
                None
            },
            rot_with_parent: effect.rot_with_parent,
            ..ChildComp::default()
        };
        let position = Vec2::new(spawn.x, spawn.y);
        let rotation = effect.base_rotation + spawn.rotation;
        child.add(position, rotation, child.parent.and_then(parent));
        let mut state = self.free_states.pop().unwrap_or_else(EffectState::new);
        state.effect = spawn.effect;
        state.position = position;
        state.rotation = rotation;
        state.color = spawn.color;
        state.data = spawn.data;
        state.child = child;
        state.timed = TimedComp {
            time: 0.0,
            lifetime: effect.lifetime,
        };
        state.added = true;
        self.states.push(state);
    }
    /// Effect.startDelay's Time.run closure calls add directly, without a
    /// second visibility/settings check when its delay expires.
    pub fn add_delayed(
        &mut self,
        spawn: EffectSpawn,
        parent: impl Fn(EntityId) -> Option<ParentTransform>,
    ) {
        self.add(spawn, &parent);
    }
    pub fn update(
        &mut self,
        delta: f32,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        parent: impl Fn(EntityId) -> Option<ParentTransform>,
        queue: &EntityFreeQueue<EntityPoolTask>,
    ) {
        let mut index = 0;
        while index < self.states.len() {
            let state = &mut self.states[index];
            let transform = state.child.parent.and_then(|id| {
                state.data.as_ref()
                    .and_then(|data| strong_position_parent(data, world, units, None))
                    .or_else(|| parent(id))
            });
            state.child.update(&mut state.position, &mut state.rotation, transform);
            if state.timed.update(delta) {
                // EntityGroup.removeIndex swaps the last entry into this
                // position and adjusts the update cursor to visit it next.
                let mut state = self.states.swap_remove(index);
                state.added = false;
                queue.queue_free(EntityPoolTask::Effect(state.identity.clone()));
                self.retired.insert(state.id, state);
            } else {
                index += 1;
            }
        }
    }
    pub fn draw(
        &mut self,
        world: &crate::core::World,
        units: &crate::entities::UnitWorld,
        assets: &dyn EffectRenderAssets,
        draw: &mut DrawList,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
        animate_shields: bool,
    ) {
        for state in &mut self.states {
            state.draw(
                &self.definitions[&state.effect],
                world,
                units,
                assets,
                draw,
                lights,
                lighting,
                delta,
                paused,
                animate_shields,
            );
        }
    }
}

// Wrapped effects override create instead of rendering an entity of their own.
fn wrapper_renderer(
    _: &mut EffectContainer,
    _: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
}
