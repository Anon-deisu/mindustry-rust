// Source: core/src/mindustry/service/GameService.java
//! The activated platform service owns the enum state and synchronous listeners.
//! Event registration is provided by event_registration; its activation, Timer
//! scheduling and remaining build/research/UI listeners need their application owners.
use super::{Achievement, AchievementBook, AchievementContext, GameService, SStat, StatState};
use crate::{
    TeamId,
    arc::settings::Settings,
    content::{Planets, UnitTypes},
    core::World,
    entities::{Unit, UnitWorld, unit_type_store::UnitTypeStore},
    game::{
        GameState,
        event_type::{LaunchItemEvent, Trigger},
    },
    type_::{Planet, Sector, SectorPreset},
    world::blocks::power::PowerWorld,
};
use std::{
    collections::HashSet,
    io,
};

pub struct ServiceRuntime<S: GameService> {
    pub backend: S,
    pub stats: StatState,
    pub achievements: AchievementBook,
    pub units_built: HashSet<String>,
    pub blocks_built: HashSet<String>,
}

impl<S: GameService> ServiceRuntime<S> {
    pub const UPDATE_INTERVAL_SECONDS: f32 = 2.0;

    /// Called once when registerEvents runs, after the real platform activates.
    pub fn new(backend: S, settings: &Settings) -> Self {
        Self {
            backend,
            stats: StatState::default(),
            achievements: AchievementBook::default(),
            units_built: settings.get_json("units-built", HashSet::new),
            blocks_built: settings.get_json("blocks-built", HashSet::new),
        }
    }

    pub fn complete(&mut self, achievement: Achievement, context: &AchievementContext<'_>) {
        self.achievements
            .complete(achievement, &mut self.backend, context);
    }

    pub fn max_stat(&mut self, stat: SStat, amount: i32, context: &AchievementContext<'_>) {
        self.stats.max(
            stat,
            amount,
            &mut self.backend,
            &mut self.achievements,
            context,
        );
    }

    pub fn save(&self, settings: &mut Settings) -> io::Result<()> {
        settings.put_json("units-built", &self.units_built)?;
        settings.put_json("blocks-built", &self.blocks_built)
    }

    pub fn trigger(
        &mut self,
        trigger: Trigger,
        state: &GameState,
        context: &AchievementContext<'_>,
    ) {
        let achievement = match trigger {
            Trigger::OpenConsole => Some(Achievement::OpenConsole),
            Trigger::OpenWiki => Some(Achievement::OpenWiki),
            Trigger::ImportMod => Some(Achievement::InstallMod),
            Trigger::ExclusionDeath => Some(Achievement::DieExclusion),
            Trigger::EnablePixelation => Some(Achievement::EnablePixelation),
            _ if state.is_campaign() => match trigger {
                Trigger::UnitCommandAttack => Some(Achievement::IssueAttackCommand),
                Trigger::UnitCommandBoost => Some(Achievement::BoostUnit),
                Trigger::ImpactPower => Some(Achievement::PowerupImpactReactor),
                Trigger::FlameAmmo => Some(Achievement::UseFlameAmmo),
                Trigger::TurretCool => Some(Achievement::CoolTurret),
                Trigger::SuicideBomb => Some(Achievement::SuicideBomb),
                Trigger::BlastGenerator => Some(Achievement::BlastGenerator),
                Trigger::ForceProjectorBreak => Some(Achievement::BreakForceProjector),
                Trigger::NeoplasmReact => Some(Achievement::NeoplasmWater),
                Trigger::ShockwaveTowerUse => Some(Achievement::ShockwaveTowerUse),
                Trigger::Shock => Some(Achievement::ShockWetEnemy),
                Trigger::BlastFreeze => Some(Achievement::BlastFrozenUnit),
                Trigger::ThoriumReactorOverheat => {
                    self.stats.increment(SStat::ReactorsOverheated);
                    None
                }
                _ => None,
            },
            _ => None,
        };
        if let Some(achievement) = achievement {
            self.complete(achievement, context);
        }
    }

    /// The event is handled while the destroyed object still exists.
    pub fn unit_destroyed(
        &mut self,
        unit: &Unit,
        boss_status: &crate::type_::StatusEffectRef,
        state: &GameState,
        player_team: TeamId,
    ) {
        if state.is_campaign() && unit.team != player_team {
            self.stats.increment(SStat::UnitsDestroyed);
            if unit.is_boss(boss_status) {
                self.stats.increment(SStat::BossesDefeated);
            }
        }
    }

