// Source: core/src/mindustry/mod/ContentParser.java
// Source: core/src/mindustry/mod/DataPatcher.java
// Source: core/src/mindustry/entities/abilities/Ability.java
use super::{
    block_content::resolve_nested,
    block_content_fields::assign_declared,
    patch_fields::{Field, PatchObject, bullet_value, string},
};
use crate::{
    content::ContentRegistry,
    ctype::{ContentType, ContentValue, ModOrigin},
    entities::{CombatWorld, abilities::*},
    io::json_reader::Jval,
    type_::StatusEffect,
};

// ContentParser constructs the concrete Ability first. DataPatcher subsequently
// walks those same instances; it can address public fields but not runtime timers.
macro_rules! ability_fields {
    ($( $variant:ident($ty:ident) {
        $( $name:literal => $field_type:ident($member:ident $(, $kind:ident)?), )*
    } )*) => {
        fn new_ability(class: &str) -> Result<Ability, String> {
            match class {
                $( stringify!($ty) => Ok(Ability::$variant($ty::default())), )*
                _ => Err(format!("Not an ability class: '{class}'")),
            }
        }

        impl PatchObject for Ability {
            fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
                Ok(match self {
                    $(Self::$variant(ability) => match name {
                        "display" => Field::Bool(&mut ability.base.display),
                        "data" => Field::F32(&mut ability.base.data),
                        $( $name => Field::$field_type(&mut ability.$member $(, ContentType::$kind)?), )*
                        _ => return Err(format!(
                            "Unknown field '{name}' for class '{}'", stringify!($ty)
                        )),
                    },)*
                })
            }
        }
    };
}

