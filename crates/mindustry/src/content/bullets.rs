// Source: core/src/mindustry/content/Bullets.java
use crate::{
    ContentId,
    arc::graphics::Color,
    content::StatusEffects,
    entities::{
        CombatWorld,
        bullet::{BasicBulletType, BulletType, FireBulletType, SpaceLiquidBulletType},
    },
};

#[derive(Clone, Copy, Debug)]
pub struct Bullets {
    pub placeholder: ContentId,
    pub damage_lightning: ContentId,
    pub damage_lightning_ground: ContentId,
    pub damage_lightning_air: ContentId,
    pub fireball: ContentId,
    pub space_liquid: ContentId,
}
impl Bullets {
    pub fn load(combat: &mut CombatWorld, registry: &crate::content::ContentRegistry) -> Self {
        let mut placeholder = BasicBulletType::with_sprite(2.5, 9.0, "ohno", registry);
        placeholder.width = 7.0;
        placeholder.height = 9.0;
        placeholder.lifetime = 60.0;
        placeholder.ammo_multiplier = 2.0;
        let placeholder = combat.register_basic(placeholder, registry);
        let mut lightning = BulletType::new(0.0001, 0.0, registry);
        lightning.lifetime = 10.0; // Fx.lightning.lifetime
        lightning.hit_effect = "hitLancer".into();
        lightning.despawn_effect = "none".into();
        lightning.status = Some(registry.status_builtin_reference(StatusEffects::SHOCKED));
        lightning.status_duration = 10.0;
        lightning.hittable = false;
        lightning.light_color = Color::WHITE;
        let damage_lightning = combat.register_type(lightning.clone(), registry);
        let mut ground = lightning.clone();
        ground.collides_air = false;
        let damage_lightning_ground = combat.register_type(ground, registry);
        let mut air = lightning;
        air.collides_ground = false;
        air.collides_tiles = false;
        let damage_lightning_air = combat.register_type(air, registry);
        let mut fireball = FireBulletType::new(1.0, 4.0, registry);
        fireball.hittable = false;
        let fireball = combat.register_fire(fireball, registry);
        let mut space = SpaceLiquidBulletType::with_defaults(registry);
        space.knockback = 0.7;
        space.drag = 0.01;
        let space_liquid = combat.register_space_liquid(space, registry);
        let result = Self {
            placeholder,
            damage_lightning,
            damage_lightning_ground,
            damage_lightning_air,
            fireball,
            space_liquid,
        };
        combat.special_bullets = Some(result);
        for definition in &mut combat.bullet_types {
            if definition.lightning_type.is_none() {
                definition.lightning_type =
                    Some(result.lightning_for(definition.collides_air, definition.collides_ground));
            }
        }
        result
    }
    pub fn lightning_for(&self, air: bool, ground: bool) -> ContentId {
        if !air {
            self.damage_lightning_ground
        } else if !ground {
            self.damage_lightning_air
        } else {
            self.damage_lightning
        }
    }
}
