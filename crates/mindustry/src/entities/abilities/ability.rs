// Source: core/src/mindustry/entities/abilities/Ability.java
use super::{
    AbilityHealthRef, ArmorPlateAbility, ArmorPlateUnit, EmptyDataAbility, EnergyFieldAbility,
    EnergyFieldUnit, EnergyFieldWorld, MoveLightningAbility, MoveLightningWorld, ShieldArcAbility,
    ShieldArcWorld, SuppressionFieldAbility, SuppressionFieldWorld, UnitSpawnAbility,
    UnitSpawnWorld,
};
use super::{
    ForceFieldAbility, LiquidExplodeAbility, LiquidRegenAbility, RegenAbility, RepairFieldAbility,
    ShieldRegenFieldAbility,
};
use super::{
    MoveEffectAbility, MoveEffectUnit, MoveEffectWorld, SpawnDeathAbility, SpawnDeathWorld,
};
use super::{StatusFieldAbility, StatusFieldUnit, StatusFieldWorld};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{graphics::Color, math::Rand},
    entities::{UnitRef, entity_pool::EntityHandle},
};

static NEXT_ABILITY_IDENTITY: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(1);

#[derive(Debug)]
pub struct AbilityData {
    pub identity_hash: i32,
    pub display: bool,
    pub data: f32,
}
impl Default for AbilityData {
    fn default() -> Self {
        Self {
            identity_hash: NEXT_ABILITY_IDENTITY.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            display: true,
            data: 0.0,
        }
    }
}

impl Clone for AbilityData {
    fn clone(&self) -> Self {
        Self {
            identity_hash: NEXT_ABILITY_IDENTITY.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            display: self.display,
            data: self.data,
        }
    }
}

pub trait AbilityUnit {
    fn id(&self) -> EntityId;
    fn unit_ref(&self) -> UnitRef;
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
}
#[derive(Clone, Debug)]
pub struct AbilityTarget {
    pub reference: UnitRef,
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
    pub team: TeamId,
    pub x: f32,
    pub y: f32,
    pub delta_x: f32,
    pub delta_y: f32,
    pub vel_x: f32,
    pub vel_y: f32,
    pub absorbable: bool,
    pub reflectable: bool,
    pub damage: f32,
    pub shield_damage: f32,
    pub lifetime: f32,
}
#[derive(Clone, Debug)]
pub enum ShieldEffectData {
    Unit(UnitRef),
    Target(AbilityHealthRef),
    Block(crate::ctype::ContentRef),
    ForceField { sides: i32, rotation: f32 },
    Integer(i32),
}
pub trait AbilityWorld {
    type Unit: AbilityUnit;
    fn active_ability<'a>(&self, unit: &'a mut Self::Unit) -> &'a mut Ability;
    fn random_range(&mut self, min: f32, max: f32) -> f32;
    fn random_max(&mut self, max: f32) -> f32;
    fn random_signed(&mut self, amount: f32) -> f32;
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool;
    fn tile(&self, x: i32, y: i32) -> Option<TilePosition>;
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)>;
    fn remove_puddle_liquid(&mut self, tile: TilePosition, amount: f32);
    fn deposit(
        &mut self,
        owner: &mut Self::Unit,
        tile: TilePosition,
        liquid: ContentId,
        amount: f32,
    ) -> std::io::Result<()>;
    fn effect(
        &mut self,
        owner: &Self::Unit,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        parent: Option<UnitRef>,
    );
    fn nearby_allied(
        &self,
        owner: &impl AbilityUnit,
        team: TeamId,
        x: f32,
        y: f32,
        range: f32,
    ) -> Vec<AbilityTarget>;
    fn heal_unit(&mut self, reference: &UnitRef, amount: f32);
    fn sound(&mut self, name: &str, x: f32, y: f32, pitch: f32, volume: f32);
    fn set_unit_shield(&mut self, reference: &UnitRef, shield: f32, alpha: f32);
    fn unit_health_multiplier(&self, team: TeamId) -> f32;
    fn unit_shield_color(&self, owner: &impl AbilityUnit) -> Color;
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityHandle>;
    fn shield_bullet(&self, handle: &EntityHandle) -> ShieldBullet;
    fn absorb_bullet(
        &mut self,
        owner: &mut Self::Unit,
        handle: &EntityHandle,
    ) -> std::io::Result<()>;
    fn colored_effect(
        &mut self,
        owner: &Self::Unit,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
        parent: Option<UnitRef>,
        data: Option<ShieldEffectData>,
    );
}

