// Source: core/src/mindustry/type/UnitType.java (setStats).
use super::{UnitEntityKind, UnitRequirementSource, UnitType};
use crate::{
    arc::{math::Mathf, settings::Settings, util::strings::auto_fixed},
    core::World,
    ui::Bundle,
    world::meta::{Stat, StatUnit, StatValue, Stats, stat_values},
};

impl UnitType {
    /// Rebuilds the source's on-demand statistics from the authoritative content and recipe graph.
    pub fn compute_stats(
        &self,
        world: &World,
        requirements: &dyn UnitRequirementSource,
        bundle: &Bundle,
        settings: &Settings,
    ) -> Stats {
        let mut stats = Stats::default();
        self.set_stats(&mut stats, world, requirements, bundle, settings);
        stats
    }
    pub fn set_stats(
        &self,
        stats: &mut Stats,
        world: &World,
        requirements: &dyn UnitRequirementSource,
        bundle: &Bundle,
        settings: &Settings,
    ) {
        stats.add_value(Stat::HEALTH, self.health);
        stats.add_value(Stat::ARMOR, self.armor);
        stats.add_number(Stat::SPEED, self.speed * 60.0 / 8.0, StatUnit::TILES_SECOND);
        stats.add(
            Stat::SIZE,
            stat_values::squared(self.hit_size / 8.0, StatUnit::BLOCKS),
        );
        stats.add_value(Stat::ITEM_CAPACITY, self.item_capacity as f32);
        // The Java String/Object... overload ignores the trailing StatUnit: the format has no '@'.
        stats.add(
            Stat::RANGE,
            StatValue::Text(auto_fixed(self.max_range / 8.0, 1)),
        );
        if self.crush_damage > 0.0 {
            stats.add_number(
                Stat::CRUSH_DAMAGE,
                self.crush_damage * 60.0 * 5.0,
                StatUnit::PER_SECOND,
            );
        }
        if self.leg_splash_damage > 0.0 && self.leg_splash_range > 0.0 {
            let text = bundle
                .format(
                    "bullet.splashdamage",
                    &[
                        &auto_fixed(self.leg_splash_damage, 2),
                        &auto_fixed(self.leg_splash_range / 8.0, 2),
                    ],
                )
                .replace("[stat]", "[white]");
            let per_leg = StatUnit::PER_LEG.localized(|key| bundle.get(key).unwrap().to_owned());
            stats.add(
                Stat::LEG_SPLASH_DAMAGE,
                StatValue::Text(format!("{text} {per_leg}")),
            );
        }
        stats.add_bool(Stat::TARGETS_AIR, self.target_air);
        stats.add_bool(Stat::TARGETS_GROUND, self.target_ground);
        if self.abilities.iter().any(|ability| ability.data().display) {
            stats.add(Stat::ABILITIES, StatValue::UnitAbilities { unit: self.unlockable.content.reference() });
        }
        stats.add_bool(Stat::FLYING, self.flying);
        if !self.flying {
            stats.add_bool(Stat::CAN_BOOST, self.can_boost);
            if self.can_boost {
                stats.add_number(
                    Stat::BOOSTING_SPEED,
                    self.boost_multiplier * self.speed * 60.0 / 8.0,
                    StatUnit::TILES_SECOND,
                );
            }
        }
        if self.mine_tier >= 1 {
            stats.add_percent(Stat::MINE_SPEED, self.mine_speed);
            let mut blocks = Vec::new();
            for block in world.blocks.active() {
                if let Some(item) = &block.item_drop {
                    let material = if block.is_floor() {
                        let floor = world.floor(&block.reference()).unwrap();
                        (floor.wall_ore && self.mine_walls) || (!floor.wall_ore && self.mine_floor)
                    } else {
                        self.mine_walls
                    };
                    if material
                        && world.items.resolve(item).hardness <= self.mine_tier
                        && (!block.player_unmineable || settings.get_bool("doubletapmine"))
                    {
                        blocks.push(block.reference());
                    }
                }
            }
            stats.add(
                Stat::MINE_TIER,
                StatValue::Drillables {
                    drill_time: self.mine_speed,
                    hardness_multiplier: 1.0,
                    size: 1.0,
                    multipliers: None,
                    blocks,
                },
            );
        }
        if self.build_speed > 0.0 {
            stats.add_percent(Stat::BUILD_SPEED, self.build_speed);
        }
        if matches!(
            self.constructor,
            UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload
        ) {
            stats.add(
                Stat::PAYLOAD_CAPACITY,
                stat_values::squared(Mathf::sqrt(self.payload_capacity / 64.0), StatUnit::BLOCKS),
            );
        }
        let requirements = self.get_first_requirements(requirements);
        if !requirements.is_null() {
            stats.add(Stat::BUILD_COST, stat_values::items(requirements));
        }
        if !self.weapons.is_empty() {
            stats.add(Stat::WEAPONS, StatValue::UnitWeapons { unit: self.unlockable.content.reference() });
        }
        if !self.immunities.is_empty() {
            let mut effects = self.immunities.iter().cloned().collect::<Vec<_>>();
            effects.sort_unstable_by_key(|status| status.id());
            stats.add(Stat::IMMUNITIES, StatValue::StatusEffects { effects });
        }
    }
}
