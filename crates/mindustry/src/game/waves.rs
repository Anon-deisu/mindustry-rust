// Source: core/src/mindustry/game/Waves.java
use super::{SpawnGroup, SpawnGroupRef, SpawnGroups};
use crate::{
    ContentId,
    arc::math::{Mathf, Rand},
    content::{ContentRegistry, StatusEffects, UnitTypes},
    ctype::{ContentRef, ContentType},
    type_::ItemStackRef,
};

#[derive(Clone, Debug)]
pub struct Waves {
    spawns: SpawnGroups,
}
impl Default for Waves {
    fn default() -> Self {
        Self { spawns: SpawnGroups::null() }
    }
}
impl Waves {
    pub const WAVE_VERSION: i32 = 7;
    pub fn get(&mut self, registry: &ContentRegistry) -> Result<SpawnGroups, String> {
        if self.spawns.is_null() && registry.try_unit_builtin_reference(UnitTypes::DAGGER).is_some() {
            macro_rules! group {
                ($unit:ident, $($field:ident : $value:expr),* $(,)?) => {
                    SpawnGroupRef::new(SpawnGroup { $($field: $value,)* ..SpawnGroup::new(Some(registry.unit_builtin_reference(UnitTypes::$unit))) })
                }
            }
            self.spawns = SpawnGroups::from(vec![
                group!(DAGGER, end: 10, unit_scaling: 2.0, max: 30),
                group!(CRAWLER, begin: 4, end: 13, unit_amount: 2, unit_scaling: 1.5),
                group!(FLARE, begin: 12, end: 16, unit_scaling: 1.0),
                group!(DAGGER, begin: 11, unit_scaling: 1.7, spacing: 2, max: 4, shield_scaling: 25.0),
                group!(PULSAR, begin: 13, spacing: 3, unit_scaling: 0.5, max: 25),
                group!(MACE, begin: 7, spacing: 3, unit_scaling: 2.0, end: 30),
                group!(DAGGER, begin: 12, unit_scaling: 1.0, unit_amount: 4, spacing: 2, shield_scaling: 20.0, max: 14),
                group!(MACE, begin: 28, spacing: 3, unit_scaling: 1.0, end: 40, shield_scaling: 20.0),
                group!(SPIROCT, begin: 45, spacing: 3, unit_scaling: 1.0, max: 10, shield_scaling: 30.0, shields: 100.0, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE))),
                group!(PULSAR, begin: 120, spacing: 2, unit_scaling: 3.0, unit_amount: 5, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE))),
                group!(FLARE, begin: 16, unit_scaling: 1.0, spacing: 2, shield_scaling: 20.0, max: 20),
                group!(QUASAR, begin: 82, spacing: 3, unit_amount: 4, unit_scaling: 3.0, shield_scaling: 30.0, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE))),
                group!(PULSAR, begin: 41, spacing: 5, unit_amount: 1, unit_scaling: 3.0, shields: 640.0, max: 25),
                group!(FORTRESS, begin: 40, spacing: 5, unit_amount: 2, unit_scaling: 2.0, max: 20, shield_scaling: 30.0),
                group!(NOVA, begin: 35, spacing: 3, unit_amount: 4, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE)), items: Some(ItemStackRef::from_item(registry.item_reference(required(registry, ContentType::Item, "blast-compound")?), 60)), end: 60),
                group!(DAGGER, begin: 42, spacing: 3, unit_amount: 4, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE)), items: Some(ItemStackRef::from_item(registry.item_reference(required(registry, ContentType::Item, "pyratite")?), 100)), end: 130, max: 30),
                group!(HORIZON, begin: 40, unit_amount: 2, spacing: 2, unit_scaling: 2.0, shield_scaling: 20.0),
                group!(FLARE, begin: 50, unit_amount: 4, unit_scaling: 3.0, spacing: 5, shields: 100.0, shield_scaling: 10.0, effect: Some(registry.status_builtin_reference(StatusEffects::OVERDRIVE)), max: 20),
                group!(ZENITH, begin: 50, unit_amount: 2, unit_scaling: 3.0, spacing: 5, max: 16, shield_scaling: 30.0),
                group!(NOVA, begin: 53, unit_amount: 2, unit_scaling: 3.0, spacing: 4, shield_scaling: 30.0),
                group!(ATRAX, begin: 31, unit_amount: 4, unit_scaling: 1.0, spacing: 3, shield_scaling: 10.0),
                group!(SCEPTER, begin: 41, unit_amount: 1, unit_scaling: 1.0, spacing: 30, shield_scaling: 30.0),
                group!(REIGN, begin: 81, unit_amount: 1, unit_scaling: 1.0, spacing: 40, shield_scaling: 30.0),
                group!(ANTUMBRA, begin: 120, unit_amount: 1, unit_scaling: 1.0, spacing: 40, shield_scaling: 30.0),
                group!(VELA, begin: 100, unit_amount: 1, unit_scaling: 1.0, spacing: 30, shield_scaling: 30.0),
                group!(CORVUS, begin: 145, unit_amount: 1, unit_scaling: 1.0, spacing: 35, shield_scaling: 30.0, shields: 100.0),
                group!(HORIZON, begin: 90, unit_amount: 2, unit_scaling: 3.0, spacing: 4, shields: 40.0, shield_scaling: 30.0),
                group!(TOXOPID, begin: 210, unit_amount: 1, unit_scaling: 1.0, spacing: 35, shields: 1000.0, shield_scaling: 35.0),
            ]);
        }
        Ok(self.spawns.clone())
    }

    pub fn generate_for_sector(
        difficulty: f32,
        random: &mut Rand,
        registry: &ContentRegistry,
        flags: impl Fn(&ContentRef) -> (bool, bool),
    ) -> Result<SpawnGroups, String> {
        Self::generate(
            (difficulty as f64).powf(1.12f32 as f64) as f32,
            random,
            false,
            false,
            false,
            registry,
            flags,
        )
    }

    /// `flags` supplies the current content's `(flying, naval)` attributes.
    pub fn generate(
        difficulty: f32,
        random: &mut Rand,
        attack: bool,
        air_only: bool,
        naval: bool,
        registry: &ContentRegistry,
        flags: impl Fn(&ContentRef) -> (bool, bool),
    ) -> Result<SpawnGroups, String> {
        let unit = |id| registry.unit_builtin_reference(id);
        let mut species = vec![
            [
                unit(UnitTypes::DAGGER),
                unit(UnitTypes::MACE),
                unit(UnitTypes::FORTRESS),
                unit(UnitTypes::SCEPTER),
                unit(UnitTypes::REIGN),
            ],
            [
                unit(UnitTypes::NOVA),
                unit(UnitTypes::PULSAR),
                unit(UnitTypes::QUASAR),
                unit(UnitTypes::VELA),
                unit(UnitTypes::CORVUS),
            ],
            [
                unit(UnitTypes::CRAWLER),
                unit(UnitTypes::ATRAX),
                unit(UnitTypes::SPIROCT),
                unit(UnitTypes::ARKYID),
                unit(UnitTypes::TOXOPID),
            ],
            [
                unit(UnitTypes::RISSO),
                unit(UnitTypes::MINKE),
                unit(UnitTypes::BRYDE),
                unit(UnitTypes::SEI),
                unit(UnitTypes::OMURA),
            ],
            [
                unit(UnitTypes::RETUSA),
                unit(UnitTypes::OXYNOE),
                unit(UnitTypes::CYERCE),
                unit(UnitTypes::AEGIRES),
                unit(UnitTypes::NAVANAX),
            ],
            [
                unit(UnitTypes::FLARE),
                unit(UnitTypes::HORIZON),
                unit(UnitTypes::ZENITH),
                unit(if random.chance(0.5) {
                    UnitTypes::QUAD
                } else {
                    UnitTypes::ANTUMBRA
                }),
                unit(if random.chance(0.1) {
                    UnitTypes::QUAD
                } else {
                    UnitTypes::ECLIPSE
                }),
            ],
        ];
        if air_only {
            species.retain(|row| flags(&row[0]).0);
        }
        if naval {
            species.retain(|row| {
                let (flying, naval) = flags(&row[0]);
                flying || naval
            });
        } else {
            species.retain(|row| !flags(&row[0]).1);
        }

        let mut out = SpawnGroups::new();
        let shields_per_wave = 20.0 + difficulty * 30.0;
        progression(0, difficulty, random, &species, shields_per_wave, &mut out);
        let mut step = 5 + random.random_int_max(5);
        while step <= 150 {
            progression(
                step,
                difficulty,
                random,
                &species,
                shields_per_wave,
                &mut out,
            );
            step += (random.random_int(15, 30) as f32 * Mathf::lerp(1.0, 0.5, difficulty)) as i32;
        }
        let boss_wave =
            (random.random_int(50, 70) as f32 * Mathf::lerp(1.0, 0.5, difficulty)) as i32;
        let boss_spacing =
            (random.random_int(25, 40) as f32 * Mathf::lerp(1.0, 0.5, difficulty)) as i32;
        let boss_tier = if difficulty < 0.6 { 3 } else { 4 };
        let boss_effect = Some(registry.status_builtin_reference(StatusEffects::BOSS));
        out.push(SpawnGroupRef::new(SpawnGroup {
            unit_amount: 1,
            begin: boss_wave,
            spacing: boss_spacing,
            end: SpawnGroup::NEVER,
            max: 16,
            unit_scaling: boss_spacing as f32,
            shield_scaling: shields_per_wave,
            effect: boss_effect.clone(),
            ..SpawnGroup::new(Some(
                species[random.random_int_max(species.len() as i32 - 1) as usize][boss_tier].clone(),
            ))
        }));
        // The species draw precedes the alternate wave offset in the Java initializer.
        let alternate =
            species[random.random_int_max(species.len() as i32 - 1) as usize][boss_tier].clone();
        out.push(SpawnGroupRef::new(SpawnGroup {
            unit_amount: 1,
            begin: boss_wave + random.random_int(3, 5) * boss_spacing,
            spacing: boss_spacing,
            end: SpawnGroup::NEVER,
            max: 16,
            unit_scaling: boss_spacing as f32,
            shield_scaling: shields_per_wave,
            effect: boss_effect.clone(),
            ..SpawnGroup::new(Some(alternate))
        }));
        let final_boss_start = 120 + random.random_int_max(30);
        for begin in [final_boss_start, final_boss_start + 15] {
            out.push(SpawnGroupRef::new(SpawnGroup {
                unit_amount: 1,
                begin,
                spacing: boss_spacing / 2,
                end: SpawnGroup::NEVER,
                unit_scaling: boss_spacing as f32,
                shields: 500.0,
                shield_scaling: shields_per_wave * 4.0,
                effect: boss_effect.clone(),
                ..SpawnGroup::new(Some(
                    species[random.random_int_max(species.len() as i32 - 1) as usize][boss_tier].clone(),
                ))
            }));
        }
        if attack && difficulty >= 0.5 {
            let amount = random.random_int(1, 3 + (difficulty * 2.0) as i32);
            let mega = unit(UnitTypes::MEGA);
            for _ in 0..amount {
                let wave = random.random_int(3, 20);
                out.push(SpawnGroupRef::new(SpawnGroup {
                    unit_amount: 1,
                    begin: wave,
                    end: wave,
                    max: 16,
                    ..SpawnGroup::new(Some(mega.clone()))
                }));
            }
        }
        let shift = (difficulty * 14.0 - 5.0) as i32;
        let shift = shift.max(0);
        for group in out.iter() {
            let mut group = group.borrow_mut();
            group.begin = group.begin.wrapping_sub(shift);
            group.end = group.end.wrapping_sub(shift);
        }
        Ok(out)
    }
}