#[derive(Clone, Debug)]
pub enum Ability {
    EmptyData(EmptyDataAbility),
    Regen(RegenAbility),
    LiquidExplode(LiquidExplodeAbility),
    LiquidRegen(LiquidRegenAbility),
    RepairField(RepairFieldAbility),
    ShieldRegenField(ShieldRegenFieldAbility),
    ForceField(ForceFieldAbility),
    SpawnDeath(SpawnDeathAbility),
    MoveEffect(MoveEffectAbility),
    StatusField(StatusFieldAbility),
    EnergyField(EnergyFieldAbility),
    SuppressionField(SuppressionFieldAbility),
    ShieldArc(ShieldArcAbility),
    MoveLightning(MoveLightningAbility),
    ArmorPlate(ArmorPlateAbility),
    UnitSpawn(UnitSpawnAbility),
}
impl Ability {
    pub const DESCRIPTION_WIDTH: f32 = 350.0;
    /// Borrow one ability independently of its owner. The array remains
    /// available to nested UnitComp.destroy and TypeIO while update runs.
    pub(crate) fn take_slot(&mut self) -> Self {
        let base = AbilityData { ..*self.data() };
        let slot = match self {
            // ForceField is both an update and a death handler. Its active
            // state is exchanged back into this slot during bullet removal.
            Self::ForceField(field) => Self::ForceField(ForceFieldAbility {
                base,
                break_sound: String::new(),
                hit_sound: String::new(),
                ..*field
            }),
            _ => Self::EmptyData(EmptyDataAbility { base }),
        };
        std::mem::replace(self, slot)
    }
    pub fn data(&self) -> &AbilityData {
        match self {
            Self::EmptyData(a) => &a.base,
            Self::Regen(a) => &a.base,
            Self::LiquidExplode(a) => &a.base,
            Self::LiquidRegen(a) => &a.base,
            Self::RepairField(a) => &a.base,
            Self::ShieldRegenField(a) => &a.base,
            Self::ForceField(a) => &a.base,
            Self::SpawnDeath(a) => &a.base,
            Self::MoveEffect(a) => &a.base,
            Self::StatusField(a) => &a.base,
            Self::EnergyField(a) => &a.base,
            Self::SuppressionField(a) => &a.base,
            Self::ShieldArc(a) => &a.base,
            Self::MoveLightning(a) => &a.base,
            Self::ArmorPlate(a) => &a.base,
            Self::UnitSpawn(a) => &a.base,
        }
    }
    pub fn data_mut(&mut self) -> &mut AbilityData {
        match self {
            Self::EmptyData(a) => &mut a.base,
            Self::Regen(a) => &mut a.base,
            Self::LiquidExplode(a) => &mut a.base,
            Self::LiquidRegen(a) => &mut a.base,
            Self::RepairField(a) => &mut a.base,
            Self::ShieldRegenField(a) => &mut a.base,
            Self::ForceField(a) => &mut a.base,
            Self::SpawnDeath(a) => &mut a.base,
            Self::MoveEffect(a) => &mut a.base,
            Self::StatusField(a) => &mut a.base,
            Self::EnergyField(a) => &mut a.base,
            Self::SuppressionField(a) => &mut a.base,
            Self::ShieldArc(a) => &mut a.base,
            Self::MoveLightning(a) => &mut a.base,
            Self::ArmorPlate(a) => &mut a.base,
            Self::UnitSpawn(a) => &mut a.base,
        }
    }
    pub fn bundle(&self) -> &'static str {
        match self {
            Self::EmptyData(_) => "ability.emptydata",
            Self::Regen(_) => "ability.regen",
            Self::LiquidExplode(_) => "ability.liquidexplode",
            Self::LiquidRegen(_) => "ability.liquidregen",
            Self::RepairField(_) => "ability.repairfield",
            Self::ShieldRegenField(_) => "ability.shieldregenfield",
            Self::ForceField(_) => "ability.forcefield",
            Self::SpawnDeath(_) => "ability.spawndeath",
            Self::MoveEffect(_) => "ability.moveeffect",
            Self::StatusField(_) => "ability.statusfield",
            Self::EnergyField(_) => "ability.energyfield",
            Self::SuppressionField(_) => "ability.suppressionfield",
            Self::ShieldArc(_) => "ability.shieldarc",
            Self::MoveLightning(_) => "ability.movelightning",
            Self::ArmorPlate(_) => "ability.armorplate",
            Self::UnitSpawn(_) => "ability.unitspawn",
        }
    }
    pub fn update<U, W>(&mut self, unit: &mut U, world: &mut W, delta: f32) -> std::io::Result<()>
    where
        U: MoveEffectUnit + StatusFieldUnit + EnergyFieldUnit + ArmorPlateUnit,
        W: AbilityWorld<Unit = U>
            + MoveEffectWorld
            + StatusFieldWorld
            + EnergyFieldWorld
            + ShieldArcWorld
            + SuppressionFieldWorld
            + MoveLightningWorld
            + UnitSpawnWorld,
    {
        match self {
            Self::Regen(a) => a.update(unit, delta),
            Self::LiquidRegen(a) => a.update(unit, world, delta),
            Self::RepairField(a) => a.update(unit, world, delta),
            Self::ShieldRegenField(a) => a.update(unit, world, delta),
            Self::ForceField(a) => a.update(unit, world, delta)?,
            Self::MoveEffect(a) => a.update(unit, world, delta),
            Self::StatusField(a) => a.update(unit, world, delta)?,
            Self::EnergyField(a) => a.update(unit, world, delta)?,
            Self::SuppressionField(a) => a.update(unit, world, delta),
            Self::ShieldArc(a) => a.update(unit, world, delta)?,
            Self::MoveLightning(a) => a.update(unit, world, delta)?,
            Self::ArmorPlate(a) => a.update(unit, delta),
            Self::UnitSpawn(a) => a.update(unit, world, delta)?,

            Self::EmptyData(_) | Self::LiquidExplode(_) | Self::SpawnDeath(_) => {}
        }
        Ok(())
    }
    pub fn death<W: AbilityWorld + SpawnDeathWorld>(
        &mut self,
        unit: &mut W::Unit,
        world: &mut W,
    ) -> std::io::Result<()> {
        if let Self::LiquidExplode(ability) = self {
            ability.death(unit, world)?;
        }
        if let Self::ForceField(ability) = self {
            ability.death(unit, world);
        }
        if let Self::SpawnDeath(ability) = self {
            ability.death(unit, world)?;
        }
        Ok(())
    }
    pub fn init(&mut self) {
        if let Self::SuppressionField(ability) = self {
            ability.init();
        }
    }
    pub fn created(&mut self, unit: &mut impl AbilityUnit, world: &impl AbilityWorld) {
        if let Self::ForceField(ability) = self {
            ability.created(unit, world);
        }
        if let Self::ShieldArc(ability) = self {
            ability.created(unit, world);
        }
    }
    pub fn draw(
        &self,
        unit: &impl MoveEffectUnit,
        draw: &mut crate::graphics::draw::DrawList,
        animate_shields: bool,
        time: f32,
        regions: &impl crate::graphics::draw::RegionSource,
        shield_color: Color,
        random: &mut Rand,
    ) {
        match self {
            Self::ForceField(ability) => ability.draw(unit, draw, animate_shields, shield_color),
            Self::EnergyField(ability) => ability.draw(unit, draw, time),
            Self::SuppressionField(ability) => {
                ability.draw(unit, draw, time, ability.base.identity_hash)
            }
            Self::ShieldArc(ability) => {
                ability.draw(unit, draw, animate_shields, regions, shield_color)
            }
            Self::MoveLightning(ability) => ability.draw(unit, random, draw, regions),
            _ => {}
        }
    }
}
