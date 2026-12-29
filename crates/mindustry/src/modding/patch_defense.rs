// Source: core/src/mindustry/world/blocks/defense/{Wall,ShieldWall,MendProjector,OverdriveProjector,ForceProjector}.java
// Source: core/src/mindustry/world/blocks/units/RepairTower.java
// Source: core/src/mindustry/world/blocks/units/RepairTurret.java
use super::{
    patch_blocks::BlockPatch,
    patch_fields::{Field, PatchObject},
};
use crate::world::{
    Block,
    blocks::defense::{
        ForceProjector, MendProjector, OverdriveProjector, ShieldWall, Wall, runtime::DefenseBlock,
    },
    blocks::defense::{auto_door::AutoDoor, door::Door},
    blocks::defense::{
        base_shield::BaseShield, radar::Radar, regen_projector::RegenProjector,
        shockwave_tower::ShockwaveTower, target_dummy::TargetDummy,
    },
    blocks::defense::{shock_mine::ShockMine, thruster::Thruster},
    blocks::units::repair_tower::RepairTower,
    blocks::units::repair_turret::RepairTurret,
};

impl BlockPatch for DefenseBlock {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        if matches!(
            (&*self, name),
            (Self::AutoDoor(_) | Self::Door(_), "openRegion")
                | (Self::BuildTurret(_) | Self::Radar(_), "baseRegion" | "glowRegion")
                | (Self::ShieldWall(_), "glowRegion")
                | (Self::Shockwave(_), "heatRegion")
                | (Self::TargetDummy(_), "tether" | "tetherEnd" | "previewRegion")
                | (Self::Force(_) | Self::Mend(_) | Self::Overdrive(_) | Self::Thruster(_), "topRegion")
                | (Self::RepairTower(_), "glow")
        ) {
            return Err(format!("Unmapped defense texture field '{name}'"));
        }
        match self {
            Self::BuildTurret(value) => value.block_field(base, name),
            Self::Door(value) => value.block_field(base, name),
            Self::AutoDoor(value) => value.block_field(base, name),
            Self::Thruster(value) => value.block_field(base, name),
            Self::ShockMine(value) => value.block_field(base, name),
            Self::TargetDummy(value) => value.block_field(base, name),
            Self::Radar(value) => value.block_field(base, name),
            Self::BaseShield(value) => value.block_field(base, name),
            Self::Regen(value) => value.block_field(base, name),
            Self::Shockwave(value) => value.block_field(base, name),
            Self::Wall(value) => value.block_field(base, name),
            Self::ShieldWall(value) => value.block_field(base, name),
            Self::Mend(value) => value.block_field(base, name),
            Self::Overdrive(value) => value.block_field(base, name),
            Self::Force(value) => value.block_field(base, name),
            Self::RepairTower(value) => value.block_field(base, name),
            Self::RepairTurret(value) => value.block_field(base, name),
        }
    }
}
impl BlockPatch for crate::world::blocks::defense::build_turret::BuildTurret {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerTarget" => Field::I32(&mut self.timer_target),
            "timerTarget2" => Field::I32(&mut self.timer_target2),
            "targetInterval" => Field::I32(&mut self.target_interval),
            "buildSpeed" => Field::F32(&mut self.build_speed),
            "buildBeamOffset" => Field::F32(&mut self.build_beam_offset),
            "elevation" => Field::F32(&mut self.elevation),
            "heatColor" => Field::Color(&mut self.heat_color),
            "unitType" => return Err("BuildTurret.unitType is @NoPatch".into()),
            _ => return self.base.block_field(base, name),
        })
    }
}
impl BlockPatch for RepairTurret {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerTarget" => Field::I32(&mut self.timer_target),
            "timerEffect" => Field::I32(&mut self.timer_effect),
            "repairRadius" => Field::F32(&mut self.repair_radius),
            "repairSpeed" => Field::F32(&mut self.repair_speed),
            "powerUse" => Field::F32(&mut self.power_use),
            "length" => Field::F32(&mut self.length),
            "beamWidth" => Field::F32(&mut self.beam_width),
            "pulseRadius" => Field::F32(&mut self.pulse_radius),
            "pulseStroke" => Field::F32(&mut self.pulse_stroke),
            "acceptCoolant" => Field::Bool(&mut self.accept_coolant),
            "coolantUse" => Field::F32(&mut self.coolant_use),
            "coolEffect" => Field::EffectName(&mut self.cool_effect),
            "coolantMultiplier" => Field::F32(&mut self.coolant_multiplier),
            "baseRegion" => Field::TextureRegion(&mut self.base_region),
            "laser" => Field::TextureRegion(&mut self.laser),
            "laserEnd" => Field::TextureRegion(&mut self.laser_end),
            "laserTop" => Field::TextureRegion(&mut self.laser_top),
            "laserTopEnd" => Field::TextureRegion(&mut self.laser_top_end),
            "laserColor" => Field::Color(&mut self.laser_color),
            "laserTopColor" => Field::Color(&mut self.laser_top_color),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for RepairTower {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "range" => Field::F32(&mut self.range),
            "circleColor" => Field::Color(&mut self.circle_color),
            "glowColor" => Field::Color(&mut self.glow_color),
            "circleSpeed" => Field::F32(&mut self.circle_speed),
            "circleStroke" => Field::F32(&mut self.circle_stroke),
            "squareRad" => Field::F32(&mut self.square_rad),
            "squareSpinScl" => Field::F32(&mut self.square_spin_scl),
            "glowMag" => Field::F32(&mut self.glow_mag),
            "glowScl" => Field::F32(&mut self.glow_scl),
            "healAmount" => Field::F32(&mut self.heal_amount),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for Door {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerToggle" => Field::I32(&mut self.timer_toggle),
            "openfx" => Field::EffectName(&mut self.openfx),
            "closefx" => Field::EffectName(&mut self.closefx),
            "doorSound" => Field::SoundName(&mut self.door_sound),
            "chainEffect" => Field::Bool(&mut self.chain_effect),
            _ => return self.wall.block_field(base, name),
        })
    }
}
impl BlockPatch for AutoDoor {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerToggle" => Field::I32(&mut self.timer_toggle),
            "checkInterval" => Field::F32(&mut self.check_interval),
            "openfx" => Field::EffectName(&mut self.openfx),
            "closefx" => Field::EffectName(&mut self.closefx),
            "doorSound" => Field::SoundName(&mut self.door_sound),
            "triggerMargin" => Field::F32(&mut self.trigger_margin),
            _ => return self.wall.block_field(base, name),
        })
    }
}
impl BlockPatch for Thruster {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        self.wall.block_field(base, name)
    }
}
impl BlockPatch for ShockMine {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerDamage" => Field::I32(&mut self.timer_damage),
            "cooldown" => Field::F32(&mut self.cooldown),
            "tileDamage" => Field::F32(&mut self.tile_damage),
            "damage" => Field::F32(&mut self.damage),
            "length" => Field::I32(&mut self.length),
            "tendrils" => Field::I32(&mut self.tendrils),
            "lightningColor" => Field::Color(&mut self.lightning_color),
            "shots" => Field::I32(&mut self.shots),
            "inaccuracy" => Field::F32(&mut self.inaccuracy),
            "bullet" => Field::OptionalContent(&mut self.bullet, crate::ctype::ContentType::Bullet),
            "teamAlpha" => Field::F32(&mut self.team_alpha),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for Wall {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "lightningChance" => Field::F32(&mut self.lightning_chance),
            "lightningDamage" => Field::F32(&mut self.lightning_damage),
            "lightningLength" => Field::I32(&mut self.lightning_length),
            "lightningColor" => Field::Color(&mut self.lightning_color),
            "lightningSound" => Field::SoundName(&mut self.lightning_sound),
            "chanceDeflect" => Field::F32(&mut self.chance_deflect),
            "flashHit" => Field::Bool(&mut self.flash_hit),
            "flashColor" => Field::Color(&mut self.flash_color),
            "deflectSound" => Field::SoundName(&mut self.deflect_sound),
            "autotile" => Field::Bool(&mut self.autotile),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for ShieldWall {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "shieldHealth" => Field::F32(&mut self.shield_health),
            "breakCooldown" => Field::F32(&mut self.break_cooldown),
            "regenSpeed" => Field::F32(&mut self.regen_speed),
            "glowColor" => Field::Color(&mut self.glow_color),
            "glowMag" => Field::F32(&mut self.glow_mag),
            "glowScl" => Field::F32(&mut self.glow_scl),
            _ => return self.wall.block_field(base, name),
        })
    }
}
impl BlockPatch for MendProjector {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerUse" => Field::I32(&mut self.timer_use),
            "baseColor" => Field::Color(&mut self.base_color),
            "phaseColor" => Field::Color(&mut self.phase_color),
            "reload" => Field::F32(&mut self.reload),
            "range" => Field::F32(&mut self.range),
            "healPercent" => Field::F32(&mut self.heal_percent),
            "phaseBoost" => Field::F32(&mut self.phase_boost),
            "phaseRangeBoost" => Field::F32(&mut self.phase_range_boost),
            "useTime" => Field::F32(&mut self.use_time),
            "mendSound" => Field::SoundName(&mut self.mend_sound),
            "mendSoundVolume" => Field::F32(&mut self.mend_sound_volume),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for OverdriveProjector {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "reload" => Field::F32(&mut self.reload),
            "range" => Field::F32(&mut self.range),
            "speedBoost" => Field::F32(&mut self.speed_boost),
            "speedBoostPhase" => Field::F32(&mut self.speed_boost_phase),
            "useTime" => Field::F32(&mut self.use_time),
            "phaseRangeBoost" => Field::F32(&mut self.phase_range_boost),
            "hasBoost" => Field::Bool(&mut self.has_boost),
            "baseColor" => Field::Color(&mut self.base_color),
            "phaseColor" => Field::Color(&mut self.phase_color),
            _ => return base.field(name),
        })
    }
}
impl BlockPatch for ForceProjector {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerUse" => Field::I32(&mut self.timer_use),
            "phaseUseTime" => Field::F32(&mut self.phase_use_time),
            "phaseRadiusBoost" => Field::F32(&mut self.phase_radius_boost),
            "phaseShieldBoost" => Field::F32(&mut self.phase_shield_boost),
            "radius" => Field::F32(&mut self.radius),
            "sides" => Field::I32(&mut self.sides),
            "shieldRotation" => Field::F32(&mut self.shield_rotation),
            "shieldHealth" => Field::F32(&mut self.shield_health),
            "cooldownNormal" => Field::F32(&mut self.cooldown_normal),
            "cooldownLiquid" => Field::F32(&mut self.cooldown_liquid),
            "cooldownBrokenBase" => Field::F32(&mut self.cooldown_broken_base),
            "coolantConsumption" => Field::F32(&mut self.coolant_consumption),
            "consumeCoolant" => Field::Bool(&mut self.consume_coolant),
            "itemConsumer" => Field::Consumer(&mut self.item_consumer, "Consume"),
            "coolantConsumer" => Field::Consumer(&mut self.coolant_consumer, "Consume"),
            "crashDamageMultiplier" => Field::F32(&mut self.crash_damage_multiplier),
            "breakSound" => Field::SoundName(&mut self.break_sound),
            "hitSound" => Field::SoundName(&mut self.hit_sound),
            "hitSoundVolume" => Field::F32(&mut self.hit_sound_volume),
            "absorbEffect" => Field::EffectName(&mut self.absorb_effect),
            "shieldBreakEffect" => Field::EffectName(&mut self.shield_break_effect),
            "forceShrinkEffect" => Field::EffectName(&mut self.force_shrink_effect),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for TargetDummy {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "dpsUpdateTime" => Field::I32(&mut self.dps_update_time),
            "unitType" => Field::Content(&mut self.unit_type, crate::ctype::ContentType::Unit),
            "pullScale" => Field::F32(&mut self.pull_scale),
            "emptyStr" => Field::Text(&mut self.empty_str),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for Radar {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "discoveryTime" => Field::F32(&mut self.discovery_time),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "glowColor" => Field::Color(&mut self.glow_color),
            "glowScl" => Field::F32(&mut self.glow_scl),
            "glowMag" => Field::F32(&mut self.glow_mag),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for BaseShield {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "radius" => Field::F32(&mut self.radius),
            "sides" => Field::I32(&mut self.sides),
            "shieldColor" => Field::OptionalColor(&mut self.shield_color),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for RegenProjector {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "drawer" => Field::drawer(&mut self.drawer, base),
            "range" => Field::I32(&mut self.range),
            "healPercent" => Field::F32(&mut self.heal_percent),
            "optionalMultiplier" => Field::F32(&mut self.optional_multiplier),
            "optionalUseTime" => Field::F32(&mut self.optional_use_time),
            "effectChance" => Field::F32(&mut self.effect_chance),
            "baseColor" => Field::Color(&mut self.base_color),
            "effect" => Field::EffectName(&mut self.effect),
            _ => return base.field(name),
        })
    }
}

impl BlockPatch for ShockwaveTower {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerCheck" => Field::I32(&mut self.timer_check),
            "range" => Field::F32(&mut self.range),
            "reload" => Field::F32(&mut self.reload),
            "bulletDamage" => Field::F32(&mut self.bullet_damage),
            "falloffCount" => Field::F32(&mut self.falloff_count),
            "shake" => Field::F32(&mut self.shake),
            "checkInterval" => Field::F32(&mut self.check_interval),
            "shootSound" => Field::SoundName(&mut self.shoot_sound),
            "waveColor" => Field::Color(&mut self.wave_color),
            "heatColor" => Field::Color(&mut self.heat_color),
            "shapeColor" => Field::Color(&mut self.shape_color),
            "cooldownMultiplier" => Field::F32(&mut self.cooldown_multiplier),
            "hitEffect" => Field::EffectName(&mut self.hit_effect),
            "waveEffect" => Field::EffectName(&mut self.wave_effect),
            "shapeRotateSpeed" => Field::F32(&mut self.shape_rotate_speed),
            "shapeRadius" => Field::F32(&mut self.shape_radius),
            "shapeSides" => Field::I32(&mut self.shape_sides),
            _ => return base.field(name),
        })
    }
}
