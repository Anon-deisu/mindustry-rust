// Source: core/src/mindustry/game/Rules.java
use super::{Gamemode, MapObjectives, SpawnGroups};
use crate::arc::graphics::Color;
use crate::graphics::g3d::PlanetParams;
use crate::type_::{ItemStackRef, ItemStackSeqRef, SectorId, WeatherEntry};
use crate::world::blocks::Attributes;
use crate::{ContentId, TeamId};
use crate::{audio::MusicContainer, ctype::{ContentKey, ContentRef, ContentValue}};
use super::rules_collections::{RuleMap, RuleSet};
use std::collections::HashMap;
use std::sync::OnceLock;

macro_rules! rules {
    ($($name:ident: $ty:ty = $value:expr),* $(,)?) => {
        /// Game configuration. Runtime state is held by `GameState`.
        #[derive(Clone, Debug)]
        pub struct Rules { $(pub $name: $ty,)* }
        impl Default for Rules {
            fn default() -> Self { Self { $($name: $value,)* } }
        }
    }
}

rules! {
    allow_edit_rules: bool = false,
    infinite_resources: bool = false,
    core_build_and_config: bool = false,
    teams: TeamRules = TeamRules::default(),
    wave_timer: bool = true,
    wave_sending: bool = true,
    waves: bool = false,
    air_use_spawns: bool = false,
    waves_spawn_at_cores: bool = true,
    pvp: bool = false,
    pvp_auto_pause: bool = true,
    pause_disabled: bool = false,
    wait_enemies: bool = false,
    attack_mode: bool = false,
    editor: bool = false,
    derelict_repair: bool = true,
    can_game_over: bool = true,
    core_capture: bool = false,
    reactor_explosions: bool = true,
    possession_allowed: bool = true,
    schematics_allowed: bool = true,
    damage_explosions: bool = true,
    fire: bool = true,
    random_wave_ai: bool = false,
    unit_payload_update: bool = false,
    unit_payloads_explode: bool = false,
    unit_cap_variable: bool = true,
    hide_spawns: bool = true,
    solar_multiplier: f32 = 1.0,
    unit_build_speed_multiplier: f32 = 1.0,
    unit_cost_multiplier: f32 = 1.0,
    unit_damage_multiplier: f32 = 1.0,
    unit_health_multiplier: f32 = 1.0,
    unit_crash_damage_multiplier: f32 = 1.0,
    unit_mine_speed_multiplier: f32 = 1.0,
    unit_factory_activation_delay: f32 = 0.0,
    ghost_blocks: bool = true,
    show_other_team_pings: bool = false,
    logic_unit_control: bool = true,
    logic_unit_build: bool = true,
    logic_unit_deconstruct: bool = false,
    world_processor_player_link: bool = true,
    allow_edit_world_processors: bool = false,
    disable_world_processors: bool = false,
    block_health_multiplier: f32 = 1.0,
    block_damage_multiplier: f32 = 1.0,
    build_cost_multiplier: f32 = 1.0,
    build_speed_multiplier: f32 = 1.0,
    deconstruct_refund_multiplier: f32 = 0.5,
    objective_timer_multiplier: f32 = 1.0,
    enemy_core_build_radius: f32 = 400.0,
    polygon_core_protection: bool = false,
    place_range_check: bool = false,
    cleanup_dead_teams: bool = true,
    only_deposit_core: bool = false,
    allow_core_unloaders: bool = true,
    item_deposit_cooldown: f32 = 0.5,
    core_destroy_clear: bool = false,
    hide_banned_blocks: bool = false,
    allow_environment_deconstruct: bool = false,
    instant_build: bool = false,
    block_whitelist: bool = false,
    unit_whitelist: bool = false,
    drop_zone_radius: f32 = 300.0,
    wave_spacing: f32 = 2.0 * 60.0 * 60.0,
    initial_wave_spacing: f32 = 0.0,
    win_wave: i32 = 0,
    unit_cap: i32 = 0,
    disable_unit_cap: bool = false,
    drag_multiplier: f32 = 1.0,
    env: i32 = 233,
    attributes: Attributes = Attributes::default(),
    sector: Option<SectorId> = None,
    ambient_music: Option<Vec<MusicContainer>> = None,
    dark_music: Option<Vec<MusicContainer>> = None,
    always_play_music: bool = false,
    disable_music: bool = false,
    music_volume: f32 = 1.0,
    spawns: SpawnGroups = SpawnGroups::new(),
    loadout: ItemStackSeqRef = ItemStackSeqRef::from_stacks(vec![ItemStackRef::from_item(crate::content::Items::copper_reference(), 100)]),
    weather: Vec<WeatherEntry> = Vec::new(),
    block_limits: RuleMap<ContentRef, i32> = RuleMap::new(),
    banned_blocks: RuleSet<ContentRef> = RuleSet::new(),
    banned_units: RuleSet<crate::ctype::ContentRef> = RuleSet::new(),
    revealed_blocks: RuleSet<ContentRef> = RuleSet::new(),
    researched: RuleSet<ContentValue> = RuleSet::new(),
    objectives: MapObjectives = MapObjectives::default(),
    objective_flags: RuleSet<String> = RuleSet::new(),
    fog: bool = false,
    static_fog: bool = true,
    static_color: Color = Color::new(0.0, 0.0, 0.0, 1.0),
    dynamic_color: Color = Color::new(0.0, 0.0, 0.0, 0.5),
    lighting: bool = false,
    ambient_light: Color = Color::new(0.01, 0.01, 0.04, 0.99),
    unit_light: bool = true,
    default_team: TeamId = 1,
    wave_team: TeamId = 2,
    cloud_color: Color = Color::new(0.0, 0.0, 0.0, 0.0),
    mode_name: Option<String> = None,
    mission: Option<String> = None,
    core_incinerates: bool = true,
    border_darkness: bool = true,
    limit_map_area: bool = false,
    limit_x: i32 = 0,
    limit_y: i32 = 0,
    limit_width: i32 = 1,
    limit_height: i32 = 1,
    disable_outside_area: bool = true,
    tags: RuleMap<String, String> = RuleMap::new(),
    custom_background_callback: Option<String> = None,
    background_texture: Option<String> = None,
    background_speed: f32 = 27000.0,
    background_scl: f32 = 1.0,
    background_offset_x: f32 = 0.1,
    background_offset_y: f32 = 0.1,
    planet_background: Option<PlanetParams> = None,
    planet: ContentId = 5,
    allow_logic_data: bool = false,
}