ability_fields! {
    EmptyData(EmptyDataAbility) {}
    ArmorPlate(ArmorPlateAbility) {
        "plateRegion" => OptionalText(plate_region_name),
        "shineRegion" => OptionalText(shine_region_name),
        "plateSuffix" => Text(plate_suffix),
        "shineSuffix" => Text(shine_suffix),
        "color" => OptionalColor(color),
        "shineSpeed" => F32(shine_speed),
        "z" => F32(z),
        "drawPlate" => Bool(draw_plate),
        "drawShine" => Bool(draw_shine),
        "healthMultiplier" => F32(health_multiplier),
    }
    EnergyField(EnergyFieldAbility) {
        "damage" => F32(damage),
        "reload" => F32(reload),
        "range" => F32(range),
        "healEffect" => EffectName(heal_effect),
        "hitEffect" => EffectName(hit_effect),
        "damageEffect" => EffectName(damage_effect),
        "status" => Content(status, Status),
        "shootSound" => SoundName(shoot_sound),
        "statusDuration" => F32(status_duration),
        "x" => F32(x),
        "y" => F32(y),
        "targetGround" => Bool(target_ground),
        "targetAir" => Bool(target_air),
        "hitBuildings" => Bool(hit_buildings),
        "hitUnits" => Bool(hit_units),
        "maxTargets" => I32(max_targets),
        "healPercent" => F32(heal_percent),
        "sameTypeHealMult" => F32(same_type_heal_mult),
        "displayHeal" => Bool(display_heal),
        "layer" => F32(layer),
        "blinkScl" => F32(blink_scl),
        "blinkSize" => F32(blink_size),
        "effectRadius" => F32(effect_radius),
        "sectorRad" => F32(sector_rad),
        "rotateSpeed" => F32(rotate_speed),
        "sectors" => I32(sectors),
        "color" => Color(color),
        "useAmmo" => Bool(use_ammo),
    }
    ForceField(ForceFieldAbility) {
        "radius" => F32(radius),
        "regen" => F32(regen),
        "max" => F32(max),
        "cooldown" => F32(cooldown),
        "sides" => I32(sides),
        "rotation" => F32(rotation),
        "breakSound" => SoundName(break_sound),
        "hitSound" => SoundName(hit_sound),
        "hitSoundVolume" => F32(hit_sound_volume),
    }
    LiquidExplode(LiquidExplodeAbility) {
        "liquid" => Content(liquid, Liquid),
        "amount" => F32(amount),
        "radAmountScale" => F32(rad_amount_scale),
        "radScale" => F32(rad_scale),
        "noiseMag" => F32(noise_mag),
        "noiseScl" => F32(noise_scl),
    }
    LiquidRegen(LiquidRegenAbility) {
        "liquid" => OptionalContent(liquid, Liquid),
        "slurpSpeed" => F32(slurp_speed),
        "regenPerSlurp" => F32(regen_per_slurp),
        "slurpEffectChance" => F32(slurp_effect_chance),
        "slurpEffect" => EffectName(slurp_effect),
    }
    MoveEffect(MoveEffectAbility) {
        "minVelocity" => F32(min_velocity),
        "interval" => F32(interval),
        "chance" => F32(chance),
        "amount" => I32(amount),
        "x" => F32(x),
        "y" => F32(y),
        "rotation" => F32(rotation),
        "rangeX" => F32(range_x),
        "rangeY" => F32(range_y),
        "rangeLengthMin" => F32(range_length_min),
        "rangeLengthMax" => F32(range_length_max),
        "rotateEffect" => Bool(rotate_effect),
        "effectParam" => F32(effect_param),
        "teamColor" => Bool(team_color),
        "parentizeEffects" => Bool(parentize_effects),
        "color" => Color(color),
        "effect" => EffectName(effect),
    }
    MoveLightning(MoveLightningAbility) {
        "damage" => F32(damage),
        "chance" => F32(chance),
        "length" => I32(length),
        "minSpeed" => F32(min_speed),
        "maxSpeed" => F32(max_speed),
        "color" => Color(color),
        "y" => F32(y),
        "x" => F32(x),
        "alternate" => Bool(alternate),
        "heatRegion" => Text(heat_region),
        "bullet" => OptionalContent(bullet, Bullet),
        "bulletAngle" => F32(bullet_angle),
        "bulletSpread" => F32(bullet_spread),
        "shootEffect" => EffectName(shoot_effect),
        "parentizeEffects" => Bool(parentize_effects),
        "shootSound" => SoundName(shoot_sound),
    }
    Regen(RegenAbility) {
        "percentAmount" => F32(percent_amount),
        "amount" => F32(amount),
    }
    RepairField(RepairFieldAbility) {
        "amount" => F32(amount),
        "reload" => F32(reload),
        "range" => F32(range),
        "healPercent" => F32(heal_percent),
        "healEffect" => EffectName(heal_effect),
        "activeEffect" => EffectName(active_effect),
        "sound" => SoundName(sound),
        "soundVolume" => F32(sound_volume),
        "parentizeEffects" => Bool(parentize_effects),
        "sameTypeHealMult" => F32(same_type_heal_mult),
        "maxTargets" => I32(max_targets),
        "smartHeal" => Bool(smart_heal),
        "smartHealPercent" => F32(smart_heal_percent),
        "smartHealStrength" => F32(smart_heal_strength),
        "smartDowntime" => F32(smart_downtime),
        "smartInterval" => F32(smart_interval),
        "randDesync" => F32(rand_desync),
    }
    ShieldArc(ShieldArcAbility) {
        "radius" => F32(radius),
        "regen" => F32(regen),
        "max" => F32(max),
        "cooldown" => F32(cooldown),
        "angle" => F32(angle),
        "angleOffset" => F32(angle_offset),
        "x" => F32(x),
        "y" => F32(y),
        "whenShooting" => Bool(when_shooting),
        "width" => F32(width),
        "chanceDeflect" => F32(chance_deflect),
        "reflectBuildingDamage" => F32(reflect_building_damage),
        "reflectVel" => F32(reflect_vel),
        "reflectTime" => F32(reflect_time),
        "deflectSound" => SoundName(deflect_sound),
        "breakSound" => SoundName(break_sound),
        "hitSound" => SoundName(hit_sound),
        "hitSoundVolume" => F32(hit_sound_volume),
        "missileUnitMultiplier" => F32(missile_unit_multiplier),
        "drawArc" => Bool(draw_arc),
        "region" => OptionalText(region),
        "color" => OptionalColor(color),
        "offsetRegion" => Bool(offset_region),
        "pushUnits" => Bool(push_units),
        "pushDiffLayer" => Bool(push_diff_layer),
        "pushEffect" => EffectName(push_effect),
    }
    ShieldRegenField(ShieldRegenFieldAbility) {
        "amount" => F32(amount),
        "max" => F32(max),
        "reload" => F32(reload),
        "range" => F32(range),
        "applyEffect" => EffectName(apply_effect),
        "activeEffect" => EffectName(active_effect),
        "sound" => SoundName(sound),
        "soundVolume" => F32(sound_volume),
        "parentizeEffects" => Bool(parentize_effects),
    }
    SpawnDeath(SpawnDeathAbility) {
        "unit" => OptionalContent(unit, Unit),
        "amount" => I32(amount),
        "randAmount" => I32(rand_amount),
        "spread" => F32(spread),
        "faceOutwards" => Bool(face_outwards),
    }
    StatusField(StatusFieldAbility) {
        "effect" => OptionalContent(effect, Status),
        "duration" => F32(duration),
        "reload" => F32(reload),
        "range" => F32(range),
        "onShoot" => Bool(on_shoot),
        "applyEffect" => EffectName(apply_effect),
        "activeEffect" => EffectName(active_effect),
        "effectX" => F32(effect_x),
        "effectY" => F32(effect_y),
        "parentizeEffects" => Bool(parentize_effects),
        "effectSizeParam" => Bool(effect_size_param),
        "color" => Color(color),
    }
    SuppressionField(SuppressionFieldAbility) {
        "reload" => F32(reload),
        "maxDelay" => F32(max_delay),
        "range" => F32(range),
        "orbRadius" => F32(orb_radius),
        "orbMidScl" => F32(orb_mid_scl),
        "orbSinScl" => F32(orb_sin_scl),
        "orbSinMag" => F32(orb_sin_mag),
        "color" => Color(color),
        "layer" => F32(layer),
        "x" => F32(x),
        "y" => F32(y),
        "particles" => I32(particles),
        "particleSize" => F32(particle_size),
        "particleLen" => F32(particle_len),
        "rotateScl" => F32(rotate_scl),
        "particleLife" => F32(particle_life),
        "active" => Bool(active),
        "particleInterp" => Interp(particle_interp),
        "particleColor" => Color(particle_color),
        "effectColor" => Color(effect_color),
        "applyParticleChance" => F32(apply_particle_chance),
    }
    UnitSpawn(UnitSpawnAbility) {
        "unit" => OptionalContent(unit, Unit),
        "spawnTime" => F32(spawn_time),
        "spawnX" => F32(spawn_x),
        "spawnY" => F32(spawn_y),
        "spawnEffect" => EffectName(spawn_effect),
        "parentizeEffects" => Bool(parentize_effects),
    }
}

