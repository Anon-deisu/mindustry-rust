// Source: core/src/mindustry/entities/bullet/EmpBulletType.java
use super::{BasicBulletType, Bullet, BulletTarget};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::World,
    ctype::ContentRef,
    entities::damage_laser::LineQueryContext,
};
use std::io;

#[derive(Clone, Debug)]
pub struct EmpBuilding {
    pub target: BulletTarget,
    pub has_power: bool,
    pub can_overdrive: bool,
    pub time_scale: f32,
    pub max_health: f32,
    pub size: i32,
    pub block: ContentRef,
    /// None means Building.power == null; Some is graph.lastPowerProduced.
    pub power_produced: Option<f32>,
}

#[derive(Clone, Debug)]
pub enum EmpEffectData {
    None,
    Target(EntityId),
    Block(ContentRef),
}

pub trait EmpContext: LineQueryContext {
    fn emp_buildings(&self, x: f32, y: f32, radius: f32) -> Vec<EmpBuilding>;
    fn emp_building(&self, id: EntityId) -> EmpBuilding;
    /// Units.nearbyEnemies radius query, retaining the source hittable filter.
    fn emp_units(&self, team: TeamId, x: f32, y: f32, radius: f32) -> Vec<BulletTarget>;
    fn emp_boost(&mut self, id: EntityId, scale: f32, duration: f32);
    fn emp_slowdown(&mut self, id: EntityId, scale: f32, duration: f32);
    fn emp_heal(&mut self, id: EntityId, amount: f32) -> io::Result<()>;
    fn emp_damage_building(&mut self, id: EntityId, amount: f32) -> io::Result<()>;
    fn emp_damage_unit(&mut self, id: EntityId, amount: f32) -> io::Result<()>;
    fn emp_status(&mut self, id: EntityId, status: ContentId, duration: f32) -> io::Result<()>;
    fn emp_chance(&mut self, chance: f32) -> bool;
    fn emp_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        data: EmpEffectData,
    );
}

#[derive(Clone, Debug)]
pub struct EmpBulletType {
    pub basic: BasicBulletType,
    pub radius: f32,
    pub time_increase: f32,
    pub time_duration: f32,
    pub power_damage_scl: f32,
    pub power_scl_decrease: f32,
    pub hit_power_effect: String,
    pub chain_effect: String,
    pub apply_effect: String,
    pub hit_units: bool,
    pub unit_damage_scl: f32,
}

impl Default for EmpBulletType {
    fn default() -> Self {
        Self::new()
    }
}

impl EmpBulletType {
    pub fn new() -> Self {
        Self {
            basic: BasicBulletType::default(),
            radius: 100.0,
            time_increase: 2.5,
            time_duration: 60.0 * 10.0,
            power_damage_scl: 2.0,
            power_scl_decrease: 0.2,
            hit_power_effect: "hitEmpSpark".into(),
            chain_effect: "chainEmp".into(),
            apply_effect: "heal".into(),
            hit_units: true,
            unit_damage_scl: 0.7,
        }
    }

