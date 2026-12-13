//! Borrowed views of the one projectile state used by walls and force projectors.
use super::{Bullet, BulletContext, BulletType};
use crate::world::blocks::defense::{force_projector::ShieldBullet, wall::WallBullet};
use crate::{EntityId, TeamId};

pub struct WallBulletRef<'a> {
    pub bullet: &'a mut Bullet,
    pub definition: &'a BulletType,
    pub owner_building: crate::world::BuildingRef,
}
impl WallBullet for WallBulletRef<'_> {
    fn position(&self) -> (f32, f32) {
        (self.bullet.x, self.bullet.y)
    }
    fn velocity(&self) -> (f32, f32) {
        (self.bullet.vel.x, self.bullet.vel.y)
    }
    fn rotation(&self) -> f32 {
        self.bullet.rotation()
    }
    fn damage(&self) -> f32 {
        self.bullet.damage
    }
    fn reflectable(&self) -> bool {
        self.definition.reflectable
    }
    fn set_position(&mut self, x: f32, y: f32) {
        self.bullet.x = x;
        self.bullet.y = y;
    }
    fn set_velocity(&mut self, x: f32, y: f32) {
        self.bullet.vel.x = x;
        self.bullet.vel.y = y;
    }
    fn set_owner(&mut self, owner: EntityId) {
        self.bullet.owner = Some(owner);
        self.bullet.owner_unit = None;
        self.bullet.owner_building = Some(self.owner_building.clone());
    }
    fn set_team(&mut self, team: TeamId) {
        self.bullet.team = team;
    }
    fn advance_time(&mut self, amount: f32) {
        self.bullet.time += amount;
    }
}

pub struct ShieldBulletRef<'a, C: BulletContext> {
    pub bullet: &'a mut Bullet,
    pub definition: &'a BulletType,
    pub context: &'a mut C,
}
impl<C: BulletContext> ShieldBullet for ShieldBulletRef<'_, C> {
    fn position(&self) -> (f32, f32) {
        (self.bullet.x, self.bullet.y)
    }
    fn team(&self) -> TeamId {
        self.bullet.team
    }
    fn absorbable(&self) -> bool {
        self.definition.absorbable
    }
    fn absorbed(&self) -> bool {
        self.bullet.absorbed
    }
    fn shield_damage(&self) -> f32 {
        self.definition.shield_damage(self.bullet)
    }
    fn absorb(&mut self) -> std::io::Result<()> {
        self.bullet.absorb(self.definition, self.context)
    }
}
