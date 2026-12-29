// Source: core/src/mindustry/entities/comp/BulletComp.java
// Source: core/src/mindustry/entities/bullet/BulletType.java
//! The shared live projectile store. World tiles/buildings remain owned by core::World.
use super::simulation_timers::{CombatTask, SimulationTask};
use super::{
    bullet::{
        Bullet, BulletBuilding, BulletContext, BulletDefinition, BulletOwner,
        BulletPositionData, BulletTarget, BulletTargetRef, BulletTile, BulletType,
    },
    damage,
    lightning::Lightning,
    mover::Mover,
};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Angles, Mathf, Vec2},
    core::{World, runtime_context::UnitFrameContext},
    world::Building,
};
use std::collections::BTreeMap;
use std::io;
mod context;
mod mass_driver;
pub(super) use context::CombatContext;
use context::{CombatDrawQuery, SchedulingContext};

/// Single-frame audio and screen effects. Gameplay callbacks use UnitFrameContext.
#[derive(Debug)]
pub enum CombatEvent {
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    SoundGlobal {
        name: String,
        pitch: f32,
        volume: f32,
        pan: f32,
    },
    /// Logic `playsound` with a numeric Sounds registry ID.
    SoundId {
        id: i32,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
        check_frame: bool,
    },
    SoundGlobalId {
        id: i32,
        pitch: f32,
        volume: f32,
        pan: f32,
        check_frame: bool,
    },
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
        duration: f32,
    },
    /// LExecutor's cutscene shake calls Renderer.shake without a world position.
    ShakeGlobal {
        intensity: f32,
        duration: f32,
    },
}

/// Arguments shared by Call.createBullet and BulletType.createBullet.
#[derive(Clone, Copy, Debug)]
pub struct CreateBullet {
    pub bullet_type: ContentId,
    pub team: TeamId,
    pub position: Vec2,
    pub angle: f32,
    pub damage: f32,
    pub velocity_scale: f32,
    pub lifetime_scale: f32,
}
impl CreateBullet {
    pub fn new(
        bullet_type: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        angle: f32,
        damage: f32,
        velocity_scale: f32,
        lifetime_scale: f32,
    ) -> Self {
        Self {
            bullet_type,
            team,
            position: Vec2::new(x, y),
            angle,
            damage,
            velocity_scale,
            lifetime_scale,
        }
    }
}

#[derive(Clone)]
pub struct BulletSpawn {
    pub bullet_type: ContentId,
    pub team: TeamId,
    owner: Option<BulletOwner>,
    pub(super) shooter: Option<BulletOwner>,
    pub position: Vec2,
    pub angle: f32,
    pub damage: f32,
    pub velocity_scale: f32,
    pub lifetime_scale: f32,
    pub aim: Vec2,
    pub aim_building: Option<crate::world::BuildingRef>,
    pub mover: Option<Mover>,
    pub data_liquid: Option<ContentId>,
    pub data_bullet: Option<super::entity_pool::EntityHandle>,
    pub driver_data: Option<
        std::rc::Rc<
            std::cell::RefCell<crate::world::blocks::distribution::mass_driver::DriverBulletData>,
        >,
    >,
}
impl BulletSpawn {
    pub fn new(bullet_type: ContentId, team: TeamId, x: f32, y: f32, angle: f32) -> Self {
        Self {
            bullet_type,
            team,
            owner: None,
            shooter: None,
            position: Vec2::new(x, y),
            angle,
            damage: -1.0,
            velocity_scale: 1.0,
            lifetime_scale: 1.0,
            aim: Vec2::new(-1.0, -1.0),
            aim_building: None,
            mover: None,
            data_liquid: None,
            data_bullet: None,
            driver_data: None,
        }
    }
    /// The owner-only overload passes the same object as the shooter.
    pub fn set_owner(&mut self, owner: Option<BulletOwner>) {
        self.shooter = owner.clone();
        self.owner = owner;
    }
    pub(crate) fn set_weapon_owner(&mut self, unit: &super::Unit) {
        use super::units::unit_controller::UnitControllerKind;
        self.owner = Some(unit.unit_ref().into());
        // An unowned missile passes null explicitly to spawnUnit.
        self.shooter = match &unit.controller {
            UnitControllerKind::Missile { shooter } => shooter.clone().map(BulletOwner::Unit),
            _ => self.owner.clone(),
        };
    }
    fn child(parent: &Bullet, bullet_type: ContentId, x: f32, y: f32, angle: f32) -> Self {
        Self {
            owner: parent.owner.clone(),
            shooter: parent.shooter.clone(),
            ..Self::new(bullet_type, parent.team, x, y, angle)
        }
    }
}