    /// Run after the ordinary BulletType.hit body, including its fragment hooks.
    pub fn hit_after_base(
        &self,
        bullet: &Bullet,
        x: f32,
        y: f32,
        context: &mut impl EmpContext,
    ) -> io::Result<()> {
        if bullet.absorbed {
            return Ok(());
        }
        for candidate in context.emp_buildings(x, y, self.radius) {
            let mut other = context.emp_building(candidate.target.id);
            if other.target.team == Some(bullet.team) {
                if other.has_power && other.can_overdrive && other.time_scale < self.time_increase {
                    context.emp_boost(other.target.id, self.time_increase, self.time_duration);
                    context.emp_effect(
                        &self.chain_effect,
                        x,
                        y,
                        0.0,
                        self.hit_color,
                        EmpEffectData::Target(other.target.id),
                    );
                    context.emp_effect(
                        &self.apply_effect,
                        other.target.position.x,
                        other.target.position.y,
                        other.size as f32 * 7.0,
                        Color::WHITE,
                        EmpEffectData::None,
                    );
                }
                if other.has_power && other.target.health.unwrap() < other.max_health {
                    context.emp_heal(
                        other.target.id,
                        self.heal_percent / 100.0 * other.max_health + self.heal_amount,
                    )?;
                    context.emp_effect(
                        "healBlockFull",
                        other.target.position.x,
                        other.target.position.y,
                        other.size as f32,
                        self.hit_color,
                        EmpEffectData::Block(other.block),
                    );
                    context.emp_effect(
                        &self.apply_effect,
                        other.target.position.x,
                        other.target.position.y,
                        other.size as f32 * 7.0,
                        Color::WHITE,
                        EmpEffectData::None,
                    );
                }
            } else if other.power_produced.is_some() {
                if let Some(absorber) = find_absorber(
                    context,
                    bullet.team,
                    x,
                    y,
                    other.target.position.x,
                    other.target.position.y,
                ) {
                    other = context.emp_building(absorber);
                }
                if other.power_produced.is_some_and(|power| power > 0.0) {
                    context.emp_slowdown(
                        other.target.id,
                        self.power_scl_decrease,
                        self.time_duration,
                    );
                    context.emp_damage_building(
                        other.target.id,
                        self.damage * self.power_damage_scl,
                    )?;
                    context.emp_effect(
                        &self.hit_power_effect,
                        other.target.position.x,
                        other.target.position.y,
                        Mathf::angle(
                            other.target.position.x - bullet.x,
                            other.target.position.y - bullet.y,
                        ),
                        self.hit_color,
                        EmpEffectData::None,
                    );
                    context.emp_effect(
                        &self.chain_effect,
                        x,
                        y,
                        0.0,
                        self.hit_color,
                        EmpEffectData::Target(other.target.id),
                    );
                }
            }
        }
        if self.hit_units {
            for other in context.emp_units(bullet.team, x, y, self.radius) {
                if other.team == Some(bullet.team) {
                    continue;
                }
                if find_absorber(
                    context,
                    bullet.team,
                    x,
                    y,
                    other.position.x,
                    other.position.y,
                )
                .is_some()
                {
                    continue;
                }
                context.emp_effect(
                    &self.hit_power_effect,
                    other.position.x,
                    other.position.y,
                    Mathf::angle(other.position.x - bullet.x, other.position.y - bullet.y),
                    self.hit_color,
                    EmpEffectData::None,
                );
                context.emp_effect(
                    &self.chain_effect,
                    x,
                    y,
                    0.0,
                    self.hit_color,
                    EmpEffectData::Target(other.id),
                );
                context.emp_damage_unit(other.id, self.damage * self.unit_damage_scl)?;
                if context.emp_chance(self.status_chance) {
                    context.emp_status(other.id, self.status, self.status_duration)?;
                }
            }
        }
        Ok(())
    }
}

// Source: core/src/mindustry/entities/Damage.java (findAbsorber)
fn find_absorber(
    context: &impl LineQueryContext,
    team: TeamId,
    x: f32,
    y: f32,
    end_x: f32,
    end_y: f32,
) -> Option<EntityId> {
    let mut result = None;
    World::raycast(
        World::to_tile(x),
        World::to_tile(y),
        World::to_tile(end_x),
        World::to_tile(end_y),
        |tx, ty| {
            if let Some(building) = context.query_building_at(tx, ty) {
                if building.target.team != Some(team) && building.absorb_lasers {
                    result = Some(building.target.id);
                    return true;
                }
            }
            false
        },
    );
    result
}

impl std::ops::Deref for EmpBulletType {
    type Target = BasicBulletType;
    fn deref(&self) -> &Self::Target {
        &self.basic
    }
}
impl std::ops::DerefMut for EmpBulletType {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.basic
    }
}