// Arc Json includes protected instance fields when constructing an object.
// DataPatcher.checkField restricts edits on existing objects to public fields.
fn declaration_field<'a>(ability: &'a mut Ability, name: &str) -> Result<Field<'a>, String> {
    Ok(match (ability, name) {
        (Ability::ArmorPlate(a), "warmup") => Field::F32(&mut a.warmup),
        (Ability::EnergyField(a), "timer") => Field::F32(&mut a.timer),
        (Ability::EnergyField(a), "curStroke") => Field::F32(&mut a.cur_stroke),
        (Ability::EnergyField(a), "anyNearby") => Field::Bool(&mut a.any_nearby),
        (Ability::ForceField(a), "radiusScale") => Field::F32(&mut a.radius_scale),
        (Ability::ForceField(a), "alpha") => Field::F32(&mut a.alpha),
        (Ability::ForceField(a), "wasBroken") => Field::Bool(&mut a.was_broken),
        (Ability::MoveEffect(a), "counter") => Field::F32(&mut a.counter),
        (Ability::MoveLightning(a), "side") => Field::F32(&mut a.side),
        (Ability::RepairField(a), "healTimer") => Field::F32(&mut a.heal_timer),
        (Ability::RepairField(a), "downTimer") => Field::F32(&mut a.down_timer),
        (Ability::RepairField(a), "healthMissing") => Field::F32(&mut a.health_missing),
        (Ability::RepairField(a), "sumMaxHealth") => Field::F32(&mut a.sum_max_health),
        (Ability::RepairField(a), "sumTypeMult") => Field::F32(&mut a.sum_type_mult),
        (Ability::RepairField(a), "healthChange") => Field::F32(&mut a.health_change),
        (Ability::RepairField(a), "hasHealed") => Field::Bool(&mut a.has_healed),
        (Ability::RepairField(a), "healNow") => Field::Bool(&mut a.heal_now),
        (Ability::ShieldArc(a), "widthScale") => Field::F32(&mut a.width_scale),
        (Ability::ShieldArc(a), "alpha") => Field::F32(&mut a.alpha),
        (Ability::ShieldRegenField(a), "timer") => Field::F32(&mut a.timer),
        (Ability::ShieldRegenField(a), "applied") => Field::Bool(&mut a.applied),
        (Ability::StatusField(a), "timer") => Field::F32(&mut a.timer),
        (Ability::SuppressionField(a), "timer") => Field::F32(&mut a.timer),
        (Ability::UnitSpawn(a), "timer") => Field::F32(&mut a.timer),
        (ability, _) => return ability.field(name),
    })
}

