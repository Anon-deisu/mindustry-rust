//! Runtime subtype dispatch preserves each translated BulletType subclass.
use super::{
    ArtilleryBulletType, BasicBulletType, BombBulletType, Bullet, BulletType, ContinuousBulletType,
    ContinuousFlameBulletType, ContinuousLaserBulletType, EmpBulletType, EmptyBulletType,
    ExplosionBulletType, FireBulletType, FlakBulletType, InterceptorBulletType,
    LaserBoltBulletType, LaserBulletType, LightningBulletType, LiquidBulletType, MassDriverBolt,
    MissileBulletType, MultiBulletType, PointBulletType, PointLaserBulletType, RailBulletType,
    SapBulletType, ShrapnelBulletType, SpaceLiquidBulletType,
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
    Empty(EmptyBulletType),
    Explosion(ExplosionBulletType),
    Shrapnel(ShrapnelBulletType),
    Continuous(ContinuousBulletType),
    ContinuousLaser(ContinuousLaserBulletType),
    ContinuousFlame(ContinuousFlameBulletType),
    Rail(RailBulletType),
    Interceptor(InterceptorBulletType),
    Point(PointBulletType),
    PointLaser(PointLaserBulletType),
    Multi(MultiBulletType),
    Sap(SapBulletType),
    Emp(EmpBulletType),
    MassDriver(MassDriverBolt),
}
impl BulletDefinition {
    pub fn range_with_units(
        &self,
        definitions: &[Self],
        unit_range: &mut dyn FnMut(&crate::ctype::ContentRef) -> Option<f32>,
    ) -> f32 {
        match self {
            Self::Multi(b) => b.calculate_range(|id| {
                definitions[id as usize].range_with_units(definitions, unit_range)
            }),
            Self::Laser(b) => b.length.max(b.max_range),
            Self::Lightning(b) => b.calculate_range(),
            Self::Shrapnel(b) => b.calculate_range(),
            Self::Rail(b) => b.calculate_range(),
            Self::Sap(b) => b.calculate_range(),
            Self::Continuous(b) => b.calculate_range(),
            Self::ContinuousLaser(b) => b.continuous_base.calculate_range(),
            Self::ContinuousFlame(b) => b.continuous_base.calculate_range(),
            _ => self
                .deref()
                .calculate_range(self.spawn_unit.as_ref().or(self.despawn_unit.as_ref()).and_then(unit_range)),
        }
    }
    pub fn continuous_type(&self) -> Option<&ContinuousBulletType> {
        match self {
            Self::Continuous(b) => Some(b),
            Self::ContinuousLaser(b) => Some(&b.continuous_base),
            Self::ContinuousFlame(b) => Some(&b.continuous_base),
            _ => None,
        }
    }
    pub fn continuous_state(&self, bullet: &Bullet) -> Option<(&ContinuousBulletType, f32)> {
        match self {
            Self::Continuous(b) => Some((b, b.current_length(bullet))),
            Self::ContinuousLaser(b) => Some((&b.continuous_base, b.current_length(bullet))),
            Self::ContinuousFlame(b) => Some((&b.continuous_base, b.current_length(bullet))),
            _ => None,
        }
    }
    pub fn continuous_damage(&self) -> f32 {
        if let Self::PointLaser(b) = self {
            return b.continuous_damage();
        }
        self.continuous_type()
            .map_or(-1.0, ContinuousBulletType::continuous_damage)
    }
    pub fn estimate_dps(
        id: crate::ContentId,
        definitions: &[Self],
        unit_dps: &dyn Fn(&crate::ctype::ContentRef) -> f32,
    ) -> f32 {
        let definition = &definitions[id as usize];
        if let Self::Multi(b) = definition {
            return b.estimate_dps(|id| Self::estimate_dps(id, definitions, unit_dps));
        }
        if let Self::PointLaser(b) = definition {
            return b.estimate_dps();
        }
        if let Some(continuous) = definition.continuous_type() {
            if continuous.continuous {
                return continuous.damage * 100.0 / continuous.damage_interval * 3.0;
            }
        }
        let base = if definition.cached_dps.get() >= 0.0 {
            definition.cached_dps.get()
        } else if let Some(unit) = &definition.spawn_unit {
            unit_dps(unit)
        } else if let Some(unit) = &definition.despawn_unit {
            unit_dps(unit)
        } else {
            let mut sum = (definition.damage + definition.splash_damage * 0.75)
                * if definition.pierce {
                    if definition.pierce_cap == -1 {
                        2.0
                    } else {
                        definition.pierce_cap.clamp(1, 2) as f32
                    }
                } else {
                    1.0
                };
            if let Some(frag) = definition.frag_bullet.filter(|frag| *frag != id) {
                sum += Self::estimate_dps(frag, definitions, unit_dps)
                    * definition.frag_bullets as f32
                    / 2.0;
            }
            for &spawn in &definition.spawn_bullets {
                sum += Self::estimate_dps(spawn, definitions, unit_dps);
            }
            definition.cached_dps.set(sum);
            sum
        };
        match definition {
            Self::Laser(_) => base * 3.0,
            Self::Lightning(_) => base * (definition.lightning_length as f32 / 10.0).max(1.0),
            _ => base,
        }
    }
    pub fn initialize(&mut self, registry: &crate::content::ContentRegistry) {
        self.deref_mut().init(registry);
        match self {
            Self::Base(_)
            | Self::Fire(_)
            | Self::SpaceLiquid(_)
            | Self::Liquid(_)
            | Self::Empty(_)
            | Self::Explosion(_)
            | Self::Point(_)
            | Self::PointLaser(_)
            | Self::Multi(_) => {}
            Self::Lightning(b) => {
                b.base.range = b.calculate_range();
            }
            Self::Laser(b) => b.initialize(),
            Self::Basic(b) => b.load(),
            Self::Bomb(b) => b.basic.load(),
            Self::Missile(b) => b.basic.load(),
            Self::LaserBolt(b) => b.basic.load(),
            Self::Artillery(b) => b.basic.load(),
            Self::Flak(b) => b.basic.load(),
            Self::Shrapnel(b) => b.initialize(),
            Self::Continuous(b) => b.initialize(),
            Self::ContinuousLaser(b) => b.continuous_base.initialize(),
            Self::ContinuousFlame(b) => b.continuous_base.initialize(),
            Self::Rail(b) => b.base.range = b.calculate_range(),
            Self::Sap(b) => b.base.range = b.calculate_range(),
            Self::Interceptor(b) => b.basic.load(),
            Self::Emp(b) => b.basic.load(),
            Self::MassDriver(b) => b.basic.load(),
        }
    }
    pub fn draw(
        &self,
        bullet: &Bullet,
        draw: &mut DrawList,
        region_exists: &impl Fn(&str) -> bool,
        liquids: &crate::type_::LiquidStore,
        environment_heat: f32,
        time: f32,
        query: &mut impl crate::entities::damage_laser::LineQueryContext,
        regions: &impl crate::graphics::draw::RegionSource,
        lod: &crate::graphics::Lod,
        data_position: Option<crate::arc::math::Vec2>,
    ) {
        match self {
            Self::Base(base) => base.draw_trail(bullet, draw),
            Self::Basic(basic) => basic.draw(bullet, draw, region_exists),
            Self::Bomb(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Missile(b) => b.basic.draw(bullet, draw, region_exists),
            Self::LaserBolt(b) => b.draw(bullet, draw, region_exists),
            Self::Artillery(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Fire(b) => b.draw(bullet, draw),
            Self::SpaceLiquid(b) => b.draw(
                bullet,
                draw,
                bullet.data_liquid.as_ref().map(|liquid| liquids.resolve(liquid)),
            ),
            Self::Lightning(b) => b.base.draw_trail(bullet, draw),
            Self::Laser(b) => b.draw(bullet, draw),
            Self::Liquid(b) => b.draw(
                bullet,
                draw,
                liquids.resolve(b.liquid.as_ref().unwrap()),
                environment_heat,
            ),
            Self::Flak(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Empty(b) => b.base.draw_trail(bullet, draw),
            Self::Explosion(b) => b.base.draw_trail(bullet, draw),
            Self::Shrapnel(b) => b.draw(bullet, draw),
            Self::Continuous(b) => b.base.draw_trail(bullet, draw),
            Self::ContinuousLaser(b) => {
                let length = b.find_draw_length(bullet, query);
                b.draw(bullet, draw, time, length);
            }
            Self::ContinuousFlame(b) => {
                let length = b.find_draw_length(bullet, query);
                b.draw(bullet, draw, time, length);
            }
            Self::Rail(b) => b.base.draw_trail(bullet, draw),
            Self::Interceptor(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Emp(b) => b.basic.draw(bullet, draw, region_exists),
            Self::MassDriver(b) => b.basic.draw(bullet, draw, region_exists),
            Self::Point(b) => b.base.draw_trail(bullet, draw),
            Self::PointLaser(b) => b.draw(bullet, draw, time, regions, lod),
            Self::Multi(b) => b.base.draw_trail(bullet, draw),
            Self::Sap(b) => {
                if let Some(endpoint) = data_position {
                    b.draw(bullet, draw, endpoint, regions, lod);
                }
            }
        }
    }
    pub fn update_subclass(
        &self,
        bullet: &mut Bullet,
        time: f32,
        effect: impl FnMut(&str, f32, f32, f32, crate::arc::graphics::Color),
    ) {
        if let Self::Artillery(b) = self {
            b.update_subclass(bullet, time, effect);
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
            Self::Liquid(b) => &b.base,
            Self::Flak(b) => &b.basic.base,
            Self::Empty(b) => &b.base,
            Self::Explosion(b) => &b.base,
            Self::Shrapnel(b) => &b.base,
            Self::Continuous(b) => &b.base,
            Self::ContinuousLaser(b) => &b.continuous_base.base,
            Self::ContinuousFlame(b) => &b.continuous_base.base,
            Self::Rail(b) => &b.base,
            Self::Interceptor(b) => &b.basic.base,
            Self::Emp(b) => &b.basic.base,
            Self::MassDriver(b) => &b.basic.base,
            Self::Point(b) => &b.base,
            Self::PointLaser(b) => &b.base,
            Self::Multi(b) => &b.base,
            Self::Sap(b) => &b.base,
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
            Self::Liquid(b) => &mut b.base,
            Self::Flak(b) => &mut b.basic.base,
            Self::Empty(b) => &mut b.base,
            Self::Explosion(b) => &mut b.base,
            Self::Shrapnel(b) => &mut b.base,
            Self::Continuous(b) => &mut b.base,
            Self::ContinuousLaser(b) => &mut b.continuous_base.base,
            Self::ContinuousFlame(b) => &mut b.continuous_base.base,
            Self::Rail(b) => &mut b.base,
            Self::Interceptor(b) => &mut b.basic.base,
            Self::Emp(b) => &mut b.basic.base,
            Self::MassDriver(b) => &mut b.basic.base,
            Self::Point(b) => &mut b.base,
            Self::PointLaser(b) => &mut b.base,
            Self::Multi(b) => &mut b.base,
            Self::Sap(b) => &mut b.base,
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
impl From<LiquidBulletType> for BulletDefinition {
    fn from(value: LiquidBulletType) -> Self {
        Self::Liquid(value)
    }
}
impl From<FlakBulletType> for BulletDefinition {
    fn from(value: FlakBulletType) -> Self {
        Self::Flak(value)
    }
}
impl From<EmptyBulletType> for BulletDefinition {
    fn from(value: EmptyBulletType) -> Self {
        Self::Empty(value)
    }
}
impl From<ExplosionBulletType> for BulletDefinition {
    fn from(value: ExplosionBulletType) -> Self {
        Self::Explosion(value)
    }
}
impl From<ShrapnelBulletType> for BulletDefinition {
    fn from(value: ShrapnelBulletType) -> Self {
        Self::Shrapnel(value)
    }
}
impl From<ContinuousBulletType> for BulletDefinition {
    fn from(value: ContinuousBulletType) -> Self {
        Self::Continuous(value)
    }
}
impl From<ContinuousLaserBulletType> for BulletDefinition {
    fn from(value: ContinuousLaserBulletType) -> Self {
        Self::ContinuousLaser(value)
    }
}
impl From<ContinuousFlameBulletType> for BulletDefinition {
    fn from(value: ContinuousFlameBulletType) -> Self {
        Self::ContinuousFlame(value)
    }
}
impl From<RailBulletType> for BulletDefinition {
    fn from(value: RailBulletType) -> Self {
        Self::Rail(value)
    }
}
impl From<InterceptorBulletType> for BulletDefinition {
    fn from(value: InterceptorBulletType) -> Self {
        Self::Interceptor(value)
    }
}
impl From<PointBulletType> for BulletDefinition {
    fn from(value: PointBulletType) -> Self {
        Self::Point(value)
    }
}
impl From<PointLaserBulletType> for BulletDefinition {
    fn from(value: PointLaserBulletType) -> Self {
        Self::PointLaser(value)
    }
}
impl From<MultiBulletType> for BulletDefinition {
    fn from(value: MultiBulletType) -> Self {
        Self::Multi(value)
    }
}
impl From<SapBulletType> for BulletDefinition {
    fn from(value: SapBulletType) -> Self {
        Self::Sap(value)
    }
}
impl From<EmpBulletType> for BulletDefinition {
    fn from(value: EmpBulletType) -> Self {
        Self::Emp(value)
    }
}
impl From<MassDriverBolt> for BulletDefinition {
    fn from(value: MassDriverBolt) -> Self {
        Self::MassDriver(value)
    }
}
