// Source: core/src/mindustry/entities/abilities/Ability.java
use super::{
    ForceFieldAbility, LiquidExplodeAbility, LiquidRegenAbility, RegenAbility, RepairFieldAbility,
    ShieldRegenFieldAbility,
};
use super::{SpawnDeathAbility, SpawnDeathWorld, MoveEffectAbility, MoveEffectUnit, MoveEffectWorld};
use super::{StatusFieldAbility, StatusFieldUnit, StatusFieldWorld};
use crate::{ContentId, EntityId, TeamId, TilePosition, arc::graphics::Color};

#[derive(Clone, Debug)]
pub struct AbilityData {
    pub display: bool,
    pub data: f32,
}
impl Default for AbilityData {
    fn default() -> Self {
        Self {
            display: true,
            data: 0.0,
        }
    }
}

pub trait AbilityUnit {
    fn id(&self) -> EntityId;
    fn unit_type(&self) -> ContentId;
    fn team(&self) -> TeamId;
    fn health(&self) -> f32;
    fn max_health(&self) -> f32;
    fn heal(&mut self, amount: f32);
    fn is_flying(&self) -> bool;
    fn hit_size(&self) -> f32;
    fn tile_position(&self) -> (i32, i32);
    fn position(&self) -> (f32, f32);
    fn rotation(&self) -> f32;
    fn shield(&self) -> f32;
    fn set_shield(&mut self, shield: f32);
    fn set_shield_alpha(&mut self, alpha: f32);
    fn shield_color(&self) -> Color;
}
#[derive(Clone, Copy, Debug)]
pub struct AbilityTarget {
    pub id: EntityId,
    pub unit_type: ContentId,
    pub x: f32,
    pub y: f32,
    pub health: f32,
    pub max_health: f32,
    pub shield: f32,
    pub shield_color: Color,
}
#[derive(Clone, Copy, Debug)]
pub struct ShieldBullet {
    pub id: EntityId,
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub absorbable: bool,
    pub shield_damage: f32,
}
#[derive(Clone, Copy, Debug)]
pub enum ShieldEffectData {
    ForceField { sides: i32, rotation: f32 },
    Integer(i32),
}
pub trait AbilityWorld {
    fn random_range(&mut self, min: f32, max: f32) -> f32;
    fn random_max(&mut self, max: f32) -> f32;
    fn random_signed(&mut self, amount: f32) -> f32;
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn tile(&self, x: i32, y: i32) -> Option<TilePosition>;
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)>;
    fn remove_puddle_liquid(&mut self, tile: TilePosition, amount: f32);
    fn deposit(&mut self, tile: TilePosition, liquid: ContentId, amount: f32);
    fn effect(&mut self, name: &str, x: f32, y: f32, rotation: f32, parent: Option<EntityId>);
    fn nearby_allied(&self, team: TeamId, x: f32, y: f32, range: f32) -> Vec<AbilityTarget>;
    fn heal_unit(&mut self, id: EntityId, amount: f32);
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn set_unit_shield(&mut self, id: EntityId, shield: f32, alpha: f32);
    fn unit_health_multiplier(&self, team: TeamId) -> f32;
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<ShieldBullet>;
    fn absorb_bullet(&mut self, id: EntityId);
    fn colored_effect(
        &mut self,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<EntityId>,
        data: Option<ShieldEffectData>,
    );
}

#[derive(Clone, Debug)]
pub enum Ability {
    Regen(RegenAbility),
    LiquidExplode(LiquidExplodeAbility),
    LiquidRegen(LiquidRegenAbility),
    RepairField(RepairFieldAbility),
    ShieldRegenField(ShieldRegenFieldAbility),
    ForceField(ForceFieldAbility),
    SpawnDeath(SpawnDeathAbility),
    MoveEffect(MoveEffectAbility),
    StatusField(StatusFieldAbility),
}
impl Ability {
    pub const DESCRIPTION_WIDTH: f32 = 350.0;
    pub fn data(&self) -> &AbilityData {
        match self {
            Self::Regen(a) => &a.base,
            Self::LiquidExplode(a) => &a.base,
            Self::LiquidRegen(a) => &a.base,
            Self::RepairField(a) => &a.base,
            Self::ShieldRegenField(a) => &a.base,
            Self::ForceField(a) => &a.base,
            Self::SpawnDeath(a) => &a.base,
            Self::MoveEffect(a) => &a.base,
            Self::StatusField(a) => &a.base,
        }
    }
    pub fn data_mut(&mut self) -> &mut AbilityData {
        match self {
            Self::Regen(a) => &mut a.base,
            Self::LiquidExplode(a) => &mut a.base,
            Self::LiquidRegen(a) => &mut a.base,
            Self::RepairField(a) => &mut a.base,
            Self::ShieldRegenField(a) => &mut a.base,
            Self::ForceField(a) => &mut a.base,
            Self::SpawnDeath(a) => &mut a.base,
            Self::MoveEffect(a) => &mut a.base,
            Self::StatusField(a) => &mut a.base,
        }
    }
    pub fn bundle(&self) -> &'static str {
        match self {
            Self::Regen(_) => "ability.regen",
            Self::LiquidExplode(_) => "ability.liquidexplode",
            Self::LiquidRegen(_) => "ability.liquidregen",
            Self::RepairField(_) => "ability.repairfield",
            Self::ShieldRegenField(_) => "ability.shieldregenfield",
            Self::ForceField(_) => "ability.forcefield",
            Self::SpawnDeath(_) => "ability.spawndeath",
            Self::MoveEffect(_) => "ability.moveeffect",
            Self::StatusField(_) => "ability.statusfield",
        }
    }
    pub fn update<U: MoveEffectUnit + StatusFieldUnit, W: MoveEffectWorld + StatusFieldWorld<Unit = U>>(
        &mut self,
        unit: &mut U,
        world: &mut W,
        delta: f32,
    ) {
        match self {
            Self::Regen(a) => a.update(unit, delta),
            Self::LiquidRegen(a) => a.update(unit, world, delta),
            Self::RepairField(a) => a.update(unit, world, delta),
            Self::ShieldRegenField(a) => a.update(unit, world, delta),
            Self::ForceField(a) => a.update(unit, world, delta),
            Self::MoveEffect(a) => a.update(unit, world, delta),
            Self::StatusField(a) => a.update(unit, world, delta),
            Self::LiquidExplode(_) | Self::SpawnDeath(_) => {}
        }
    }
    pub fn death(&mut self, unit: &impl AbilityUnit, world: &mut (impl AbilityWorld + SpawnDeathWorld)) {
        if let Self::LiquidExplode(ability) = self {
            ability.death(unit, world);
        }
        if let Self::ForceField(ability) = self {
            ability.death(unit, world);
        }
        if let Self::SpawnDeath(ability) = self { ability.death(unit, world); }
    }
    pub fn created(&mut self, unit: &mut impl AbilityUnit, world: &impl AbilityWorld) {
        if let Self::ForceField(ability) = self {
            ability.created(unit, world);
        }
    }
    pub fn draw(
        &self,
        unit: &impl AbilityUnit,
        draw: &mut crate::graphics::draw::DrawList,
        animate_shields: bool,
    ) {
        if let Self::ForceField(ability) = self {
            ability.draw(unit, draw, animate_shields);
        }
    }
}
