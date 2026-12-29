// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/mod/ContentParser.java
use super::{
    block_content::resolve_nested,
    block_content_fields::assign_declared,
    patch_fields::{Field, PatchObject, Stored, bullet_value},
};
use crate::{
    ContentId,
    content::{Bullets, ContentRegistry},
    ctype::ContentType,
    entities::{CombatWorld, bullet::*},
    io::json_reader::Jval,
};

/// MassDriver.bullet has a dedicated class parser: the declared field type
/// selects MassDriverBolt even when the object contains no type tag.
pub(super) fn allocate_mass_driver(
    value: &Jval,
    registry: &ContentRegistry,
    bullets: Option<Bullets>,
    combat: &mut CombatWorld,
    warnings: &mut Vec<String>,
) -> Result<ContentId, String> {
    let Jval::Object(fields) = value else {
        return Err("MassDriverBolt constructor requires an object".into());
    };
    if fields.iter().any(|(name, _)| name == "type") {
        warnings.push("Unknown field 'type' for class 'MassDriverBolt'".into());
    }
    let id = combat.allocate_definition(MassDriverBolt::new().into());
    read_fields(id, fields, registry, bullets, combat, warnings)?;
    Ok(id)
}

/// A Java BulletType constructor registers its concrete instance *before*
/// readFields constructs any nested frag, interval or lightning projectiles.
pub(super) fn allocate(
    value: &Jval,
    registry: &ContentRegistry,
    bullets: Option<Bullets>,
    combat: &mut CombatWorld,
    warnings: &mut Vec<String>,
) -> Result<ContentId, String> {
    let Jval::Object(fields) = value else {
        return Err("BulletType constructor requires an object".into());
    };
    let name = fields
        .iter()
        .find(|(name, _)| name == "type")
        .map(|(_, value)| super::patch_fields::string(value))
        .transpose()?
        .unwrap_or_else(|| "basic".into());
    // ContentParser first tries capitalize(type) + "BulletType", then type.
    let alternate = resolve_nested(&format!("{name}BulletType"), "", warnings, registry);
    let class = if alternate.is_empty() {
        resolve_nested(&name, "BasicBulletType", warnings, registry)
    } else {
        alternate
    };
    let definition = match class.strip_suffix("BulletType").unwrap_or(class) {
        "" => BulletDefinition::Base(BulletType::default()),
        "Basic" => BulletDefinition::Basic(BasicBulletType::default()),
        "Bomb" => BulletDefinition::Bomb(BombBulletType::default()),
        "Missile" => BulletDefinition::Missile(MissileBulletType::default()),
        "LaserBolt" => BulletDefinition::LaserBolt(LaserBoltBulletType::default()),
        "Artillery" => BulletDefinition::Artillery(ArtilleryBulletType::default()),
        "Fire" => BulletDefinition::Fire(FireBulletType::default()),
        "SpaceLiquid" => BulletDefinition::SpaceLiquid(SpaceLiquidBulletType::default()),
        "Lightning" => BulletDefinition::Lightning(LightningBulletType::default()),
        "Laser" => BulletDefinition::Laser(LaserBulletType::default()),
        "Liquid" => BulletDefinition::Liquid(LiquidBulletType::default()),
        "Flak" => BulletDefinition::Flak(FlakBulletType::default()),
        "Empty" => BulletDefinition::Empty(EmptyBulletType::default()),
        "Explosion" => BulletDefinition::Explosion(ExplosionBulletType::default()),
        "Shrapnel" => BulletDefinition::Shrapnel(ShrapnelBulletType::default()),
        "Continuous" => BulletDefinition::Continuous(ContinuousBulletType::default()),
        "ContinuousLaser" => {
            BulletDefinition::ContinuousLaser(ContinuousLaserBulletType::default())
        }
        "ContinuousFlame" => {
            BulletDefinition::ContinuousFlame(ContinuousFlameBulletType::default())
        }
        "Rail" => BulletDefinition::Rail(RailBulletType::default()),
        "Interceptor" => BulletDefinition::Interceptor(InterceptorBulletType::default()),
        "Point" => BulletDefinition::Point(PointBulletType::default()),
        "PointLaser" => BulletDefinition::PointLaser(PointLaserBulletType::default()),
        "Multi" => BulletDefinition::Multi(MultiBulletType::default()),
        "Sap" => BulletDefinition::Sap(SapBulletType::default()),
        "Emp" => BulletDefinition::Emp(EmpBulletType::default()),
        "MassDriverBolt" => BulletDefinition::MassDriver(MassDriverBolt::default()),
        _ => {
            return Err(format!(
                "BulletType class '{class}' has no typed constructor"
            ));
        }
    };
    let id = combat.allocate_definition(definition);
    read_fields(id, fields, registry, bullets, combat, warnings)?;
    Ok(id)
}