    /// First UnitCreateEvent listener: persistent type discovery and T5 completion.
    pub fn unit_created_types(
        &mut self,
        unit: &Unit,
        unit_types: &UnitTypeStore,
        state: &GameState,
        settings: &mut Settings,
        context: &AchievementContext<'_>,
    ) -> io::Result<()> {
        if state.is_campaign() && unit.team == state.rules.borrow().default_team {
            if self
                .units_built
                .insert(unit_types.resolve(unit.type_ref()).name.clone())
            {
                let count = unit_types
                    .values()
                    .filter(|definition| {
                        self.units_built.contains(&definition.name) && !definition.is_hidden()
                    })
                    .count() as i32;
                self.max_stat(SStat::UnitTypesBuilt, count, context);
                self.save(settings)?;
            }
            if Self::is_t5(unit, unit_types) {
                self.complete(Achievement::BuildT5, context);
            }
        }
        Ok(())
    }

    /// Registered later than the first UnitCreateEvent listener in GameService.
    pub fn unit_created_count(&mut self, unit: &Unit, state: &GameState, player_team: TeamId) {
        if state.is_campaign() && unit.team == player_team {
            self.stats.increment(SStat::UnitsBuilt);
        }
    }

    fn is_t5(unit: &Unit, unit_types: &UnitTypeStore) -> bool {
        [
            UnitTypes::OMURA,
            UnitTypes::REIGN,
            UnitTypes::TOXOPID,
            UnitTypes::ECLIPSE,
            UnitTypes::OCT,
            UnitTypes::CORVUS,
        ]
        .into_iter()
        .any(|id| unit.type_ref() == unit_types.builtin_ref(id))
    }

    pub fn unit_drowned(
        &mut self,
        unit: &Unit,
        state: &GameState,
        context: &AchievementContext<'_>,
    ) {
        if state.is_campaign() && unit.is_player() {
            self.complete(Achievement::Drown, context);
        }
    }

    pub fn pickup(
        &mut self,
        carrier: &Unit,
        unit: Option<&Unit>,
        unit_types: &UnitTypeStore,
        state: &GameState,
        context: &AchievementContext<'_>,
    ) {
        if carrier.is_player() && state.is_campaign() && unit.is_some_and(|unit| Self::is_t5(unit, unit_types)) {
            self.complete(Achievement::PickupT5, context);
        }
    }

    pub fn block_destroyed(
        &mut self,
        state: &GameState,
        player_team: TeamId,
        team: TeamId,
    ) {
        crate::game::building_events::record_service_destroyed_stat(
            state,
            &mut self.stats,
            player_team,
            team,
        );
    }

    pub fn schematic_created(&mut self) {
        self.stats.increment(SStat::SchematicsCreated);
    }

    pub fn map_made(&mut self) {
        self.stats.increment(SStat::MapsMade);
    }

    pub fn map_published(&mut self) {
        self.stats.increment(SStat::MapsPublished);
    }

    pub fn sector_launched(&mut self) {
        self.stats.increment(SStat::TimesLaunched);
    }

    pub fn item_launched_achievement(
        &mut self,
        state: &GameState,
        context: &AchievementContext<'_>,
    ) {
        if state.is_campaign() {
            self.complete(Achievement::LaunchItemPad, context);
        }
    }

    pub fn item_launched_count(&mut self, event: &LaunchItemEvent) {
        self.stats.add(SStat::ItemsLaunched, event.stack().borrow().amount);
    }

    pub fn wave(&mut self, state: &GameState, context: &AchievementContext<'_>) {
        if state.is_campaign() {
            self.max_stat(SStat::MaxWavesSurvived, state.wave, context);
            if state.stats.buildings_built == 0
                && state.wave >= 10
                && !state
                    .get_sector()
                    .is_some_and(|sector| sector.planet == Planets::SERPULO && sector.id == 263)
            {
                self.complete(Achievement::Survive10WavesNoBlocks, context);
            }
        }
    }

    pub fn player_joined(
        &mut self,
        network_server: bool,
        player_count: usize,
        context: &AchievementContext<'_>,
    ) {
        if network_server {
            self.max_stat(SStat::MaxPlayersServer, player_count as i32, context);
        }
    }

    pub fn win(&mut self, state: &GameState) {
        if state.rules.borrow().pvp {
            self.stats.increment(SStat::PvpsWon);
        }
    }

    pub fn pre_connect(
        &mut self,
        host: Option<&crate::net::Host>,
        context: &AchievementContext<'_>,
    ) {
        if host.is_some_and(|host| {
            !host.address.starts_with("steam:") && !host.address.starts_with("192.")
        }) {
            self.complete(Achievement::JoinCommunityServer, context);
        }
    }

