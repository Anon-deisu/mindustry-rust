// Source: core/src/mindustry/entities/bullet/LightningBulletType.java
use super::BulletType;
use crate::{content::StatusEffects,graphics::Pal};
#[derive(Clone,Debug)]
pub struct LightningBulletType{pub base:BulletType}
impl LightningBulletType {
    pub fn with_defaults(registry: &crate::content::ContentRegistry) -> Self {Self::new(registry)}}
impl LightningBulletType{
    pub fn new(registry: &crate::content::ContentRegistry) -> Self {
        let mut base=BulletType::new(0.0,1.0, registry);base.lifetime=1.0;base.despawn_effect="none".into();
        base.hit_effect="hitLancer".into();base.keep_velocity=false;base.hittable=false;
        base.status=Some(registry.status_builtin_reference(StatusEffects::SHOCKED));base.lightning_length=25;base.lightning_length_rand=0;base.lightning_color=Pal::LANCER_LASER;
        Self{base}
    }
    pub fn calculate_range(&self)->f32{(self.lightning_length as f32+self.lightning_length_rand as f32/2.0)*6.0}
}
impl std::ops::Deref for LightningBulletType{type Target=BulletType;fn deref(&self)->&Self::Target{&self.base}}
impl std::ops::DerefMut for LightningBulletType{fn deref_mut(&mut self)->&mut Self::Target{&mut self.base}}