fn field_at<'a>(
    definition: &'a mut BulletDefinition,
    name: &str,
    registry: &ContentRegistry,
) -> Result<Field<'a>, String> {
    let mut field = Field::Object(definition);
    for segment in name.split('.') {
        field = field.child(segment, registry)?;
    }
    Ok(field)
}

fn read_fields(
    id: ContentId,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
    bullets: Option<Bullets>,
    combat: &mut CombatWorld,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    enum BulletField {
        Required,
        Optional,
        Array,
    }
    for (name, value) in fields {
        if name == "type" || name == "research" {
            continue;
        }
        if name == "parts" {
            combat.bullet_types[id as usize].parts =
                super::block_content::draw_part::read_parts(value, registry, warnings)?;
            continue;
        }
        // Constructing a child can relocate the bullet table. Release the
        // field borrow and reacquire it by the original registration ID.
        let name = name.replace(' ', "_");
        let kind = match field_at(&mut combat.bullet_types[id as usize], &name, registry) {
            Err(error) if error.starts_with("Unknown ") => {
                warnings.push(error);
                continue;
            }
            Err(error) => return Err(error),
            Ok(Field::Content(_, ContentType::Bullet)) => BulletField::Required,
            Ok(Field::OptionalContent(_, ContentType::Bullet)) => BulletField::Optional,
            Ok(Field::ContentVec(_, ContentType::Bullet)) => BulletField::Array,
            Ok(field) => {
                assign_declared(field, value, registry, warnings)?;
                continue;
            }
        };
        let content = match kind {
            BulletField::Required => {
                Stored::Content(bullet_value(value, registry, bullets, combat, warnings)?)
            }
            BulletField::Optional => {
                Stored::OptionalContent(if matches!(value, Jval::Null) {
                    None
                } else {
                    Some(bullet_value(value, registry, bullets, combat, warnings)?)
                })
            }
            BulletField::Array => {
                let Jval::Array(values) = value else {
                    return Err(format!("BulletType.{name} requires an array"));
                };
                Stored::ContentVec(
                    values
                        .iter()
                        .map(|child| bullet_value(child, registry, bullets, combat, warnings))
                        .collect::<Result<_, _>>()?,
                )
            }
        };
        field_at(&mut combat.bullet_types[id as usize], &name, registry)?
            .restore(content, registry)?;
    }
    Ok(())
}
impl PatchObject for BulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "parts" => Field::Draw(super::patch_draw::DrawField::Parts(
                &mut self.parts,
                Some("null"),
            )),
            "lifetime" => Field::F32(&mut self.lifetime),
            "speed" => Field::F32(&mut self.speed),
            "damage" => Field::F32(&mut self.damage),
            "showStats" => Field::Bool(&mut self.show_stats),
            "statLiquidConsumed" => Field::F32(&mut self.stat_liquid_consumed),
            "suppressionRange" => Field::F32(&mut self.suppression_range),
            "suppressionDuration" => Field::F32(&mut self.suppression_duration),
            "suppressionEffectChance" => Field::F32(&mut self.suppression_effect_chance),
            "suppressColor" => Field::Color(&mut self.suppress_color),
            "hitSize" => Field::F32(&mut self.hit_size),
            "drawSize" => Field::F32(&mut self.draw_size),
            "drag" => Field::F32(&mut self.drag),
            "accel" => Field::F32(&mut self.accel),
            "pierce" => Field::Bool(&mut self.pierce),
            "pierceBuilding" => Field::Bool(&mut self.pierce_building),
            "pierceCap" => Field::I32(&mut self.pierce_cap),
            "pierceDamageFactor" => Field::F32(&mut self.pierce_damage_factor),
            "removeAfterPierce" => Field::Bool(&mut self.remove_after_pierce),
            "laserBullet" => Field::Bool(&mut self.laser_bullet),
            "laserAbsorb" => Field::Bool(&mut self.laser_absorb),
            "collidesTiles" => Field::Bool(&mut self.collides_tiles),
            "collidesTeam" => Field::Bool(&mut self.collides_team),
            "collidesAir" => Field::Bool(&mut self.collides_air),
            "collidesGround" => Field::Bool(&mut self.collides_ground),
            "collides" => Field::Bool(&mut self.collides),
            "collideFloor" => Field::Bool(&mut self.collide_floor),
            "collideTerrain" => Field::Bool(&mut self.collide_terrain),
            "hittable" => Field::Bool(&mut self.hittable),
            "reflectable" => Field::Bool(&mut self.reflectable),
            "absorbable" => Field::Bool(&mut self.absorbable),
            "hitUnder" => Field::Bool(&mut self.hit_under),
            "sticky" => Field::Bool(&mut self.sticky),
            "stickyExtraLifetime" => Field::F32(&mut self.sticky_extra_lifetime),
            "underwater" => Field::Bool(&mut self.underwater),
            "buildingDamageMultiplier" => Field::F32(&mut self.building_damage_multiplier),
            "shieldDamageMultiplier" => Field::F32(&mut self.shield_damage_multiplier),
            "maxRange" => Field::F32(&mut self.max_range),
            "rangeOverride" => Field::F32(&mut self.range_override),
            "range" => Field::F32(&mut self.range),
            "healPercent" => Field::F32(&mut self.heal_percent),
            "healAmount" => Field::F32(&mut self.heal_amount),
            "healColor" => Field::Color(&mut self.heal_color),
            "healEffect" => Field::EffectName(&mut self.heal_effect),
            "healSound" => Field::SoundName(&mut self.heal_sound),
            "healSoundVolume" => Field::F32(&mut self.heal_sound_volume),
            "fragBullet" => Field::OptionalContent(&mut self.frag_bullet, ContentType::Bullet),
            "spawnUnit" => Field::OptionalContent(&mut self.spawn_unit, ContentType::Unit),
            "despawnUnit" => Field::OptionalContent(&mut self.despawn_unit, ContentType::Unit),
            "despawnUnitChance" => Field::F32(&mut self.despawn_unit_chance),
            "despawnUnitCount" => Field::I32(&mut self.despawn_unit_count),
            "despawnUnitRadius" => Field::F32(&mut self.despawn_unit_radius),
            "faceOutwards" => Field::Bool(&mut self.face_outwards),
            "puddles" => Field::I32(&mut self.puddles),
            "puddleRange" => Field::F32(&mut self.puddle_range),
            "puddleAmount" => Field::F32(&mut self.puddle_amount),
            "puddleLiquid" => Field::OptionalContent(&mut self.puddle_liquid, ContentType::Liquid),
            "fragOnAbsorb" => Field::Bool(&mut self.frag_on_absorb),
            "fragOnHit" => Field::Bool(&mut self.frag_on_hit),
            "fragOnDespawn" => Field::Bool(&mut self.frag_on_despawn),
            "fragBullets" => Field::I32(&mut self.frag_bullets),
            "fragRandomSpread" => Field::F32(&mut self.frag_random_spread),
            "fragSpread" => Field::F32(&mut self.frag_spread),
            "fragAngle" => Field::F32(&mut self.frag_angle),
            "fragVelocityMin" => Field::F32(&mut self.frag_velocity_min),
            "fragVelocityMax" => Field::F32(&mut self.frag_velocity_max),
            "fragLifeMin" => Field::F32(&mut self.frag_life_min),
            "fragLifeMax" => Field::F32(&mut self.frag_life_max),
            "fragOffsetMin" => Field::F32(&mut self.frag_offset_min),
            "fragOffsetMax" => Field::F32(&mut self.frag_offset_max),
            "pierceFragCap" => Field::I32(&mut self.pierce_frag_cap),
            "weaveMag" => Field::F32(&mut self.weave_mag),
            "weaveScale" => Field::F32(&mut self.weave_scale),
            "weaveRandom" => Field::Bool(&mut self.weave_random),
            "rotateSpeed" => Field::F32(&mut self.rotate_speed),
            "circleShooter" => Field::Bool(&mut self.circle_shooter),
            "circleShooterRadius" => Field::F32(&mut self.circle_shooter_radius),
            "circleShooterRadiusSmooth" => Field::F32(&mut self.circle_shooter_radius_smooth),
            "circleShooterRotateSpeed" => Field::F32(&mut self.circle_shooter_rotate_speed),
            "angleOffset" => Field::F32(&mut self.angle_offset),
            "randomAngleOffset" => Field::F32(&mut self.random_angle_offset),
            "createChance" => Field::F32(&mut self.create_chance),
            "ignoreSpawnAngle" => Field::Bool(&mut self.ignore_spawn_angle),
            "lifeScaleRandMin" => Field::F32(&mut self.life_scale_rand_min),
            "lifeScaleRandMax" => Field::F32(&mut self.life_scale_rand_max),
            "velocityScaleRandMin" => Field::F32(&mut self.velocity_scale_rand_min),
            "velocityScaleRandMax" => Field::F32(&mut self.velocity_scale_rand_max),
            "keepVelocity" => Field::Bool(&mut self.keep_velocity),
            "scaleKeepVelocity" => Field::Bool(&mut self.scale_keep_velocity),
            "killShooter" => Field::Bool(&mut self.kill_shooter),
            "instantDisappear" => Field::Bool(&mut self.instant_disappear),
            "pierceArmor" => Field::Bool(&mut self.pierce_armor),
            "armorMultiplier" => Field::F32(&mut self.armor_multiplier),
            "blockArmorMultiplier" => Field::F32(&mut self.block_armor_multiplier),
            "despawnHit" => Field::Bool(&mut self.despawn_hit),
            "hitEffect" => Field::EffectName(&mut self.hit_effect),
            "despawnEffect" => Field::EffectName(&mut self.despawn_effect),
            "intervalBullet" => {
                Field::OptionalContent(&mut self.interval_bullet, ContentType::Bullet)
            }
            "bulletInterval" => Field::F32(&mut self.bullet_interval),
            "intervalBullets" => Field::I32(&mut self.interval_bullets),
            "intervalDelay" => Field::F32(&mut self.interval_delay),
            "intervalRandomSpread" => Field::F32(&mut self.interval_random_spread),
            "intervalSpread" => Field::F32(&mut self.interval_spread),
            "intervalAngle" => Field::F32(&mut self.interval_angle),
            "homingPower" => Field::F32(&mut self.homing_power),
            "followAimSpeed" => Field::F32(&mut self.follow_aim_speed),
            "homingRange" => Field::F32(&mut self.homing_range),
            "homingDelay" => Field::F32(&mut self.homing_delay),
            "splashDamage" => Field::F32(&mut self.splash_damage),
            "splashDamageRadius" => Field::F32(&mut self.splash_damage_radius),
            "splashDamagePierce" => Field::Bool(&mut self.splash_damage_pierce),
            "spawnBullets" => Field::ContentVec(&mut self.spawn_bullets, ContentType::Bullet),
            "spawnBulletRandomSpread" => Field::F32(&mut self.spawn_bullet_random_spread),
            "layer" => Field::F32(&mut self.layer),
            "trailLength" => Field::I32(&mut self.trail_length),
            "trailWidth" => Field::F32(&mut self.trail_width),
            "trailInterp" => Field::Interp(&mut self.trail_interp),
            "trailColor" => Field::Color(&mut self.trail_color),
            "trailSinMag" => Field::F32(&mut self.trail_sin_mag),
            "trailSinScl" => Field::F32(&mut self.trail_sin_scl),
            "setDefaults" => Field::Bool(&mut self.set_defaults),
            "scaleLife" => Field::Bool(&mut self.scale_life),
            "inaccuracy" => Field::F32(&mut self.inaccuracy),
            "recoil" => Field::F32(&mut self.recoil),
            "optimalLifeFract" => Field::F32(&mut self.optimal_life_fract),
            "chargeEffect" => Field::EffectName(&mut self.charge_effect),
            "shootEffect" => Field::EffectName(&mut self.shoot_effect),
            "shootPattern" => Field::OptionalPattern(&mut self.shoot_pattern),
            "smokeEffect" => Field::EffectName(&mut self.smoke_effect),
            "hitColor" => Field::Color(&mut self.hit_color),
            "maxDamageFraction" => Field::F32(&mut self.max_damage_fraction),
            "lifesteal" => Field::F32(&mut self.lifesteal),
            "knockback" => Field::F32(&mut self.knockback),
            "impact" => Field::Bool(&mut self.impact),
            "status" => Field::Content(&mut self.status, ContentType::Status),
            "statusDuration" => Field::F32(&mut self.status_duration),
            "statusChance" => Field::F32(&mut self.status_chance),
            "ammoMultiplier" => Field::F32(&mut self.ammo_multiplier),
            "unitSort" => Field::UnitSort(&mut self.unit_sort),
            "hitSound" => Field::SoundName(&mut self.hit_sound),
            "hitSoundVolume" => Field::F32(&mut self.hit_sound_volume),
            "hitSoundPitch" => Field::F32(&mut self.hit_sound_pitch),
            "hitSoundPitchRange" => Field::F32(&mut self.hit_sound_pitch_range),
            "despawnSound" => Field::SoundName(&mut self.despawn_sound),
            "lightColor" => Field::Color(&mut self.light_color),
            "lightOpacity" => Field::F32(&mut self.light_opacity),
            "lightRadius" => Field::F32(&mut self.light_radius),
            "trailChance" => Field::F32(&mut self.trail_chance),
            "trailInterval" => Field::F32(&mut self.trail_interval),
            "trailMinVelocity" => Field::F32(&mut self.trail_min_velocity),
            "trailEffect" => Field::EffectName(&mut self.trail_effect),
            "trailSpread" => Field::F32(&mut self.trail_spread),
            "trailParam" => Field::F32(&mut self.trail_param),
            "trailRotation" => Field::Bool(&mut self.trail_rotation),
            "rangeChange" => Field::F32(&mut self.range_change),
            "minRangeChange" => Field::F32(&mut self.min_range_change),
            "extraRangeMargin" => Field::F32(&mut self.extra_range_margin),
            "reloadMultiplier" => Field::F32(&mut self.reload_multiplier),
            "targetBlocks" => Field::Bool(&mut self.target_blocks),
            "targetMissiles" => Field::Bool(&mut self.target_missiles),
            "shootSound" => Field::SoundName(&mut self.shoot_sound),
            "scaledSplashDamage" => Field::Bool(&mut self.scaled_splash_damage),
            "hitShake" => Field::F32(&mut self.hit_shake),
            "despawnShake" => Field::F32(&mut self.despawn_shake),
            "displayAmmoMultiplier" => Field::Bool(&mut self.display_ammo_multiplier),
            "lightningType" => {
                Field::OptionalContent(&mut self.lightning_type, ContentType::Bullet)
            }
            "lightning" => Field::I32(&mut self.lightning),
            "lightningLength" => Field::I32(&mut self.lightning_length),
            "lightningLengthRand" => Field::I32(&mut self.lightning_length_rand),
            "lightningDamage" => Field::F32(&mut self.lightning_damage),
            "lightningCone" => Field::F32(&mut self.lightning_cone),
            "lightningAngle" => Field::F32(&mut self.lightning_angle),
            "lightningColor" => Field::Color(&mut self.lightning_color),
            "makeFire" => Field::Bool(&mut self.make_fire),
            "delayFrags" => Field::Bool(&mut self.delay_frags),
            "incendAmount" => Field::I32(&mut self.incend_amount),
            "incendSpread" => Field::F32(&mut self.incend_spread),
            "incendChance" => Field::F32(&mut self.incend_chance),
            "id" | "minfo" | "removed" => {
                return Err(format!("Field '{name}' cannot be edited (@NoPatch)"));
            }
            _ => {
                return Err(format!(
                    "Unknown BulletType field '{name}'"
                ));
            }
        })
    }
}
impl PatchObject for BasicBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "backColor" => Field::Color(&mut self.back_color),
            "frontColor" => Field::Color(&mut self.front_color),
            "mixColorFrom" => Field::Color(&mut self.mix_color_from),
            "mixColorTo" => Field::Color(&mut self.mix_color_to),
            "width" => Field::F32(&mut self.width),
            "height" => Field::F32(&mut self.height),
            "shrinkX" => Field::F32(&mut self.shrink_x),
            "shrinkY" => Field::F32(&mut self.shrink_y),
            "shrinkInterp" => Field::Interp(&mut self.shrink_interp),
            "spin" => Field::F32(&mut self.spin),
            "rotationOffset" => Field::F32(&mut self.rotation_offset),
            "sprite" => Field::Text(&mut self.sprite),
            "backSprite" => Field::OptionalText(&mut self.back_sprite),
            "backRegion" => Field::Text(&mut self.back_region),
            "frontRegion" => Field::Text(&mut self.front_region),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for BombBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.basic.field(name)
    }
}
impl PatchObject for MissileBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.basic.field(name)
    }
}
impl PatchObject for LaserBoltBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "width" => Field::F32(&mut self.width),
            "height" => Field::F32(&mut self.height),
            _ => return self.basic.field(name),
        })
    }
}
impl PatchObject for ArtilleryBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "trailMult" => Field::F32(&mut self.trail_mult),
            "trailSize" => Field::F32(&mut self.trail_size),
            _ => return self.basic.field(name),
        })
    }
}
impl PatchObject for FireBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "colorFrom" => Field::Color(&mut self.color_from),
            "colorMid" => Field::Color(&mut self.color_mid),
            "colorTo" => Field::Color(&mut self.color_to),
            "radius" => Field::F32(&mut self.radius),
            "velMin" => Field::F32(&mut self.vel_min),
            "velMax" => Field::F32(&mut self.vel_max),
            "fireTrailChance" => Field::F32(&mut self.fire_trail_chance),
            "trailEffect2" => Field::EffectName(&mut self.trail_effect2),
            "fireEffectChance" => Field::F32(&mut self.fire_effect_chance),
            "fireEffectChance2" => Field::F32(&mut self.fire_effect_chance2),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for SpaceLiquidBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "orbSize" => Field::F32(&mut self.orb_size),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for LightningBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.base.field(name)
    }
}
impl PatchObject for LaserBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "colors" => Field::Colors(&mut self.colors),
            "laserEffect" => Field::EffectName(&mut self.laser_effect),
            "length" => Field::F32(&mut self.length),
            "width" => Field::F32(&mut self.width),
            "lengthFalloff" => Field::F32(&mut self.length_falloff),
            "sideLength" => Field::F32(&mut self.side_length),
            "sideWidth" => Field::F32(&mut self.side_width),
            "sideAngle" => Field::F32(&mut self.side_angle),
            "lightningSpacing" => Field::F32(&mut self.lightning_spacing),
            "lightningDelay" => Field::F32(&mut self.lightning_delay),
            "lightningAngleRand" => Field::F32(&mut self.lightning_angle_rand),
            "largeHit" => Field::Bool(&mut self.large_hit),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for BulletDefinition {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match self {
            Self::Base(value) => value.field(name),
            Self::Basic(value) => value.field(name),
            Self::Bomb(value) => value.field(name),
            Self::Missile(value) => value.field(name),
            Self::LaserBolt(value) => value.field(name),
            Self::Artillery(value) => value.field(name),
            Self::Fire(value) => value.field(name),
            Self::SpaceLiquid(value) => value.field(name),
            Self::Lightning(value) => value.field(name),
            Self::Laser(value) => value.field(name),
            Self::Liquid(value) => value.field(name),
            Self::Flak(value) => value.field(name),
            Self::Empty(value) => value.field(name),
            Self::Explosion(value) => value.field(name),
            Self::Shrapnel(value) => value.field(name),
            Self::Continuous(value) => value.field(name),
            Self::ContinuousLaser(value) => value.field(name),
            Self::ContinuousFlame(value) => value.field(name),
            Self::Rail(value) => value.field(name),
            Self::Interceptor(value) => value.field(name),
            Self::Point(value) => value.field(name),
            Self::PointLaser(value) => value.field(name),
            Self::Multi(value) => value.field(name),
            Self::Sap(value) => value.field(name),
            Self::Emp(value) => value.field(name),
            Self::MassDriver(value) => value.field(name),
        }
    }
}
impl PatchObject for MassDriverBolt {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.basic.field(name)
    }
}
impl PatchObject for SapBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "length" => Field::F32(&mut self.length),
            "lengthRand" => Field::F32(&mut self.length_rand),
            "sapStrength" => Field::F32(&mut self.sap_strength),
            "color" => Field::Color(&mut self.color),
            "width" => Field::F32(&mut self.width),
            "sprite" => Field::Text(&mut self.sprite),
            "laserRegion" => Field::Text(&mut self.laser_region),
            "laserEndRegion" => Field::Text(&mut self.laser_end_region),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for EmpBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "radius" => Field::F32(&mut self.radius),
            "timeIncrease" => Field::F32(&mut self.time_increase),
            "timeDuration" => Field::F32(&mut self.time_duration),
            "powerDamageScl" => Field::F32(&mut self.power_damage_scl),
            "powerSclDecrease" => Field::F32(&mut self.power_scl_decrease),
            "hitPowerEffect" => Field::EffectName(&mut self.hit_power_effect),
            "chainEffect" => Field::EffectName(&mut self.chain_effect),
            "applyEffect" => Field::EffectName(&mut self.apply_effect),
            "hitUnits" => Field::Bool(&mut self.hit_units),
            "unitDamageScl" => Field::F32(&mut self.unit_damage_scl),
            _ => return self.basic.field(name),
        })
    }
}
impl PatchObject for MultiBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "bullets" => Field::ContentVec(&mut self.bullets, ContentType::Bullet),
            "repeat" => Field::I32(&mut self.repeat),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for InterceptorBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.basic.field(name)
    }
}
impl PatchObject for PointBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        match name {
            "trailSpacing" => Ok(Field::F32(&mut self.trail_spacing)),
            _ => self.base.field(name),
        }
    }
}
impl PatchObject for PointLaserBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "sprite" => Field::Text(&mut self.sprite),
            "laser" => Field::Text(&mut self.laser),
            "laserEnd" => Field::Text(&mut self.laser_end),
            "color" => Field::Color(&mut self.color),
            "beamEffect" => Field::EffectName(&mut self.beam_effect),
            "beamEffectInterval" => Field::F32(&mut self.beam_effect_interval),
            "beamEffectSize" => Field::F32(&mut self.beam_effect_size),
            "oscScl" => Field::F32(&mut self.osc_scl),
            "oscMag" => Field::F32(&mut self.osc_mag),
            "damageInterval" => Field::F32(&mut self.damage_interval),
            "shake" => Field::F32(&mut self.shake),
            _ => return self.base.field(name),
        })
    }
}