/// A PatchAsset parses the entire assignment before calling its setter. The
/// temporary loader makes earlier declarations visible to later array entries
/// without publishing a half-read status or a rejected array to the world.
pub(super) struct StatusPatch {
    registry: ContentRegistry,
    statuses: Vec<StatusEffect>,
}

impl StatusPatch {
    pub(super) fn publish(
        self,
        registry: &mut ContentRegistry,
        context: &mut super::data_patcher::PatchContext<'_>,
    ) {
        *registry = self.registry;
        context.registry.clone_from(registry);
        context.registry.set_current_mod(None);
        context.world.processors.registry.clone_from(context.registry);
        let statuses = &mut context.units.as_deref_mut().unwrap().status_effects;
        for status in self.statuses {
            let id = status.id;
            statuses.push(status);
            // DataPatcher.created runs init/postInit, not the ContentAsset
            // loadIcon, addedContent or logic-variable registration passes.
            StatusEffect::init(statuses, id);
            statuses[id as usize].post_init();
        }
    }
}

pub(super) enum AbilitySource<'a> {
    Existing(&'a ContentRegistry),
    Patch {
        registry: &'a ContentRegistry,
        created: &'a mut Option<Box<StatusPatch>>,
    },
    Declaration {
        registry: &'a mut ContentRegistry,
        statuses: &'a mut Vec<StatusEffect>,
        origin: ModOrigin,
        bundle: Option<&'a crate::ui::Bundle>,
        settings: Option<&'a crate::arc::settings::Settings>,
        research: Option<&'a mut Vec<(ContentValue, Jval)>>,
    },
}

impl AbilitySource<'_> {
    pub(super) fn registry(&self) -> &ContentRegistry {
        match self {
            Self::Existing(registry) => registry,
            Self::Patch { registry, created } => match created {
                Some(patch) => &patch.registry,
                None => registry,
            },
            Self::Declaration { registry, .. } => registry,
        }
    }

    fn status(
        &mut self,
        value: &Jval,
        warnings: &mut Vec<String>,
    ) -> Result<crate::ContentId, String> {
        match value {
            Jval::Object(fields) => self.inline_status(fields, warnings),
            // ContentParser.locate has no currentMod during PatchAsset reads.
            Jval::String(name) if matches!(self, Self::Patch { .. }) => self
                .registry()
                .id(ContentType::Status, name)
                .ok_or_else(|| format!("Unknown status effect: '{name}'")),
            _ => super::patch_fields::content(value, ContentType::Status, self.registry()),
        }
    }

    fn inline_status(
        &mut self,
        fields: &[(String, Jval)],
        warnings: &mut Vec<String>,
    ) -> Result<crate::ContentId, String> {
        let name = fields
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case("name"))
            .ok_or("Missing StatusEffect name")?;
        let name = string(&name.1)?;
        let register = |registry: &mut ContentRegistry, name: String| {
            registry
                .register(ContentType::Status, &name)
                .map(|id| StatusEffect::new(id, name))
                .map_err(|error| error.to_string())
        };
        let (registry, statuses, effect, research) = match self {
            Self::Existing(_) => return Err("Inline StatusEffect requires a content owner".into()),
            Self::Patch { registry, created } => {
                let patch = created.get_or_insert_with(|| {
                    Box::new(StatusPatch {
                        registry: (**registry).clone(),
                        statuses: Vec::new(),
                    })
                });
                // finishParsing cleared currentMod. Java concatenates a null
                // String with the supplied name before readFields rewrites it.
                let effect = register(&mut patch.registry, format!("null{name}"))?;
                (&patch.registry, &mut patch.statuses, effect, None)
            }
            Self::Declaration {
                registry,
                statuses,
                origin,
                bundle,
                settings,
                research,
            } => {
                let name = registry.transform_name(&name);
                let mut effect = register(registry, name)?;
                effect.minfo.origin = Some(origin.clone());
                if let Some(bundle) = bundle {
                    effect.load_services(bundle, *settings);
                }
                (&**registry, &mut **statuses, effect, research.as_deref_mut())
            }
        };
        let id = effect.id;
        // The constructor registers before readFields and does not install
        // the separate top-level status file's opposite/affinity init block.
        statuses.push(effect);
        let effect = statuses.last_mut().unwrap();
        for (key, value) in fields {
            match key.as_str() {
                // Arc Json also visits MappableContent's final instance name;
                // the ContentLoader key has already been registered above.
                "name" => effect.name = string(value)?,
                "research" => {}
                _ => super::content_parser::read_property(effect, key, value, registry, warnings)?,
            }
        }
        if let Some((_, value)) = fields.iter().find(|(key, _)| key == "research") {
            if let Some(research) = research {
                research.push((ContentValue::Other(effect.key()), value.clone()));
            } else {
                warnings.push("Modifying the tech tree is not allowed".into());
            }
        }
        Ok(id)
    }
}

