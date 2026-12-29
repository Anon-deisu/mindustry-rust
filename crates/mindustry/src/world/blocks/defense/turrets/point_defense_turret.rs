// Source: core/src/mindustry/world/blocks/defense/turrets/PointDefenseTurret.java
use super::{ReloadTurret, ReloadTurretBuild, turret::TurretEvent};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Rect, Vec2},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    graphics::{
        Drawf,
        draw::{DrawList, RegionSource},
    },
    world::Building,
};
use std::{
    io::{Read, Write},
    rc::Rc,
};

#[derive(Debug)]
pub struct PointDefenseTurret {
    pub base: ReloadTurret,
    pub timer_target: i32,
    pub retarget_time: f32,
    pub color: Color,
    pub beam_effect: String,
    pub hit_effect: String,
    pub shoot_effect: String,
    pub shoot_sound: String,
    pub shoot_cone: f32,
    pub bullet_damage: f32,
    pub shoot_length: f32,
}
impl std::ops::Deref for PointDefenseTurret {
    type Target = ReloadTurret;
    fn deref(&self) -> &ReloadTurret {
        &self.base
    }
}
impl std::ops::DerefMut for PointDefenseTurret {
    fn deref_mut(&mut self) -> &mut ReloadTurret {
        &mut self.base
    }
}
impl PointDefenseTurret {
    pub fn visit_block_refs(&self, _visitor: &mut dyn FnMut(&crate::ctype::ContentRef)) {}