impl Rules {
    pub fn copy(
        &self,
        registry: &crate::content::ContentRegistry,
        blocks: &crate::world::BlockStore,
        position: &dyn Fn(&crate::world::BuildingRef) -> crate::TilePosition, read: &crate::io::json_io::JsonReadContext<'_>,
    ) -> Result<Self, String> {
        Self::from_json(&self.to_json(registry, blocks, position)?, registry, read)
    }
    /// Retains map-only content fields after patched content is loaded.
    pub fn retain_content_fields(
        &mut self,
        source: &Self,
        mut is_patch: impl FnMut(&ContentValue) -> bool,
    ) {
        use crate::ctype::ContentType;
        self.spawns = source.spawns.clone();
        self.objectives = source.objectives.clone();
        self.weather = source.weather.clone();
        if source.banned_blocks.borrow().iter().any(|reference| {
            is_patch(&ContentValue::Block(reference.clone()))
        }) {
            self.banned_blocks = source.banned_blocks.clone();
        }
        if source.banned_units.borrow().iter().any(|reference| {
            is_patch(&ContentValue::Unit(reference.clone()))
        }) {
            self.banned_units = source.banned_units.clone();
        }
        if source.loadout.iter().any(|stack| {
            is_patch(&ContentValue::Item(stack.borrow().item.as_ref().unwrap().clone()))
        }) {
            self.loadout = source.loadout.clone();
        }
    }
    pub fn mode(&self) -> Gamemode {
        if self.pvp {
            Gamemode::Pvp
        } else if self.editor {
            Gamemode::Editor
        } else if self.attack_mode {
            Gamemode::Attack
        } else if self.infinite_resources {
            Gamemode::Sandbox
        } else {
            Gamemode::Survival
        }
    }
    pub fn has_env(&self, env: i32) -> bool {
        self.env & env != 0
    }
    pub fn build_radius(&self, team: TeamId) -> f32 {
        let rule = self.teams.get(team);
        if rule.protect_cores {
            self.enemy_core_build_radius + rule.extra_core_build_radius
        } else {
            0.0
        }
    }
    pub fn unit_build_speed(&self, team: TeamId) -> f32 {
        self.unit_build_speed_multiplier * self.teams.get(team).unit_build_speed_multiplier
    }
    pub fn unit_cost(&self, team: TeamId) -> f32 {
        self.unit_cost_multiplier * self.teams.get(team).unit_cost_multiplier
    }
    pub fn unit_damage(&self, team: TeamId) -> f32 {
        self.unit_damage_multiplier * self.teams.get(team).unit_damage_multiplier
    }
    pub fn unit_health(&self, team: TeamId) -> f32 {
        let result = self.unit_health_multiplier * self.teams.get(team).unit_health_multiplier;
        if result.is_nan() {
            result
        } else {
            result.max(0.000001)
        }
    }
    pub fn unit_crash_damage(&self, team: TeamId) -> f32 {
        self.unit_damage(team)
            * self.unit_crash_damage_multiplier
            * self.teams.get(team).unit_crash_damage_multiplier
    }
    pub fn unit_mine_speed(&self, team: TeamId) -> f32 {
        self.unit_mine_speed_multiplier * self.teams.get(team).unit_mine_speed_multiplier
    }
    pub fn block_health(&self, team: TeamId) -> f32 {
        self.block_health_multiplier * self.teams.get(team).block_health_multiplier
    }
    pub fn block_damage(&self, team: TeamId) -> f32 {
        self.block_damage_multiplier * self.teams.get(team).block_damage_multiplier
    }
    pub fn build_speed(&self, team: TeamId) -> f32 {
        self.build_speed_multiplier * self.teams.get(team).build_speed_multiplier
    }
    pub fn is_block_banned(&self, block: &ContentRef) -> bool {
        self.block_whitelist != self.banned_blocks.contains(block)
    }
    pub fn is_unit_banned(&self, unit: &crate::ctype::ContentRef) -> bool {
        self.unit_whitelist != self.banned_units.contains(unit)
    }
    pub fn unit_activation_delay(&self, team: TeamId) -> f32 {
        self.unit_factory_activation_delay + self.teams.get(team).unit_factory_activation_delay
    }
    pub fn is_infinite_resources(&self, team: TeamId) -> bool {
        self.infinite_resources || self.teams.get(team).infinite_resources
    }
}

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct TeamRule {
    pub ai_core_spawn: bool,
    pub protect_cores: bool,
    pub check_placement: bool,
    pub cheat: bool,
    pub fill_items: bool,
    pub infinite_resources: bool,
    pub prebuild_ai: bool,
    pub build_ai: bool,
    pub build_ai_tier: f32,
    pub rts_ai: bool,
    pub rts_min_squad: i32,
    pub rts_max_squad: i32,
    pub rts_min_weight: f32,
    pub unit_factory_activation_delay: f32,
    pub unit_build_speed_multiplier: f32,
    pub unit_damage_multiplier: f32,
    pub unit_crash_damage_multiplier: f32,
    pub unit_mine_speed_multiplier: f32,
    pub unit_cost_multiplier: f32,
    pub unit_health_multiplier: f32,
    pub block_health_multiplier: f32,
    pub block_damage_multiplier: f32,
    pub build_speed_multiplier: f32,
    pub extra_core_build_radius: f32,
}

