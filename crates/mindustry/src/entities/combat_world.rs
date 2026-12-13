// Source: core/src/mindustry/entities/comp/BulletComp.java
// Source: core/src/mindustry/entities/bullet/BulletType.java
//! The shared live projectile store. World tiles/buildings remain owned by core::World.
use super::simulation_timers::{CombatTask, SimulationTask};
use super::{
    bullet::{
        BasicBulletType, Bullet, BulletBuilding, BulletContext, BulletDefinition, BulletTarget,
        BulletTile, BulletType,
    },
    damage,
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
use context::{CombatContext, CombatDrawQuery, SchedulingContext, SuppressionRuntime};

#[derive(Debug)]
pub enum CombatEvent {
    Created {
        id: EntityId,
        bullet_type: ContentId,
    },
    Removed {
        id: EntityId,
        bullet_type: ContentId,
        x: f32,
        y: f32,
        absorbed: bool,
    },
    EntityHit {
        entity: EntityId,
        bullet: EntityId,
        damage: f32,
        pierce_armor: bool,
        armor_multiplier: f32,
    },
    BuildingBulletDestroyed {
        building: EntityId,
        bullet: EntityId,
    },
    UnitBulletDestroyed {
        unit: EntityId,
        bullet: EntityId,
    },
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
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
        duration: f32,
    },
    UnitCollision {
        unit: EntityId,
        bullet: EntityId,
        x: f32,
        y: f32,
    },
    UnitSpawned {
        unit: EntityId,
        unit_type: crate::ctype::ContentRef,
        projectile_type: ContentId,
    },
}

