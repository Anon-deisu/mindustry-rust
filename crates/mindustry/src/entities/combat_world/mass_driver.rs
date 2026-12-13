// Source: core/src/mindustry/entities/bullet/MassDriverBolt.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
use super::context::{CombatContext, SchedulingContext};
use crate::{
    ContentId,
    arc::{graphics::Color, math::Vec2},
    entities::{
        bullet::{
            Bullet,
            mass_driver_bolt::{MassDriverContext, MassDriverEndpoint},
        },
        dynamic_explosion::{DynamicExplosionContext, ExplosionTask},
    },
    type_::Item,
    world::blocks::distribution::{
        mass_driver::{DriverBuildingRef, DriverBulletData},
        mass_driver_runtime,
    },
};
use std::io;

impl MassDriverContext for CombatContext<'_, '_, '_, '_> {
    fn mass_driver_data(&self, bullet: &Bullet) -> Option<DriverBulletData> {
        bullet
            .driver_data
            .as_ref()
            .map(|data| data.borrow().clone())
    }

    fn mass_driver_building(&self, reference: &DriverBuildingRef) -> MassDriverEndpoint {
        let building = self.building_reference(reference);
        MassDriverEndpoint {
            position: Vec2::new(building.x, building.y),
            dead: building.dead,
        }
    }

    fn mass_driver_receive(&mut self, bullet: &mut Bullet) -> io::Result<()> {
        let data = bullet.driver_data.as_ref().unwrap().clone();
        let destination = data.borrow().to.clone();
        {
            let mut cargo = data.borrow_mut();
            mass_driver_runtime::receive(
                self.world,
                self.combat,
                &mut self.units,
                self.frame,
                &destination,
                &mut cargo,
                [bullet.x, bullet.y],
                self.detached.as_deref_mut(),
                self.detached_building.as_deref_mut(),
            );
        }
        // Despawn reads the shared manifest to drop only the unreceived items.
        // Release its mutable borrow before entering the original remove hooks.
        let definition = self.combat.bullet_types[bullet.type_id as usize].clone();
        bullet.remove(&definition, self)
    }

    fn mass_driver_drop_item(&mut self, x: f32, y: f32, rotation: f32, item: ContentId) {
        self.frame.emit_effect_data(
            &self.world.timers,
            "dropItem",
            x,
            y,
            rotation,
            Color::WHITE,
            Some(std::rc::Rc::new(crate::entities::effect::ItemEffectData {
                item,
            })),
            None,
            None,
        );
    }

    fn mass_driver_random_int(&mut self, maximum: i32) -> i32 {
        self.world.rng.random_int_max(maximum)
    }

    fn mass_driver_random_range(&mut self, range: f32) -> f32 {
        self.world.rng.range(range)
    }

    fn mass_driver_item(&self, item: ContentId) -> &Item {
        &self.world.items[item as usize]
    }

    fn mass_driver_damage_explosions(&self) -> bool {
        self.frame.state.rules.borrow().damage_explosions
    }
}

// Source: core/src/mindustry/entities/Damage.java (dynamicExplosion)
impl DynamicExplosionContext for CombatContext<'_, '_, '_, '_> {
    fn random_max(&mut self, max: f32) -> f32 {
        DynamicExplosionContext::random_max(
            &mut SchedulingContext {
                combat: self.combat,
                world: self.world,
                frame: self.frame,
            },
            max,
        )
    }

    fn schedule(&mut self, delay: f32, task: ExplosionTask) {
        DynamicExplosionContext::schedule(
            &mut SchedulingContext {
                combat: self.combat,
                world: self.world,
                frame: self.frame,
            },
            delay,
            task,
        );
    }

    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32) {
        DynamicExplosionContext::effect(
            &mut SchedulingContext {
                combat: self.combat,
                world: self.world,
                frame: self.frame,
            },
            name,
            x,
            y,
            rotation,
        );
    }

    fn shake(&mut self, x: f32, y: f32, intensity: f32, duration: f32) {
        DynamicExplosionContext::shake(
            &mut SchedulingContext {
                combat: self.combat,
                world: self.world,
                frame: self.frame,
            },
            x,
            y,
            intensity,
            duration,
        );
    }
}
