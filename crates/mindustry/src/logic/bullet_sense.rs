// Source: core/src/mindustry/entities/comp/BulletComp.java (sense)
// Source: core/src/mindustry/logic/Senseable.java
use super::{LAccess, LVar, LogicObject};
use crate::{
    core::World,
    entities::{CombatWorld, entity_pool::EntityHandle},
    game::Team,
    world::TILE_SIZE,
};

pub fn sense(
    combat: &CombatWorld,
    reference: &EntityHandle,
    property: &LogicObject,
    output: &mut LVar,
) {
    if matches!(property, LogicObject::Block(_) | LogicObject::Content { .. }) {
        output.setnum(0.0);
        return;
    }
    let LogicObject::Access(sensor) = property else {
        output.setobj(None);
        return;
    };
    let bullet = combat.captured_bullet_ref(reference);
    let value = match sensor {
        LAccess::Rotation => bullet.rotation as f64,
        LAccess::Health => bullet.damage as f64,
        LAccess::MaxHealth => combat.bullet_types[bullet.type_id as usize].damage as f64,
        LAccess::X => World::conv(bullet.x) as f64,
        LAccess::Y => World::conv(bullet.y) as f64,
        LAccess::VelocityX => (bullet.vel.x * 60.0 / TILE_SIZE) as f64,
        LAccess::VelocityY => (bullet.vel.y * 60.0 / TILE_SIZE) as f64,
        LAccess::Dead => f64::from(!bullet.added),
        LAccess::Team => bullet.team as f64,
        LAccess::Range => combat.bullet_types[bullet.type_id as usize].range as f64,
        LAccess::ShootX => World::conv(bullet.aim_x) as f64,
        LAccess::ShootY => World::conv(bullet.aim_y) as f64,
        LAccess::Speed => (combat.bullet_types[bullet.type_id as usize].speed * 60.0 / TILE_SIZE) as f64,
        LAccess::Size => (combat.bullet_types[bullet.type_id as usize].hit_size / TILE_SIZE) as f64,
        LAccess::Color => {
            let mut color = Team::all()[bullet.team as usize].color;
            color.a = 1.0;
            color.to_double_bits()
        }
        LAccess::BulletLifetime => bullet.lifetime as f64,
        LAccess::BulletTime => bullet.time as f64,
        _ => f32::NAN as f64,
    };
    output.setnum(value);
}
