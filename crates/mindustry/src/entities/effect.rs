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
pub(crate) mod lines;
pub use explosion_effect::ExplosionEffect;
pub mod particle_effect;
pub use particle_effect::ParticleEffect;
pub mod noise_effect;
pub use noise_effect::NoiseEffect;
pub mod seq_effect;
pub use seq_effect::SeqEffect;
pub mod payload_transfer;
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
    use crate::entities::abilities::{AbilityHealthRef, ShieldEffectData};
    use crate::logic::LogicObject;

    let unit_reference = data
        .downcast_ref::<crate::entities::UnitRef>()
        .or_else(|| match data.downcast_ref::<ShieldEffectData>() {
            Some(ShieldEffectData::Unit(reference))
            | Some(ShieldEffectData::Target(AbilityHealthRef::Unit(reference))) => Some(reference),
            _ => None,
        })
        .or_else(|| match data.downcast_ref::<LogicObject>() {
            Some(LogicObject::Unit(reference)) => Some(reference),
            _ => None,
        });
    if let Some(reference) = unit_reference {
        let unit = units.resolve_ref(world, reference, detached);
        return Some(ParentTransform {
            position: Vec2::new(unit.x, unit.y),
            rotation: Some(unit.rotation),
        });
    }
    let building_reference = data
        .downcast_ref::<crate::world::BuildingRef>()
        .or_else(|| match data.downcast_ref::<ShieldEffectData>() {
            Some(ShieldEffectData::Target(AbilityHealthRef::Building(reference))) => {
                Some(reference)
            }
            _ => None,
        })
        .or_else(|| match data.downcast_ref::<LogicObject>() {
            Some(LogicObject::Building(reference)) => Some(reference),
            _ => None,
        });
    if let Some(reference) = building_reference {
        let building = world.resolve_building_ref_with_detached(
            units,
            reference,
            &[],
            detached.as_slice(),
            &[],
        );
        return Some(ParentTransform {
            position: Vec2::new(building.x, building.y),
            rotation: crate::world::blocks::units::repair_turret_parent::rotation(
                world, units, reference, detached,
            ),
        });
    }
    None
}

pub type EffectRenderer =
    for<'world> fn(&mut EffectContainer<'world>, &mut DrawList, &mut LightRenderer, &Lighting);

/// A content reference, resolved against the canonical World at render time.
#[derive(Clone, Debug)]
pub struct BlockEffectData {
    pub block: crate::ctype::ContentRef,
}

#[derive(Clone, Copy, Debug)]
pub struct ItemEffectData {
    pub item: crate::ContentId,
}

#[derive(Clone)]
pub enum PayloadEffectContent {
    Block(crate::ctype::ContentRef),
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
        regions: &(impl crate::graphics::draw::RegionSource + ?Sized),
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
        regions: &(impl crate::graphics::draw::RegionSource + ?Sized),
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

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct EffectGroupRef(EntityHandle);

impl crate::entities::sync_group::GroupEntity for EffectGroupRef {
    const MAPPING: bool = false;