fn progression(
    start: i32,
    difficulty: f32,
    random: &mut Rand,
    species: &[[ContentRef; 5]],
    shields_per_wave: f32,
    out: &mut SpawnGroups,
) {
    let scaling = [1.0, 2.0, 3.0, 4.0, 5.0];
    let mut current_species = &species[random.random_int_max(species.len() as i32 - 1) as usize];
    let mut current_tier = 0usize;
    let mut wave = start;
    while wave < 150 {
        let next = random.random_int(8, 16)
            + Mathf::lerp(5.0, 0.0, difficulty) as i32
            + current_tier as i32 * 4;
        let shield_amount = ((wave as f32 - 30.0) * shields_per_wave).max(0.0);
        let space = if start == 0 {
            1
        } else {
            random.random_int(1, 2)
        };
        let unit_type = current_species[current_tier.min(current_species.len() - 1)].clone();
        out.push(SpawnGroupRef::new(SpawnGroup {
            unit_amount: if wave == start {
                1
            } else {
                6 / scaling[current_tier] as i32
            },
            begin: wave,
            end: if wave + next >= 150 {
                SpawnGroup::NEVER
            } else {
                wave + next
            },
            max: 13,
            unit_scaling: (if difficulty < 0.4 {
                random.random(2.5, 5.0)
            } else {
                random.random(1.0, 4.0)
            }) * scaling[current_tier],
            shields: shield_amount,
            shield_scaling: shields_per_wave,
            spacing: space,
            ..SpawnGroup::new(Some(unit_type.clone()))
        }));
        out.push(SpawnGroupRef::new(SpawnGroup {
            unit_amount: 3 / scaling[current_tier] as i32,
            begin: wave + next - 1,
            end: wave + next + random.random_int(6, 10),
            max: 6,
            unit_scaling: random.random(2.0, 4.0),
            spacing: random.random_int(2, 4),
            shields: shield_amount / 2.0,
            shield_scaling: shields_per_wave,
            ..SpawnGroup::new(Some(unit_type.clone()))
        }));
        wave += next + 1;
        if current_tier < 3 || (random.chance(0.05) && difficulty > 0.8) {
            current_tier += 1;
        }
        current_tier = current_tier.min(3);
        if random.chance(0.3) {
            current_species = &species[random.random_int_max(species.len() as i32 - 1) as usize];
        }
    }
}

fn required(
    registry: &ContentRegistry,
    kind: ContentType,
    name: &str,
) -> Result<ContentId, String> {
    registry
        .id(kind, name)
        .ok_or_else(|| format!("Missing wave content {kind}:{name}"))
}
