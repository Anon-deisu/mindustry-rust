// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/world/blocks/defense/turrets/BaseTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ReloadTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ItemTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PowerTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/LiquidTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PointDefenseTurret.java
use super::{
    patch_blocks::BlockPatch,
    patch_fields::{Field, PatchObject},
};
use crate::{
    ctype::ContentType,
    world::blocks::defense::turrets::TractorBeamTurret,
    world::{
        Block,
        blocks::defense::turrets::{
            BaseTurret, ContinuousLiquidTurret, ContinuousTurret, ItemTurret, LaserTurret,
            LiquidTurret, PayloadAmmoTurret, PointDefenseTurret, PowerTurret, ReloadTurret, Turret,
            TurretDefinition,
        },
    },
};
impl BlockPatch for TractorBeamTurret {
    fn block_field<'a>(&'a mut self, base: &'a mut Block, name: &str) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerTarget" => Field::I32(&mut self.timer_target),
            "baseRegion" | "laser" | "laserStart" | "laserEnd" => {
                return Err(format!("Unmapped TractorBeamTurret field '{name}'"));
            }
            "retargetTime" => Field::F32(&mut self.retarget_time),
            "shootCone" => Field::F32(&mut self.shoot_cone),
            "shootLength" => Field::F32(&mut self.shoot_length),
            "laserWidth" => Field::F32(&mut self.laser_width),
            "force" => Field::F32(&mut self.force),
            "scaledForce" => Field::F32(&mut self.scaled_force),
            "damage" => Field::F32(&mut self.damage),
            "targetAir" => Field::Bool(&mut self.target_air),
            "targetGround" => Field::Bool(&mut self.target_ground),
            "laserColor" => Field::Color(&mut self.laser_color),
            "status" => Field::Content(&mut self.status, ContentType::Status),
            "statusDuration" => Field::F32(&mut self.status_duration),
            "statusChance" => Field::F32(&mut self.status_chance),
            "shootSound" => Field::SoundName(&mut self.shoot_sound),
            "shootSoundVolume" => Field::F32(&mut self.shoot_sound_volume),
            _ => return self.base.block_field(base, name),
        })
    }
}