    fn id(&self) -> EntityId {
        self.0.id()
    }
}

pub struct EffectSystem {
    pub logic_fx: crate::logic::logic_fx::LogicFxRef,
    pub definitions: BTreeMap<i32, Effect>,
    names: HashMap<String, i32>,
    /// Canonical live bodies keyed by stable allocation identity. Iteration
    /// order belongs exclusively to the effect and draw reference groups.
    pub states: HashMap<EntityHandle, EffectState>,
    group: crate::entities::sync_group::EntityReferenceGroup<EffectGroupRef>,
    draw_entities: crate::entities::draw_group::DrawGroup,
    retired: Vec<EffectState>,
    free_states: Vec<EffectState>,
    overflow: Vec<EffectState>,
    next_effect: i32,
    creation: BTreeMap<i32, EffectCreation>,
}

impl EffectSystem {
    pub fn clear(&mut self, queue: &EntityFreeQueue<EntityPoolTask>) {
        let group = self.group.clone();
        group.clear(|reference| self.remove_ref(&reference.0, queue));
    }
    /// Generated EffectState.remove: both reference groups are changed before
    /// EntityComp clears added, and the same allocation is queued for pooling.
    pub fn remove_ref(
        &mut self,
        reference: &EntityHandle,
        queue: &EntityFreeQueue<EntityPoolTask>,
    ) {
        if !self.resolve(reference).added {
            return;
        }
        self.group.remove(&EffectGroupRef(reference.clone()));
        self.draw_entities
            .remove(&crate::entities::draw_group::DrawEntity::Effect(
                reference.clone(),
            ));
        let mut state = self.states.remove(reference).unwrap();
        state.added = false;
        queue.queue_free(EntityPoolTask::Effect(reference.clone()));
        self.retired.push(state);
    }
    pub fn free_effect(&mut self, handle: EntityHandle) {
        let index = self
            .retired
            .iter()
            .position(|state| state.identity.ptr_eq(&handle))
            .unwrap();
        let mut state = self.retired.swap_remove(index);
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
            .get(handle)
            .or_else(|| {
                self.retired
                    .iter()
                    .chain(self.free_states.iter())
                    .chain(self.overflow.iter())
                    .find(|state| state.identity.ptr_eq(handle))
            })
            .unwrap()
    }
    pub fn new(draw_entities: crate::entities::draw_group::DrawGroup) -> Self {
        Self {
            logic_fx: crate::logic::logic_fx::LogicFxRef::default(),
            definitions: BTreeMap::new(),
            names: HashMap::new(),
            states: HashMap::new(),
            group: crate::entities::sync_group::EntityReferenceGroup::new(),
            draw_entities,
            retired: Vec::new(),
            free_states: Vec::new(),
            overflow: Vec::new(),
            next_effect: 0,
            creation: BTreeMap::new(),
        }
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
    /// Resolve an inline ContentParser Effect at its first typed consumer. The
    /// field parser stores a unique symbolic name, while this system owns real
    /// effect ids and lifetime/clip behavior.
    pub fn find_or_register(&mut self, name: &str) -> Option<&Effect> {
        if self.names.contains_key(name) {
            return self.find(name);
        }
        let source = crate::modding::patch_fields::inline_effect_source(name)?;
        self.register_inline(name, &source).ok()?;
        self.find(name)
    }
    fn register_inline(
        &mut self,
        name: &str,
        source: &crate::io::json_reader::Jval,
    ) -> Result<i32, String> {
        use crate::modding::patch_fields::{InlineEffect, parse_inline_effect};
        let effect = match parse_inline_effect(source)? {
            InlineEffect::Basic(mut effect) => {
                effect.name = name.to_owned();
                self.register(effect)
            }
            InlineEffect::Particle(effect) => self.register(effect.into_effect(name)),
            InlineEffect::Wave(effect) => self.register(effect.into_effect(name)),
            InlineEffect::Triangle(effect) => self.register(effect.into_effect(name)),
            InlineEffect::Explosion(effect) => self.register(effect.into_effect(name)),
            InlineEffect::Noise { effect, mut base } => {
                base.name = name.to_owned();
                self.register(effect.into_effect(base))
            }
            InlineEffect::Seq { children, mut base } => {
                let mut effects = Vec::with_capacity(children.len());
                for child in children {
                    let source = crate::modding::patch_fields::inline_effect_source(&child);
                    let id = if let Some(source) = source {
                        self.register_inline(&child, &source)?
                    } else {
                        self.find(&child)
                            .ok_or_else(|| format!("Unknown Effect '{child}'"))?
                            .id
                    };
                    effects.push(self.definitions[&id].clone());
                }
                base.name = name.to_owned();
                self.register(SeqEffect::into_effect(base, effects))
            }
            InlineEffect::Multi(children) => {
                let mut ids = Vec::with_capacity(children.len());
                for child in children {
                    let source = crate::modding::patch_fields::inline_effect_source(&child);
                    let id = if let Some(source) = source {
                        self.register_inline(&child, &source)?
                    } else {
                        self.find(&child)
                            .ok_or_else(|| format!("Unknown Effect '{child}'"))?
                            .id
                    };
                    ids.push(id);
                }
                self.register_multi(name, ids)
            }
            InlineEffect::Wrap {
                effect,
                color,
                rotation,
            } => {
                let id = self.resolve_inline_child(&effect)?;
                self.register_wrap(name, id, color, rotation)
            }
            InlineEffect::Radial {
                effect,
                amount,
                spacing,
                rotation_offset,
                length_offset,
                effect_rotation_offset,
            } => {
                let id = self.resolve_inline_child(&effect)?;
                self.register_radial(
                    name,
                    id,
                    amount,
                    spacing,
                    rotation_offset,
                    length_offset,
                    effect_rotation_offset,
                )
            }
        };
        Ok(effect)
    }
    fn resolve_inline_child(&mut self, name: &str) -> Result<i32, String> {
        if let Some(source) = crate::modding::patch_fields::inline_effect_source(name) {
            self.register_inline(name, &source)
        } else {
            self.find(name)
                .map(|effect| effect.id)
                .ok_or_else(|| format!("Unknown Effect '{name}'"))
        }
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
        let child = ChildComp {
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
        let reference = state.identity.clone();
        self.states.insert(reference.clone(), state);
        self.group.add(EffectGroupRef(reference.clone()));
        self.draw_entities
            .add(crate::entities::draw_group::DrawEntity::Effect(
                reference.clone(),
            ));
        let state = self.states.get_mut(&reference).unwrap();
        state
            .child
            .add(position, rotation, state.child.parent.and_then(parent));
        state.added = true;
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
        let group = self.group.clone();
        group.begin_update();
        while let Some(reference) = group.next_update() {
            let state = self.states.get_mut(&reference.0).unwrap();
            let transform = state.child.parent.and_then(|id| {
                state
                    .data
                    .as_ref()
                    .and_then(|data| strong_position_parent(data, world, units, None))
                    .or_else(|| parent(id))
            });
            state
                .child
                .update(&mut state.position, &mut state.rotation, transform);
            if state.timed.update(delta) {
                self.remove_ref(&reference.0, queue);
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
        let group = self.group.clone();
        group.each(|reference| {
            self.draw_ref(
                &reference.0,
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
        });
    }
    /// Mutate the renderer-adjusted lifetime on the allocation retained by
    /// Groups.draw, without reconstructing it from its current numeric ID.
    pub fn draw_ref(
        &mut self,
        reference: &EntityHandle,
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
        let state = match self.states.get_mut(reference) {
            Some(state) => state,
            None => self
                .retired
                .iter_mut()
                .chain(self.free_states.iter_mut())
                .chain(self.overflow.iter_mut())
                .find(|state| state.identity.ptr_eq(reference))
                .unwrap(),
        };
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

// Wrapped effects override create instead of rendering an entity of their own.
fn wrapper_renderer(
    _: &mut EffectContainer,
    _: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
}
