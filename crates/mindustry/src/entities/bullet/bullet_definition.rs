//! Runtime subtype dispatch preserves each translated BulletType subclass.
use super::{
    ArtilleryBulletType, BasicBulletType, BombBulletType, Bullet, BulletType, LaserBoltBulletType,
    MissileBulletType,
};
use crate::graphics::DrawList;

#[derive(Clone, Debug)]
pub enum BulletDefinition {
    Base(BulletType),
    Basic(BasicBulletType),
    Bomb(BombBulletType),
    Missile(MissileBulletType),
    LaserBolt(LaserBoltBulletType),
    Artillery(ArtilleryBulletType),
}
impl BulletDefinition {
    pub fn initialize(&mut self) {
        self.deref_mut().init();
        match self {
            Self::Base(_) => {}
            Self::Basic(b) => b.load(),
            Self::Bomb(b) => b.basic.load(),
            Self::Missile(b) => b.basic.load(),
            Self::LaserBolt(b) => b.basic.load(),
            Self::Artillery(b) => b.basic.load(),
        }
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        region_exists: &impl Fn(&str) -> bool,
    ) {
        match self {
            Self::Base(base) => base.draw_trail(bullet, draw),
            Self::Basic(basic) => basic.draw(bullet, draw, region_exists),
            Self::Bomb(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Missile(b) => b.basic.draw(bullet, draw, region_exists),
            Self::LaserBolt(b) => b.draw(bullet, draw, region_exists),
            Self::Artillery(b) => b.basic.draw(bullet, draw, region_exists),
        }
    }
    pub fn update_subclass(
        &self,
        bullet: &mut Bullet,
        time: f32,
        events: &mut Vec<crate::entities::CombatEvent>,
    ) {
        if let Self::Artillery(b) = self {
            b.update_subclass(bullet, time, events);
        }
    }
}
use std::ops::{Deref, DerefMut};
impl Deref for BulletDefinition {
    type Target = BulletType;
    fn deref(&self) -> &Self::Target {
        match self {
            Self::Base(base) => base,
            Self::Basic(basic) => &basic.base,
            Self::Bomb(b) => &b.basic.base,
            Self::Missile(b) => &b.basic.base,
            Self::LaserBolt(b) => &b.basic.base,
            Self::Artillery(b) => &b.basic.base,
        }
    }
}
impl DerefMut for BulletDefinition {
    fn deref_mut(&mut self) -> &mut Self::Target {
        match self {
            Self::Base(base) => base,
            Self::Basic(basic) => &mut basic.base,
            Self::Bomb(b) => &mut b.basic.base,
            Self::Missile(b) => &mut b.basic.base,
            Self::LaserBolt(b) => &mut b.basic.base,
            Self::Artillery(b) => &mut b.basic.base,
        }
    }
}
impl From<BulletType> for BulletDefinition {
    fn from(value: BulletType) -> Self {
        Self::Base(value)
    }
}
impl From<BasicBulletType> for BulletDefinition {
    fn from(value: BasicBulletType) -> Self {
        Self::Basic(value)
    }
}
impl From<BombBulletType> for BulletDefinition {
    fn from(value: BombBulletType) -> Self {
        Self::Bomb(value)
    }
}
impl From<MissileBulletType> for BulletDefinition {
    fn from(value: MissileBulletType) -> Self {
        Self::Missile(value)
    }
}
impl From<LaserBoltBulletType> for BulletDefinition {
    fn from(value: LaserBoltBulletType) -> Self {
        Self::LaserBolt(value)
    }
}
impl From<ArtilleryBulletType> for BulletDefinition {
    fn from(value: ArtilleryBulletType) -> Self {
        Self::Artillery(value)
    }
}