impl BlockPatch for BaseTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "range" => Field::F32(&mut self.range),
            "placeOverlapMargin" => Field::F32(&mut self.place_overlap_margin),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "fogRadiusMultiplier" => Field::F32(&mut self.fog_radius_multiplier),
            "disableOverlapCheck" => Field::Bool(&mut self.disable_overlap_check),
            "activationTime" => Field::F32(&mut self.activation_time),
            "coolEffect" => Field::EffectName(&mut self.cool_effect),
            "coolantMultiplier" => Field::F32(&mut self.coolant_multiplier),
            "coolant" => Field::TurretCoolant(&mut self.coolant),
            _ => return canonical.field(name),
        })
    }
}
impl BlockPatch for ReloadTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        match name {
            "reload" => Ok(Field::F32(&mut self.reload)),
            _ => self.base.block_field(canonical, name),
        }
    }
}
impl BlockPatch for Turret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerTarget" => Field::I32(&mut self.timer_target),
            "shoot" => Field::Pattern(&mut self.shoot),
            "targetInterval" => Field::F32(&mut self.target_interval),
            "newTargetInterval" => Field::F32(&mut self.new_target_interval),
            "maxAmmo" => Field::I32(&mut self.max_ammo),
            "ammoPerShot" => Field::I32(&mut self.ammo_per_shot),
            "consumeAmmoOnce" => Field::Bool(&mut self.consume_ammo_once),
            "heatRequirement" => Field::F32(&mut self.heat_requirement),
            "maxHeatEfficiency" => Field::F32(&mut self.max_heat_efficiency),
            "inaccuracy" => Field::F32(&mut self.inaccuracy),
            "velocityRnd" => Field::F32(&mut self.velocity_rnd),
            "extraVelocity" => Field::F32(&mut self.extra_velocity),
            "lifeRnd" => Field::F32(&mut self.life_rnd),
            "extraLife" => Field::F32(&mut self.extra_life),
            "scaleLifetimeOffset" => Field::F32(&mut self.scale_lifetime_offset),
            "shootCone" => Field::F32(&mut self.shoot_cone),
            "shootX" => Field::F32(&mut self.shoot_x),
            "shootY" => Field::F32(&mut self.shoot_y),
            "xRand" => Field::F32(&mut self.x_rand),
            "drawMinRange" => Field::Bool(&mut self.draw_min_range),
            "trackingRange" => Field::F32(&mut self.tracking_range),
            "minRange" => Field::F32(&mut self.min_range),
            "minWarmup" => Field::F32(&mut self.min_warmup),
            "accurateDelay" => Field::Bool(&mut self.accurate_delay),
            "moveWhileCharging" => Field::Bool(&mut self.move_while_charging),
            "reloadWhileCharging" => Field::Bool(&mut self.reload_while_charging),
            "warmupMaintainTime" => Field::F32(&mut self.warmup_maintain_time),
            "targetAir" => Field::Bool(&mut self.target_air),
            "targetGround" => Field::Bool(&mut self.target_ground),
            "targetBlocks" => Field::Bool(&mut self.target_blocks),
            "targetHealing" => Field::Bool(&mut self.target_healing),
            "playerControllable" => Field::Bool(&mut self.player_controllable),
            "displayAmmoMultiplier" => Field::Bool(&mut self.display_ammo_multiplier),
            "targetUnderBlocks" => Field::Bool(&mut self.target_under_blocks),
            "alwaysShooting" => Field::Bool(&mut self.always_shooting),
            "predictTarget" => Field::Bool(&mut self.predict_target),
            "heatColor" => Field::Color(&mut self.heat_color),
            "shootEffect" => Field::OptionalEffectName(&mut self.shoot_effect),
            "smokeEffect" => Field::OptionalEffectName(&mut self.smoke_effect),
            "ammoUseEffect" => Field::EffectName(&mut self.ammo_use_effect),
            "shootSound" => Field::SoundName(&mut self.shoot_sound),
            "shootSoundVolume" => Field::F32(&mut self.shoot_sound_volume),
            "chargeSound" => Field::SoundName(&mut self.charge_sound),
            "loopSound" => Field::SoundName(&mut self.loop_sound),
            "loopSoundVolume" => Field::F32(&mut self.loop_sound_volume),
            "soundPitchMin" => Field::F32(&mut self.sound_pitch_min),
            "soundPitchMax" => Field::F32(&mut self.sound_pitch_max),
            "ammoEjectBack" => Field::F32(&mut self.ammo_eject_back),
            "shootWarmupSpeed" => Field::F32(&mut self.shoot_warmup_speed),
            "linearWarmup" => Field::Bool(&mut self.linear_warmup),
            "recoil" => Field::F32(&mut self.recoil),
            "recoils" => Field::I32(&mut self.recoils),
            "recoilTime" => Field::F32(&mut self.recoil_time),
            "recoilPow" => Field::F32(&mut self.recoil_pow),
            "cooldownTime" => Field::F32(&mut self.cooldown_time),
            "elevation" => Field::F32(&mut self.elevation),
            "shake" => Field::F32(&mut self.shake),
            "unitSort" => Field::UnitSort(&mut self.unit_sort),
            "drawer" => Field::Draw(super::patch_draw::DrawField::Drawer(
                &mut self.drawer,
                canonical,
                crate::world::draw::DrawerOwner::Turret,
            )),
            "unitFilter" | "buildingFilter" => {
                return Err(format!(
                    "Turret object field '{name}' requires its typed patch provider"
                ));
            }
            _ => return self.base.block_field(canonical, name),
        })
    }
}
impl BlockPatch for ItemTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        if name == "ammoTypes" {
            return Ok(Field::ContentMap(
                &mut self.ammo_types,
                ContentType::Item,
                ContentType::Bullet,
            ));
        }
        self.turret.block_field(canonical, name)
    }
}
impl BlockPatch for PowerTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        match name {
            "shootType" => Ok(Field::Content(&mut self.shoot_type, ContentType::Bullet)),
            _ => self.turret.block_field(canonical, name),
        }
    }
}
impl BlockPatch for LiquidTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        match name {
            "extinguish" => Ok(Field::Bool(&mut self.extinguish)),
            "ammoTypes" => Ok(Field::ContentMap(
                &mut self.ammo_types,
                ContentType::Liquid,
                ContentType::Bullet,
            )),
            _ => self.turret.block_field(canonical, name),
        }
    }
}
impl BlockPatch for PointDefenseTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "timerTarget" => Field::I32(&mut self.timer_target),
            "baseRegion" => return Err("Unmapped PointDefenseTurret field 'baseRegion'".into()),
            "retargetTime" => Field::F32(&mut self.retarget_time),
            "color" => Field::Color(&mut self.color),
            "beamEffect" => Field::EffectName(&mut self.beam_effect),
            "hitEffect" => Field::EffectName(&mut self.hit_effect),
            "shootEffect" => Field::EffectName(&mut self.shoot_effect),
            "shootSound" => Field::SoundName(&mut self.shoot_sound),
            "shootCone" => Field::F32(&mut self.shoot_cone),
            "bulletDamage" => Field::F32(&mut self.bullet_damage),
            "shootLength" => Field::F32(&mut self.shoot_length),
            _ => return self.base.block_field(canonical, name),
        })
    }
}
impl BlockPatch for ContinuousTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "shootType" => Field::Content(&mut self.shoot_type, ContentType::Bullet),
            "aimChangeSpeed" => Field::F32(&mut self.aim_change_speed),
            "scaleDamageEfficiency" => Field::Bool(&mut self.scale_damage_efficiency),
            _ => return self.turret.block_field(canonical, name),
        })
    }
}
impl BlockPatch for ContinuousLiquidTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "ammoTypes" => Field::ContentMap(
                &mut self.ammo_types,
                ContentType::Liquid,
                ContentType::Bullet,
            ),
            "liquidConsumed" => Field::F32(&mut self.liquid_consumed),
            _ => return self.continuous.block_field(canonical, name),
        })
    }
}
impl BlockPatch for LaserTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        Ok(match name {
            "firingMoveFract" => Field::F32(&mut self.firing_move_fract),
            "shootDuration" => Field::F32(&mut self.shoot_duration),
            _ => return self.power.block_field(canonical, name),
        })
    }
}
impl BlockPatch for PayloadAmmoTurret {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        if name == "ammoTypes" {
            return Ok(Field::UnlockableBulletMap(&mut self.ammo_types));
        }
        self.turret.block_field(canonical, name)
    }
}
impl BlockPatch for TurretDefinition {
    fn block_field<'a>(
        &'a mut self,
        canonical: &'a mut Block,
        name: &str,
    ) -> Result<Field<'a>, String> {
        match self {
            Self::Base(value) => value.block_field(canonical, name),
            Self::Item(value) => value.block_field(canonical, name),
            Self::Power(value) => value.block_field(canonical, name),
            Self::Liquid(value) => value.block_field(canonical, name),
            Self::Continuous(value) => value.block_field(canonical, name),
            Self::ContinuousLiquid(value) => value.block_field(canonical, name),
            Self::Laser(value) => value.block_field(canonical, name),
            Self::PayloadAmmo(value) => value.block_field(canonical, name),
        }
    }
}
