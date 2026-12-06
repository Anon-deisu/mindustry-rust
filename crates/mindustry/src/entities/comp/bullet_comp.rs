// Source: core/src/mindustry/entities/comp/BulletComp.java
use crate::arc::math::geom::{Geometry, Rect};
use crate::entities::{
    bullet::BulletType,
    mover::{Mover, MovingBullet},
};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::{Mathf, Vec2},
};

#[derive(Clone, Copy, Debug)]
pub struct BulletTarget {
    pub id: EntityId,
    pub team: Option<TeamId>,
    pub position: Vec2,
    pub rotation: Option<f32>,
    pub health: Option<f32>,
    pub valid: bool,
    pub flying: Option<bool>,
}
#[derive(Clone, Copy, Debug)]
pub struct BulletBuilding {
    pub target: BulletTarget,
    pub tile_position: TilePosition,
    pub under_bullets: bool,
    pub dead: bool,
    pub absorb_lasers: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct BulletTile {
    pub has_surface: bool,
    pub block_is_air: bool,
    pub static_wall: bool,
}
#[derive(Clone, Debug)]
pub struct StickyTarget {
    pub id: EntityId,
    pub reference: BulletPositionData,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub rotation_offset: f32,
}

#[derive(Clone, Debug)]
pub enum BulletPositionData {
    Position(Vec2),
    Unit(crate::entities::unit_ref::UnitRef),
    Building(crate::world::BuildingRef),
}

/// Integration boundary for type polymorphism, world lookup, damage, and visuals.
/// Every hook is required: no event or collision can silently disappear.
pub trait BulletContext {
    fn add_to_groups(&mut self, reference: &crate::entities::entity_pool::EntityHandle);
    fn remove_from_groups(&mut self, reference: &crate::entities::entity_pool::EntityHandle);
    fn queue_free(&mut self, handle: crate::entities::entity_pool::EntityHandle);
    fn groups_clearing(&self) -> bool;
    fn world_size(&self) -> (i32, i32);
    fn target(&self, id: EntityId) -> Option<BulletTarget>;
    fn capture_target(&self, id: EntityId) -> BulletPositionData;
    fn resolve_target(&self, reference: &BulletPositionData) -> BulletTarget;
    fn building_at(&self, x: i32, y: i32) -> Option<BulletBuilding>;
    fn building_ref_at(&self, x: i32, y: i32) -> Option<crate::world::BuildingRef>;
    fn resolve_building(&self, reference: &crate::world::BuildingRef) -> &crate::world::Building;
    fn building_under_bullets(&self, reference: &crate::world::BuildingRef) -> bool;
    fn building_absorb_lasers(&self, reference: &crate::world::BuildingRef) -> bool;
    fn aim_building_ref(&self, tile: TilePosition) -> Option<crate::world::BuildingRef>;
    fn tile_at(&self, x: i32, y: i32) -> Option<BulletTile>;
    fn aim_building(&self, tile: TilePosition) -> Option<EntityId>;
    fn building_collides(&mut self, bullet: &Bullet, building: EntityId) -> bool;
    fn building_collides_ref(&mut self, bullet: &Bullet, building: &crate::world::BuildingRef) -> bool;
    fn type_test_collision(&mut self, bullet: &Bullet, building: EntityId) -> bool;
    fn type_test_collision_ref(&mut self, bullet: &Bullet, building: &crate::world::BuildingRef) -> bool;
    fn building_collision(
        &mut self,
        bullet: &mut Bullet,
        building: EntityId,
    ) -> std::io::Result<bool>;
    fn building_collision_ref(
        &mut self,
        bullet: &mut Bullet,
        building: &crate::world::BuildingRef,
    ) -> std::io::Result<bool>;
    fn init_type(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()>;
    fn update_type(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        delta: f32,
    ) -> std::io::Result<()>;
    fn hit(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        x: f32,
        y: f32,
    ) -> std::io::Result<()>;
    fn hit_entity(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        target: EntityId,
        health: f32,
    ) -> std::io::Result<()>;
    fn hit_entity_ref(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        target: &crate::entities::UnitRef,
        health: f32,
    ) -> std::io::Result<()>;
    fn hit_tile(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        building: EntityId,
        x: f32,
        y: f32,
        initial_health: f32,
        direct: bool,
    ) -> std::io::Result<()>;
    fn hit_tile_ref(
        &mut self,
        bullet: &mut Bullet,
        definition: &BulletType,
        building: &crate::world::BuildingRef,
        x: f32,
        y: f32,
        initial_health: f32,
        direct: bool,
    ) -> std::io::Result<()>;
    fn despawned(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()>;
    fn removed(&mut self, bullet: &mut Bullet, definition: &BulletType) -> std::io::Result<()>;
}

pub struct Bullet {
    pub identity: crate::entities::entity_pool::EntityHandle,
    pub id: EntityId,
    pub type_id: ContentId,
    pub team: TeamId,
    pub owner: Option<EntityId>,
    pub shooter: Option<EntityId>,
    pub owner_unit: Option<crate::entities::unit_ref::UnitRef>,
    pub shooter_unit: Option<crate::entities::unit_ref::UnitRef>,
    pub owner_building: Option<crate::world::BuildingRef>,
    pub shooter_building: Option<crate::world::BuildingRef>,
    pub owner_bullet: Option<crate::entities::entity_pool::EntityHandle>,
    pub shooter_bullet: Option<crate::entities::entity_pool::EntityHandle>,
    pub x: f32,
    pub y: f32,
    pub last_x: f32,
    pub last_y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub hit_size: f32,
    pub damage: f32,
    /// Retains the owner's multiplier when that owner leaves the entity store.
    pub owner_damage_multiplier: f32,
    pub time: f32,
    pub lifetime: f32,
    pub rotation: f32,
    pub vel: Vec2,
    pub collided: Vec<EntityId>,
    pub fdata: f32,
    pub data_liquid: Option<crate::ctype::ContentRef>,
    pub data_bullet: Option<crate::entities::entity_pool::EntityHandle>,
    pub data_position: Option<BulletPositionData>,
    pub driver_data: Option<
        std::rc::Rc<
            std::cell::RefCell<crate::world::blocks::distribution::mass_driver::DriverBulletData>,
        >,
    >,
    pub keep_alive: bool,
    pub just_spawned: bool,
    pub aim_tile: Option<TilePosition>,
    pub aim_x: f32,
    pub aim_y: f32,
    pub origin_x: f32,
    pub origin_y: f32,
    pub building_damage_multiplier: f32,
    pub mover: Option<Mover>,
    pub absorbed: bool,
    pub hit: bool,
    pub added: bool,
    pub frags: i32,
    pub sticky_target: Option<StickyTarget>,
    pub timers: [f32; 6],
    pub trail: Option<crate::graphics::Trail>,
}
impl Bullet {
    pub fn new(id: EntityId, type_id: ContentId, team: TeamId) -> Self {
        Self {
            identity: crate::entities::entity_pool::EntityHandle::new(id),
            id,
            type_id,
            team,
            owner: None,
            shooter: None,
            owner_unit: None,
            shooter_unit: None,
            owner_building: None,
            shooter_building: None,
            owner_bullet: None,
            shooter_bullet: None,
            x: 0.0,
            y: 0.0,
            last_x: 0.0,
            last_y: 0.0,
            delta_x: 0.0,
            delta_y: 0.0,
            hit_size: 0.0,
            damage: 0.0,
            owner_damage_multiplier: 1.0,
            time: 0.0,
            lifetime: 0.0,
            rotation: 0.0,
            vel: Vec2::new(0.0, 0.0),
            collided: Vec::with_capacity(6),
            fdata: 0.0,
            data_liquid: None,
            data_bullet: None,
            data_position: None,
            driver_data: None,
            keep_alive: false,
            just_spawned: true,
            aim_tile: None,
            aim_x: 0.0,
            aim_y: 0.0,
            origin_x: 0.0,
            origin_y: 0.0,
            building_damage_multiplier: 0.0,
            mover: None,
            absorbed: false,
            hit: false,
            added: false,
            frags: 0,
            sticky_target: None,
            timers: [0.0; 6],
            trail: None,
        }
    }
    /// TimerComp.timer; direct Interval.get callers retain their separate semantics.
    pub fn timer(&mut self, index: usize, interval: f32, time: f32) -> bool {
        super::timer_comp::timer(&mut self.timers, index, interval, time)
    }
    pub fn add(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
    ) -> std::io::Result<()> {
        if self.added {
            return Ok(());
        } // EntityProcess-generated add guard.
        context.add_to_groups(&self.identity);
        // EntityProcess equal-priority ordering is BulletComp, EntityComp, HitboxComp.
        // Thus init observes added == false, despite group membership already existing.
        context.init_type(self, definition)?;
        self.added = true;
        self.update_last_position();
        Ok(())
    }
    pub fn remove(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
    ) -> std::io::Result<()> {
        if !self.added {
            return Ok(());
        } // EntityProcess-generated remove guard.
        context.remove_from_groups(&self.identity);
        if !context.groups_clearing() {
            if !self.hit {
                context.despawned(self, definition)?;
            }
            context.removed(self, definition)?;
            self.collided.clear();
        }
        self.added = false;
        context.queue_free(self.identity.clone());
        Ok(())
    }
    pub fn update_last_position(&mut self) {
        self.delta_x = self.x - self.last_x;
        self.delta_y = self.y - self.last_y;
        self.last_x = self.x;
        self.last_y = self.y;
    }
    /// Exact EntityProcess alphabetical reset. Initialized reference fields
    /// collided, team, timer, and vel are retained; every other field resets.
    pub fn reset_generated(&mut self) {
        self.absorbed = false;
        self.added = false;
        self.aim_tile = None;
        self.aim_x = 0.0;
        self.aim_y = 0.0;
        self.building_damage_multiplier = 0.0;
        self.damage = 0.0;
        self.data_liquid = None;
        self.data_bullet = None;
        self.data_position = None;
        self.driver_data = None;
        self.delta_x = 0.0;
        self.delta_y = 0.0;
        self.fdata = 0.0;
        self.frags = 0;
        self.hit = false;
        self.hit_size = 0.0;
        self.id = crate::entities::entity_group::next_id();
        self.identity.set_id(self.id);
        self.just_spawned = true;
        self.keep_alive = false;
        self.last_x = 0.0;
        self.last_y = 0.0;
        self.lifetime = 0.0;
        self.mover = None;
        self.origin_x = 0.0;
        self.origin_y = 0.0;
        self.owner = None;
        self.owner_unit = None;
        self.owner_building = None;
        self.owner_bullet = None;
        self.rotation = 0.0;
        self.shooter = None;
        self.shooter_unit = None;
        self.shooter_building = None;
        self.shooter_bullet = None;
        self.sticky_target = None;
        self.time = 0.0;
        self.trail = None;
        self.type_id = -1;
        self.x = 0.0;
        self.y = 0.0;
        self.owner_damage_multiplier = 1.0;
    }
    pub fn absorb(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
    ) -> std::io::Result<()> {
        self.absorbed = true;
        self.remove(definition, context)
    }
    pub fn has_collided(&self, id: EntityId) -> bool {
        self.collided.contains(&id)
    }
    pub fn collides(&self, definition: &BulletType, other: BulletTarget) -> bool {
        definition.collides
            && other.team.is_some_and(|team| team != self.team)
            && other.flying.is_none_or(|flying| {
                if flying {
                    definition.collides_air
                } else {
                    definition.collides_ground
                }
            })
            && !(definition.pierce && self.has_collided(other.id))
            && self.sticky_target.is_none()
    }
    pub fn collision(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
        other: BulletTarget,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        let BulletPositionData::Unit(reference) = context.capture_target(other.id) else {
            unreachable!("Bullet Hitboxc collisions are Unit objects");
        };
        self.collision_ref(definition, context, &reference, x, y)
    }
    pub fn collision_ref(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
        other: &crate::entities::UnitRef,
        x: f32,
        y: f32,
    ) -> std::io::Result<()> {
        let reference = BulletPositionData::Unit(other.clone());
        if definition.sticky {
            if self.sticky_target.is_none() {
                self.x = x + self.vel.x;
                self.y = y + self.vel.y;
                self.stick_to_ref(definition, context, reference);
            }
        } else {
            context.hit(self, definition, x, y)?;
            if !definition.pierce {
                self.hit = true;
                self.remove(definition, context)?;
            } else {
                self.collided.push(other.id());
            }
            let health = context.resolve_target(&reference).health.unwrap();
            context.hit_entity_ref(self, definition, other, health)?;
        }
        Ok(())
    }
    pub fn stick_to(
        &mut self,
        definition: &BulletType,
        context: &impl BulletContext,
        other: BulletTarget,
    ) {
        self.stick_to_ref(definition, context, context.capture_target(other.id));
    }
    fn stick_to_ref(
        &mut self,
        definition: &BulletType,
        context: &impl BulletContext,
        reference: BulletPositionData,
    ) {
        self.lifetime += definition.sticky_extra_lifetime;
        let other = context.resolve_target(&reference);
        self.sticky_target = Some(StickyTarget {
            id: other.id,
            reference,
            x: self.x - other.position.x,
            y: self.y - other.position.y,
            rotation: other.rotation.unwrap_or(0.0),
            rotation_offset: self.rotation,
        });
    }
    pub fn update(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
        delta: f32,
    ) -> std::io::Result<()> {
        if !self.just_spawned {
            self.x += self.vel.x * delta;
            self.y += self.vel.y * delta;
            let scale = Mathf::max_zero(1.0 - definition.drag * delta);
            self.vel.x *= scale;
            self.vel.y *= scale;
        }
        self.just_spawned = false;
        if let Some(mover) = self.mover.clone() {
            mover(self, delta);
        }
        if definition.accel != 0.0 {
            self.vel
                .set_length(self.vel.len() + definition.accel * delta);
        }
        context.update_type(self, definition, delta)?;
        if let Some(sticky) = &self.sticky_target {
            let target = context.resolve_target(&sticky.reference);
            if target.health.is_some() && target.valid {
                let rotate = target
                    .rotation
                    .map_or(0.0, |rotation| rotation - sticky.rotation);
                let mut offset = Vec2::new(sticky.x, sticky.y);
                offset.rotate(rotate);
                self.x = offset.x + target.position.x;
                self.y = offset.y + target.position.y;
                self.rotation = rotate + sticky.rotation_offset;
                self.vel.set_angle(self.rotation);
            }
        } else if definition.collides_tiles && definition.collides && definition.collides_ground {
            self.tile_raycast(
                definition,
                context,
                Self::to_tile(self.last_x),
                Self::to_tile(self.last_y),
                Self::to_tile(self.x),
                Self::to_tile(self.y),
            )?;
        }
        if definition.remove_after_pierce
            && definition.pierce_cap != -1
            && self.collided.len() as i32 >= definition.pierce_cap
        {
            self.hit = true;
            self.remove(definition, context)?;
        }
        if self.keep_alive {
            self.time -= delta;
            self.keep_alive = false;
        }
        Ok(())
    }
    pub fn turn(&mut self, definition: &BulletType, x: f32, y: f32, delta: f32) {
        let mut offset = Vec2::new(x * delta, y * delta);
        offset.rotate(self.vel.angle());
        self.vel.x += offset.x;
        self.vel.y += offset.y;
        self.vel.limit(definition.speed);
    }
    fn check_under_build_ref(
        &self,
        definition: &BulletType,
        context: &impl BulletContext,
        build: &crate::world::BuildingRef,
        x: f32,
        y: f32,
    ) -> bool {
        !context.building_under_bullets(build)
            || self.aim_tile.and_then(|tile| context.aim_building_ref(tile)).as_ref() == Some(build)
            || definition.hit_under
            || context.resolve_building(build).team == self.team
            || (definition.pierce
                && self.aim_tile.is_some_and(|tile| {
                    let aim_x = (tile >> 16) as i16 as f32 * 8.0;
                    let aim_y = tile as i16 as f32 * 8.0;
                    Mathf::dst(x, y, self.origin_x, self.origin_y)
                        > Mathf::dst(aim_x, aim_y, self.origin_x, self.origin_y) + 2.0
                }))
            || (self.aim_x == -1.0 && self.aim_y == -1.0)
    }
    pub fn check_under_build(
        &self,
        definition: &BulletType,
        context: &impl BulletContext,
        build: BulletBuilding,
        x: f32,
        y: f32,
    ) -> bool {
        self.check_under_build_with_aim(
            definition,
            self.aim_tile.and_then(|tile| context.aim_building(tile)),
            build,
            x,
            y,
        )
    }
    pub fn check_under_build_with_aim(
        &self,
        definition: &BulletType,
        aim_building: Option<EntityId>,
        build: BulletBuilding,
        x: f32,
        y: f32,
    ) -> bool {
        !build.under_bullets
            || aim_building == Some(build.target.id)
            || definition.hit_under
            || build.target.team == Some(self.team)
            || (definition.pierce
                && self.aim_tile.is_some_and(|tile| {
                    let aim_x = (tile >> 16) as i16 as f32 * 8.0;
                    let aim_y = tile as i16 as f32 * 8.0;
                    Mathf::dst(x, y, self.origin_x, self.origin_y)
                        > Mathf::dst(aim_x, aim_y, self.origin_x, self.origin_y) + 2.0
                }))
            || (self.aim_x == -1.0 && self.aim_y == -1.0)
    }
    pub fn tile_raycast(
        &mut self,
        definition: &BulletType,
        context: &mut impl BulletContext,
        x1: i32,
        y1: i32,
        x2: i32,
        y2: i32,
    ) -> std::io::Result<()> {
        let (mut x, mut y) = (x1, y1);
        let dx = (x2 - x).abs();
        let dy = (y2 - y).abs();
        let sx = if x < x2 { 1 } else { -1 };
        let sy = if y < y2 { 1 } else { -1 };
        let mut error = dx - dy;
        let (width, height) = context.world_size();
        while x >= 0 && y >= 0 && x < width && y < height {
            let build = context.building_ref_at(x, y);
            if definition.collide_floor || definition.collide_terrain {
                let tile = context.tile_at(x, y);
                if (definition.collide_floor
                    && tile.is_none_or(|tile| tile.has_surface || !tile.block_is_air))
                    || (definition.collide_terrain && tile.is_some_and(|tile| tile.static_wall))
                {
                    self.remove(definition, context)?;
                    self.hit = true;
                    return Ok(());
                }
            }
            if let Some(build) = build {
                if self.added
                    && self.check_under_build_ref(
                        definition,
                        context,
                        &build,
                        x as f32 * 8.0,
                        y as f32 * 8.0,
                    )
                    && context.building_collides_ref(self, &build)
                    && context.type_test_collision_ref(self, &build)
                    && !context.resolve_building(&build).dead
                    && (definition.collides_team || context.resolve_building(&build).team != self.team)
                    && !(definition.pierce_building
                        && self.has_collided(context.resolve_building(&build).id))
                {
                    if definition.sticky {
                        if context.resolve_building(&build).team != self.team {
                            // The Java endpoint is intentionally tile coordinates, not world coordinates.
                            if let Some(hit) = Geometry::raycast_rect(
                                self.last_x,
                                self.last_y,
                                x as f32,
                                y as f32,
                                Rect::new(x as f32 * 8.0 - 4.0, y as f32 * 8.0 - 4.0, 8.0, 8.0),
                            ) {
                                self.x = hit.x;
                                self.y = hit.y;
                            }
                            self.stick_to_ref(
                                definition, context, BulletPositionData::Building(build.clone()),
                            );
                            return Ok(());
                        }
                    } else {
                        let mut remove = false;
                        let mut do_remove = false;
                        let health = context.resolve_building(&build).health;
                        if context.resolve_building(&build).team != self.team {
                            remove = context.building_collision_ref(self, &build)?;
                        }
                        if remove || definition.collides_team {
                            if Mathf::dst2(self.last_x, self.last_y, x as f32 * 8.0, y as f32 * 8.0)
                                < Mathf::dst2(self.last_x, self.last_y, self.x, self.y)
                            {
                                self.x = x as f32 * 8.0;
                                self.y = y as f32 * 8.0;
                            }
                            if !definition.pierce_building {
                                self.hit = true;
                                do_remove = true;
                            } else {
                                self.collided.push(context.resolve_building(&build).id);
                            }
                        }
                        context.hit_tile_ref(
                            self,
                            definition,
                            &build,
                            x as f32 * 8.0,
                            y as f32 * 8.0,
                            health,
                            true,
                        )?;
                        if do_remove {
                            self.remove(definition, context)?;
                        }
                        if definition.laser_bullet && context.building_absorb_lasers(&build) {
                            self.hit = true;
                            self.remove(definition, context)?;
                            return Ok(());
                        }
                        if definition.pierce_building {
                            return Ok(());
                        }
                    }
                }
            }
            if x == x2 && y == y2 {
                break;
            }
            let twice = 2 * error;
            if twice > -dy {
                error -= dy;
                x += sx;
            }
            if twice < dx {
                error += dx;
                y += sy;
            }
        }
        Ok(())
    }
    pub fn init_vel(&mut self, angle: f32, amount: f32) {
        self.vel.trns(angle, amount);
        self.rotation = angle;
    }
    pub fn set_rotation(&mut self, angle: f32) {
        self.rotation = angle;
        self.vel.set_angle(angle);
    }
    pub fn rotation(&self) -> f32 {
        if self.vel.is_zero_margin(0.001) {
            self.rotation
        } else {
            self.vel.angle()
        }
    }
    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
    fn to_tile(value: f32) -> i32 {
        (value / 8.0 + 0.5).floor() as i32
    }
}
impl MovingBullet for Bullet {
    fn time(&self) -> f32 {
        self.time
    }
    fn move_relative(&mut self, x: f32, y: f32, delta: f32) {
        let mut offset = Vec2::new(x * delta, y * delta);
        offset.rotate(self.rotation());
        self.x += offset.x;
        self.y += offset.y;
    }
}