impl Default for TeamRule {
    fn default() -> Self {
        Self {
            ai_core_spawn: true,
            protect_cores: true,
            check_placement: true,
            cheat: false,
            fill_items: false,
            infinite_resources: false,
            prebuild_ai: false,
            build_ai: false,
            build_ai_tier: 1.0,
            rts_ai: false,
            rts_min_squad: 4,
            rts_max_squad: 50,
            rts_min_weight: 1.2,
            unit_factory_activation_delay: 0.0,
            unit_build_speed_multiplier: 1.0,
            unit_damage_multiplier: 1.0,
            unit_crash_damage_multiplier: 1.0,
            unit_mine_speed_multiplier: 1.0,
            unit_cost_multiplier: 1.0,
            unit_health_multiplier: 1.0,
            block_health_multiplier: 1.0,
            block_damage_multiplier: 1.0,
            build_speed_multiplier: 1.0,
            extra_core_build_radius: 0.0,
        }
    }
}

impl TeamRule {
    pub fn new(team: TeamId) -> Self {
        let mut rule = Self::default();
        if team == 0 {
            rule.protect_cores = false;
            rule.check_placement = false;
        }
        rule
    }
}

impl serde::Serialize for TeamRule {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        // JsonIO uses Arc Json's default prototypes. TeamRule's prototype is
        // its no-argument constructor, not the team-specific constructor.
        let prototype = Self::default();
        let mut map = serializer.serialize_map(None)?;
        macro_rules! field {
            ($member:ident, $name:literal) => {
                if self.$member != prototype.$member {
                    map.serialize_entry($name, &self.$member)?;
                }
            };
            ($member:ident, $name:literal, float) => {
                // Java Float.equals distinguishes signed zero. All prototype
                // values are finite, so an actual NaN always differs as well.
                if self.$member.to_bits() != prototype.$member.to_bits() {
                    map.serialize_entry($name, &self.$member)?;
                }
            };
        }
        field!(ai_core_spawn, "aiCoreSpawn");
        field!(protect_cores, "protectCores");
        field!(check_placement, "checkPlacement");
        field!(cheat, "cheat");
        field!(fill_items, "fillItems");
        field!(infinite_resources, "infiniteResources");
        field!(prebuild_ai, "prebuildAi");
        field!(build_ai, "buildAi");
        field!(build_ai_tier, "buildAiTier", float);
        field!(rts_ai, "rtsAi");
        field!(rts_min_squad, "rtsMinSquad");
        field!(rts_max_squad, "rtsMaxSquad");
        field!(rts_min_weight, "rtsMinWeight", float);
        field!(unit_factory_activation_delay, "unitFactoryActivationDelay", float);
        field!(unit_build_speed_multiplier, "unitBuildSpeedMultiplier", float);
        field!(unit_damage_multiplier, "unitDamageMultiplier", float);
        field!(unit_crash_damage_multiplier, "unitCrashDamageMultiplier", float);
        field!(unit_mine_speed_multiplier, "unitMineSpeedMultiplier", float);
        field!(unit_cost_multiplier, "unitCostMultiplier", float);
        field!(unit_health_multiplier, "unitHealthMultiplier", float);
        field!(block_health_multiplier, "blockHealthMultiplier", float);
        field!(block_damage_multiplier, "blockDamageMultiplier", float);
        field!(build_speed_multiplier, "buildSpeedMultiplier", float);
        field!(extra_core_build_radius, "extraCoreBuildRadius", float);
        map.end()
    }
}