/// A callback can operate on the currently updating projectile, or capture
/// the pooled object and see any subsequent reuse when Time.run executes.
pub(super) enum BulletSource<'a> {
    Immediate(&'a mut Bullet),
    Captured(&'a super::entity_pool::EntityHandle),
}
impl BulletSource<'_> {
    pub(super) fn get<'a>(&'a self, combat: &'a CombatWorld) -> &'a Bullet {
        match self {
            Self::Immediate(bullet) => bullet,
            Self::Captured(handle) => combat.captured_bullet_ref(handle),
        }
    }
    fn increment_frags(self, combat: &mut CombatWorld) {
        let bullet = match self {
            Self::Immediate(bullet) => bullet,
            Self::Captured(handle) => combat.captured_bullet_mut(handle),
        };
        bullet.frags += 1;
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BulletGroupRef(pub(crate) super::entity_pool::EntityHandle);

impl super::sync_group::GroupEntity for BulletGroupRef {
    const MAPPING: bool = false;

    fn id(&self) -> EntityId {
        self.0.id()
    }
}

pub struct CombatWorld {
    pub bullets: BTreeMap<EntityId, Bullet>,
    pub bullet_types: Vec<BulletDefinition>,
    pub events: Vec<CombatEvent>,
    pub tile_damage_scratch: crate::arc::structs::IntFloatMap,
    pub special_bullets: Option<crate::content::bullets::Bullets>,
    pub environment: CombatEnvironment,
    pub(super) lightning: Lightning,
    pub(crate) group: super::sync_group::EntityReferenceGroup<BulletGroupRef>,
    retired: Vec<Bullet>,
    free_bullets: Vec<Bullet>,
    overflow: Vec<Bullet>,
    clearing: bool,
    pub bullet_tree: crate::arc::math::geom::QuadTree<super::entity_pool::EntityHandle>,
    /// Reused source sequence for the per-tick bullet quadtree rebuild.
    bullet_references: Vec<super::entity_pool::EntityHandle>,
}
impl Default for CombatWorld {
    fn default() -> Self {
        Self {
            bullets: BTreeMap::new(),
            bullet_types: Vec::new(),
            events: Vec::new(),
            tile_damage_scratch: crate::arc::structs::IntFloatMap::new(),
            special_bullets: None,
            environment: CombatEnvironment::default(),
            lightning: Lightning::default(),
            group: super::sync_group::EntityReferenceGroup::new(),
            retired: Vec::new(),
            free_bullets: Vec::new(),
            overflow: Vec::new(),
            clearing: false,
            bullet_tree: crate::arc::math::geom::QuadTree::new(
                crate::arc::math::geom::Rect::default(),
            ),
            bullet_references: Vec::new(),
        }
    }
}
#[derive(Clone, Copy)]
pub struct CombatEnvironment {
    pub heat: f32,
    pub delta: f32,
}
impl Default for CombatEnvironment {
    fn default() -> Self {
        Self {
            heat: 0.0,
            delta: 1.0,
        }
    }
}
impl CombatWorld {
    pub fn free_bullet(&mut self, handle: super::entity_pool::EntityHandle) {
        let mut bullet = self.take_captured_bullet(&handle);
        bullet.reset_generated();
        if self.free_bullets.len() < 5000 {
            self.free_bullets.push(bullet);
        } else {
            self.overflow.push(bullet);
        }
    }
    pub fn captured_bullet_ref(&self, handle: &super::entity_pool::EntityHandle) -> &Bullet {
        if let Some(bullet) = self
            .bullets
            .get(&handle.id())
            .filter(|bullet| bullet.identity.ptr_eq(handle))
        {
            return bullet;
        }
        self.bullets
            .values()
            .chain(self.retired.iter())
            .chain(self.free_bullets.iter())
            .chain(self.overflow.iter())
            .find(|bullet| bullet.identity.ptr_eq(handle))
            .unwrap()
    }
    pub fn captured_bullet_mut(
        &mut self,
        handle: &super::entity_pool::EntityHandle,
    ) -> &mut Bullet {
        let id = handle.id();
        if self
            .bullets
            .get(&id)
            .is_some_and(|bullet| bullet.identity.ptr_eq(handle))
        {
            return self.bullets.get_mut(&id).unwrap();
        }
        self.bullets
            .values_mut()
            .chain(self.retired.iter_mut())
            .chain(self.free_bullets.iter_mut())
            .chain(self.overflow.iter_mut())
            .find(|bullet| bullet.identity.ptr_eq(handle))
            .unwrap()
    }
    /// Transfer the body selected by allocation identity, even when another
    /// allocation has since taken the same numeric ID's current lookup slot.
    fn take_captured_bullet(&mut self, handle: &super::entity_pool::EntityHandle) -> Bullet {
        let id = handle.id();
        if self
            .bullets
            .get(&id)
            .is_some_and(|bullet| bullet.identity.ptr_eq(handle))
        {
            return self.bullets.remove(&id).unwrap();
        }
        if let Some(key) = self
            .bullets
            .iter()
            .find_map(|(key, bullet)| bullet.identity.ptr_eq(handle).then_some(*key))
        {
            self.bullets.remove(&key).unwrap()
        } else if let Some(index) = self
            .retired
            .iter()
            .position(|bullet| bullet.identity.ptr_eq(handle))
        {
            self.retired.swap_remove(index)
        } else if let Some(index) = self
            .free_bullets
            .iter()
            .position(|bullet| bullet.identity.ptr_eq(handle))
        {
            self.free_bullets.swap_remove(index)
        } else {
            let index = self
                .overflow
                .iter()
                .position(|bullet| bullet.identity.ptr_eq(handle))
                .unwrap();
            self.overflow.swap_remove(index)
        }
    }
    /// BulletType.copy() registers the copy at the next bullet ordinal.
    pub fn copy_definition(&mut self, id: ContentId) -> ContentId {
        self.allocate_definition(self.bullet_types[id as usize].clone())
    }
    pub fn update_physics(&mut self, bounds: crate::arc::math::geom::Rect) {
        if self.bullet_tree.bounds != bounds {
            self.bullet_tree = crate::arc::math::geom::QuadTree::new(bounds);
        }
        self.bullet_references.clear();
        self.group
            .copy_into_with(&mut self.bullet_references, |entry| entry.0.clone());
        let bullets = &self.bullets;
        let retired = &self.retired;
        self.bullet_tree
            .fill(&self.bullet_references, &mut |handle| {
                let bullet = bullets
                    .get(&handle.id())
                    .filter(|bullet| bullet.identity.ptr_eq(&handle))
                    .or_else(|| {
                        bullets
                            .values()
                            .chain(retired.iter())
                            .find(|bullet| bullet.identity.ptr_eq(&handle))
                    })
                    .unwrap();
                let size = bullet.hit_size;
                crate::arc::math::geom::Rect::new(
                    bullet.x - size / 2.0,
                    bullet.y - size / 2.0,
                    size,
                    size,
                )
            });
        for index in 0..self.bullet_references.len() {
            let handle = self.bullet_references[index].clone();
            self.captured_bullet_mut(&handle).update_last_position();
        }
        self.overflow
            .retain(|bullet| bullet.identity.reference_count() > 1);
    }

    pub fn intersect_bullet_refs(
        &self,
        rect: crate::arc::math::geom::Rect,
    ) -> Vec<super::entity_pool::EntityHandle> {
        self.bullet_tree.intersect(rect, &mut |handle| {
            let bullet = self.captured_bullet_ref(&handle);
            let size = bullet.hit_size;
            crate::arc::math::geom::Rect::new(
                bullet.x - size / 2.0,
                bullet.y - size / 2.0,
                size,
                size,
            )
        })
    }
    pub fn create_lightning(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        team: TeamId,
        color: crate::arc::graphics::Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_lightning_internal(
            world, units, None, team, color, damage, x, y, rotation, length, frame,
        )
    }

    pub fn create_lightning_type_with_detached(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        bullet_type: ContentId,
        team: TeamId,
        color: crate::arc::graphics::Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let mut context = CombatContext::new(self, world, units.reborrow(), frame);
        context.detached = detached;
        context.detached_building = detached_building;
        Lightning::create(
            &mut context, None, bullet_type, team, color, damage, x, y, rotation, length,
        )
    }
    pub(crate) fn create_lightning_internal(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        detached: Option<&mut super::Unit>,
        team: TeamId,
        color: crate::arc::graphics::Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_lightning_type_with_detached(
            world,
            units,
            self.special_bullets.unwrap().damage_lightning,
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            detached,
            None,
            frame,
        )
    }
    pub fn set_environment_state(&mut self, state: &crate::game::GameState, delta: f32) {
        self.environment.heat = state.env_attrs.get(crate::world::meta::Attribute::HEAT);
        self.environment.delta = delta;
    }

    /// BulletType's constructor registers the actual subclass before an anonymous
    /// initializer constructs children. No placeholder definition is inserted.
    pub fn allocate_definition(&mut self, definition: BulletDefinition) -> ContentId {
        let id = self.bullet_types.len() as ContentId;
        self.bullet_types.push(definition);
        id
    }
    pub fn allocate_definitions(&mut self, definitions: Vec<BulletDefinition>) -> Vec<ContentId> {
        definitions
            .into_iter()
            .map(|definition| self.allocate_definition(definition))
            .collect()
    }
    /// ContentLoader's ordered init pass, after every constructor/initializer ran.
    pub fn initialize_definitions(&mut self, mut unit_range: impl FnMut(ContentId) -> f32) {
        self.initialize_definitions_from(0, |unit| Some(unit_range(unit)));
    }
    /// DataPatcher appends definitions to an already initialized content table.
    pub(crate) fn initialize_definitions_from(
        &mut self,
        start: usize,
        mut unit_range: impl FnMut(ContentId) -> Option<f32>,
    ) {
        for id in start..self.bullet_types.len() {
            if let Some(frag) = self.bullet_types[id].frag_bullet {
                self.bullet_types[frag as usize].keep_velocity = false;
                self.bullet_types[frag as usize].scale_keep_velocity = false;
            }
            if self.bullet_types[id].lightning_type.is_none() {
                let definition = &mut self.bullet_types[id];
                definition.lightning_type = self.special_bullets.map(|special| {
                    special.lightning_for(definition.collides_air, definition.collides_ground)
                });
            }
            let range = self.bullet_types[id].range_with_units(&self.bullet_types, &mut unit_range);
            self.bullet_types[id].initialize(range);
        }
    }
    /// Content.load runs after init and postInit, on clients only.
    pub fn load_definitions_from(&mut self, start: usize) {
        for definition in &mut self.bullet_types[start..] {
            definition.load();
        }
    }
    pub fn create(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(world, spawn, units.reborrow(), frame, None, None)
    }

    pub fn create_net(
        &mut self,
        world: &mut World,
        spawn: CreateBullet,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        crate::net::call::create_bullet(world, units, self, frame, spawn, None, None)
    }
    pub fn create_net_with_detached(
        &mut self,
        world: &mut World,
        spawn: CreateBullet,
        units: &mut super::UnitCombatAccess<'_>,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        crate::net::call::create_bullet(
            world, units, self, frame, spawn, detached, detached_building,
        )
    }
    pub fn execute_create_bullet_body(
        &mut self,
        world: &mut World,
        spawn: CreateBullet,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut super::Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        if spawn.bullet_type == -1 {
            return Ok(());
        }
        let bullet = self.create_internal(
            world,
            BulletSpawn {
                damage: spawn.damage,
                velocity_scale: spawn.velocity_scale,
                lifetime_scale: spawn.lifetime_scale,
                ..BulletSpawn::new(
                    spawn.bullet_type,
                    spawn.team,
                    spawn.position.x,
                    spawn.position.y,
                    spawn.angle,
                )
            },
            units.reborrow(),
            frame,
            detached.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        let mut event = crate::game::event_type::BulletCreateEvent::default();
        event.set(bullet);
        frame.fire_combat_event(
            world,
            units,
            self,
            &mut event,
            detached,
            detached_building,
            None,
        )
    }
    pub fn create_with_owner(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(world, spawn, units.reborrow(), frame, Some(owner), None)
    }
    pub fn create_with_building(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut Building,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(world, spawn, units.reborrow(), frame, None, Some(owner))
    }
    pub fn create_with_detached(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(
            world,
            spawn,
            units.reborrow(),
            frame,
            detached,
            detached_building,
        )
    }
    fn create_internal<'u>(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        mut units: super::UnitCombatAccess<'u>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&'u mut super::Unit>,
        mut detached_building: Option<&'u mut Building>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        let definition = self.bullet_types[spawn.bullet_type as usize].clone();
        if let BulletDefinition::Multi(multi) = &definition {
            return multi.create(&spawn, |child| {
                self.create_internal(
                    world,
                    child,
                    units.reborrow(),
                    frame,
                    detached.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )
            });
        }
        let mut angle =
            spawn.angle + definition.angle_offset + world.rng.range(definition.random_angle_offset);
        if !Mathf::chance(&mut world.rng, definition.create_chance as f64) {
            return Ok(None);
        }
        if definition.ignore_spawn_angle {
            angle = 0.0;
        }
        if let Some(unit_type) = definition.spawn_unit {
            if !frame.services.net.client() {
                let reference = units.spawn_projectile(
                    unit_type,
                    &spawn,
                    angle,
                    detached.as_deref_mut(),
                    detached_building.as_deref_mut(),
                    &mut super::unit_creation::UnitCreateContext { world, frame },
                )?;
                self.notify_unit_spawn(world, &units, frame, &reference)?;
            }
            if definition.kill_shooter {
                let mut context = CombatContext::new(self, world, units, frame);
                context.detached = detached;
                context.detached_building = detached_building;
                context.kill_owner(spawn.owner.as_ref())?;
            }
            return Ok(None);
        }
        let mut bullet = match self.free_bullets.pop() {
            Some(bullet) => bullet,
            None => Bullet::new(
                super::entity_group::next_id(),
                spawn.bullet_type,
                spawn.team,
            ),
        };
        bullet.type_id = spawn.bullet_type;
        bullet.team = spawn.team;
        bullet.time = 0.0;
        bullet.owner = spawn.owner.clone();
        bullet.shooter = spawn.shooter.or_else(|| spawn.owner.clone());
        bullet.x = spawn.position.x;
        bullet.y = spawn.position.y;
        bullet.origin_x = bullet.x;
        bullet.origin_y = bullet.y;
        bullet.last_x = bullet.x;
        bullet.last_y = bullet.y;
        bullet.aim_x = spawn.aim.x;
        bullet.aim_y = spawn.aim.y;
        if !(spawn.aim.x == -1.0 && spawn.aim.y == -1.0) {
            bullet.aim_tile = match &spawn.aim_building {
                Some(reference) => world
                    .resolve_building_ref_with_detached(
                        units.world,
                        reference,
                        detached_building.as_deref().as_slice(),
                        detached.as_deref().as_slice(),
                        &[],
                    )
                    .tile_ref_opt()
                    .cloned(),
                None => world
                    .tile_world(spawn.aim.x, spawn.aim.y)
                    .map(|tile| tile.object_ref()),
            };
        }
        let velocity_random = if definition.velocity_scale_rand_min != 1.0
            || definition.velocity_scale_rand_max != 1.0
        {
            world.rng.random(
                definition.velocity_scale_rand_min,
                definition.velocity_scale_rand_max,
            )
        } else {
            1.0
        };
        bullet.init_vel(
            angle,
            definition.speed * spawn.velocity_scale * velocity_random,
        );
        let life_random =
            if definition.life_scale_rand_min != 1.0 || definition.life_scale_rand_max != 1.0 {
                world.rng.random(
                    definition.life_scale_rand_min,
                    definition.life_scale_rand_max,
                )
            } else {
                1.0
            };
        bullet.lifetime = definition.lifetime * spawn.lifetime_scale * life_random;
        let mut context = CombatContext::new(self, world, units, frame);
        context.detached = detached;
        context.detached_building = detached_building;
        bullet.damage = if spawn.damage < 0.0 {
            definition.damage
        } else {
            spawn.damage
        } * context.damage_multiplier(&bullet);
        bullet.building_damage_multiplier = definition.building_damage_multiplier;
        bullet.mover = spawn.mover;
        bullet.data_liquid = spawn.data_liquid;
        bullet.data_bullet = spawn.data_bullet;
        bullet.driver_data = spawn.driver_data;
        bullet.hit_size = definition.hit_size;
        if let Some(trail) = &mut bullet.trail {
            trail.clear();
        }
        let result = bullet.add(&definition, &mut context);
        if let Err(error) = result {
            context.combat.store_bullet(bullet);
            return Err(error);
        }
        // Bullet.add may change bullet.owner; keepVelocity uses create's original owner.
        if definition.keep_velocity && let Some(BulletOwner::Unit(reference)) = &spawn.owner {
            let owner = context
                .units
                .resolve_ref(context.world, reference, context.detached.as_deref());
            let length = bullet.vel.len();
            bullet.vel.add(owner.vel);
            if definition.scale_keep_velocity {
                let new_length = bullet.vel.len();
                if new_length > 0.0 {
                    bullet.lifetime *= Mathf::min(1.0, length / new_length);
                }
            }
        }
        let reference = bullet.identity.clone();
        self.store_bullet(bullet);
        Ok(Some(reference))
    }
    fn notify_unit_spawn(
        &mut self,
        world: &World,
        units: &super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &super::unit_ref::UnitRef,
    ) -> io::Result<()> {
        if frame.services.net.server() {
            crate::net::call::unit_spawn_parts(
                frame.services.net,
                world,
                units.world,
                frame.state.rules.fog,
                reference,
                frame.services.registry,
            )?;
        }
        Ok(())
    }
    /// Executed by Logic's one Arc Time.run queue, in original insertion order.
    pub fn run_task(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        task: CombatTask,
    ) -> io::Result<()> {
        match task {
            CombatTask::Suppression(task) => {
                let mut context =
                    CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                super::damage_suppression::run_particle(&mut context, task);
            }
            CombatTask::Explosion(task) => self.run_explosion_task(world, units, frame, task)?,
            CombatTask::Flak { bullet: handle } => {
                let bullet = self.captured_bullet_mut(&handle);
                if bullet.fdata < 0.0 {
                    bullet.time = bullet.lifetime;
                }
            }
            CombatTask::TileExplosion {
                team,
                source,
                x,
                y,
                radius,
                damage,
            } => {
                let mut scratch = std::mem::take(&mut self.tile_damage_scratch);
                let mut context =
                    CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                let result = damage::tile_damage(
                    &mut context,
                    &mut scratch,
                    team,
                    x,
                    y,
                    radius,
                    damage,
                    source,
                );
                context.combat.tile_damage_scratch = scratch;
                result?;
            }
            CombatTask::LaserLightning {
                bullet: handle,
                bullet_type,
                x,
                y,
                rotation,
            } => {
                let bullet = self.captured_bullet_ref(&handle);
                if bullet.added
                    && bullet.type_id == bullet_type
                    && let BulletDefinition::Laser(definition) =
                        self.bullet_types[bullet_type as usize].clone()
                {
                    let rotation = rotation + world.rng.range(definition.lightning_angle_rand);
                    let length = definition.lightning_length
                        + world.rng.random_int_max(definition.lightning_length_rand);
                    let damage = if definition.lightning_damage < 0.0 {
                        definition.damage
                    } else {
                        definition.lightning_damage
                    };
                    let mut context =
                        CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                    Lightning::from_bullet(
                        &mut context,
                        BulletSource::Captured(&handle),
                        definition.lightning_color,
                        damage,
                        x,
                        y,
                        rotation,
                        length,
                    )?;
                }
            }
            CombatTask::Fragments {
                bullet: handle,
                bullet_type,
                x,
                y,
            } => {
                let definition = self.bullet_types[bullet_type as usize].clone();
                let mut context =
                    CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                context.create_frags(&definition, x, y, BulletSource::Captured(&handle))?;
            }
        }
        Ok(())
    }

    fn store_bullet(&mut self, bullet: Bullet) {
        if self
            .group
            .contains(&BulletGroupRef(bullet.identity.clone()))
        {
            if let Some(previous) = self.bullets.insert(bullet.id, bullet) {
                self.retired.push(previous);
            }
        } else {
            self.retired.push(bullet);
        }
    }
    pub fn apply_suppression(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
        reload: f32,
        max_delay: f32,
        apply_particle_chance: f32,
        source: super::damage_suppression::SuppressionSource,
        color: crate::arc::graphics::Color,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let mut context = CombatContext::new(self, world, units.reborrow(), frame);
        super::damage_suppression::apply_suppression(
            &mut context,
            team,
            x,
            y,
            range,
            reload,
            max_delay,
            apply_particle_chance,
            source,
            color,
        );
    }
    pub fn dynamic_explosion(
        &mut self,
        world: &mut World,
        x: f32,
        y: f32,
        flammability: f32,
        explosiveness: f32,
        power: f32,
        radius: f32,
        damage: bool,
        fire: bool,
        ignore_team: Option<TeamId>,
        explosion_fx: &str,
        base_shake: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        super::dynamic_explosion::dynamic_explosion(
            &mut SchedulingContext {
                combat: self,
                world,
                frame,
            },
            x,
            y,
            flammability,
            explosiveness,
            power,
            radius,
            damage,
            fire,
            ignore_team,
            explosion_fx,
            base_shake,
        );
    }
    fn run_explosion_task(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        task: super::dynamic_explosion::ExplosionTask,
    ) -> io::Result<()> {
        use super::dynamic_explosion::ExplosionTask;
        match task {
            ExplosionTask::Lightning {
                x,
                y,
                power,
                length,
            } => {
                let rotation = world.rng.random_max(360.0);
                let length = length + world.rng.range_int(2);
                self.create_lightning(
                    world,
                    &mut super::UnitCombatAccess::new(units),
                    crate::game::team::DERELICT,
                    crate::graphics::Pal::POWER,
                    3.0 + Mathf::pow(power, 0.35),
                    x,
                    y,
                    rotation,
                    length,
                    frame,
                )?;
            }
            ExplosionTask::Fireball { x, y } => {
                // Call arguments consume RNG on clients too; generated Loc.server
                // dispatch executes the local body only on the server/offline.
                let angle = world.rng.random_max(360.0);
                let fireball = self.special_bullets.unwrap().fireball;
                let spawn = CreateBullet::new(
                    fireball,
                    crate::game::team::DERELICT,
                    x,
                    y,
                    angle,
                    self.bullet_types[fireball as usize].damage,
                    1.0,
                    1.0,
                );
                self.create_net(
                    world,
                    spawn,
                    &mut super::UnitCombatAccess::new(units),
                    frame,
                )?;
            }
            ExplosionTask::Wave {
                x,
                y,
                radius,
                explosiveness,
                damage,
                wave,
                waves,
                ignore_team,
            } => {
                let absorbed = if let Some(team) = ignore_team {
                    let shields = world.block_indexer.enemy_flagged(
                        team,
                        crate::world::meta::BlockFlag::Shield,
                        frame.state,
                    );
                    crate::world::blocks::defense::runtime::DefenseRuntime::absorb_explosion_candidates(
                        world, &shields, x, y, damage, frame,
                    )
                } else {
                    false
                };
                if !absorbed {
                    self.damage_area(
                        world,
                        &mut super::UnitCombatAccess::new(units),
                        ignore_team,
                        x,
                        y,
                        Mathf::clamp_range(radius + explosiveness, 0.0, 50.0)
                            * ((wave as f32 + 1.0) / waves as f32),
                        damage,
                        frame,
                    )?;
                }
                let effect_x = x + world.rng.range(radius);
                let effect_y = y + world.rng.range(radius);
                frame.emit_plain_effect(
                    &world.timers,
                    "blockExplosionSmoke",
                    effect_x,
                    effect_y,
                    0.0,
                    crate::arc::graphics::Color::WHITE,
                );
            }
        }
        Ok(())
    }
    /// Damage.damage(team, x, y, radius, damage, false), without a Bullet source.
    pub fn damage_area(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        radius: f32,
        amount: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.damage_area_with(
            world, units, team, x, y, radius, amount, false, true, true, frame,
        )
    }
    pub fn damage_area_with(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        radius: f32,
        amount: f32,
        complete: bool,
        air: bool,
        ground: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.damage_area_with_detached(
            world, units, team, x, y, radius, amount, complete, air, ground, None, None, frame,
        )
    }
    pub fn damage_area_with_detached(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        team: Option<TeamId>,
        x: f32,
        y: f32,
        radius: f32,
        amount: f32,
        complete: bool,
        air: bool,
        ground: bool,
        mut detached: Option<&mut super::Unit>,
        mut detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let mut context = CombatContext::new(self, world, units.reborrow(), frame);
        context.detached = detached.as_deref_mut();
        context.detached_building = detached_building.as_deref_mut();
        context.damage_area(team, x, y, radius, amount, complete, air, ground, false, None, 1.0)
    }

    pub fn remove_captured_bullet(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.remove_captured_bullet_detached(world, handle, units.reborrow(), frame, None, None)
    }
    pub(crate) fn remove_captured_bullet_detached<'u>(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: super::UnitCombatAccess<'u>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&'u mut super::Unit>,
        detached_building: Option<&'u mut Building>,
    ) -> io::Result<()> {
        if !self.captured_bullet_ref(handle).added {
            return Ok(());
        }
        let mut bullet = self.take_captured_bullet(handle);
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        let mut context = CombatContext::new(self, world, units, frame);
        context.detached = detached;
        context.detached_building = detached_building;
        let result = bullet.remove(&definition, &mut context);
        self.store_bullet(bullet);
        result
    }
    pub fn update_with_units(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        self.group.begin_update();
        while let Some(reference) = self.group.next_update() {
            let mut bullet = self.take_captured_bullet(&reference.0);
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            let result = (|| -> io::Result<()> {
                let mut context =
                    CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                bullet.update(&definition, &mut context, delta)?;
                let mut timed = super::comp::TimedComp {
                    time: bullet.time,
                    lifetime: bullet.lifetime,
                };
                let expired = timed.update(delta);
                bullet.time = timed.time;
                if expired {
                    bullet.remove(&definition, &mut context)?;
                }
                Ok(())
            })();
            self.store_bullet(bullet);
            result?;
        }
        self.collide_units(world, units, frame)?;
        units.flush_deaths(world, self, frame)
    }
    fn collide_units(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        use super::entity_collisions::CollisionSnapshot;
        self.group.begin_update();
        while let Some(reference) = self.group.next_update() {
            let mut bullet = self.take_captured_bullet(&reference.0);
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            let snapshot = CollisionSnapshot {
                position: Vec2::new(bullet.x, bullet.y),
                last_position: Vec2::new(bullet.last_x, bullet.last_y),
                hit_size: bullet.hit_size,
            };
            let result = (|| -> io::Result<()> {
                let broadphase = world.collisions.update_collision_bounds(snapshot);
                let candidates = units.enemy_units_in_rect(world, bullet.team, broadphase, None);
                for reference in candidates {
                    let unit = units.resolve_ref(world, &reference, None);
                    let other = CollisionSnapshot {
                        position: Vec2::new(unit.x, unit.y),
                        last_position: Vec2::new(unit.hitbox.last_x, unit.hitbox.last_y),
                        hit_size: unit.hit_size,
                    };
                    let target_bounds = world.collisions.candidate_hitbox(other);
                    if !world
                        .collisions
                        .current_collision_bounds()
                        .overlaps(target_bounds)
                    {
                        continue;
                    }
                    let current = CollisionSnapshot {
                        position: Vec2::new(bullet.x, bullet.y),
                        last_position: Vec2::new(bullet.last_x, bullet.last_y),
                        hit_size: bullet.hit_size,
                    };
                    let point = world.collisions.check_collision_point(current, other);
                    if !bullet.collides(&definition, unit)
                        || !unit.hittable(units.unit_type(unit.type_id))
                    {
                        continue;
                    }
                    if let Some(point) = point {
                        let mut context = CombatContext::new(
                            self,
                            world,
                            super::UnitCombatAccess::new(units),
                            frame,
                        );
                        bullet.collision(&definition, &mut context, &reference, point.x, point.y)?;
                        super::damage_laser::LineDamageContext::unit_collision(
                            &mut context,
                            &reference,
                            &mut bullet,
                            point.x,
                            point.y,
                        )?;
                        if !bullet.added {
                            break;
                        }
                    }
                }
                Ok(())
            })();
            self.store_bullet(bullet);
            result?;
        }
        Ok(())
    }

    pub fn absorb_with_owner(
        &mut self,
        handle: &super::entity_pool::EntityHandle,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.absorb_captured_bullet_detached(
            world, handle, units.reborrow(), frame, Some(owner), None,
        )
    }

    pub(crate) fn absorb_captured_bullet_detached<'u>(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: super::UnitCombatAccess<'u>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&'u mut super::Unit>,
        detached_building: Option<&'u mut Building>,
    ) -> io::Result<()> {
        let mut bullet = self.take_captured_bullet(handle);
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        let mut context = CombatContext::new(self, world, units, frame);
        context.detached = detached;
        context.detached_building = detached_building;
        let result = bullet.absorb(&definition, &mut context);
        self.store_bullet(bullet);
        result
    }
    /// Generated Bullet.remove while Groups.clear suppresses component callbacks.
    pub fn clear_captured_bullet(
        &mut self,
        world: &mut World,
        reference: &super::entity_pool::EntityHandle,
    ) {
        if !self.captured_bullet_ref(reference).added {
            return;
        }
        let mut bullet = self.take_captured_bullet(reference);
        self.group.remove(&BulletGroupRef(reference.clone()));
        world
            .draw_entities
            .remove(&super::draw_group::DrawEntity::Bullet(reference.clone()));
        bullet.added = false;
        world
            .entity_free_queue
            .queue_free(super::entity_pool::EntityPoolTask::Bullet(
                reference.clone(),
            ));
        self.retired.push(bullet);
    }
    pub fn clear(&mut self, world: &mut World) {
        self.clearing = true;
        let group = self.group.clone();
        group.clear(|reference| self.clear_captured_bullet(world, &reference.0));
        self.bullet_tree.clear();
        self.clearing = false;
    }

    /// Draw the same allocation retained in Groups.draw; the caller performs
    /// EntityGroup.draw's camera clipping before dispatching this method.
    pub fn draw_ref(
        &self,
        reference: &super::entity_pool::EntityHandle,
        draw: &mut crate::graphics::draw::DrawList,
        regions: &impl crate::graphics::draw::RegionSource,
        lod: &crate::graphics::Lod,
        world: &World,
        units: &super::UnitWorld,
    ) {
        let bullet = self.captured_bullet_ref(reference);
        let mut query = CombatDrawQuery { world, units };
        let definition = &self.bullet_types[bullet.type_id as usize];
        draw.z = definition.layer;
        let endpoint = bullet.data_position.as_ref().map(|data| match data {
            BulletPositionData::Position(position) => *position,
            BulletPositionData::Target(BulletTargetRef::Unit(reference)) => {
                let unit = units.resolve_ref(world, reference, None);
                Vec2::new(unit.x, unit.y)
            }
            BulletPositionData::Target(BulletTargetRef::Building(reference)) => {
                let building = world.resolve_building_ref(units, reference, None);
                Vec2::new(building.x, building.y)
            }
        });
        // BulletComp.draw wraps only type.draw in Drawf.underwater when the
        // definition opts in.  The command marker is expanded by
        // FloorRenderer after every floor layer is known; drawLight stays in
        // the normal world pass exactly like the Java implementation.
        let mut draw_type = |draw: &mut crate::graphics::DrawList| {
            definition.draw(
                bullet,
                draw,
                &world.liquids,
                self.environment.heat,
                world.time,
                &mut query,
                regions,
                lod,
                endpoint,
            );
        };
        if definition.underwater {
            crate::graphics::Drawf::underwater(draw, draw_type);
        } else {
            draw_type(draw);
        }
        definition.draw_light(bullet, draw);
        draw.reset();
    }
}
