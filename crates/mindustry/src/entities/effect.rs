// Source: core/src/mindustry/entities/Effect.java
//! Effects are client render entities. Definitions and live states are separate,
//! retaining renderer-modified lifetimes and delayed creation.
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Interp, Rect, Vec2},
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
            rotation: crate::world::blocks::rot_block::rotation(
                world, units, reference, detached, None,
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
    pub fn floor_dust(
        world: &crate::core::World,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        x: f32,
        y: f32,
        size: f32,
    ) {
        Self::floor_dust_angle(world, frame, Some("unitLand"), x, y, size);
    }
    pub fn floor_dust_angle(
        world: &crate::core::World,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        effect: Option<&str>,
        x: f32,
        y: f32,
        angle: f32,
    ) {
        if let Some(tile) = world.tile_world(x, y) {
            let color = crate::graphics::minimap_renderer::block_color(world, tile, &tile.floor);
            frame.emit_plain_effect(&world.timers, effect.unwrap(), x, y, angle, color);
        }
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
        regions: &(impl crate::graphics::draw::RegionSource + ?Sized),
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
        Interp::POW3_OUT.apply(self.fin())
    }
    pub fn foutpow(&self) -> f32 {
        1.0 - self.finpow()
    }
    pub fn finpowdown(&self) -> f32 {
        Interp::POW3_IN.apply(self.fin())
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

/// Sound whose random pitch/volume have been sampled at source create time.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectSoundEvent {
    pub sound: String,
    pub x: f32,
    pub y: f32,
    pub pitch: f32,
    pub volume: f32,
}

/// Delayed SoundEffect callback. Randomness is consumed when this expires.
#[derive(Clone, Debug, PartialEq)]
pub struct EffectSoundSpawn {
    pub sounds: Vec<String>,
    pub random_sound: bool,
    pub x: f32,
    pub y: f32,
    pub min_pitch: f32,
    pub max_pitch: f32,
    pub min_volume: f32,
    pub max_volume: f32,
}

// Source: core/src/mindustry/entities/effect/MultiEffect.java
// Source: core/src/mindustry/entities/effect/WrapEffect.java
// Source: core/src/mindustry/entities/effect/RadialEffect.java
// Source: core/src/mindustry/entities/effect/SoundEffect.java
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
    Sound {
        sounds: Vec<String>,
        random_sound: bool,
        min_pitch: f32,
        max_pitch: f32,
        min_volume: f32,
        max_volume: f32,
        effect: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct EffectGroupRef(pub(crate) EntityHandle);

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
    pub(crate) group: crate::entities::sync_group::EntityReferenceGroup<EffectGroupRef>,
    draw_entities: crate::entities::draw_group::DrawGroup,
    retired: Vec<EffectState>,
    free_states: Vec<EffectState>,
    overflow: Vec<EffectState>,
    next_effect: i32,
    creation: BTreeMap<i32, EffectCreation>,
    sound_events: Vec<EffectSoundEvent>,
}

impl EffectSystem {
    pub fn clear(&mut self, queue: &EntityFreeQueue<EntityPoolTask>) {
        self.sound_events.clear();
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
    pub(crate) fn resolve_mut(&mut self, handle: &EntityHandle) -> &mut EffectState {
        self.states.get_mut(handle).or_else(|| {
            self.retired.iter_mut()
                .chain(self.free_states.iter_mut())
                .chain(self.overflow.iter_mut())
                .find(|state| state.identity.ptr_eq(handle))
        }).unwrap()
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
            sound_events: Vec::new(),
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
        let wrapped = wrapped_effect(
            Effect::new(name, 50.0, 0.0, wrapper_renderer),
            &self.definitions[&effect],
        );
        let id = self.register(wrapped);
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
    /// ContentParser allocates effects at field read, independently of which
    /// ones ever reach a visible camera. Publish them before the next content
    /// phase can construct more effects, in both desktop and headless worlds.
    pub fn sync_inline_effects(
        &mut self,
        registry: &crate::content::ContentRegistry,
    ) -> Result<(), String> {
        for name in registry.inline_effects.take() {
            self.resolve_inline_child(&name)?;
        }
        Ok(())
    }

    pub fn find_or_register(&mut self, name: &str) -> Option<&Effect> {
        let id = self.resolve_inline_child(name).ok()?;
        self.get(id)
    }

    fn register_inline(
        &mut self,
        name: &str,
        source: &crate::io::json_reader::Jval,
    ) -> Result<i32, String> {
        use crate::io::json_reader::Jval;
        use crate::modding::patch_fields::{InlineEffect, parse_inline_effect};

        let constructor = parse_inline_effect(source)?;
        // new MultiEffect(parser.readValue(Effect[].class, data)) constructs
        // the children before invoking the MultiEffect constructor.
        if matches!(source, Jval::Array(_)) {
            let InlineEffect::Multi { children, .. } = constructor else {
                unreachable!()
            };
            let ids = self.resolve_inline_children(&children)?;
            return Ok(self.register_multi(name, ids));
        }

        // Object fields are read *after* make(type) calls Effect's constructor.
        // Reserve its ID before recursively resolving child constructors.
        let id = self.next_effect;
        self.next_effect += 1;
        let mut definition = match constructor {
            InlineEffect::Basic(base) => base,
            InlineEffect::Particle(effect) => effect.into_effect(name),
            InlineEffect::Wave(effect) => effect.into_effect(name),
            InlineEffect::Triangle(effect) => effect.into_effect(name),
            InlineEffect::Explosion(effect) => effect.into_effect(name),
            InlineEffect::Noise { effect, base } => effect.into_effect(base),
            InlineEffect::Seq { children, base } => {
                let effects = self.resolve_inline_children(&children)?
                    .into_iter()
                    .map(|child| self.definitions[&child].clone())
                    .collect();
                SeqEffect::into_effect(base, effects)
            }
            InlineEffect::Multi { children, base } => {
                let ids = self.resolve_inline_children(&children)?;
                self.creation.insert(id, EffectCreation::Multi(ids));
                base
            }
            InlineEffect::Wrap { base, effect, color, rotation } => {
                let effect = self.resolve_inline_child(&effect)?;
                self.creation.insert(id, EffectCreation::Wrap { effect, color, rotation });
                wrapped_effect(base, &self.definitions[&effect])
            }
            InlineEffect::Radial {
                base,
                effect,
                amount,
                spacing,
                rotation_offset,
                length_offset,
                effect_rotation_offset,
            } => {
                let effect = self.resolve_inline_child(&effect)?;
                self.creation.insert(
                    id,
                    EffectCreation::Radial {
                        effect,
                        amount,
                        rotation_spacing: spacing,
                        rotation_offset,
                        length_offset,
                        effect_rotation_offset,
                    },
                );
                base
            }
            InlineEffect::Sound {
                sounds,
                random_sound,
                min_pitch,
                max_pitch,
                min_volume,
                max_volume,
                effect,
                mut base,
            } => {
                let effect = self.resolve_inline_child(&effect)?;
                base.definition_data = Some(Rc::new(self.definitions[&effect].start_delay));
                base.initializer = Some(|base| {
                    if base.start_delay < 0.0 {
                        base.start_delay = *base
                            .definition_data
                            .as_ref()
                            .unwrap()
                            .downcast_ref::<f32>()
                            .unwrap();
                    }
                });
                self.creation.insert(
                    id,
                    EffectCreation::Sound {
                        sounds,
                        random_sound,
                        min_pitch,
                        max_pitch,
                        min_volume,
                        max_volume,
                        effect,
                    },
                );
                base
            }
        };
        definition.name = name.to_owned();
        self.register_at(id, definition);
        Ok(id)
    }
    fn resolve_inline_children(&mut self, children: &[String]) -> Result<Vec<i32>, String> {
        children.iter().map(|name| self.resolve_inline_child(name)).collect()
    }

    fn resolve_inline_child(&mut self, name: &str) -> Result<i32, String> {
        if let Some(id) = self.names.get(name) {
            return Ok(*id);
        }
        let source = crate::modding::patch_fields::inline_effect_source(name)
            .ok_or_else(|| format!("Unknown Effect '{name}'"))?;
        self.register_inline(name, &source)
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
            Some(EffectCreation::Sound {
                sounds,
                random_sound,
                min_pitch,
                max_pitch,
                min_volume,
                max_volume,
                effect: child,
            }) => {
                // SoundEffect overrides create: only an explicit init (for
                // instance by SeqEffect) copies the child's startDelay.
                let definition = &self.definitions[&spawn.effect];
                let sound = EffectSoundSpawn {
                    sounds,
                    random_sound,
                    x: spawn.x,
                    y: spawn.y,
                    min_pitch,
                    max_pitch,
                    min_volume,
                    max_volume,
                };
                if definition.start_delay > 0.0 {
                    timers.run(definition.start_delay, SimulationTask::EffectSound(sound));
                } else {
                    self.sound_events.push(sample_effect_sound(sound));
                }
                self.create_inner(
                    EffectSpawn {
                        effect: child,
                        ..spawn
                    },
                    camera,
                    headless,
                    enable_effects,
                    timers,
                    parent,
                );
                return true;
            }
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
        let mut bounds = Rect::default();
        let mut clip = Rect::default();
        bounds.set_centered(camera.x, camera.y, camera.width, camera.height);
        clip.set_centered_square(spawn.x, spawn.y, effect.clip);
        if !bounds.overlaps(clip) {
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
    pub fn play_delayed_sound(&mut self, sound: EffectSoundSpawn) {
        self.sound_events.push(sample_effect_sound(sound));
    }
    pub fn take_sound_events(&mut self) -> Vec<EffectSoundEvent> {
        std::mem::take(&mut self.sound_events)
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
        state.color.set(spawn.color);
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

fn sample_effect_sound(spawn: EffectSoundSpawn) -> EffectSoundEvent {
    let pitch = crate::arc::math::Mathf::random_range(spawn.min_pitch, spawn.max_pitch);
    let volume = crate::arc::math::Mathf::random_range(spawn.min_volume, spawn.max_volume);
    let sound = if spawn.random_sound {
        match spawn.sounds.as_slice() {
            [] => "none".to_owned(),
            sounds => {
                let index = crate::arc::math::Mathf::random_int_max(sounds.len() as i32 - 1);
                sounds[index as usize].clone()
            }
        }
    } else {
        spawn.sounds[0].clone()
    };
    EffectSoundEvent {
        sound,
        x: spawn.x,
        y: spawn.y,
        pitch,
        volume,
    }
}

// WrapEffect.init is called by an enclosing SeqEffect or an effect preview.
// Until then the wrapper keeps its own constructor and field values.
fn wrapped_effect(mut base: Effect, child: &Effect) -> Effect {
    base.definition_data = Some(Rc::new(child.clone()));
    base.initializer = Some(|effect| {
        let mut child = effect.definition_data.as_ref().unwrap().downcast_ref::<Effect>().unwrap().clone();
        child.init();
        effect.clip = child.clip;
        effect.lifetime = child.lifetime;
    });
    base
}

// Wrapped effects override create instead of rendering an entity of their own.
fn wrapper_renderer(
    _: &mut EffectContainer,
    _: &mut DrawList,
    _: &mut LightRenderer,
    _: &Lighting,
) {
}

#[cfg(test)]
mod sound_effect_tests {
    use super::*;
    use crate::io::json_reader::Jval;

    fn number(value: i64) -> Jval {
        Jval::Number(value.into())
    }

    fn sound_effect(start_delay: Option<i64>, child_delay: Option<i64>) -> Jval {
        let mut child = vec![
            ("type".into(), Jval::String("ParticleEffect".into())),
            ("lifetime".into(), number(20)),
            ("clip".into(), number(80)),
        ];
        if let Some(delay) = child_delay {
            child.push(("startDelay".into(), number(delay)));
        }
        let mut fields = vec![
            ("type".into(), Jval::String("SoundEffect".into())),
            ("sound".into(), Jval::String("shoot".into())),
            ("minPitch".into(), number(1)),
            ("maxPitch".into(), number(2)),
            ("minVolume".into(), number(1)),
            ("maxVolume".into(), number(3)),
            ("effect".into(), Jval::Object(child)),
        ];
        if let Some(delay) = start_delay {
            fields.push(("startDelay".into(), number(delay)));
        }
        Jval::Object(fields)
    }

    fn spawn(effect: i32) -> EffectSpawn {
        EffectSpawn {
            effect,
            x: 0.0,
            y: 0.0,
            rotation: 17.0,
            color: Color::WHITE,
            data: None,
            parent: None,
        }
    }

    #[test]
    fn sound_effect_creates_child_and_schedules_audio_at_its_start_delay() {
        let mut system = EffectSystem::new(crate::entities::draw_group::DrawGroup::new());
        let immediate = system
            .register_inline("inline-immediate", &sound_effect(None, None))
            .unwrap();
        let delayed = system
            .register_inline("inline-delayed", &sound_effect(None, Some(4)))
            .unwrap();
        system.definitions.get_mut(&delayed).unwrap().init();
        let camera = Viewport {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        };
        let timers = DelayQueue::new();

        assert!(system.create(spawn(immediate), camera, false, true, &timers, |_| None));
        let immediate_child = system.states.values().next().unwrap();
        assert_ne!(immediate_child.effect, immediate);
        assert_eq!(immediate_child.rotation, 17.0);
        assert_eq!(system.take_sound_events().len(), 1);
        assert!(timers.is_empty());

        assert!(system.create(spawn(delayed), camera, false, true, &timers, |_| None));
        assert_eq!(system.states.len(), 1);
        assert!(system.take_sound_events().is_empty());
        assert_eq!(timers.len(), 2);
        timers.begin_update(4.0);
        match timers.next_due().unwrap() {
            SimulationTask::EffectSound(sound) => system.play_delayed_sound(sound),
            _ => panic!("SoundEffect startDelay must schedule its sound event"),
        }
        timers.finish_task();
        match timers.next_due().unwrap() {
            SimulationTask::Effect(spawn) => system.add_delayed(spawn, |_| None),
            _ => panic!("SoundEffect must invoke its child Effect.create"),
        }
        timers.finish_task();
        timers.finish_update();
        assert_eq!(system.states.len(), 2);
        let event = system.take_sound_events().pop().unwrap();
        assert_eq!(event.sound, "shoot");
        assert_eq!((event.x, event.y), (0.0, 0.0));
        assert!((1.0..=2.0).contains(&event.pitch));
        assert!((1.0..=3.0).contains(&event.volume));

        let active_states = system.states.len();
        assert!(system.create(
            EffectSpawn {
                x: 1000.0,
                ..spawn(immediate)
            },
            camera,
            false,
            true,
            &timers,
            |_| None,
        ));
        assert_eq!(system.states.len(), active_states);
        assert_eq!(system.take_sound_events().len(), 1);

        assert!(!system.create(spawn(immediate), camera, true, true, &timers, |_| None));
        assert!(!system.create(spawn(immediate), camera, false, false, &timers, |_| None));
        assert!(system.take_sound_events().is_empty());
        assert!(timers.is_empty());

        let Jval::Object(mut fields) = sound_effect(None, None) else {
            unreachable!()
        };
        fields
            .iter_mut()
            .find(|(name, _)| name == "sound")
            .unwrap()
            .1 = Jval::Array(vec![
            Jval::String("shoot".into()),
            Jval::String("shootAlt".into()),
        ]);
        let random_sound = system
            .register_inline("inline-random-sound", &Jval::Object(fields))
            .unwrap();
        assert!(system.create(spawn(random_sound), camera, false, true, &timers, |_| None));
        let event = system.take_sound_events().pop().unwrap();
        assert!(event.sound == "shoot" || event.sound == "shootAlt");
    }
}