impl PatchObject for EmptyBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.base.field(name)
    }
}
impl PatchObject for ExplosionBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        self.base.field(name)
    }
}
impl PatchObject for ShrapnelBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "length" => Field::F32(&mut self.length),
            "width" => Field::F32(&mut self.width),
            "fromColor" => Field::Color(&mut self.from_color),
            "toColor" => Field::Color(&mut self.to_color),
            "hitLarge" => Field::Bool(&mut self.hit_large),
            "serrations" => Field::I32(&mut self.serrations),
            "serrationLenScl" => Field::F32(&mut self.serration_len_scl),
            "serrationWidth" => Field::F32(&mut self.serration_width),
            "serrationSpacing" => Field::F32(&mut self.serration_spacing),
            "serrationSpaceOffset" => Field::F32(&mut self.serration_space_offset),
            "serrationFadeOffset" => Field::F32(&mut self.serration_fade_offset),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for ContinuousBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "length" => Field::F32(&mut self.length),
            "shake" => Field::F32(&mut self.shake),
            "damageInterval" => Field::F32(&mut self.damage_interval),
            "largeHit" => Field::Bool(&mut self.large_hit),
            "continuous" => Field::Bool(&mut self.continuous),
            "timescaleDamage" => Field::Bool(&mut self.timescale_damage),
            _ => return self.base.field(name),
        })
    }
}
impl PatchObject for ContinuousLaserBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "fadeTime" => Field::F32(&mut self.fade_time),
            "lightStroke" => Field::F32(&mut self.light_stroke),
            "divisions" => Field::I32(&mut self.divisions),
            "colors" => Field::Colors(&mut self.colors),
            "strokeFrom" => Field::F32(&mut self.stroke_from),
            "strokeTo" => Field::F32(&mut self.stroke_to),
            "pointyScaling" => Field::F32(&mut self.pointy_scaling),
            "backLength" => Field::F32(&mut self.back_length),
            "frontLength" => Field::F32(&mut self.front_length),
            "width" => Field::F32(&mut self.width),
            "oscScl" => Field::F32(&mut self.osc_scl),
            "oscMag" => Field::F32(&mut self.osc_mag),
            _ => return self.continuous_base.field(name),
        })
    }
}
impl PatchObject for ContinuousFlameBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "lightStroke" => Field::F32(&mut self.light_stroke),
            "width" => Field::F32(&mut self.width),
            "oscScl" => Field::F32(&mut self.osc_scl),
            "oscMag" => Field::F32(&mut self.osc_mag),
            "divisions" => Field::I32(&mut self.divisions),
            "drawFlare" => Field::Bool(&mut self.draw_flare),
            "flareColor" => Field::Color(&mut self.flare_color),
            "flareWidth" => Field::F32(&mut self.flare_width),
            "flareInnerScl" => Field::F32(&mut self.flare_inner_scl),
            "flareLength" => Field::F32(&mut self.flare_length),
            "flareInnerLenScl" => Field::F32(&mut self.flare_inner_len_scl),
            "flareLayer" => Field::F32(&mut self.flare_layer),
            "flareRotSpeed" => Field::F32(&mut self.flare_rot_speed),
            "rotateFlare" => Field::Bool(&mut self.rotate_flare),
            "lengthWidthPans" => Field::F32Vec(&mut self.length_width_pans),
            "colors" => Field::Colors(&mut self.colors),
            "lengthInterp" => Field::Interp(&mut self.length_interp),
            _ => return self.continuous_base.field(name),
        })
    }
}
impl PatchObject for RailBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "pierceEffect" => Field::EffectName(&mut self.pierce_effect),
            "pointEffect" => Field::EffectName(&mut self.point_effect),
            "lineEffect" => Field::EffectName(&mut self.line_effect),
            "endEffect" => Field::EffectName(&mut self.end_effect),
            "length" => Field::F32(&mut self.length),
            "pointEffectSpace" => Field::F32(&mut self.point_effect_space),
            _ => return self.base.field(name),
        })
    }
}

impl PatchObject for LiquidBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "liquid" => Field::OptionalContent(&mut self.liquid, ContentType::Liquid),
            "puddleSize" => Field::F32(&mut self.puddle_size),
            "orbSize" => Field::F32(&mut self.orb_size),
            "boilTime" => Field::F32(&mut self.boil_time),
            _ => return self.base.field(name),
        })
    }
}

impl PatchObject for FlakBulletType {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "explodeRange" => Field::F32(&mut self.explode_range),
            "explodeDelay" => Field::F32(&mut self.explode_delay),
            "flakDelay" => Field::F32(&mut self.flak_delay),
            "flakInterval" => Field::F32(&mut self.flak_interval),
            _ => return self.basic.field(name),
        })
    }
}
