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
    core::World,
    world::Building,
};
use std::collections::BTreeMap;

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
    Effect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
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
    Shake {
        x: f32,
        y: f32,
        intensity: f32,
        duration: f32,
    },
    Lightning {
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        lines: Vec<Vec2>,
    },
    EffectNumber {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        data: f32,
    },
    UnitCollision {
        unit: EntityId,
        bullet: EntityId,
        x: f32,
        y: f32,
    },
    UnitSpawned {
        unit: EntityId,
        unit_type: ContentId,
        projectile_type: ContentId,
    },
    TrailFade {
        x: f32,
        y: f32,
        width: f32,
        color: crate::arc::graphics::Color,
        trail: crate::graphics::Trail,
    },
}

#[derive(Clone)]
pub struct BulletSpawn {
    pub bullet_type: ContentId,
    pub team: TeamId,
    pub owner: Option<EntityId>,
    pub shooter: Option<EntityId>,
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
    pub data_liquid: Option<ContentId>,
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
            damage_multiplier: 1.0,
            velocity_scale: 1.0,
            lifetime_scale: 1.0,
            owner_velocity: None,
            aim: Vec2::new(-1.0, -1.0),
            aim_tile: None,
            mover: None,
            data_liquid: None,
        }
    }
    fn child(parent: &Bullet, bullet_type: ContentId, x: f32, y: f32, angle: f32) -> Self {
        Self {
            owner: parent.owner,
            shooter: parent.shooter,
            damage_multiplier: parent.owner_damage_multiplier,
            ..Self::new(bullet_type, parent.team, x, y, angle)
        }
    }
}

