//! Runtime subtype dispatch preserves each translated BulletType subclass.
use super::{
    ArtilleryBulletType, BasicBulletType, BombBulletType, Bullet, BulletType, FireBulletType,
    LaserBoltBulletType, LaserBulletType, LightningBulletType, MissileBulletType,
    SpaceLiquidBulletType,LiquidBulletType,FlakBulletType,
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
    Fire(FireBulletType),
    SpaceLiquid(SpaceLiquidBulletType),
    Lightning(LightningBulletType),
    Laser(LaserBulletType),
    Liquid(LiquidBulletType),
    Flak(FlakBulletType),
}
impl BulletDefinition {
    pub fn initialize(&mut self) {
        self.deref_mut().init();
        match self {
            Self::Base(_) | Self::Fire(_) | Self::SpaceLiquid(_) | Self::Liquid(_) => {}
            Self::Lightning(b) => {
                b.base.range = b.calculate_range();
            }
            Self::Laser(b) => b.initialize(),
            Self::Basic(b) => b.load(),
            Self::Bomb(b) => b.basic.load(),
            Self::Missile(b) => b.basic.load(),
            Self::LaserBolt(b) => b.basic.load(),
            Self::Artillery(b) => b.basic.load(),
            Self::Flak(b)=>b.basic.load(),
        }
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        region_exists: &impl Fn(&str) -> bool,
        liquids: &[crate::type_::Liquid],
        environment_heat:f32,
    ) {
        match self {
            Self::Base(base) => base.draw_trail(bullet, draw),
            Self::Basic(basic) => basic.draw(bullet, draw, region_exists),
            Self::Bomb(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Missile(b) => b.basic.draw(bullet, draw, region_exists),
            Self::LaserBolt(b) => b.draw(bullet, draw, region_exists),
            Self::Artillery(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Fire(b) => b.draw(bullet, draw),
            Self::SpaceLiquid(b) => b.draw(bullet, draw, bullet.data_liquid.map(|id|&liquids[id as usize])),
            Self::Lightning(b) => b.base.draw_trail(bullet, draw),
            Self::Laser(b) => b.draw(bullet, draw),
            Self::Liquid(b)=>b.draw(bullet,draw,&liquids[b.liquid.unwrap() as usize],environment_heat),
            Self::Flak(b)=>b.basic.draw(bullet,draw,region_exists),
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
            Self::Fire(b) => &b.base,
            Self::SpaceLiquid(b) => &b.base,
            Self::Lightning(b) => &b.base,
            Self::Laser(b) => &b.base,
            Self::Liquid(b)=>&b.base,
            Self::Flak(b)=>&b.basic.base,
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
            Self::Fire(b) => &mut b.base,
            Self::SpaceLiquid(b) => &mut b.base,
            Self::Lightning(b) => &mut b.base,
            Self::Laser(b) => &mut b.base,
            Self::Liquid(b)=>&mut b.base,
            Self::Flak(b)=>&mut b.basic.base,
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
impl From<FireBulletType> for BulletDefinition {
    fn from(value: FireBulletType) -> Self {
        Self::Fire(value)
    }
}
impl From<SpaceLiquidBulletType> for BulletDefinition {
    fn from(value: SpaceLiquidBulletType) -> Self {
        Self::SpaceLiquid(value)
    }
}
impl From<LightningBulletType> for BulletDefinition {
    fn from(value: LightningBulletType) -> Self {
        Self::Lightning(value)
    }
}
impl From<LaserBulletType> for BulletDefinition {
    fn from(value: LaserBulletType) -> Self {
        Self::Laser(value)
    }
}
impl From<LiquidBulletType> for BulletDefinition {fn from(value:LiquidBulletType)->Self{Self::Liquid(value)}}
impl From<FlakBulletType> for BulletDefinition {fn from(value:FlakBulletType)->Self{Self::Flak(value)}}