#[derive(Clone)]
pub struct BulletSpawn {
    pub bullet_type: ContentId,
    pub team: TeamId,
    pub owner: Option<EntityId>,
    pub shooter: Option<EntityId>,
    pub owner_unit: Option<super::unit_ref::UnitRef>,
    pub shooter_unit: Option<super::unit_ref::UnitRef>,
    pub owner_building: Option<crate::world::BuildingRef>,
    pub shooter_building: Option<crate::world::BuildingRef>,
    pub owner_bullet: Option<super::entity_pool::EntityHandle>,
    pub shooter_bullet: Option<super::entity_pool::EntityHandle>,
    pub position: Vec2,
    pub angle: f32,
    pub damage: f32,
    pub damage_multiplier: f32,
    pub velocity_scale: f32,
    pub lifetime_scale: f32,
    pub owner_velocity: Option<Vec2>,
    pub aim: Vec2,
    pub aim_tile: Option<TilePosition>,
    pub mover: Option<Mover>,
    pub data_liquid: Option<crate::ctype::ContentRef>,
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
            owner_unit: None,
            shooter_unit: None,
            owner_building: None,
            shooter_building: None,
            owner_bullet: None,
            shooter_bullet: None,
            position: Vec2::new(x, y),
            angle,
            damage: -1.0,
            damage_multiplier: 1.0,
            velocity_scale: 1.0,
            lifetime_scale: 1.0,
            owner_velocity: None,
            aim: Vec2::new(-1.0, -1.0),
            aim_tile: None,
            mover: None,
            data_liquid: None,
            data_bullet: None,
            driver_data: None,
        }
    }
    fn child(parent: &Bullet, bullet_type: ContentId, x: f32, y: f32, angle: f32) -> Self {
        Self {
            owner: parent.owner,
            shooter: parent.shooter,
            owner_unit: parent.owner_unit.clone(),
            shooter_unit: parent.shooter_unit.clone(),
            owner_building: parent.owner_building.clone(),
            shooter_building: parent.shooter_building.clone(),
            owner_bullet: parent.owner_bullet.clone(),
            shooter_bullet: parent.shooter_bullet.clone(),
            damage_multiplier: parent.owner_damage_multiplier,
            ..Self::new(bullet_type, parent.team, x, y, angle)
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct BulletGroupRef(super::entity_pool::EntityHandle);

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
    // BulletType and Damage own distinct original reusable UnitDamageEvent instances.
    pub(crate) bullet_damage_event: crate::game::event_type::UnitDamageEvent,
    pub(crate) area_damage_event: crate::game::event_type::UnitDamageEvent,
    pub(crate) bullet_create_event: crate::game::event_type::BulletCreateEvent,
    pub headless: bool,
    pub special_bullets: Option<crate::content::bullets::Bullets>,
    pub environment: CombatEnvironment,
    group: super::sync_group::EntityReferenceGroup<BulletGroupRef>,
    retired: Vec<Bullet>,
    free_bullets: Vec<Bullet>,
    overflow: Vec<Bullet>,
    clearing: bool,
    pub bullet_tree: crate::arc::math::geom::QuadTree<super::entity_pool::EntityHandle>,
}
impl Default for CombatWorld {
    fn default() -> Self {
        Self {
            bullets: BTreeMap::new(),
            bullet_types: Vec::new(),
            events: Vec::new(),
            tile_damage_scratch: crate::arc::structs::IntFloatMap::new(),
            bullet_damage_event: crate::game::event_type::UnitDamageEvent::default(),
            area_damage_event: crate::game::event_type::UnitDamageEvent::default(),
            bullet_create_event: crate::game::event_type::BulletCreateEvent::default(),
            headless: false,
            special_bullets: None,
            environment: CombatEnvironment::default(),
            group: super::sync_group::EntityReferenceGroup::new(),
            retired: Vec::new(),
            free_bullets: Vec::new(),
            overflow: Vec::new(),
            clearing: false,
            bullet_tree: crate::arc::math::geom::QuadTree::new(
                crate::arc::math::geom::Rect::default(),
            ),
        }
    }
}
#[derive(Clone, Copy)]
pub struct CombatEnvironment {
    pub env: i32,
    pub fire: bool,
    pub network_client: bool,
    pub heat: f32,
    pub delta: f32,
    pub wave_team: TeamId,
}
impl Default for CombatEnvironment {
    fn default() -> Self {
        let rules = crate::game::Rules::default();
        Self {
            env: rules.env,
            fire: rules.fire,
            network_client: false,
            heat: 0.0,
            delta: 1.0,
            wave_team: rules.wave_team,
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
        if let Some(bullet) = self.bullets.get(&handle.id())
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
        if self.bullets.get(&id).is_some_and(|bullet| bullet.identity.ptr_eq(handle)) {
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
        if self.bullets.get(&id).is_some_and(|bullet| bullet.identity.ptr_eq(handle)) {
            return self.bullets.remove(&id).unwrap();
        }
        if let Some(key) = self.bullets.iter()
            .find_map(|(key, bullet)| bullet.identity.ptr_eq(handle).then_some(*key))
        {
            self.bullets.remove(&key).unwrap()
        } else if let Some(index) = self.retired.iter()
            .position(|bullet| bullet.identity.ptr_eq(handle))
        {
            self.retired.swap_remove(index)
        } else if let Some(index) = self.free_bullets.iter()
            .position(|bullet| bullet.identity.ptr_eq(handle))
        {
            self.free_bullets.swap_remove(index)
        } else {
            let index = self.overflow.iter()
                .position(|bullet| bullet.identity.ptr_eq(handle)).unwrap();
            self.overflow.swap_remove(index)
        }
    }
    pub fn initialize_unit_ranges(&mut self, mut lookup: impl FnMut(&crate::ctype::ContentRef) -> (f32, f32)) {
        let ranges: Vec<_> = self
            .bullet_types
            .iter()
            .map(|definition| {
                definition.range_with_units(&self.bullet_types, &mut |id| {
                    let (lifetime, speed) = lookup(id);
                    Some(lifetime * speed)
                })
            })
            .collect();
        for (definition, range) in self.bullet_types.iter_mut().zip(ranges) {
            definition.range = range;
        }
    }
    pub fn update_physics(&mut self, bounds: crate::arc::math::geom::Rect) {
        if self.bullet_tree.bounds != bounds {
            self.bullet_tree = crate::arc::math::geom::QuadTree::new(bounds);
        }
        let handles: Vec<_> = self.group.copy().into_iter().map(|entry| entry.0).collect();
        let bullets = &self.bullets;
        let retired = &self.retired;
        self.bullet_tree.fill(&handles, &mut |handle| {
            let bullet = bullets.get(&handle.id())
                .filter(|bullet| bullet.identity.ptr_eq(&handle))
                .or_else(|| bullets.values().chain(retired.iter())
                    .find(|bullet| bullet.identity.ptr_eq(&handle))).unwrap();
            let size = bullet.hit_size;
            crate::arc::math::geom::Rect::new(
                bullet.x - size / 2.0,
                bullet.y - size / 2.0,
                size,
                size,
            )
        });
        for handle in handles {
            self.captured_bullet_mut(&handle).update_last_position();
        }
        self.overflow
            .retain(|bullet| bullet.identity.reference_count() > 1);
    }
    pub fn bullet_ref(&self, id: EntityId) -> &Bullet {
        self.bullets
            .get(&id)
            .or_else(|| self.retired.iter().rev().find(|bullet| bullet.id == id))
            .unwrap()
    }
    pub fn bullet_ref_mut(&mut self, id: EntityId) -> &mut Bullet {
        if self.bullets.contains_key(&id) {
            self.bullets.get_mut(&id).unwrap()
        } else {
            self.retired.iter_mut().rev().find(|bullet| bullet.id == id).unwrap()
        }
    }
    pub fn intersect_bullets(&self, rect: crate::arc::math::geom::Rect) -> Vec<EntityId> {
        self.intersect_bullet_refs(rect).into_iter().map(|handle| handle.id()).collect()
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
    pub fn create_lightning_type(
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
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_lightning_type_with_detached(
            world,
            units,
            bullet_type,
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            None,
            None,
            frame,
        )
    }
    pub fn create_lightning_type_with_owner(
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
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_lightning_type_with_detached(
            world,
            units,
            bullet_type,
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            Some(owner),
            None,
            frame,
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
        let definition = &self.bullet_types[bullet_type as usize];
        let branch = super::lightning::LightningBranch {
            bullet_type,
            owner: None,
            owner_unit: None,
            owner_building: None,
            owner_bullet: None,
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            hitter: false,
            damage_multiplier: 1.0,
            collides_air: definition.collides_air,
            collides_ground: definition.collides_ground,
            pierce_cap: -1,
        };
        let mut context = CombatContext::new(self, world, units.reborrow(), frame);
        context.detached = detached;
        context.detached_building = detached_building;
        super::lightning::Lightning::create(&mut context, branch)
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
        let branch = super::lightning::LightningBranch {
            bullet_type: self.special_bullets.unwrap().damage_lightning,
            owner: None,
            owner_unit: None,
            owner_building: None,
            owner_bullet: None,
            team,
            color,
            damage,
            x,
            y,
            rotation,
            length,
            hitter: false,
            damage_multiplier: 1.0,
            collides_air: true,
            collides_ground: true,
            pierce_cap: -1,
        };
        let access = units.reborrow();
        let mut context = CombatContext::new(self, world, access, frame);
        context.detached = detached;
        super::lightning::Lightning::create(&mut context, branch)
    }
    pub fn set_environment(&mut self, rules: &crate::game::Rules, network_client: bool) {
        self.environment = CombatEnvironment {
            env: rules.env,
            fire: rules.fire,
            network_client,
            wave_team: rules.wave_team,
            ..self.environment
        };
    }
    pub fn set_environment_state(
        &mut self,
        state: &crate::game::GameState,
        delta: f32,
        network_client: bool,
    ) {
        self.set_environment(&state.rules.borrow(), network_client);
        self.environment.heat = state.env_attrs.get(crate::world::meta::Attribute::HEAT);
        self.environment.delta = delta;
    }
    pub fn register_liquid(&mut self, definition: super::bullet::LiquidBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_shrapnel(
        &mut self,
        definition: super::bullet::ShrapnelBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_continuous(
        &mut self,
        definition: super::bullet::ContinuousBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_continuous_laser(
        &mut self,
        definition: super::bullet::ContinuousLaserBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_continuous_flame(
        &mut self,
        definition: super::bullet::ContinuousFlameBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_empty(&mut self, definition: super::bullet::EmptyBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_interceptor(
        &mut self,
        definition: super::bullet::InterceptorBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_point(&mut self, definition: super::bullet::PointBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_point_laser(
        &mut self,
        definition: super::bullet::PointLaserBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_multi(&mut self, definition: super::bullet::MultiBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_sap(&mut self, definition: super::bullet::SapBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_emp(&mut self, definition: super::bullet::EmpBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_mass_driver(&mut self, definition: super::bullet::MassDriverBolt, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_rail(&mut self, definition: super::bullet::RailBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_explosion(
        &mut self,
        definition: super::bullet::ExplosionBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_flak(&mut self, definition: super::bullet::FlakBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_type(&mut self, definition: BulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_basic(&mut self, definition: BasicBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_bomb(&mut self, definition: super::bullet::BombBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_missile(&mut self, definition: super::bullet::MissileBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_laser_bolt(
        &mut self,
        definition: super::bullet::LaserBoltBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_artillery(
        &mut self,
        definition: super::bullet::ArtilleryBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_fire(&mut self, definition: super::bullet::FireBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_space_liquid(
        &mut self,
        definition: super::bullet::SpaceLiquidBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_lightning(
        &mut self,
        definition: super::bullet::LightningBulletType,
        registry: &crate::content::ContentRegistry,
    ) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_laser(&mut self, definition: super::bullet::LaserBulletType, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definition(definition.into(), registry)
    }
    pub fn register_definition(&mut self, definition: BulletDefinition, registry: &crate::content::ContentRegistry) -> ContentId {
        self.register_definitions(vec![definition], registry)[0]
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
    pub fn initialize_definitions(&mut self, mut unit_range: impl FnMut(&crate::ctype::ContentRef) -> f32, registry: &crate::content::ContentRegistry) {
        for id in 0..self.bullet_types.len() {
            self.initialize_definition(id, &mut unit_range, registry);
        }
    }
    /// DataPatcher.created and the dp content pass initialize only newly
    /// constructed definitions. Existing fragments keep their shared identity.
    pub(crate) fn initialize_definition(
        &mut self,
        id: usize,
        mut unit_range: impl FnMut(&crate::ctype::ContentRef) -> f32,
        registry: &crate::content::ContentRegistry,
    ) {
        let special = self.special_bullets.unwrap();
        if let Some(frag) = self.bullet_types[id].frag_bullet {
            self.bullet_types[frag as usize].keep_velocity = false;
            self.bullet_types[frag as usize].scale_keep_velocity = false;
        }
        if self.bullet_types[id].lightning_type.is_none() {
            self.bullet_types[id].lightning_type = Some(special.lightning_for(
                self.bullet_types[id].collides_air,
                self.bullet_types[id].collides_ground,
            ));
        }
        self.bullet_types[id].initialize(registry);
        let range = self.bullet_types[id]
            .range_with_units(&self.bullet_types, &mut |unit| Some(unit_range(unit)));
        self.bullet_types[id].range = range;
    }
    pub fn register_definitions(&mut self, definitions: Vec<BulletDefinition>, registry: &crate::content::ContentRegistry) -> Vec<ContentId> {
        let start = self.bullet_types.len();
        self.bullet_types.extend(definitions);
        for id in start..self.bullet_types.len() {
            self.bullet_types[id].initialize(registry);
            if self.bullet_types[id].lightning_type.is_none() {
                if let Some(special) = self.special_bullets {
                    self.bullet_types[id].lightning_type = Some(special.lightning_for(
                        self.bullet_types[id].collides_air,
                        self.bullet_types[id].collides_ground,
                    ));
                }
            }
        }
        for id in start..self.bullet_types.len() {
            if let Some(frag) = self.bullet_types[id].frag_bullet {
                self.bullet_types[frag as usize].keep_velocity = false;
                self.bullet_types[frag as usize].scale_keep_velocity = false;
            }
        }
        for id in start..self.bullet_types.len() {
            if matches!(self.bullet_types[id], BulletDefinition::Multi(_)) {
                let range =
                    self.bullet_types[id].range_with_units(&self.bullet_types, &mut |_| None);
                self.bullet_types[id].range = range;
            }
        }
        (start..self.bullet_types.len())
            .map(|id| id as ContentId)
            .collect()
    }
    pub fn create(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<EntityId>> {
        self.create_ref(world, spawn, units, frame).map(|bullet| bullet.map(|reference| reference.id()))
    }
    /// The original return allocation survives callbacks that change IDs or group membership.
    pub fn create_ref(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(world, spawn, units.reborrow(), frame, None, None)
    }
    pub fn create_with_units(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<EntityId>> {
        let access = units.reborrow();
        self.create_internal(world, spawn, access, frame, None, None)
            .map(|bullet| bullet.map(|reference| reference.id()))
    }
    pub fn create_net(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_net_internal(world, spawn, units, frame, None, None)
    }
    pub fn create_net_with_owner(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_net_internal(world, spawn, units, frame, Some(owner), None)
    }
    pub fn create_net_with_detached(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.create_net_internal(world, spawn, units, frame, detached, detached_building)
    }
    fn create_net_internal(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut super::Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        use crate::net::{rpc::RpcPacket, rpc_schema::RpcId};
        if frame.services.net.invokes_locally(RpcId::CreateBullet) {
            self.execute_create_bullet_body_internal(
                world,
                spawn.clone(),
                units,
                frame,
                detached.as_deref_mut(),
                detached_building.as_deref_mut(),
            )?;
        }
        if frame.services.net.transmits(RpcId::CreateBullet) {
            let packet = RpcPacket::new(RpcId::CreateBullet, |output| {
                output.write_i16(spawn.bullet_type)?;
                output.write_u8(spawn.team)?;
                output.write_f32(spawn.position.x)?;
                output.write_f32(spawn.position.y)?;
                output.write_f32(spawn.angle)?;
                output.write_f32(spawn.damage)?;
                output.write_f32(spawn.velocity_scale)?;
                output.write_f32(spawn.lifetime_scale)
            })?;
            frame.services.net.send_rpc(&packet)?;
        }
        Ok(())
    }
    pub fn execute_create_bullet_body(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.execute_create_bullet_body_internal(world, spawn, units, frame, None, None)
    }
    fn execute_create_bullet_body_internal(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut super::Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        if spawn.bullet_type == -1 {
            return Ok(());
        } // BulletType.createBullet's null type branch.
        let reference = self.create_internal(
            world,
            spawn,
            units.reborrow(),
            frame,
            detached.as_deref_mut(),
            detached_building.as_deref_mut(),
        )?;
        let mut event = self.bullet_create_event.clone();
        event.set(reference);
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
    pub fn create_ref_with_owner(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<super::entity_pool::EntityHandle>> {
        self.create_internal(world, spawn, units.reborrow(), frame, Some(owner), None)
    }
    pub fn create_with_owner(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<EntityId>> {
        self.create_internal(world, spawn, units.reborrow(), frame, Some(owner), None)
            .map(|bullet| bullet.map(|reference| reference.id()))
    }
    pub fn create_with_building(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut Building,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<EntityId>> {
        self.create_internal(world, spawn, units.reborrow(), frame, None, Some(owner))
            .map(|bullet| bullet.map(|reference| reference.id()))
    }
    pub fn create_with_detached(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<Option<EntityId>> {
        self.create_internal(
            world,
            spawn,
            units.reborrow(),
            frame,
            detached,
            detached_building,
        ).map(|bullet| bullet.map(|reference| reference.id()))
    }
    fn create_internal<'u>(
        &mut self,
        world: &mut World,
        mut spawn: BulletSpawn,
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
        {
            let access = &units;
            if spawn.owner_unit.is_none() && spawn.owner_building.is_none() && spawn.owner_bullet.is_none() {
                spawn.owner_unit = spawn
                    .owner
                    .and_then(|id| {
                        detached
                            .as_deref()
                            .filter(|unit| unit.id == id)
                            .or_else(|| access.unit(id))
                    })
                    .map(super::Unit::unit_ref);
            }
            if spawn.shooter_unit.is_none() && spawn.shooter_building.is_none() && spawn.shooter_bullet.is_none() {
                spawn.shooter_unit = spawn
                    .shooter
                    .and_then(|id| {
                        detached
                            .as_deref()
                            .filter(|unit| unit.id == id)
                            .or_else(|| access.unit(id))
                    })
                    .map(super::Unit::unit_ref);
            }
        }
        if let Some(reference) = &spawn.owner_unit {
            spawn.owner = Some(reference.id());
        }
        if let Some(reference) = &spawn.shooter_unit {
            spawn.shooter = Some(reference.id());
        }
        if spawn.owner_building.is_none() && spawn.owner_unit.is_none() && spawn.owner_bullet.is_none() {
            spawn.owner_building = spawn
                .owner
                .and_then(|id| {
                    detached_building
                        .as_deref()
                        .filter(|building| building.id == id)
                        .or_else(|| world.buildings.get(&id))
                })
                .map(Building::object_ref);
        }
        if spawn.shooter_building.is_none() && spawn.shooter_unit.is_none() && spawn.shooter_bullet.is_none() {
            spawn.shooter_building = spawn
                .shooter
                .and_then(|id| {
                    detached_building
                        .as_deref()
                        .filter(|building| building.id == id)
                        .or_else(|| world.buildings.get(&id))
                })
                .map(Building::object_ref);
        }
        if let Some(reference) = &spawn.owner_building {
            spawn.owner = Some(reference.id());
        }
        if let Some(reference) = &spawn.shooter_building {
            spawn.shooter = Some(reference.id());
        }
        if let Some(reference) = &spawn.owner_bullet {
            spawn.owner = Some(reference.id());
        }
        if let Some(reference) = &spawn.shooter_bullet {
            spawn.shooter = Some(reference.id());
        }
        if let Some(unit_type) = &definition.spawn_unit {
            if !frame.services.net.client() {
                let access = &mut units;
                let shooter_unit = spawn.shooter_unit.as_ref();
                let shooter_building = spawn.shooter_building.as_ref();
                let unit = access.spawn_projectile_ref(
                    unit_type,
                    spawn.team,
                    spawn.position.x,
                    spawn.position.y,
                    angle,
                    shooter_unit,
                    shooter_building,
                    detached.as_deref_mut(),
                    detached_building.as_deref_mut(),
                    &mut super::unit_creation::UnitCreateContext { world, frame },
                )?;
                self.events.push(CombatEvent::UnitSpawned {
                    unit: unit.id(),
                    unit_type: unit_type.clone(),
                    projectile_type: spawn.bullet_type,
                });
                self.notify_unit_spawn(world, access, frame, &unit)?;
            }
            if definition.kill_shooter {
                if spawn.owner.is_some() {
                    self.kill_owner(
                        world,
                        &mut units,
                        frame,
                        spawn.owner_unit.as_ref(),
                        spawn.owner_building.as_ref(),
                        detached.as_deref_mut(),
                        detached_building.as_deref_mut(),
                    )?;
                }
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
        let id = bullet.id;
        let reference = bullet.identity.clone();
        bullet.type_id = spawn.bullet_type;
        bullet.team = spawn.team;
        bullet.time = 0.0;
        bullet.owner = spawn.owner;
        bullet.shooter = spawn.shooter.or(spawn.owner);
        bullet.owner_unit = spawn.owner_unit;
        bullet.owner_building = spawn.owner_building;
        bullet.owner_bullet = spawn.owner_bullet;
        bullet.shooter_unit = if spawn.shooter.is_none() {
            bullet.owner_unit.clone()
        } else {
            spawn.shooter_unit
        };
        bullet.shooter_building = if spawn.shooter.is_none() {
            bullet.owner_building.clone()
        } else {
            spawn.shooter_building
        };
        bullet.shooter_bullet = if spawn.shooter.is_none() {
            bullet.owner_bullet.clone()
        } else {
            spawn.shooter_bullet
        };
        bullet.x = spawn.position.x;
        bullet.y = spawn.position.y;
        bullet.origin_x = bullet.x;
        bullet.origin_y = bullet.y;
        bullet.last_x = bullet.x;
        bullet.last_y = bullet.y;
        bullet.aim_x = spawn.aim.x;
        bullet.aim_y = spawn.aim.y;
        if !(spawn.aim.x == -1.0 && spawn.aim.y == -1.0) {
            bullet.aim_tile = spawn.aim_tile.or_else(|| {
                world
                    .tile_world(spawn.aim.x, spawn.aim.y)
                    .map(|tile| tile.pos())
            });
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
        if let Some(reference) = &bullet.owner_unit {
            let access = &units;
            let owner = access.resolve_ref(world, reference, detached.as_deref());
            spawn.damage_multiplier =
                owner.damage_multiplier * frame.state.rules.borrow().unit_damage(spawn.team);
        } else {
            if bullet.owner_building.is_some() {
                spawn.damage_multiplier = frame.state.rules.borrow().block_damage(spawn.team);
            }
        }
        bullet.damage = if spawn.damage < 0.0 {
            definition.damage
        } else {
            spawn.damage
        } * spawn.damage_multiplier;
        bullet.owner_damage_multiplier = spawn.damage_multiplier;
        bullet.building_damage_multiplier = definition.building_damage_multiplier;
        bullet.mover = spawn.mover;
        bullet.data_liquid = spawn.data_liquid;
        bullet.data_bullet = spawn.data_bullet;
        bullet.driver_data = spawn.driver_data;
        bullet.hit_size = definition.hit_size;
        if let Some(trail) = &mut bullet.trail {
            trail.clear();
        }
        let mut context = CombatContext::new(self, world, units, frame);
        context.detached = detached;
        context.detached_building = detached_building;
        let result = bullet.add(&definition, &mut context);
        if let Err(error) = result {
            context.combat.store_bullet(bullet);
            return Err(error);
        }
        if definition.keep_velocity {
            let owner_velocity = if let Some(reference) = &bullet.owner_unit {
                Some(
                    context
                        .units
                        .resolve_ref(context.world, reference, context.detached.as_deref())
                        .vel,
                )
            } else if let Some(reference) = &bullet.owner_bullet {
                Some(if reference.ptr_eq(&bullet.identity) {
                    bullet.vel
                } else {
                    context.combat.captured_bullet_ref(reference).vel
                })
            } else {
                spawn.owner_velocity
            };
            if let Some(velocity) = owner_velocity {
                let length = bullet.vel.len();
                bullet.vel.add(velocity);
                let new_length = bullet.vel.len();
                if definition.scale_keep_velocity && new_length > 0.0 {
                    bullet.lifetime *= (length / new_length).min(1.0);
                }
            }
        }
        self.store_bullet(bullet);
        self.events.push(CombatEvent::Created {
            id,
            bullet_type: spawn.bullet_type,
        });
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
                frame.state.rules.borrow().fog,
                reference,
                frame.services.registry,
            )?;
        }
        Ok(())
    }
    fn kill_owner(
        &mut self,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        owner_unit: Option<&super::unit_ref::UnitRef>,
        owner_building: Option<&crate::world::BuildingRef>,
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        if let Some(reference) = owner_unit {
            units.kill_ref(world, self, frame, reference, detached)?;
        } else if let Some(reference) = owner_building {
            crate::world::blocks::defense::block_unit_world::kill_building_ref(
                world,
                self,
                units,
                frame,
                reference,
                detached,
                detached_building,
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
                let mut context = SuppressionRuntime {
                    combat: self,
                    world,
                    units: super::UnitCombatAccess::new(units),
                    detached: None,
                    detached_building: None,
                    frame,
                };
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
                angle_random,
            } => {
                let bullet = self.captured_bullet_ref(&handle);
                if bullet.added && bullet.type_id == bullet_type {
                    let mut bullet = self.take_captured_bullet(&handle);
                    let definition = self.bullet_types[bullet_type as usize].clone();
                    let rotation = rotation + world.rng.range(angle_random);
                    let length = definition.lightning_length
                        + world.rng.random_int_max(definition.lightning_length_rand);
                    let damage = if definition.lightning_damage < 0.0 {
                        definition.damage
                    } else {
                        definition.lightning_damage
                    };
                    let mut context =
                        CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                    let result =
                        context.lightning(&mut bullet, &definition, damage, x, y, rotation, length);
                    self.store_bullet(bullet);
                    result?;
                }
            }
            CombatTask::Fragments {
                bullet: handle,
                bullet_type,
                x,
                y,
            } => {
                let definition = self.bullet_types[bullet_type as usize].clone();
                self.captured_frags(world, units, frame, &handle, &definition, x, y)?;
            }
        }
        Ok(())
    }
    fn captured_frags(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        handle: &super::entity_pool::EntityHandle,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) -> io::Result<()> {
        if let Some(frag_type) = definition.frag_bullet {
            let bullet = self.captured_bullet_ref(handle);
            if (definition.frag_on_absorb || !bullet.absorbed)
                && (definition.pierce_frag_cap < 0 || bullet.frags < definition.pierce_frag_cap)
            {
                for i in 0..definition.frag_bullets {
                    let length = world
                        .rng
                        .random(definition.frag_offset_min, definition.frag_offset_max);
                    let angle = self.captured_bullet_ref(handle).rotation()
                        + world.rng.range(definition.frag_random_spread / 2.0)
                        + definition.frag_angle
                        + definition.frag_spread * i as f32
                        - (definition.frag_bullets - 1) as f32 * definition.frag_spread / 2.0;
                    let velocity_scale = world
                        .rng
                        .random(definition.frag_velocity_min, definition.frag_velocity_max);
                    let lifetime_scale = world
                        .rng
                        .random(definition.frag_life_min, definition.frag_life_max);
                    let mut spawn = BulletSpawn::child(
                        self.captured_bullet_ref(handle),
                        frag_type,
                        x + Angles::trnsx(angle, length),
                        y + Angles::trnsy(angle, length),
                        angle,
                    );
                    spawn.velocity_scale = velocity_scale;
                    spawn.lifetime_scale = lifetime_scale;
                    // Do not detach the allocation: obtaining a fragment may reuse
                    // this very pooled parent, visible to the next loop iteration.
                    self.create_with_units(
                        world,
                        spawn,
                        &mut super::UnitCombatAccess::new(units),
                        frame,
                    )?;
                }
                self.captured_bullet_mut(handle).frags += 1;
            }
        }
        Ok(())
    }
    fn store_bullet(&mut self, bullet: Bullet) {
        if self.group.contains(&BulletGroupRef(bullet.identity.clone())) {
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
        let mut context = SuppressionRuntime {
            combat: self,
            world,
            units: units.reborrow(),
            detached: None,
            detached_building: None,
            frame,
        };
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
                let branch = super::lightning::LightningBranch {
                    bullet_type: self.special_bullets.unwrap().damage_lightning,
                    owner: None,
                    owner_unit: None,
                    owner_building: None,
                    owner_bullet: None,
                    team: crate::game::team::DERELICT,
                    color: crate::graphics::Pal::POWER,
                    damage: 3.0 + Mathf::pow(power, 0.35),
                    x,
                    y,
                    rotation,
                    length,
                    hitter: false,
                    damage_multiplier: 1.0,
                    collides_air: true,
                    collides_ground: true,
                    pierce_cap: -1,
                };
                let mut context =
                    CombatContext::new(self, world, super::UnitCombatAccess::new(units), frame);
                super::lightning::Lightning::create(&mut context, branch)?;
            }
            ExplosionTask::Fireball { x, y } => {
                // Call arguments consume RNG on clients too; generated Loc.server
                // dispatch executes the local body only on the server/offline.
                let angle = world.rng.random_max(360.0);
                let fireball = self.special_bullets.unwrap().fireball;
                let mut spawn =
                    BulletSpawn::new(fireball, crate::game::team::DERELICT, x, y, angle);
                spawn.damage = self.bullet_types[fireball as usize].damage;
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
                    &world.timers, "blockExplosionSmoke", effect_x, effect_y, 0.0,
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
    /// Damage.damage(..., scaled=true, source=null) used by logicExplosion.
    pub fn damage_area_scaled_with(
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
        self.damage_area_with_options(
            world, units, team, x, y, radius, amount, complete, air, ground, true,
            None, None, frame,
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
        detached: Option<&mut super::Unit>,
        detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.damage_area_with_options(
            world, units, team, x, y, radius, amount, complete, air, ground, false,
            detached, detached_building, frame,
        )
    }
    fn damage_area_with_options(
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
        scaled: bool,
        mut detached: Option<&mut super::Unit>,
        mut detached_building: Option<&mut Building>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let rectangle =
            crate::arc::math::geom::Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
        let targets = match team {
            Some(team) => units.enemy_units_in_rect(world, team, rectangle, detached.as_deref()),
            None => units.units_in_rect(world, None, rectangle, detached.as_deref()),
        };
        for reference in targets {
            let unit = units.resolve_ref(world, &reference, detached.as_deref());
            if Some(unit.team) == team
                || !unit.check_target(air, ground)
                || !unit.hittable(units.resolve_unit_type(unit.type_ref()))
                || !unit.within(x, y, radius + if scaled { unit.hit_size / 2.0 } else { 0.0 })
            {
                continue;
            }
            let distance = Mathf::dst(unit.x, unit.y, x, y);
            let distance = if scaled {
                (distance - units.resolve_unit_type(unit.type_ref()).hit_size / 2.0).max(0.0)
            } else {
                distance
            };
            units.damage_ref_frame(
                world,
                self,
                frame,
                &reference,
                damage::calculate_damage(distance, radius, amount),
                Some(1.0),
                true,
                detached.as_deref_mut(),
            )?;
            let unit = units.resolve_ref_mut(world, &reference, detached.as_deref_mut());
            let mut displacement = Vec2::new(unit.x - x, unit.y - y);
            let distance = displacement.len();
            displacement.set_length(
                (if radius > 0.0 {
                    1.0 - distance / radius
                } else {
                    1.0
                }) * 2.0
                    / unit.mass(),
            );
            unit.vel.add(displacement);
            if complete && amount >= 9999999.0 && unit.is_player() {
                frame.fire_trigger_with_detached(
                    world,
                    units,
                    self,
                    crate::game::event_type::Trigger::ExclusionDeath,
                    detached.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )?;
            }
        }
        if ground {
            if complete {
                let mut context = CombatContext::new(self, world, units.reborrow(), frame);
                context.detached = detached.as_deref_mut();
                context.detached_building = detached_building.as_deref_mut();
                damage::complete_damage(&mut context, team, x, y, radius, amount)?;
            } else {
                world.timers.run(
                    0.0,
                    SimulationTask::Combat(CombatTask::TileExplosion {
                        team,
                        source: None,
                        x: World::to_tile(x),
                        y: World::to_tile(y),
                        radius: radius / 8.0,
                        damage: amount,
                    }),
                );
            }
        }
        Ok(())
    }
    pub fn remove_bullet(
        &mut self,
        world: &mut World,
        id: EntityId,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let handle = self.bullet_ref(id).identity.clone();
        self.remove_captured_bullet(world, &handle, units, frame)
    }
    pub fn remove_captured_bullet(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.remove_captured_bullet_internal(world, handle, units.reborrow(), frame, None)
    }
    pub fn remove_captured_bullet_with_owner(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.remove_captured_bullet_internal(world, handle, units.reborrow(), frame, Some(owner))
    }
    fn remove_captured_bullet_internal<'u>(
        &mut self,
        world: &mut World,
        handle: &super::entity_pool::EntityHandle,
        units: super::UnitCombatAccess<'u>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&'u mut super::Unit>,
    ) -> io::Result<()> {
        if !self.captured_bullet_ref(handle).added {
            return Ok(());
        }
        let mut bullet = self.take_captured_bullet(handle);
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        let mut context = CombatContext::new(self, world, units, frame);
        context.detached = detached;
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
        self.update_internal(world, units, frame, delta)
    }
    fn update_internal(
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
            let id = bullet.id;
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            let snapshot = CollisionSnapshot {
                id,
                position: Vec2::new(bullet.x, bullet.y),
                last_position: Vec2::new(bullet.last_x, bullet.last_y),
                hit_size: bullet.hit_size,
            };
            let result = (|| -> io::Result<()> {
                let broadphase = world.collisions.update_collision_bounds(snapshot);
                let candidates = units.enemy_units_in_rect(world, bullet.team, broadphase, None);
                for reference in candidates {
                    let unit = units.resolve_ref(world, &reference, None);
                    let target_id = unit.id;
                    let other = CollisionSnapshot {
                        id: target_id,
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
                        id: bullet.id,
                        position: Vec2::new(bullet.x, bullet.y),
                        last_position: Vec2::new(bullet.last_x, bullet.last_y),
                        hit_size: bullet.hit_size,
                    };
                    let point = world.collisions.check_collision_point(current, other);
                    if !unit.hittable(units.resolve_unit_type(unit.type_ref()))
                        || !unit.check_target(definition.collides_air, definition.collides_ground)
                    {
                        continue;
                    }
                    let target = CombatContext::unit_snapshot(unit);
                    if !bullet.collides(&definition, target) {
                        continue;
                    }
                    if let Some(point) = point {
                        let mut context = CombatContext::new(
                            self,
                            world,
                            super::UnitCombatAccess::new(units),
                            frame,
                        );
                        context.hit_units.borrow_mut().insert(target_id, reference);
                        bullet.collision(&definition, &mut context, target, point.x, point.y)?;
                        super::damage_laser::LineDamageContext::unit_collision(
                            &mut context,
                            target_id,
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
    pub fn absorb(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.absorb_with_units(id, world, units, frame)
    }
    pub fn absorb_with_units(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.absorb_internal(id, world, units.reborrow(), frame, None, None)
    }
    pub fn absorb_with_owner(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        owner: &mut super::Unit,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.absorb_internal(id, world, units.reborrow(), frame, Some(owner), None)
    }
    pub fn absorb_with_building(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
        building: &mut Building,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        self.absorb_internal(id, world, units.reborrow(), frame, None, Some(building))
    }
    fn absorb_internal<'u>(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: super::UnitCombatAccess<'u>,
        frame: &mut UnitFrameContext<'_, '_>,
        detached: Option<&'u mut super::Unit>,
        detached_building: Option<&'u mut Building>,
    ) -> io::Result<()> {
        let handle = self.bullet_ref(id).identity.clone();
        let mut bullet = self.take_captured_bullet(&handle);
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
        world.draw_entities.remove(&super::draw_group::DrawEntity::Bullet(reference.clone()));
        bullet.added = false;
        world.entity_free_queue.queue_free(
            super::entity_pool::EntityPoolTask::Bullet(reference.clone()),
        );
        self.retired.push(bullet);
    }
    pub fn clear(&mut self, world: &mut World) {
        self.clearing = true;
        let group = self.group.clone();
        group.clear(|reference| self.clear_captured_bullet(world, &reference.0));
        self.bullet_tree.clear();
        self.clearing = false;
    }
    pub fn draw(
        &self,
        draw: &mut crate::graphics::draw::DrawList,
        regions: &impl crate::graphics::draw::RegionSource,
        lod: &crate::graphics::Lod,
        world: &World,
        units: &super::UnitWorld,
    ) {
        self.group.each(|reference| {
            self.draw_ref(&reference.0, draw, regions, lod, world, units);
        });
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
        let definition = &self.bullet_types[bullet.type_id as usize];
        draw.z = definition.layer;
        if definition.underwater {
            crate::graphics::Drawf::underwater(
                draw,
                crate::graphics::draw::UnderwaterDraw::Bullet(reference.clone()),
            );
        } else {
            self.draw_body_ref(reference, draw, regions, lod, world, units);
        }
        if !matches!(
            definition,
            BulletDefinition::Laser(_)
                | BulletDefinition::ContinuousLaser(_)
                | BulletDefinition::ContinuousFlame(_)
                | BulletDefinition::Sap(_)
        ) && definition.light_opacity > 0.0
            && definition.light_radius > 0.0
        {
            crate::graphics::Drawf::light_circle(
                draw,
                bullet.x,
                bullet.y,
                definition.light_radius,
                definition.light_color,
                definition.light_opacity,
            );
        }
        draw.reset();
    }
    /// BulletType.draw only, evaluated at each liquid cache layer. Unlike
    /// BulletComp.draw this does not restore type.layer or run drawLight.
    pub fn draw_body_ref(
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
        let endpoint = bullet.data_position.as_ref().map(|data| match data {
            super::comp::bullet_comp::BulletPositionData::Position(position) => *position,
            super::comp::bullet_comp::BulletPositionData::Unit(reference) => {
                let unit = units.resolve_ref(world, reference, None);
                Vec2::new(unit.x, unit.y)
            }
            super::comp::bullet_comp::BulletPositionData::Building(reference) => {
                let building = world.resolve_building_ref(units, reference, None);
                Vec2::new(building.x, building.y)
            }
        });
        definition.draw(
            bullet,
            draw,
            &|name| regions.has_region(name),
            &world.liquids,
            self.environment.heat,
            world.time,
            &mut query,
            regions,
            lod,
            endpoint,
        );
    }
    pub fn draw_trails(&self, draw: &mut crate::graphics::draw::DrawList) {
        for reference in self.group.copy() {
            let bullet = self.captured_bullet_ref(&reference.0);
            let definition = &self.bullet_types[bullet.type_id as usize];
            draw.z = definition.layer;
            definition.draw_trail(bullet, draw);
        }
        draw.reset();
    }
    pub fn draw_lights(
        &self,
        lights: &mut crate::graphics::light_renderer::LightRenderer,
        settings: &crate::graphics::light_renderer::Lighting,
    ) {
        for bullet in self.bullets.values() {
            let definition = &self.bullet_types[bullet.type_id as usize];
            if matches!(
                definition,
                BulletDefinition::Laser(_)
                    | BulletDefinition::ContinuousLaser(_)
                    | BulletDefinition::ContinuousFlame(_)
                    | BulletDefinition::Sap(_)
            ) {
                continue;
            }
            if definition.light_opacity > 0.0 && definition.light_radius > 0.0 {
                lights.add(
                    settings,
                    bullet.x,
                    bullet.y,
                    definition.light_radius,
                    definition.light_color,
                    definition.light_opacity,
                );
            }
        }
    }
}