    pub fn sector_captured(
        &mut self,
        sector: &Sector,
        planet: &Planet,
        preset: Option<&SectorPreset>,
        state: &GameState,
        network_client: bool,
        context: &AchievementContext<'_>,
    ) {
        let played = sector.is_being_played(state, network_client);
        if played || network_client {
            if state.wave <= 5 && state.rules.borrow().attack_mode {
                self.complete(Achievement::DefeatAttack5Waves, context);
            }
            if state.stats.buildings_destroyed == 0 {
                self.complete(Achievement::CaptureNoBlocksBroken, context);
            }
        }
        if state.rules.borrow().attack_mode {
            self.stats.increment(SStat::AttacksWon);
        }
        if !played && !network_client {
            self.complete(Achievement::CaptureBackground, context);
        }
        if sector.key.planet == Planets::SERPULO
            && planet.sectors.iter().map(crate::type_::SectorRef::borrow).all(|sector| sector.has_base(state))
        {
            self.complete(Achievement::CaptureAllSectors, context);
        }
        if preset.is_some_and(|preset| preset.is_last_sector) {
            if sector.key.planet == Planets::EREKIR {
                self.complete(Achievement::CompleteErekir, context);
            }
            if sector.key.planet == Planets::SERPULO {
                self.complete(Achievement::CompleteSerpulo, context);
            }
        }
        if sector.key.planet == Planets::SERPULO {
            let amount = planet
                .sectors
                .iter().map(crate::type_::SectorRef::borrow)
                .filter(|sector| sector.has_base(state))
                .count() as i32;
            self.stats.set(
                SStat::SectorsControlled,
                amount,
                &mut self.backend,
                &mut self.achievements,
                context,
            );
        }
    }

    pub fn turn(
        &mut self,
        planets: &[Planet],
        state: &GameState,
        world: &World,
        units: &UnitWorld,
        network_client: bool,
        context: &AchievementContext<'_>,
    ) {
        let mut production = 0.0f32;
        let mut items = 0i32;
        let live_core = state
            .teams
            .cores(state.rules.borrow().default_team)
            .first()
            .and_then(|reference| {
                world
                    .resolve_building_ref(units, reference, None)
                    .items
                    .as_ref()
            });
        for planet in planets {
            for sector in &planet.sectors {
                let sector = &*sector.borrow();
                if sector.has_base(state) {
                    for value in sector.info.borrow().production.borrow().values() {
                        let mean = value.borrow().mean;
                        if mean > 0.0 {
                            production += mean * 60.0;
                        }
                    }
                    items = items.wrapping_add(
                        sector
                            .items(state, network_client, &world.items, live_core)
                            .total,
                    );
                }
            }
        }
        self.max_stat(
            SStat::MaxProduction,
            (production as f64 + 0.5).floor() as i32,
            context,
        );
        self.max_stat(SStat::TotalCampaignItems, items, context);
    }

    /// Invoked by the platform's two-second Timer task, including while in menus.
    pub fn check_update(
        &mut self,
        state: &GameState,
        world: &World,
        units: &UnitWorld,
        player_team: TeamId,
        context: &AchievementContext<'_>,
    ) {
        self.stats
            .flush_all(&mut self.backend, &mut self.achievements, context);
        if !state.is_campaign() {
            return;
        }
        let group = units.unit_group.clone();
        let mut active = 0i32;
        let mut index = 0;
        while index < group.size() {
            let reference = group.index(index);
            let unit = units.resolve_ref(world, &reference, None);
            if unit.team == player_team {
                active = active.wrapping_add(1);
            }
            index += 1;
        }
        self.max_stat(SStat::MaxUnitActive, active, context);
        // The original performs a second Seq.count after maxUnitActive.max;
        // it is not one cached membership/count snapshot shared by both calls.
        let mut polys = 0i32;
        let mut index = 0;
        while index < group.size() {
            let reference = group.index(index);
            let unit = units.resolve_ref(world, &reference, None);
            if unit.type_ref() == units.unit_types.builtin_ref(UnitTypes::POLY) && unit.team == player_team {
                polys = polys.wrapping_add(1);
            }
            index += 1;
        }
        if polys >= 10 {
            self.complete(Achievement::Active10Polys, context);
        }
        for reference in state.teams.cores(player_team) {
            let core = world.resolve_building_ref(units, reference, None);
            if world.items.iter().all(|item| {
                !item.is_on_planet(Some(state.get_planet()), Planets::SUN)
                    || core.items.as_ref().unwrap().get(&item.reference())
                        >= world.resolve_block(&core.block).item_capacity
            }) {
                self.complete(Achievement::FillCoreAllCampaign, context);
                break;
            }
        }
        for graph in world
            .logistics
            .graphs
            .values()
            .filter(|graph| graph.updater_active)
        {
            if graph.all.len() > 1
                && PowerWorld::building(world, &graph.all[0]).team == player_team
                && graph.has_power_balance_samples()
            {
                let balance = graph.power_balance() * 60.0;
                if balance < -10_000.0 {
                    self.complete(Achievement::Negative10kPower, context);
                }
                if balance > 100_000.0 {
                    self.complete(Achievement::Positive100kPower, context);
                }
                if graph.battery_stored(world) > 1_000_000.0 {
                    self.complete(Achievement::Store1milPower, context);
                }
            }
        }
    }
}
