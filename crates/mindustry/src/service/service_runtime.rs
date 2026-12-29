// Source: core/src/mindustry/service/GameService.java
//! The activated platform service owns the enum state and synchronous listeners.
//! Events are registered on the simulation bus when the client service becomes active.
use super::{Achievement, AchievementBook, AchievementContext, GameService, SStat, StatState};
use crate::{
    ContentId, TeamId,
    arc::{settings::Settings, structs::ObjectSet},
    content::{Planets, UnitTypes},
    core::World,
    entities::{Unit, UnitWorld},
    game::{
        GameState,
        event_type::{LaunchItemEvent, Trigger},
    },
    type_::{Planet, Sector, SectorPreset, UnitType},
    world::blocks::power::PowerWorld,
};
use std::{collections::BTreeMap, io, sync::Arc};

// Arc Json.writeValue(ObjectSet) writes the occupied table slots under
// "values"; Json.readValue also accepts a plain array.
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum BuiltNames {
    Object { values: Vec<String> },
    Array(Vec<String>),
}

impl BuiltNames {
    fn read(settings: &Settings, key: &str) -> ObjectSet<String> {
        let (Self::Object { values } | Self::Array(values)) =
            settings.get_json(key, || Self::Array(Vec::new()));
        let mut names = ObjectSet::new();
        for value in values {
            names.add(value);
        }
        names
    }

    fn write(settings: &mut Settings, key: &str, names: &ObjectSet<String>) -> io::Result<()> {
        settings.put_json(key, &Self::Object { values: names.to_seq() })
    }
}

pub struct ServiceRuntime<S: GameService> {
    pub backend: S,
    pub stats: StatState,
    pub achievements: AchievementBook,
    pub units_built: ObjectSet<String>,
    pub blocks_built: ObjectSet<String>,
    pub frame_id: u64,
}

impl<S: GameService> ServiceRuntime<S> {
    pub const UPDATE_INTERVAL_SECONDS: f32 = 2.0;

    /// Called once when registerEvents runs, after the real platform activates.
    pub fn new(backend: S, settings: &Settings) -> Self {
        Self {
            backend,
            stats: StatState::default(),
            achievements: AchievementBook::default(),
            units_built: BuiltNames::read(settings, "units-built"),
            blocks_built: BuiltNames::read(settings, "blocks-built"),
            frame_id: 0,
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
        BuiltNames::write(settings, "units-built", &self.units_built)?;
        BuiltNames::write(settings, "blocks-built", &self.blocks_built)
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
        boss_status: ContentId,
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
        unit_types: &BTreeMap<ContentId, Arc<UnitType>>,
        state: &GameState,
        settings: &mut Settings,
        context: &AchievementContext<'_>,
    ) -> io::Result<()> {
        if state.is_campaign() && unit.team == state.rules.default_team {
            if self
                .units_built
                .add(unit_types[&unit.type_id].name.clone())
            {
                self.save_unit_types(unit_types, settings, context)?;
            }
            if Self::is_t5(unit) {
                self.complete(Achievement::BuildT5, context);
            }
        }
        Ok(())
    }

    fn save_unit_types(
        &mut self,
        unit_types: &BTreeMap<ContentId, Arc<UnitType>>,
        settings: &mut Settings,
        context: &AchievementContext<'_>,
    ) -> io::Result<()> {
        let count = unit_types
            .values()
            .filter(|definition| {
                self.units_built.contains(&definition.name) && !definition.is_hidden()
            })
            .count() as i32;
        self.max_stat(SStat::UnitTypesBuilt, count, context);
        self.save(settings)
    }

    /// GameService waits two app posts after SaveLoadEvent for TeamData's type cache.
    pub fn save_loaded(
        &mut self,
        state: &GameState,
        units: &UnitWorld,
        settings: &mut Settings,
        context: &AchievementContext<'_>,
    ) -> io::Result<()> {
        if !state.is_campaign() {
            return Ok(());
        }
        let mut added = false;
        let team = state.teams.get(state.rules.default_team);
        for (&type_id, definition) in &units.unit_types {
            if team
                .and_then(|data| data.unit_cache(type_id))
                .is_some_and(|group| !group.is_empty())
            {
                if Self::is_t5_type(type_id) {
                    self.complete(Achievement::BuildT5, context);
                }
                added |= self.units_built.add(definition.name.clone());
            }
        }
        if added {
            self.save_unit_types(&units.unit_types, settings, context)?;
        }
        Ok(())
    }

    /// Registered later than the first UnitCreateEvent listener in GameService.
    pub fn unit_created_count(&mut self, unit: &Unit, state: &GameState, player_team: TeamId) {
        if state.is_campaign() && unit.team == player_team {
            self.stats.increment(SStat::UnitsBuilt);
        }
    }

    pub(crate) fn is_t5(unit: &Unit) -> bool {
        Self::is_t5_type(unit.type_id)
    }

    fn is_t5_type(type_id: ContentId) -> bool {
        matches!(
            type_id,
            UnitTypes::OMURA
                | UnitTypes::REIGN
                | UnitTypes::TOXOPID
                | UnitTypes::ECLIPSE
                | UnitTypes::OCT
                | UnitTypes::CORVUS
        )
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

    pub fn block_destroyed(&mut self, state: &GameState, player_team: TeamId, team: TeamId) {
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
        self.stats.add(SStat::ItemsLaunched, event.stack.amount);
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
        if state.rules.pvp {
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
            if state.wave <= 5 && state.rules.attack_mode {
                self.complete(Achievement::DefeatAttack5Waves, context);
            }
            if state.stats.buildings_destroyed == 0 {
                self.complete(Achievement::CaptureNoBlocksBroken, context);
            }
        }
        if state.rules.attack_mode {
            self.stats.increment(SStat::AttacksWon);
        }
        if !played && !network_client {
            self.complete(Achievement::CaptureBackground, context);
        }
        if sector.key.planet == Planets::SERPULO
            && planet.sectors.iter().all(|sector| sector.has_base(state))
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
                .iter()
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
            .cores(state.rules.default_team)
            .first()
            .and_then(|reference| {
                world
                    .resolve_building_ref(units, reference, None)
                    .items
                    .as_ref()
            });
        for planet in planets {
            for sector in &planet.sectors {
                if sector.has_base(state) {
                    for value in sector.info.production.values() {
                        if value.mean > 0.0 {
                            production += value.mean * 60.0;
                        }
                    }
                    items = items.wrapping_add(
                        sector
                            .items(state, network_client, world.item_count, live_core)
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
            if unit.type_id == UnitTypes::POLY && unit.team == player_team {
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
                    || core.items.as_ref().unwrap().get(item.id)
                        >= world.resolve_block(&core.block).item_capacity
            }) {
                self.complete(Achievement::FillCoreAllCampaign, context);
                break;
            }
        }
        let group = &world.logistics.power_graph_group;
        for index in 0..group.size() {
            let graph = world.power_graph(group.index(index));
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