    pub fn new(block: &mut crate::world::Block) -> Self {
        let mut base = ReloadTurret::new(block);
        let timer_target = block.timers;
        block.timers += 1;
        base.rotate_speed = 20.0;
        base.reload = 30.0;
        base.coolant_multiplier = 2.0;
        Self {
            base,
            timer_target,
            retarget_time: 5.0,
            color: Color::WHITE,
            beam_effect: "pointBeam".into(),
            hit_effect: "pointHit".into(),
            shoot_effect: "sparkShoot".into(),
            shoot_sound: "shootSegment".into(),
            shoot_cone: 5.0,
            bullet_damage: 10.0,
            shoot_length: 3.0,
        }
    }
    pub fn init(&mut self, block: &mut crate::world::Block) {
        self.base.base.init(block);
    }
    pub fn base_region(
        &self,
        block: &crate::world::Block,
        regions: &dyn RegionSource,
    ) -> crate::graphics::draw::TextureRegion {
        let name = format!("{}-base", block.name);
        if regions.has_region(&name) {
            regions.region(&name)
        } else {
            regions.region(&format!("block-{}", block.size))
        }
    }
    pub fn icons(
        &self,
        block: &crate::world::Block,
        regions: &dyn RegionSource,
    ) -> Vec<crate::graphics::draw::TextureRegion> {
        vec![
            self.base_region(block, regions),
            crate::world::draw::block_region(block, regions),
        ]
    }
}
#[derive(Clone, Debug, Default)]
pub struct PointDefenseBuild {
    pub base: ReloadTurretBuild,
    pub target: Option<crate::entities::entity_pool::EntityHandle>,
}
impl std::ops::Deref for PointDefenseBuild {
    type Target = ReloadTurretBuild;
    fn deref(&self) -> &ReloadTurretBuild {
        &self.base
    }
}
impl std::ops::DerefMut for PointDefenseBuild {
    fn deref_mut(&mut self) -> &mut ReloadTurretBuild {
        &mut self.base
    }
}
impl PointDefenseBuild {
    pub fn should_consume(&self, building: &Building) -> bool {
        building.enabled && self.target.is_some()
    }
    pub fn update_tile(
        &mut self,
        definition: &crate::world::Definition<PointDefenseTurret>,
        building: &mut Building,
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
        events: &mut Vec<TurretEvent>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let mut config = definition.borrow();
        if building.timer(
            config.timer_target as usize,
            config.retarget_time,
            world.time,
        ) {
            let mut nearest = None;
            let mut distance = f32::MAX;
            for reference in combat.intersect_bullet_refs(Rect::new(
                building.x - config.range,
                building.y - config.range,
                config.range * 2.0,
                config.range * 2.0,
            )) {
                let bullet = combat.captured_bullet_ref(&reference);
                let definition = &combat.bullet_types[bullet.type_id as usize];
                if bullet.team != building.team && definition.hittable {
                    let cost = Mathf::dst2(bullet.x, bullet.y, building.x, building.y);
                    if cost <= distance {
                        nearest = Some(reference);
                        distance = cost;
                    }
                }
            }
            self.target = nearest;
        }
        if self
            .target
            .as_ref()
            .is_some_and(|handle| !combat.captured_bullet_ref(handle).added)
        {
            self.target = None;
        }
        if config.coolant.is_some() && self.reload_counter < config.reload {
            let coolant = config.coolant.as_ref().unwrap();
            if coolant.efficiency(building, delta, &world.liquids) > 0.0
                && building.efficiency > 0.0
            {
                let capacity = coolant.heat_capacity(building, &world.liquids);
                let amount = coolant.amount() * coolant.efficiency(building, delta, &world.liquids);
                coolant.update(building, delta, &world.liquids);
                self.reload_counter +=
                    amount * building.edelta(delta) * capacity * config.coolant_multiplier;
                if world.rng.chance(0.06 * amount as f64) {
                    let size = world.resolve_block(&building.block).size;
                    let name = config.cool_effect.clone();
                    let x = building.x + world.rng.range(size as f32 * 4.0);
                    let y = building.y + world.rng.range(size as f32 * 4.0);
                    drop(config);
                    frame.emit_plain_effect(&world.timers, &name, x, y, 0.0, Color::WHITE);
                    config = definition.borrow();
                }
            }
        }
        if let Some(handle) = self.target.clone() {
            let bullet = combat.captured_bullet_ref(&handle);
            if Mathf::within(building.x, building.y, bullet.x, bullet.y, config.range)
                && bullet.team != building.team
                && combat.bullet_types[bullet.type_id as usize].hittable
            {
                let destination = Angles::angle_between(building.x, building.y, bullet.x, bullet.y);
                self.rotation = Angles::move_toward(
                    self.rotation,
                    destination,
                    config.rotate_speed * building.edelta(delta),
                );
                self.reload_counter += building.edelta(delta);
                if Angles::within(self.rotation, destination, config.shoot_cone)
                    && self.reload_counter >= config.reload
                {
                    let damage =
                        config.bullet_damage * frame.state.rules.block_damage(building.team);
                    if bullet.damage > damage {
                        combat.captured_bullet_mut(&handle).damage -= damage;
                    } else {
                        drop(config);
                        combat.remove_captured_bullet_detached(
                            world,
                            &handle,
                            UnitCombatAccess::new(units),
                            frame,
                            detached_unit,
                            Some(building),
                        )?;
                        config = definition.borrow();
                    }
                    let offset = Vec2::new(
                        Angles::trnsx(self.rotation, config.shoot_length),
                        Angles::trnsy(self.rotation, config.shoot_length),
                    );
                    let name = config.beam_effect.clone();
                    let color = config.color;
                    let target = combat.captured_bullet_ref(self.target.as_ref().unwrap());
                    let position = Vec2::new(target.x, target.y);
                    drop(config);
                    frame.emit_effect_data(
                        &world.timers,
                        &name,
                        building.x + offset.x,
                        building.y + offset.y,
                        self.rotation,
                        color,
                        Some(Rc::new(position)),
                        None,
                        None,
                    );
                    config = definition.borrow();
                    let name = config.shoot_effect.clone();
                    let color = config.color;
                    drop(config);
                    frame.emit_plain_effect(
                        &world.timers,
                        &name,
                        building.x + offset.x,
                        building.y + offset.y,
                        self.rotation,
                        color,
                    );
                    config = definition.borrow();
                    let name = config.hit_effect.clone();
                    let target = combat.captured_bullet_ref(self.target.as_ref().unwrap());
                    let (x, y) = (target.x, target.y);
                    let color = config.color;
                    drop(config);
                    frame.emit_plain_effect(&world.timers, &name, x, y, 0.0, color);
                    config = definition.borrow();
                    events.push(TurretEvent::Sound {
                        name: config.shoot_sound.clone(),
                        x: building.x + offset.x,
                        y: building.y + offset.y,
                        pitch: world.rng.random(0.9, 1.1),
                        volume: 1.0,
                    });
                    self.reload_counter = 0.0;
                }
            }
        }
        Ok(())
    }
    pub fn draw(
        &self,
        block: &crate::world::Block,
        config: &PointDefenseTurret,
        building: &Building,
        regions: &dyn RegionSource,
        draw: &mut DrawList,
    ) {
        let base = config.base_region(block, regions);
        draw.sprite(
            &base.name,
            building.x,
            building.y,
            base.width * base.scale,
            base.height * base.scale,
            0.0,
        );
        let region = crate::world::draw::block_region(block, regions);
        Drawf::shadow_region(
            draw,
            &region,
            building.x - block.size as f32 / 2.0,
            building.y - block.size as f32 / 2.0,
            self.rotation - 90.0,
        );
        draw.sprite(
            &region.name,
            building.x,
            building.y,
            region.width * region.scale,
            region.height * region.scale,
            self.rotation - 90.0,
        );
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.rotation.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read) -> std::io::Result<()> {
        self.rotation = super::super::read_f32(read)?;
        Ok(())
    }
}

impl crate::world::blocks::rot_block::RotBlock for PointDefenseBuild {
    fn build_rotation(&self, _building: &Building) -> f32 {
        self.base.build_rotation()
    }
}