#[derive(Clone, Debug)]
pub struct TeamRules {
    values: Box<[OnceLock<Box<TeamRule>>; 256]>,
}

impl Default for TeamRules {
    fn default() -> Self {
        Self {
            values: Box::new(std::array::from_fn(|_| OnceLock::new())),
        }
    }
}

impl TeamRules {
    pub fn get(&self, team: TeamId) -> &TeamRule {
        self.values[usize::from(team)].get_or_init(|| Box::new(TeamRule::new(team)))
    }
    pub fn get_mut(&mut self, team: TeamId) -> &mut TeamRule {
        let value = &mut self.values[usize::from(team)];
        value.get_or_init(|| Box::new(TeamRule::new(team)));
        value.get_mut().unwrap()
    }
    pub fn explicit(&self) -> impl Iterator<Item = (TeamId, &TeamRule)> {
        self.values
            .iter()
            .enumerate()
            .filter_map(|(id, value)| value.get().map(|rule| (id as TeamId, rule.as_ref())))
    }
    pub fn set(&mut self, team: TeamId, rules: TeamRule) {
        self.values[usize::from(team)] = OnceLock::from(Box::new(rules));
    }
}

impl serde::Serialize for TeamRules {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(None)?;
        for (id, rule) in self.explicit() {
            map.serialize_entry(&id.to_string(), rule)?;
        }
        map.end()
    }
}

impl<'de> serde::Deserialize<'de> for TeamRules {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let entries = <HashMap<TeamId, TeamRule> as serde::Deserialize>::deserialize(deserializer)?;
        let mut rules = Self::default();
        for (id, rule) in entries {
            rules.set(id, rule);
        }
        Ok(rules)
    }
}