pub(super) fn construct(
    value: &Jval,
    registry: &ContentRegistry,
    combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<Ability, String> {
    read_ability(value, &mut AbilitySource::Existing(registry), combat, warnings)
}

pub(super) fn read_ability(
    value: &Jval,
    source: &mut AbilitySource<'_>,
    mut combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<Ability, String> {
    let Jval::Object(fields) = value else {
        return Err("Ability requires an object".into());
    };
    let name = fields
        .iter()
        .find(|(key, _)| key == "type")
        .map(|(_, value)| string(value))
        .transpose()?
        .ok_or("Ability requires a type")?;
    let class = resolve_nested(&name, "", warnings, source.registry());
    if class.is_empty() {
        return Err(format!("Type not found: {name}"));
    }
    let mut ability = new_ability(class)?;
    for (key, value) in fields {
        if key == "type" || key == "research" {
            continue;
        }
        let field = match declaration_field(&mut ability, &key.replace(' ', "_")) {
            Ok(field) => field,
            Err(warning) => {
                warnings.push(warning);
                continue;
            }
        };
        match (field, value) {
            (Field::OptionalContent(target, ContentType::Bullet), _) => {
                let combat = combat.as_deref_mut().ok_or("Missing bullet owner")?;
                *target = Some(bullet_value(
                    value, source.registry(), combat.special_bullets, combat, warnings,
                )?);
            }
            (Field::OptionalContent(target, ContentType::Status), _) => {
                *target = Some(source.status(value, warnings)?);
            }
            (Field::Content(target, ContentType::Status), _) => {
                *target = source.status(value, warnings)?;
            }
            (field, _) => assign_declared(field, value, source.registry(), warnings)?,
        }
    }
    let missing = match &ability {
        Ability::LiquidRegen(a) if a.liquid.is_none() => "liquid",
        Ability::SpawnDeath(a) if a.unit.is_none() => "unit",
        Ability::StatusField(a) if a.effect.is_none() => "effect",
        Ability::UnitSpawn(a) if a.unit.is_none() => "unit",
        _ => return Ok(ability),
    };
    Err(format!("'{missing}' in {class} is missing!"))
}

pub(super) fn read_abilities(
    target: &mut Vec<Ability>,
    value: &Jval,
    registry: &ContentRegistry,
    combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    read_from(target, value, &mut AbilitySource::Existing(registry), combat, warnings)
}

pub(super) fn read_from(
    target: &mut Vec<Ability>,
    value: &Jval,
    source: &mut AbilitySource<'_>,
    combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let add = match value {
        Jval::Object(fields) => fields.iter().find(|(name, _)| name == "add"),
        _ => None,
    };
    let Jval::Array(values) = add.map_or(value, |(_, add)| add) else {
        return Err("Expected ability array".into());
    };
    let entries = read_list(values, source, combat, warnings)?;
    if add.is_some() {
        target.extend(entries);
    } else {
        *target = entries;
    }
    Ok(())
}

pub(super) fn read_list(
    values: &[Jval],
    source: &mut AbilitySource<'_>,
    mut combat: Option<&mut CombatWorld>,
    warnings: &mut Vec<String>,
) -> Result<Vec<Ability>, String> {
    values
        .iter()
        .map(|v| read_ability(v, source, combat.as_deref_mut(), warnings))
        .collect()
}

pub(super) fn append(
    target: &mut Vec<Ability>,
    value: &Jval,
    registry: &ContentRegistry,
    combat: Option<&mut CombatWorld>,
) -> Result<(), String> {
    let values = match value {
        Jval::Array(values) => values.as_slice(),
        value => std::slice::from_ref(value),
    };
    let mut warnings = Vec::new();
    target.extend(read_list(
        values, &mut AbilitySource::Existing(registry), combat, &mut warnings,
    )?);
    for warning in warnings {
        crate::arc::util::log::warn!("{warning}");
    }
    Ok(())
}