pub struct CombatWorld {
    pub bullets: BTreeMap<EntityId, Bullet>,
    pub bullet_types: Vec<BulletDefinition>,
    pub events: Vec<CombatEvent>,
    /// Generated Call.createBullet broadcasts still awaiting the network transport.
    pub bullet_create_requests: Vec<BulletSpawn>,
    /// Units.notifyUnitSpawn requests awaiting the server's unitSpawn transport.
    pub unit_spawn_notifications: Vec<EntityId>,
    pub headless: bool,
    pub special_bullets: Option<crate::content::bullets::Bullets>,
    pub environment: CombatEnvironment,
    group: super::entity_group::EntityIdGroup,
    retired: BTreeMap<EntityId, Bullet>,
    free_bullets: Vec<Bullet>,
    overflow: BTreeMap<EntityId, Bullet>,
    clearing: bool,
    pub bullet_tree: crate::arc::math::geom::QuadTree<EntityId>,
}
impl Default for CombatWorld {
    fn default() -> Self {
        Self {
            bullets: BTreeMap::new(),
            bullet_types: Vec::new(),
            events: Vec::new(),
            bullet_create_requests: Vec::new(),
            unit_spawn_notifications: Vec::new(),
            headless: false,
            special_bullets: None,
            environment: CombatEnvironment::default(),
            group: super::entity_group::EntityIdGroup::new(),
            retired: BTreeMap::new(),
            free_bullets: Vec::new(),
            overflow: BTreeMap::new(),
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
        let mut bullet = self.retired.remove(&handle.id()).unwrap();
        bullet.reset_generated();
        if self.free_bullets.len() < 5000 {
            self.free_bullets.push(bullet);
        } else {
            self.overflow.insert(bullet.id, bullet);
        }
    }
    pub fn captured_bullet_ref(&self, handle: &super::entity_pool::EntityHandle) -> &Bullet {
        let id = handle.id();
        if let Some(bullet) = self.bullets.get(&id) {
            bullet
        } else if let Some(bullet) = self.retired.get(&id) {
            bullet
        } else if let Some(bullet) = self.overflow.get(&id) {
            bullet
        } else {
            self.free_bullets
                .iter()
                .find(|bullet| bullet.identity.ptr_eq(handle))
                .unwrap()
        }
    }
    pub fn captured_bullet_mut(
        &mut self,
        handle: &super::entity_pool::EntityHandle,
    ) -> &mut Bullet {
        let id = handle.id();
        if self.bullets.contains_key(&id) {
            self.bullets.get_mut(&id).unwrap()
        } else if self.retired.contains_key(&id) {
            self.retired.get_mut(&id).unwrap()
        } else if self.overflow.contains_key(&id) {
            self.overflow.get_mut(&id).unwrap()
        } else {
            self.free_bullets
                .iter_mut()
                .find(|bullet| bullet.identity.ptr_eq(handle))
                .unwrap()
        }
    }
    pub fn initialize_unit_ranges(&mut self, mut lookup: impl FnMut(ContentId) -> (f32, f32)) {
        for definition in &mut self.bullet_types {
            if let Some(id) = definition.spawn_unit.or(definition.despawn_unit) {
                let (lifetime, speed) = lookup(id);
                if !matches!(
                    definition,
                    BulletDefinition::Laser(_) | BulletDefinition::Lightning(_)
                ) {
                    definition.range = definition.calculate_range(Some(lifetime * speed));
                }
            }
        }
    }
    pub fn update_physics(&mut self, bounds: crate::arc::math::geom::Rect) {
        if self.bullet_tree.bounds != bounds {
            self.bullet_tree = crate::arc::math::geom::QuadTree::new(bounds);
        }
        let ids = self.group.copy();
        let bullets = &self.bullets;
        self.bullet_tree.fill(&ids, &mut |id| {
            let bullet = &bullets[&id];
            let size = bullet.hit_size;
            crate::arc::math::geom::Rect::new(
                bullet.x - size / 2.0,
                bullet.y - size / 2.0,
                size,
                size,
            )
        });
        for id in ids {
            self.bullets.get_mut(&id).unwrap().update_last_position();
        }
        self.overflow
            .retain(|_, bullet| bullet.identity.reference_count() > 1);
    }
    pub fn bullet_ref(&self, id: EntityId) -> &Bullet {
        self.bullets
            .get(&id)
            .or_else(|| self.retired.get(&id))
            .unwrap()
    }
    pub fn intersect_bullets(&self, rect: crate::arc::math::geom::Rect) -> Vec<EntityId> {
        self.bullet_tree.intersect(rect, &mut |id| {
            let bullet = self.bullet_ref(id);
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
    ) {
        let branch = super::lightning::LightningBranch {
            bullet_type: self.special_bullets.unwrap().damage_lightning,
            owner: None,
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
        let mut context = CombatContext::new(self, world);
        context.units = Some(access);
        super::lightning::Lightning::create(&mut context, branch);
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
        self.set_environment(&state.rules, network_client);
        self.environment.heat = state.env_attrs.get(crate::world::meta::Attribute::HEAT);
        self.environment.delta = delta;
    }
    pub fn register_liquid(&mut self, definition: super::bullet::LiquidBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_flak(&mut self, definition: super::bullet::FlakBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_type(&mut self, definition: BulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_basic(&mut self, definition: BasicBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_bomb(&mut self, definition: super::bullet::BombBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_missile(&mut self, definition: super::bullet::MissileBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_laser_bolt(
        &mut self,
        definition: super::bullet::LaserBoltBulletType,
    ) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_artillery(
        &mut self,
        definition: super::bullet::ArtilleryBulletType,
    ) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_fire(&mut self, definition: super::bullet::FireBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_space_liquid(
        &mut self,
        definition: super::bullet::SpaceLiquidBulletType,
    ) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_lightning(
        &mut self,
        definition: super::bullet::LightningBulletType,
    ) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_laser(&mut self, definition: super::bullet::LaserBulletType) -> ContentId {
        self.register_definition(definition.into())
    }
    pub fn register_definition(&mut self, definition: BulletDefinition) -> ContentId {
        self.register_definitions(vec![definition])[0]
    }
    pub fn register_definitions(&mut self, definitions: Vec<BulletDefinition>) -> Vec<ContentId> {
        let start = self.bullet_types.len();
        self.bullet_types.extend(definitions);
        for id in start..self.bullet_types.len() {
            self.bullet_types[id].initialize();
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
        (start..self.bullet_types.len())
            .map(|id| id as ContentId)
            .collect()
    }
    pub fn create(&mut self, world: &mut World, spawn: BulletSpawn) -> Option<EntityId> {
        self.create_internal(world, spawn, None)
    }
    pub fn create_with_units(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        units: &mut super::UnitCombatAccess<'_>,
    ) -> Option<EntityId> {
        let access = units.reborrow();
        self.create_internal(world, spawn, Some(access))
    }
    fn create_internal(
        &mut self,
        world: &mut World,
        spawn: BulletSpawn,
        mut units: Option<super::UnitCombatAccess<'_>>,
    ) -> Option<EntityId> {
        let definition = self.bullet_types[spawn.bullet_type as usize].clone();
        let mut angle =
            spawn.angle + definition.angle_offset + world.rng.range(definition.random_angle_offset);
        if !Mathf::chance(&mut world.rng, definition.create_chance as f64) {
            return None;
        }
        if definition.ignore_spawn_angle {
            angle = 0.0;
        }
        if let Some(unit_type) = definition.spawn_unit {
            if !self.environment.network_client {
                let access = units.as_mut().unwrap();
                let shooter=spawn.shooter.map(|id|if world.buildings.contains_key(&id){crate::world::blocks::defense::turrets::runtime::TurretRuntime::control_unit(world,access,id)}else{id});
                let unit = access.spawn_projectile(
                    unit_type,
                    spawn.team,
                    spawn.position.x,
                    spawn.position.y,
                    angle,
                    shooter,
                    &mut world.rng,
                );
                self.events.push(CombatEvent::UnitSpawned {
                    unit,
                    unit_type,
                    projectile_type: spawn.bullet_type,
                });
            }
            if definition.kill_shooter {
                if let Some(owner) = spawn.owner {
                    if let Some(units) = units.as_mut() {
                        if units.units.contains_key(&owner) {
                            units.kill_unit(owner);
                        } else if world.buildings.contains_key(&owner) {
                            world.remove_building(owner);
                        }
                    } else if world.buildings.contains_key(&owner) {
                        world.remove_building(owner);
                    }
                }
            }
            return None;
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
        bullet.type_id = spawn.bullet_type;
        bullet.team = spawn.team;
        bullet.owner = spawn.owner;
        bullet.shooter = spawn.shooter.or(spawn.owner);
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
        bullet.damage = if spawn.damage < 0.0 {
            definition.damage
        } else {
            spawn.damage
        } * spawn.damage_multiplier;
        bullet.owner_damage_multiplier = spawn.damage_multiplier;
        bullet.building_damage_multiplier = definition.building_damage_multiplier;
        bullet.mover = spawn.mover;
        bullet.data_liquid = spawn.data_liquid;
        bullet.hit_size = definition.hit_size;
        let mut context = CombatContext::new(self, world);
        context.units = units;
        bullet.add(&definition, &mut context);
        if definition.keep_velocity {
            if let Some(velocity) = spawn.owner_velocity {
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
        Some(id)
    }
    pub fn update(&mut self, world: &mut World, delta: f32) {
        self.update_internal(world, None, delta);
    }
    /// Executed by Logic's one Arc Time.run queue, in original insertion order.
    pub fn run_task(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        state: &crate::game::GameState,
        task: CombatTask,
    ) {
        let rules = &state.rules;
        match task {
            CombatTask::Explosion(task) => self.run_explosion_task(world, units, state, task),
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
            } => damage::tile_damage(
                &mut WorldDamage(world),
                team,
                x,
                y,
                radius,
                damage,
                source.as_ref().map(|handle| handle.id()),
            ),
            CombatTask::LaserLightning {
                bullet: handle,
                bullet_type,
                x,
                y,
                rotation,
                angle_random,
            } => {
                let id = handle.id();
                if self
                    .bullets
                    .get(&id)
                    .is_some_and(|bullet| bullet.added && bullet.type_id == bullet_type)
                {
                    let mut bullet = self.bullets.remove(&id).unwrap();
                    let definition = self.bullet_types[bullet_type as usize].clone();
                    let rotation = rotation + world.rng.range(angle_random);
                    let length = definition.lightning_length
                        + world.rng.random_int_max(definition.lightning_length_rand);
                    let damage = if definition.lightning_damage < 0.0 {
                        definition.damage
                    } else {
                        definition.lightning_damage
                    };
                    let mut context = CombatContext::new(self, world);
                    context.units = Some(super::UnitCombatAccess::new(units, rules));
                    context.lightning(&mut bullet, &definition, damage, x, y, rotation, length);
                    self.store_bullet(bullet);
                }
            }
            CombatTask::Fragments {
                bullet: handle,
                bullet_type,
                x,
                y,
            } => {
                let definition = self.bullet_types[bullet_type as usize].clone();
                self.captured_frags(world, units, rules, &handle, &definition, x, y);
            }
        }
    }
    fn captured_frags(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        rules: &crate::game::Rules,
        handle: &super::entity_pool::EntityHandle,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) {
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
                        &mut super::UnitCombatAccess::new(units, rules),
                    );
                }
                self.captured_bullet_mut(handle).frags += 1;
            }
        }
    }
    fn store_bullet(&mut self, bullet: Bullet) {
        if bullet.added {
            self.bullets.insert(bullet.id, bullet);
        } else {
            self.retired.insert(bullet.id, bullet);
        }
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
    ) {
        super::dynamic_explosion::dynamic_explosion(
            &mut CombatContext::new(self, world),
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
        state: &crate::game::GameState,
        task: super::dynamic_explosion::ExplosionTask,
    ) {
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
                let mut context = CombatContext::new(self, world);
                context.units = Some(super::UnitCombatAccess::new(units, &state.rules));
                super::lightning::Lightning::create(&mut context, branch);
            }
            ExplosionTask::Fireball { x, y } => {
                // Call arguments consume RNG on clients too; generated Loc.server
                // dispatch executes the local body only on the server/offline.
                let angle = world.rng.random_max(360.0);
                let fireball = self.special_bullets.unwrap().fireball;
                let mut spawn =
                    BulletSpawn::new(fireball, crate::game::team::DERELICT, x, y, angle);
                spawn.damage = self.bullet_types[fireball as usize].damage;
                if !self.environment.network_client {
                    self.create_with_units(
                        world,
                        spawn.clone(),
                        &mut super::UnitCombatAccess::new(units, &state.rules),
                    );
                    self.bullet_create_requests.push(spawn);
                }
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
                        state,
                    );
                    crate::world::blocks::defense::runtime::DefenseRuntime::absorb_explosion_candidates(
                        world, &shields, x, y, damage,
                    )
                } else {
                    false
                };
                if !absorbed {
                    self.damage_area(
                        world,
                        &mut super::UnitCombatAccess::new(units, &state.rules),
                        ignore_team,
                        x,
                        y,
                        Mathf::clamp_range(radius + explosiveness, 0.0, 50.0)
                            * ((wave as f32 + 1.0) / waves as f32),
                        damage,
                    );
                }
                self.events.push(CombatEvent::Effect {
                    name: "blockExplosionSmoke".into(),
                    x: x + world.rng.range(radius),
                    y: y + world.rng.range(radius),
                    rotation: 0.0,
                    color: crate::arc::graphics::Color::WHITE,
                });
            }
        }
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
    ) {
        self.damage_area_with(world, units, team, x, y, radius, amount, false, true, true);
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
    ) {
        let rectangle =
            crate::arc::math::geom::Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
        let targets = match team {
            Some(team) => units.enemy_units_in_rect(team, rectangle, None),
            None => units.units_in_rect(None, rectangle, None),
        };
        for id in targets {
            let unit = &units.units[&id];
            if Some(unit.team) == team
                || !unit.check_target(air, ground)
                || !unit.hittable(units.unit_type(unit.type_id))
                || !unit.within(x, y, radius)
            {
                continue;
            }
            let distance = Mathf::dst(unit.x, unit.y, x, y);
            units.damage_unit(id, damage::calculate_damage(distance, radius, amount));
            let unit = units.units.get_mut(&id).unwrap();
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
                units
                    .events
                    .push(super::UnitEvent::Trigger("exclusionDeath".into()));
            }
        }
        if ground {
            if complete {
                damage::complete_damage(&mut WorldDamage(world), team, x, y, radius, amount);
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
    }
    pub fn remove_bullet(
        &mut self,
        world: &mut World,
        id: EntityId,
        units: &mut super::UnitCombatAccess<'_>,
    ) {
        let mut bullet = self.bullets.remove(&id).unwrap();
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        let access = units.reborrow();
        let mut context = CombatContext::new(self, world);
        context.units = Some(access);
        bullet.remove(&definition, &mut context);
        self.store_bullet(bullet);
    }
    pub fn update_with_units(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        rules: &crate::game::Rules,
        delta: f32,
    ) {
        self.update_internal(world, Some((units, rules)), delta);
    }
    fn update_internal(
        &mut self,
        world: &mut World,
        mut unit_context: Option<(&mut super::UnitWorld, &crate::game::Rules)>,
        delta: f32,
    ) {
        self.group.begin_update();
        while let Some(id) = self.group.next_update() {
            let Some(mut bullet) = self.bullets.remove(&id) else {
                continue;
            };
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            {
                let mut context = CombatContext::new(self, world);
                context.units = unit_context
                    .as_mut()
                    .map(|(units, rules)| super::UnitCombatAccess::new(&mut **units, *rules));
                bullet.update(&definition, &mut context, delta);
                // TimedComp runs last (priority 100), even on frames where BulletComp kept it alive.
                let mut timed = super::comp::TimedComp {
                    time: bullet.time,
                    lifetime: bullet.lifetime,
                };
                let expired = timed.update(delta);
                bullet.time = timed.time;
                if bullet.added && expired {
                    bullet.remove(&definition, &mut context);
                }
            }
            self.store_bullet(bullet);
        }
        if let Some((units, rules)) = unit_context {
            self.collide_units(world, units, rules);
            units.flush_deaths(world, self, rules);
        }
    }
    fn collide_units(
        &mut self,
        world: &mut World,
        units: &mut super::UnitWorld,
        rules: &crate::game::Rules,
    ) {
        use super::entity_collisions::{CollisionSnapshot, EntityCollisions};
        self.group.begin_update();
        while let Some(id) = self.group.next_update() {
            let Some(mut bullet) = self.bullets.remove(&id) else {
                continue;
            };
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            let snapshot = CollisionSnapshot {
                id,
                position: Vec2::new(bullet.x, bullet.y),
                last_position: Vec2::new(bullet.last_x, bullet.last_y),
                hit_size: bullet.hit_size,
            };
            let broadphase = snapshot.swept_bounds();
            let candidates = units.enemy_units_in_rect(bullet.team, broadphase, None);
            for target_id in candidates {
                let unit = &units.units[&target_id];
                if !unit.hittable(units.unit_type(unit.type_id))
                    || !unit.check_target(definition.collides_air, definition.collides_ground)
                {
                    continue;
                }
                let target = CombatContext::unit_snapshot(unit);
                if !bullet.collides(&definition, target) {
                    continue;
                }
                let other = CollisionSnapshot {
                    id: target_id,
                    position: Vec2::new(unit.x, unit.y),
                    last_position: Vec2::new(unit.hitbox.last_x, unit.hitbox.last_y),
                    hit_size: unit.hit_size,
                };
                if let Some(point) = EntityCollisions::collision_point(snapshot, other) {
                    let mut context = CombatContext::new(self, world);
                    context.units = Some(super::UnitCombatAccess::new(&mut *units, rules));
                    bullet.collision(&definition, &mut context, target, point.x, point.y);
                    if !bullet.added {
                        break;
                    }
                }
            }
            self.store_bullet(bullet);
        }
    }
    pub fn absorb(&mut self, id: EntityId, world: &mut World) {
        let mut bullet = self.bullets.remove(&id).unwrap();
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        bullet.absorb(&definition, &mut CombatContext::new(self, world));
        self.store_bullet(bullet);
    }
    pub fn absorb_with_units(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut super::UnitCombatAccess<'_>,
    ) {
        let mut bullet = self.bullets.remove(&id).unwrap();
        let definition = self.bullet_types[bullet.type_id as usize].clone();
        let access = units.reborrow();
        let mut context = CombatContext::new(self, world);
        context.units = Some(access);
        bullet.absorb(&definition, &mut context);
        self.store_bullet(bullet);
    }
    pub fn clear(&mut self, world: &mut World) {
        self.clearing = true;
        for id in self.group.copy() {
            let mut bullet = self.bullets.remove(&id).unwrap();
            let definition = self.bullet_types[bullet.type_id as usize].clone();
            bullet.remove(&definition, &mut CombatContext::new(self, world));
            self.store_bullet(bullet);
        }
        self.group.clear();
        self.bullet_tree.clear();
        self.clearing = false;
    }
    pub fn draw(
        &self,
        draw: &mut crate::graphics::draw::DrawList,
        region_exists: impl Fn(&str) -> bool,
        liquids: &[crate::type_::Liquid],
    ) {
        for id in self.group.copy() {
            let bullet = &self.bullets[&id];
            let definition = &self.bullet_types[bullet.type_id as usize];
            draw.z = definition.layer;
            definition.draw(bullet, draw, &region_exists, liquids, self.environment.heat);
        }
        draw.reset();
    }
    pub fn draw_trails(&self, draw: &mut crate::graphics::draw::DrawList) {
        for id in self.group.copy() {
            let bullet = &self.bullets[&id];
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
            if matches!(definition, BulletDefinition::Laser(_)) {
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

struct CombatContext<'a, 'u> {
    combat: &'a mut CombatWorld,
    world: &'a mut World,
    hit_buildings: BTreeMap<EntityId, Building>,
    units: Option<super::UnitCombatAccess<'u>>,
}
impl<'a, 'u> CombatContext<'a, 'u> {
    fn new(combat: &'a mut CombatWorld, world: &'a mut World) -> Self {
        Self {
            combat,
            world,
            hit_buildings: BTreeMap::new(),
            units: None,
        }
    }
    fn target_snapshot(building: &Building) -> BulletTarget {
        BulletTarget {
            id: building.id,
            team: Some(building.team),
            position: Vec2::new(building.x, building.y),
            rotation: None,
            health: Some(building.health),
            valid: !building.dead,
            flying: None,
        }
    }
    fn create(&mut self, mut spawn: BulletSpawn) -> Option<EntityId> {
        if let Some(units) = &mut self.units {
            if let Some(owner) = spawn.owner.and_then(|id| units.units.get(&id)) {
                spawn.owner_velocity = Some(owner.vel);
                spawn.damage_multiplier =
                    owner.damage_multiplier * units.rules.unit_damage(spawn.team);
            }
            self.combat.create_with_units(self.world, spawn, units)
        } else {
            self.combat.create(self.world, spawn)
        }
    }
    fn create_fire(&mut self, x: f32, y: f32) {
        let environment = self.combat.environment;
        let position = self.world.tile_world(x, y).map(|tile| tile.pos());
        super::Fires::create_for_environment(
            self.world,
            position,
            environment.network_client,
            environment.fire,
            environment.env,
        );
    }
    fn liquid_hit(
        &mut self,
        bullet: &Bullet,
        definition: &super::bullet::LiquidBulletType,
        x: f32,
        y: f32,
    ) {
        let liquid_id = definition.liquid.unwrap();
        let liquid = &self.world.liquids[liquid_id as usize];
        let color = liquid.color;
        let extinguishes = liquid.temperature <= 0.5 && liquid.flammability < 0.3;
        let intensity = 400.0 * (liquid.heat_capacity / 0.4) * (definition.puddle_size / 6.0);
        self.combat.events.push(CombatEvent::Effect {
            name: definition.hit_effect.clone(),
            x,
            y,
            rotation: 0.0,
            color,
        });
        let env = self.combat.environment;
        let context = super::PuddleContext {
            delta: env.delta,
            environment_heat: env.heat,
            env: env.env,
            network_client: env.network_client,
            headless: self.combat.headless,
            fire_enabled: env.fire,
            wave_team: env.wave_team,
        };
        if let Some(position) = self.world.tile_world(x, y).map(|tile| tile.pos()) {
            super::Puddles::deposit(
                self.world,
                self.combat,
                position,
                position,
                liquid_id,
                definition.puddle_size,
                true,
                true,
                context,
            );
        }
        if extinguishes {
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)] {
                let position = self
                    .world
                    .tile_world(x + dx as f32 * 8.0, y + dy as f32 * 8.0)
                    .map(|tile| tile.pos());
                super::Fires::extinguish(self.world, position, intensity, env.delta);
            }
        }
        let _ = bullet; // LiquidBulletType's hit override does not use the bullet state.
    }
    fn lightning(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    ) {
        let multiplier = self.damage_multiplier(bullet);
        let branch = super::lightning::LightningBranch {
            bullet_type: definition.lightning_type.unwrap(),
            owner: bullet.owner,
            team: bullet.team,
            color: definition.lightning_color,
            damage,
            x,
            y,
            rotation,
            length,
            hitter: true,
            damage_multiplier: multiplier,
            collides_air: definition.collides_air,
            collides_ground: definition.collides_ground,
            pierce_cap: definition.pierce_cap,
        };
        super::lightning::Lightning::create(self, branch);
    }
    fn unit_snapshot(unit: &super::Unit) -> BulletTarget {
        BulletTarget {
            id: unit.id,
            team: Some(unit.team),
            position: Vec2::new(unit.x, unit.y),
            rotation: Some(unit.rotation),
            health: Some(unit.health),
            valid: unit.is_valid(),
            flying: Some(unit.is_flying()),
        }
    }
    fn homing_target(&self, bullet: &Bullet, definition: &BulletType, aim: Vec2) -> Option<Vec2> {
        if definition.collides_ground {
            if let Some(building) = bullet.aim_tile.and_then(|tile| self.world.build_at(tile)) {
                if building.team != bullet.team && !bullet.has_collided(building.id) {
                    return Some(Vec2::new(building.x, building.y));
                }
            }
        }
        if bullet.team == 0 && !definition.heals() {
            return None;
        }
        let mut target = None;
        let mut closest = 0.0;
        let mut priority = -99999.0;
        if let Some(units) = &self.units {
            let range = definition.homing_range;
            let rect = crate::arc::math::geom::Rect::new(
                aim.x - range,
                aim.y - range,
                range * 2.0,
                range * 2.0,
            );
            for id in units.enemy_units_in_rect(bullet.team, rect, None) {
                let unit = &units.units[&id];
                let ty = units.unit_type(unit.type_id);
                if unit.team == bullet.team
                    || unit.team == 0
                    || unit.dead
                    || !unit.added
                    || unit.hidden_in_fog
                    || !unit.targetable(ty, bullet.team)
                    || !unit.check_target(definition.collides_air, definition.collides_ground)
                    || bullet.has_collided(unit.id)
                {
                    continue;
                }
                let distance =
                    Mathf::dst2(unit.x, unit.y, aim.x, aim.y) - unit.hit_size * unit.hit_size;
                if distance < definition.homing_range * definition.homing_range
                    && (target.is_none() || distance < closest || ty.target_priority > priority)
                    && ty.target_priority >= priority
                {
                    target = Some(Vec2::new(unit.x, unit.y));
                    closest = distance;
                    priority = ty.target_priority;
                }
            }
        }
        if target.is_some() || !definition.collides_ground {
            return target;
        }
        for building in self.world.buildings.values() {
            let block = self.world.block(building.block);
            if building.dead
                || !block.targetable
                || bullet.has_collided(building.id)
                || !(building.team != bullet.team || definition.heals() && building.damaged())
            {
                continue;
            }
            let distance = Mathf::dst2(building.x, building.y, aim.x, aim.y);
            if distance < definition.homing_range * definition.homing_range
                && (target.is_none() || distance < closest || block.priority > priority)
                && block.priority >= priority
            {
                target = Some(Vec2::new(building.x, building.y));
                closest = distance;
                priority = block.priority;
            }
        }
        target
    }
    fn damage_multiplier(&self, bullet: &mut Bullet) -> f32 {
        if let Some(units) = &self.units {
            let rules = units.rules;
            if let Some(owner) = bullet.owner {
                if let Some(unit) = units.units.get(&owner) {
                    bullet.owner_damage_multiplier =
                        unit.damage_multiplier * rules.unit_damage(bullet.team);
                } else if self.world.buildings.contains_key(&owner) {
                    bullet.owner_damage_multiplier = rules.block_damage(bullet.team);
                }
            }
        }
        bullet.owner_damage_multiplier
    }
    fn trail_effect(&mut self, bullet: &Bullet, definition: &BulletType) {
        let mut offset = Vec2::ZERO;
        if definition.trail_spread > 0.0 {
            let length = self.world.rng.random_max(definition.trail_spread);
            offset.rnd(&mut self.world.rng, length);
        }
        self.combat.events.push(CombatEvent::Effect {
            name: definition.trail_effect.clone(),
            x: bullet.x + offset.x,
            y: bullet.y + offset.y,
            rotation: if definition.trail_rotation {
                bullet.rotation()
            } else {
                definition.trail_param
            },
            color: definition.trail_color,
        });
    }
    fn splash_units(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
        multiplier: f32,
    ) {
        let Some(units) = &mut self.units else {
            return;
        };
        let rules = units.rules;
        let radius = definition.splash_damage_radius;
        let rectangle =
            crate::arc::math::geom::Rect::new(x - radius, y - radius, radius * 2.0, radius * 2.0);
        let targets: Vec<_> = units
            .enemy_units_in_rect(bullet.team, rectangle, None)
            .into_iter()
            .map(|id| &units.units[&id])
            .filter(|unit| {
                unit.added
                    && unit.team != bullet.team
                    && unit.check_target(definition.collides_air, definition.collides_ground)
                    && unit.hittable(units.unit_type(unit.type_id))
                    && unit.within(
                        x,
                        y,
                        radius
                            + if definition.scaled_splash_damage {
                                unit.hit_size / 2.0
                            } else {
                                0.0
                            },
                    )
            })
            .map(|unit| {
                (
                    unit.id,
                    unit.dead,
                    Mathf::dst(unit.x, unit.y, x, y),
                    units.unit_type(unit.type_id).hit_size,
                )
            })
            .collect();
        for (id, was_dead, distance, type_hit_size) in targets {
            let falloff_distance = if definition.scaled_splash_damage {
                (distance - type_hit_size / 2.0).max(0.0)
            } else {
                distance
            };
            let amount = damage::calculate_damage(
                falloff_distance,
                radius,
                definition.splash_damage * multiplier,
            );
            if definition.armor_multiplier != 1.0 {
                let _ = units.damage_unit_armor_mult(id, amount, definition.armor_multiplier, true);
            } else {
                let _ = units.damage_unit(id, amount);
            }
            self.combat.events.push(CombatEvent::EntityHit {
                entity: id,
                bullet: bullet.id,
                damage: amount,
                pierce_armor: false,
                armor_multiplier: definition.armor_multiplier,
            });
            let unit = units.units.get_mut(&id).unwrap();
            if !was_dead && unit.dead {
                self.combat.events.push(CombatEvent::UnitBulletDestroyed {
                    unit: id,
                    bullet: bullet.id,
                });
            }
            let mut displacement = Vec2::new(unit.x - x, unit.y - y);
            let length = displacement.len();
            displacement.set_length(
                (if radius > 0.0 {
                    1.0 - length / radius
                } else {
                    1.0
                }) * 2.0
                    / unit.mass(),
            );
            unit.vel.add(displacement);
        }
        if definition.status != 0 {
            let targets: Vec<_> = units
                .enemy_units_in_rect(bullet.team, rectangle, None)
                .into_iter()
                .map(|id| &units.units[&id])
                .filter(|unit| {
                    unit.added
                        && unit.team != bullet.team
                        && unit.check_target(definition.collides_air, definition.collides_ground)
                        && unit.hittable(units.unit_type(unit.type_id))
                        && unit.within(x, y, radius)
                })
                .map(|unit| unit.id)
                .collect();
            for id in targets {
                if Mathf::chance(&mut self.world.rng, definition.status_chance as f64) {
                    units.apply_status(
                        id,
                        definition.status,
                        definition.status_duration,
                        rules.wave_team,
                        &mut self.world.rng,
                    );
                }
            }
        }
    }
    fn frags(&mut self, bullet: &mut Bullet, definition: &BulletType, x: f32, y: f32) {
        // Child creation consumes the same RNG between fragment draws, as in the Java callback.
        if let Some(frag_type) = definition.frag_bullet {
            if (definition.frag_on_absorb || !bullet.absorbed)
                && (definition.pierce_frag_cap < 0 || bullet.frags < definition.pierce_frag_cap)
            {
                for i in 0..definition.frag_bullets {
                    let length = self
                        .world
                        .rng
                        .random(definition.frag_offset_min, definition.frag_offset_max);
                    let angle = bullet.rotation()
                        + self.world.rng.range(definition.frag_random_spread / 2.0)
                        + definition.frag_angle
                        + definition.frag_spread * i as f32
                        - (definition.frag_bullets - 1) as f32 * definition.frag_spread / 2.0;
                    let mut spawn = BulletSpawn::child(
                        bullet,
                        frag_type,
                        x + Angles::trnsx(angle, length),
                        y + Angles::trnsy(angle, length),
                        angle,
                    );
                    spawn.velocity_scale = self
                        .world
                        .rng
                        .random(definition.frag_velocity_min, definition.frag_velocity_max);
                    spawn.lifetime_scale = self
                        .world
                        .rng
                        .random(definition.frag_life_min, definition.frag_life_max);
                    self.create(spawn);
                }
                bullet.frags += 1;
            }
        }
    }
    fn create_units(&mut self, bullet: &Bullet, definition: &BulletType, x: f32, y: f32) {
        if !self.combat.environment.network_client {
            if let Some(unit_type) = definition.despawn_unit {
                if Mathf::chance(&mut self.world.rng, definition.despawn_unit_chance as f64) {
                    for _ in 0..definition.despawn_unit_count {
                        let length = self.world.rng.random_max(definition.despawn_unit_radius);
                        let mut offset = Vec2::ZERO;
                        offset.rnd(&mut self.world.rng, length);
                        let units = self.units.as_mut().unwrap();
                        let id = units.spawn(
                            unit_type,
                            bullet.team,
                            x + offset.x,
                            y + offset.y,
                            0.0,
                            &mut self.world.rng,
                        );
                        units.units.get_mut(&id).unwrap().rotation = if definition.face_outwards {
                            offset.angle()
                        } else {
                            bullet.rotation()
                        };
                        self.combat.events.push(CombatEvent::UnitSpawned {
                            unit: id,
                            unit_type,
                            projectile_type: bullet.type_id,
                        });
                        self.combat.unit_spawn_notifications.push(id);
                    }
                }
            }
        }
    }
    fn hit_effects(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
        create_frags: bool,
    ) {
        self.combat.events.push(CombatEvent::Effect {
            name: definition.hit_effect.clone(),
            x,
            y,
            rotation: bullet.rotation(),
            color: definition.hit_color,
        });
        self.combat.events.push(CombatEvent::Sound {
            name: definition.hit_sound.clone(),
            x,
            y,
            pitch: definition.hit_sound_pitch
                + self.world.rng.range(definition.hit_sound_pitch_range),
            volume: definition.hit_sound_volume,
        });
        self.combat.events.push(CombatEvent::Shake {
            x: bullet.x,
            y: bullet.y,
            intensity: definition.hit_shake,
            duration: definition.hit_shake,
        });
        if create_frags && definition.frag_on_hit {
            if definition.delay_frags
                && definition
                    .frag_bullet
                    .is_some_and(|id| self.combat.bullet_types[id as usize].delay_frags)
            {
                self.world.timers.run(
                    0.0,
                    SimulationTask::Combat(CombatTask::Fragments {
                        bullet: bullet.identity.clone(),
                        bullet_type: bullet.type_id,
                        x,
                        y,
                    }),
                );
            } else {
                self.frags(bullet, definition, x, y);
            }
        }
        if definition.incend_chance > 0.0
            && Mathf::chance(&mut self.world.rng, definition.incend_chance as f64)
        {
            for _ in 0..definition.incend_amount {
                let fx = x + self.world.rng.range(definition.incend_spread);
                let fy = y + self.world.rng.range(definition.incend_spread);
                self.create_fire(fx, fy);
            }
        }
        self.create_units(bullet, definition, x, y);
        if definition.splash_damage_radius > 0.0 && !bullet.absorbed {
            let multiplier = self.damage_multiplier(bullet);
            self.splash_units(bullet, definition, x, y, multiplier);
            let amount =
                definition.splash_damage * multiplier * definition.building_damage_multiplier;
            if definition.collides_ground {
                if definition.splash_damage_pierce {
                    damage::complete_damage(
                        &mut WorldDamage(self.world),
                        Some(bullet.team),
                        x,
                        y,
                        definition.splash_damage_radius,
                        amount,
                    );
                } else {
                    self.world.timers.run(
                        0.0,
                        SimulationTask::Combat(CombatTask::TileExplosion {
                            team: Some(bullet.team),
                            source: Some(bullet.identity.clone()),
                            x: World::to_tile(x),
                            y: World::to_tile(y),
                            radius: definition.splash_damage_radius / 8.0,
                            damage: amount,
                        }),
                    );
                }
            }
            if definition.heals() {
                for building in self.world.buildings.values_mut().filter(|building| {
                    building.team == bullet.team
                        && building.damaged()
                        && Mathf::within(
                            building.x,
                            building.y,
                            x,
                            y,
                            definition.splash_damage_radius,
                        )
                }) {
                    building.heal(
                        definition.heal_percent / 100.0 * building.max_health
                            + definition.heal_amount,
                    );
                    self.world.block_indexer.notify_health_changed(building);
                    self.combat.events.push(CombatEvent::Effect {
                        name: "healBlockFull".into(),
                        x: building.x,
                        y: building.y,
                        rotation: 0.0,
                        color: crate::graphics::Pal::HEAL,
                    });
                }
            }
            if definition.make_fire {
                let locations: Vec<_> = self
                    .world
                    .buildings
                    .values()
                    .filter(|building| {
                        building.team != bullet.team
                            && Mathf::within(
                                building.x,
                                building.y,
                                x,
                                y,
                                definition.splash_damage_radius,
                            )
                    })
                    .map(|b| (b.x, b.y))
                    .collect();
                for (fx, fy) in locations {
                    self.create_fire(fx, fy);
                }
            }
        }
        for _ in 0..definition.lightning {
            let rotation = bullet.rotation()
                + self.world.rng.range(definition.lightning_cone / 2.0)
                + definition.lightning_angle;
            let length = definition.lightning_length
                + self
                    .world
                    .rng
                    .random_int_max(definition.lightning_length_rand);
            let damage = if definition.lightning_damage < 0.0 {
                definition.damage
            } else {
                definition.lightning_damage
            };
            self.lightning(
                bullet, definition, damage, bullet.x, bullet.y, rotation, length,
            );
        }
    }
}
impl BulletContext for CombatContext<'_, '_> {
    fn add_to_groups(&mut self, id: EntityId) {
        self.combat.group.add(id);
    }
    fn remove_from_groups(&mut self, id: EntityId) {
        self.combat.group.remove(id);
    }
    fn queue_free(&mut self, handle: super::entity_pool::EntityHandle) {
        self.world
            .entity_free_queue
            .queue_free(super::entity_pool::EntityPoolTask::Bullet(handle));
    }
    fn groups_clearing(&self) -> bool {
        self.combat.clearing
    }
    fn world_size(&self) -> (i32, i32) {
        (self.world.width(), self.world.height())
    }
    fn target(&self, id: EntityId) -> Option<BulletTarget> {
        if let Some(units) = &self.units {
            if let Some(unit) = units.units.get(&id) {
                return Some(Self::unit_snapshot(unit));
            }
        }
        self.world.buildings.get(&id).map(Self::target_snapshot)
    }
    fn building_at(&self, x: i32, y: i32) -> Option<BulletBuilding> {
        let building = self.world.build(x, y)?;
        let block = self.world.block(building.block);
        Some(BulletBuilding {
            target: Self::target_snapshot(building),
            tile_position: building.tile,
            under_bullets: block.under_bullets,
            dead: building.dead,
            absorb_lasers: block.absorb_lasers,
        })
    }
    fn tile_at(&self, x: i32, y: i32) -> Option<BulletTile> {
        let tile = self.world.tile(x, y)?;
        Some(BulletTile {
            has_surface: self.world.floors[&tile.floor].has_surface(),
            block_is_air: tile.block == 0,
            static_wall: self.world.block(tile.block).is_static()
                && self.world.block(tile.block).solid,
        })
    }
    fn aim_building(&self, tile: TilePosition) -> Option<EntityId> {
        self.world.tile_at(tile).and_then(|tile| tile.build)
    }
    fn building_collides(&mut self, _bullet: &Bullet, _building: EntityId) -> bool {
        true
    } // BuildingComp.collide
    fn type_test_collision(&mut self, bullet: &Bullet, building: EntityId) -> bool {
        let target = self
            .world
            .buildings
            .get(&building)
            .or_else(|| self.hit_buildings.get(&building))
            .unwrap();
        self.combat.bullet_types[bullet.type_id as usize].test_collision(
            bullet.team,
            target.team,
            target.healthf(),
        )
    }
    fn building_collision(&mut self, bullet: &mut Bullet, building: EntityId) -> bool {
        self.hit_buildings
            .insert(building, self.world.buildings[&building].clone());
        let definition = self.combat.bullet_types[bullet.type_id as usize].clone();
        let combat = &mut *self.combat;
        let units = self.units.as_mut();
        let mut units = units;
        let wall_result = crate::world::blocks::defense::runtime::DefenseRuntime::collide_wall(
            self.world,
            bullet,
            &definition,
            building,
            |world, team, color, damage, x, y, rotation, length| {
                combat.create_lightning(
                    world,
                    units.as_deref_mut().unwrap(),
                    team,
                    color,
                    damage,
                    x,
                    y,
                    rotation,
                    length,
                );
            },
        );
        if let Some(remove) = wall_result {
            return remove;
        }
        let mut amount = definition.building_damage(bullet);
        if !definition.pierce_armor {
            amount = damage::apply_armor(
                amount,
                self.world
                    .block(self.world.buildings[&building].block)
                    .armor
                    * definition.armor_multiplier
                    * definition.block_armor_multiplier,
            );
        }
        if self.world.damage_building(building, amount) {
            self.combat
                .events
                .push(CombatEvent::BuildingBulletDestroyed {
                    building,
                    bullet: bullet.id,
                });
        }
        true
    }
    fn init_type(&mut self, bullet: &mut Bullet, definition: &BulletType) {
        if let BulletDefinition::Laser(laser) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            let length = super::damage_laser::collide_laser(
                self,
                bullet,
                definition,
                laser.length,
                laser.large_hit,
                definition.laser_absorb,
                definition.pierce_cap,
            );
            let rotation = bullet.rotation();
            self.combat.events.push(CombatEvent::EffectNumber {
                name: laser.laser_effect.clone(),
                x: bullet.x,
                y: bullet.y,
                rotation,
                color: crate::arc::graphics::Color::WHITE,
                data: length * 0.75,
            });
            if laser.lightning_spacing > 0.0 {
                let (mut distance, mut index) = (0.0, 0);
                while distance <= length {
                    let x = bullet.x + Angles::trnsx(rotation, distance);
                    let y = bullet.y + Angles::trnsy(rotation, distance);
                    for sign in [-1.0, 1.0] {
                        self.world.timers.run(
                            index as f32 * laser.lightning_delay,
                            SimulationTask::Combat(CombatTask::LaserLightning {
                                bullet: bullet.identity.clone(),
                                bullet_type: bullet.type_id,
                                x,
                                y,
                                rotation: rotation + 90.0 * sign,
                                angle_random: laser.lightning_angle_rand,
                            }),
                        );
                    }
                    index += 1;
                    distance += laser.lightning_spacing;
                }
            }
            return; // LaserBulletType.init(Bullet) deliberately does not call super.init.
        }
        if definition.kill_shooter {
            if let Some(owner) = bullet.owner {
                if self.world.buildings.contains_key(&owner) {
                    self.world.remove_building(owner);
                }
            }
        }
        if definition.instant_disappear {
            bullet.time = definition.lifetime + 1.0;
        }
        for id in &definition.spawn_bullets {
            let angle =
                bullet.rotation() + self.world.rng.range(definition.spawn_bullet_random_spread);
            self.create(BulletSpawn::child(bullet, *id, bullet.x, bullet.y, angle));
        }
        if let BulletDefinition::Fire(fire) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            fire.init_bullet(bullet, &mut self.world.rng);
        }
        if matches!(
            self.combat.bullet_types[bullet.type_id as usize],
            BulletDefinition::Lightning(_)
        ) {
            let length = definition.lightning_length
                + self
                    .world
                    .rng
                    .random_int_max(definition.lightning_length_rand);
            self.lightning(
                bullet,
                definition,
                definition.damage,
                bullet.x,
                bullet.y,
                bullet.rotation(),
                length,
            );
        }
    }
    fn update_type(&mut self, bullet: &mut Bullet, definition: &BulletType, delta: f32) {
        definition.update_trail(bullet, delta, self.world.time, self.combat.headless);
        if definition.homing_power > 0.0001 && bullet.time >= definition.homing_delay {
            let aim = Vec2::new(
                if bullet.aim_x < 0.0 {
                    bullet.x
                } else {
                    bullet.aim_x
                },
                if bullet.aim_y < 0.0 {
                    bullet.y
                } else {
                    bullet.aim_y
                },
            );
            let target = self.homing_target(bullet, definition, aim);
            if let Some(target) = target {
                let angle = Angles::angle_between(bullet.x, bullet.y, target.x, target.y);
                bullet.vel.set_angle(Angles::move_toward(
                    bullet.rotation(),
                    angle,
                    definition.homing_power * delta * 50.0,
                ));
            }
        }
        definition.update_weaving(bullet, delta);
        let can_spawn = definition.trail_min_velocity <= 0.0
            || bullet.vel.len2() >= definition.trail_min_velocity * definition.trail_min_velocity;
        let chance = definition.trail_chance > 0.0
            && can_spawn
            && Mathf::chance_delta(&mut self.world.rng, definition.trail_chance as f64, delta);
        if chance {
            self.trail_effect(bullet, definition);
        }
        if definition.trail_interval > 0.0
            && can_spawn
            && (self.world.time - bullet.timers[0] >= definition.trail_interval
                || self.world.time < bullet.timers[0])
        {
            bullet.timers[0] = self.world.time;
            self.trail_effect(bullet, definition);
        }
        if let Some(id) = definition.interval_bullet {
            if bullet.time >= definition.interval_delay
                && (self.world.time - bullet.timers[2] >= definition.bullet_interval
                    || self.world.time < bullet.timers[2])
            {
                bullet.timers[2] = self.world.time;
                for i in 0..definition.interval_bullets {
                    let angle = bullet.rotation()
                        + self.world.rng.range(definition.interval_random_spread)
                        + definition.interval_angle
                        + (i as f32 - (definition.interval_bullets as f32 - 1.0) / 2.0)
                            * definition.interval_spread;
                    self.create(BulletSpawn::child(bullet, id, bullet.x, bullet.y, angle));
                }
            }
        }
        let subtype = self.combat.bullet_types[bullet.type_id as usize].clone();
        subtype.update_subclass(bullet, self.world.time, &mut self.combat.events);
        if let BulletDefinition::Flak(flak) = &subtype {
            if bullet.time >= flak.flak_delay
                && bullet.fdata >= 0.0
                && (self.world.time - bullet.timers[2] >= flak.flak_interval
                    || self.world.time < bullet.timers[2])
            {
                bullet.timers[2] = self.world.time;
                let units = self.units.as_ref().unwrap();
                let rect = crate::arc::math::geom::Rect::new(
                    bullet.x - flak.explode_range,
                    bullet.y - flak.explode_range,
                    flak.explode_range * 2.0,
                    flak.explode_range * 2.0,
                );
                for id in units.enemy_units_in_rect(bullet.team, rect, None) {
                    let unit = &units.units[&id];
                    if bullet.fdata < 0.0
                        || !unit.check_target(definition.collides_air, definition.collides_ground)
                        || !unit.targetable(units.unit_type(unit.type_id), bullet.team)
                    {
                        continue;
                    }
                    if unit.within(bullet.x, bullet.y, flak.explode_range + unit.hit_size / 2.0) {
                        bullet.fdata = -1.0;
                        self.world.timers.run(
                            flak.explode_delay,
                            SimulationTask::Combat(CombatTask::Flak {
                                bullet: bullet.identity.clone(),
                            }),
                        );
                    }
                }
            }
        }
        if let BulletDefinition::Fire(fire) = &subtype {
            if fire.update_subclass(bullet, delta, &mut self.world.rng, &mut self.combat.events) {
                let environment = self.combat.environment;
                let position = self
                    .world
                    .tile_world(bullet.x, bullet.y)
                    .map(|tile| tile.pos());
                super::Fires::create_for_environment(
                    self.world,
                    position,
                    environment.network_client,
                    environment.fire,
                    environment.env,
                );
            }
        }
        if let BulletDefinition::Liquid(liquid_type) = subtype {
            let liquid = &self.world.liquids[liquid_type.liquid.unwrap() as usize];
            if liquid.will_boil(self.combat.environment.heat)
                && bullet.time >= Mathf::random_seed_max(bullet.id as i64, liquid_type.boil_time)
            {
                self.combat.events.push(CombatEvent::Effect {
                    name: "vaporSmall".into(),
                    x: bullet.x,
                    y: bullet.y,
                    rotation: 0.0,
                    color: liquid.gas_color,
                });
                bullet.remove(definition, self);
                return;
            }
            if liquid.can_extinguish() {
                if let Some(tile) = self.world.tile_world(bullet.x, bullet.y) {
                    if super::Fires::has(self.world, tile.x as i32, tile.y as i32) {
                        let position = tile.pos();
                        super::Fires::extinguish(self.world, Some(position), 100.0, delta);
                        bullet.remove(definition, self);
                        self.hit(bullet, definition, bullet.x, bullet.y);
                    }
                }
            }
        }
    }
    fn hit(&mut self, bullet: &mut Bullet, definition: &BulletType, x: f32, y: f32) {
        if let BulletDefinition::Liquid(liquid) =
            self.combat.bullet_types[bullet.type_id as usize].clone()
        {
            self.liquid_hit(bullet, &liquid, x, y);
            return;
        }
        self.hit_effects(bullet, definition, x, y, true);
    }
    fn hit_entity(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        target: EntityId,
        mut health: f32,
    ) {
        let units = self.units.as_mut().unwrap();
        let rules = units.rules;
        let target_unit = &units.units[&target];
        let was_dead = target_unit.dead;
        let mut amount = bullet.damage;
        let shield = target_unit.shield_comp.shield.max(0.0);
        if definition.max_damage_fraction > 0.0 {
            let cap = target_unit.max_health * definition.max_damage_fraction + shield;
            amount = amount.min(cap);
            health = health.min(cap);
        } else {
            health += shield;
        }
        let lifesteal = target_unit.health.min(amount).max(0.0) * definition.lifesteal;
        if definition.lifesteal > 0.0 {
            if let Some(owner) = bullet.owner {
                if let Some(owner) = units.units.get_mut(&owner) {
                    owner.heal(lifesteal);
                } else if let Some(owner) = self.world.buildings.get_mut(&owner) {
                    owner.heal(lifesteal);
                    self.world.block_indexer.notify_health_changed(owner);
                }
            }
        }
        if definition.pierce_armor {
            let _ = units.damage_unit_pierce(target, amount, true);
        } else if definition.armor_multiplier != 1.0 {
            let _ = units.damage_unit_armor_mult(target, amount, definition.armor_multiplier, true);
        } else {
            let _ = units.damage_unit(target, amount);
        }
        let target_type = units.units[&target].type_id;
        let knockback_multiplier = units.unit_type(target_type).knockback_multiplier;
        if knockback_multiplier > 0.0 {
            let unit = units.units.get_mut(&target).unwrap();
            let mut impulse = Vec2::new(unit.x - bullet.x, unit.y - bullet.y);
            impulse
                .nor()
                .scl(definition.knockback * 80.0 * knockback_multiplier);
            if definition.impact {
                impulse.set_angle(
                    bullet.rotation()
                        + if definition.knockback < 0.0 {
                            180.0
                        } else {
                            0.0
                        },
                );
            }
            unit.impulse(impulse);
        }
        if Mathf::chance(&mut self.world.rng, definition.status_chance as f64) {
            units.apply_status(
                target,
                definition.status,
                definition.status_duration,
                rules.wave_team,
                &mut self.world.rng,
            );
        }
        if !was_dead && units.units[&target].dead {
            self.combat.events.push(CombatEvent::UnitBulletDestroyed {
                unit: target,
                bullet: bullet.id,
            });
        }
        self.combat.events.push(CombatEvent::EntityHit {
            entity: target,
            bullet: bullet.id,
            damage: bullet.damage,
            pierce_armor: definition.pierce_armor,
            armor_multiplier: definition.armor_multiplier,
        });
        if definition.handle_pierce(bullet, health) {
            bullet.remove(definition, self);
        }
    }
    fn hit_tile(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        building: EntityId,
        x: f32,
        y: f32,
        initial_health: f32,
        direct: bool,
    ) {
        let target = self
            .hit_buildings
            .get(&building)
            .cloned()
            .or_else(|| self.world.buildings.get(&building).cloned())
            .unwrap();
        if definition.make_fire && target.team != bullet.team {
            self.create_fire(target.x, target.y);
        }
        if definition.heals() && target.team == bullet.team {
            if let Some(live) = self.world.buildings.get_mut(&building) {
                live.heal(
                    definition.heal_percent / 100.0 * live.max_health + definition.heal_amount,
                );
                self.world.block_indexer.notify_health_changed(live);
            }
            self.hit(bullet, definition, bullet.x, bullet.y);
        } else if target.team != bullet.team && direct {
            self.hit(bullet, definition, bullet.x, bullet.y);
            if definition.lifesteal > 0.0 {
                if let Some(owner) = bullet.owner {
                    let remaining = self
                        .world
                        .buildings
                        .get(&building)
                        .map_or(0.0, |b| b.health);
                    let amount = remaining.min(definition.damage).max(0.0) * definition.lifesteal;
                    if let Some(unit) = self
                        .units
                        .as_mut()
                        .and_then(|units| units.units.get_mut(&owner))
                    {
                        unit.heal(amount);
                    } else if let Some(building) = self.world.buildings.get_mut(&owner) {
                        building.heal(amount);
                        self.world.block_indexer.notify_health_changed(building);
                    }
                }
            }
        }
        if definition.handle_pierce(bullet, initial_health) {
            bullet.remove(definition, self);
        }
        let _ = (x, y); // the base BulletType uses the bullet coordinate for hit effects.
    }
    fn despawned(&mut self, bullet: &mut Bullet, definition: &BulletType) {
        if definition.despawn_hit {
            if let BulletDefinition::Liquid(liquid) =
                self.combat.bullet_types[bullet.type_id as usize].clone()
            {
                self.liquid_hit(bullet, &liquid, bullet.x, bullet.y);
            } else {
                self.hit_effects(bullet, definition, bullet.x, bullet.y, false);
            }
        } else {
            self.create_units(bullet, definition, bullet.x, bullet.y);
        }
        self.combat.events.push(CombatEvent::Effect {
            name: definition.despawn_effect.clone(),
            x: bullet.x,
            y: bullet.y,
            rotation: bullet.rotation(),
            color: definition.hit_color,
        });
        self.combat.events.push(CombatEvent::Sound {
            name: definition.despawn_sound.clone(),
            x: bullet.x,
            y: bullet.y,
            pitch: 1.0 + self.world.rng.range(definition.hit_sound_pitch_range),
            volume: 1.0,
        });
        self.combat.events.push(CombatEvent::Shake {
            x: bullet.x,
            y: bullet.y,
            intensity: definition.despawn_shake,
            duration: definition.despawn_shake,
        });
        if let BulletDefinition::Liquid(liquid_type) =
            &self.combat.bullet_types[bullet.type_id as usize]
        {
            let liquid = &self.world.liquids[liquid_type.liquid.unwrap() as usize];
            if !liquid.will_boil(self.combat.environment.heat) {
                self.combat.events.push(CombatEvent::Effect {
                    name: definition.hit_effect.clone(),
                    x: bullet.x,
                    y: bullet.y,
                    rotation: bullet.rotation(),
                    color: liquid.color,
                });
            }
        }
    }
    fn removed(&mut self, bullet: &mut Bullet, definition: &BulletType) {
        self.combat.events.push(CombatEvent::Removed {
            id: bullet.id,
            bullet_type: bullet.type_id,
            x: bullet.x,
            y: bullet.y,
            absorbed: bullet.absorbed,
        });
        if definition.trail_length > 0 {
            if let Some(trail) = &bullet.trail {
                if trail.size() > 0 {
                    self.combat.events.push(CombatEvent::TrailFade {
                        x: bullet.x,
                        y: bullet.y,
                        width: definition.trail_width,
                        color: definition.trail_color,
                        trail: trail.copy(),
                    });
                }
            }
        }
        if bullet.frags == 0 && definition.frag_on_despawn && definition.frag_bullet.is_some() {
            self.frags(bullet, definition, bullet.x, bullet.y);
        }
    }
}

struct WorldDamage<'a>(&'a mut World);
impl super::damage_laser::LineDamageContext for CombatContext<'_, '_> {
    fn line_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
        air: bool,
        ground: bool,
    ) -> Vec<super::damage_laser::LineUnit> {
        let units = self.units.as_ref().unwrap();
        units
            .enemy_units_in_rect(team, rect, None)
            .into_iter()
            .map(|id| &units.units[&id])
            .map(|u| super::damage_laser::LineUnit {
                target: Self::unit_snapshot(u),
                hitbox: u.hitbox.hitbox(u.x, u.y),
                hittable: u.hittable(units.unit_type(u.type_id)),
                check_target: u.check_target(air, ground),
            })
            .collect()
    }
    fn line_building(&self, id: EntityId) -> BulletBuilding {
        let building = self
            .world
            .buildings
            .get(&id)
            .or_else(|| self.hit_buildings.get(&id))
            .unwrap();
        let block = self.world.block(building.block);
        BulletBuilding {
            target: Self::target_snapshot(building),
            tile_position: building.tile,
            under_bullets: block.under_bullets,
            dead: building.dead,
            absorb_lasers: block.absorb_lasers,
        }
    }
    fn unit_collision(&mut self, unit: EntityId, bullet: EntityId, x: f32, y: f32) {
        self.combat
            .events
            .push(CombatEvent::UnitCollision { unit, bullet, x, y });
    }
}
impl super::dynamic_explosion::DynamicExplosionContext for CombatContext<'_, '_> {
    fn random_max(&mut self, max: f32) -> f32 {
        self.world.rng.random_max(max)
    }
    fn schedule(&mut self, delay: f32, task: super::dynamic_explosion::ExplosionTask) {
        self.world
            .timers
            .run(delay, SimulationTask::Combat(CombatTask::Explosion(task)));
    }
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32) {
        self.combat.events.push(CombatEvent::Effect {
            name: name.into(),
            x,
            y,
            rotation,
            color: crate::arc::graphics::Color::WHITE,
        });
    }
    fn shake(&mut self, x: f32, y: f32, intensity: f32, duration: f32) {
        self.combat.events.push(CombatEvent::Shake {
            x,
            y,
            intensity,
            duration,
        });
    }
}
impl super::lightning::LightningContext for CombatContext<'_, '_> {
    fn create_damage_bullet(
        &mut self,
        branch: super::lightning::LightningBranch,
        x: f32,
        y: f32,
        rotation: f32,
    ) {
        let mut spawn = BulletSpawn::new(branch.bullet_type, branch.team, x, y, rotation);
        spawn.owner = branch.owner;
        spawn.damage = branch.damage * branch.damage_multiplier;
        spawn.damage_multiplier = branch.damage_multiplier;
        self.create(spawn);
    }
    fn jitter(&mut self, range: f32) -> f32 {
        self.world.rng.range(range)
    }
    fn insulated_enemy(&self, team: TeamId, x: i32, y: i32) -> bool {
        self.world
            .build(x, y)
            .is_some_and(|b| b.team != team && self.world.block(b.block).insulated)
    }
    fn nearby_enemy_units(
        &self,
        team: TeamId,
        rect: crate::arc::math::geom::Rect,
    ) -> Vec<super::lightning::LightningTarget> {
        let units = self.units.as_ref().unwrap();
        units
            .enemy_units_in_rect(team, rect, None)
            .into_iter()
            .map(|id| &units.units[&id])
            .map(|u| super::lightning::LightningTarget {
                id: u.id,
                position: Vec2::new(u.x, u.y),
                flying: u.is_flying(),
                grounded: u.is_grounded(),
            })
            .collect()
    }
    fn lightning_effect(
        &mut self,
        x: f32,
        y: f32,
        rotation: f32,
        color: crate::arc::graphics::Color,
        lines: Vec<Vec2>,
    ) {
        self.combat.events.push(CombatEvent::Lightning {
            x,
            y,
            rotation,
            color,
            lines,
        });
    }
}
impl damage::TileDamageWorld for WorldDamage<'_> {
    fn width(&self) -> i32 {
        self.0.width()
    }
    fn height(&self) -> i32 {
        self.0.height()
    }
    fn building_at(&self, x: i32, y: i32) -> Option<damage::ExplosionBuilding> {
        let b = self.0.build(x, y)?;
        Some(damage::ExplosionBuilding {
            id: b.id,
            team: b.team,
            health: b.health,
            size: self.0.block(b.block).size,
        })
    }
    fn damage_building(
        &mut self,
        id: EntityId,
        _source: Option<EntityId>,
        _team: Option<TeamId>,
        amount: f32,
    ) {
        self.0.damage_building(id, amount);
    }
}
