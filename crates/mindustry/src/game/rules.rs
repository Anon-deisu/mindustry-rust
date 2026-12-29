// Source: core/src/mindustry/game/Rules.java
use super::{Gamemode, MapObjectives, SpawnGroup};
use crate::arc::graphics::Color;
use crate::graphics::g3d::PlanetParams;
use crate::type_::{ItemStack, SectorId, WeatherEntry};
use crate::world::blocks::Attributes;
use crate::{ContentId, TeamId};
use crate::{
    audio::MusicContainer,
    ctype::{ContentKey, ContentRef, ContentValue},
};
use std::collections::{HashMap, HashSet};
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
    // Session-only view of GameState.playtesting_map for block callbacks.
    // Unlike editor, this is never written to Rules JSON or sent over the wire.
    playtesting: bool = false,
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
    spawns: Vec<SpawnGroup> = Vec::new(),
    loadout: Vec<ItemStack> = vec![ItemStack::new(0, 100)],
    weather: Vec<WeatherEntry> = Vec::new(),
    block_limits: HashMap<ContentRef, i32> = HashMap::new(),
    banned_blocks: HashSet<ContentRef> = HashSet::new(),
    banned_units: HashSet<ContentId> = HashSet::new(),
    revealed_blocks: HashSet<ContentRef> = HashSet::new(),
    researched: HashSet<ContentValue> = HashSet::new(),
    objectives: MapObjectives = MapObjectives::default(),
    objective_flags: HashSet<String> = HashSet::new(),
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
    tags: HashMap<String, String> = HashMap::new(),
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
    ) -> Result<Self, String> {
        crate::io::json_io::copy(self, registry, blocks)
    }
    /// Transfers map-only content fields after patched content is loaded.
    pub fn retain_content_fields(
        &mut self,
        source: Self,
        mut is_patch: impl FnMut(&ContentValue) -> bool,
    ) {
        use crate::ctype::ContentType;
        self.spawns = source.spawns;
        self.objectives = source.objectives;
        self.weather = source.weather;
        if source
            .banned_blocks
            .iter()
            .any(|reference| is_patch(&ContentValue::Block(reference.clone())))
        {
            self.banned_blocks = source.banned_blocks;
        }
        if source.banned_units.iter().any(|&id| {
            is_patch(&ContentValue::Other(ContentKey {
                content_type: ContentType::Unit,
                id,
            }))
        }) {
            self.banned_units = source.banned_units;
        }
        if source.loadout.iter().any(|stack| {
            is_patch(&ContentValue::Other(ContentKey {
                content_type: ContentType::Item,
                id: stack.item,
            }))
        }) {
            self.loadout = source.loadout;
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
    pub fn is_unit_banned(&self, unit: ContentId) -> bool {
        self.unit_whitelist != self.banned_units.contains(&unit)
    }
    pub fn unit_activation_delay(&self, team: TeamId) -> f32 {
        self.unit_factory_activation_delay + self.teams.get(team).unit_factory_activation_delay
    }
    pub fn is_infinite_resources(&self, team: TeamId) -> bool {
        self.infinite_resources || self.teams.get(team).infinite_resources
    }
}

macro_rules! team_rule {
    ($($name:ident: $ty:ident = $default:expr => $key:literal,)*) => {
        #[derive(Clone, Debug)]
        pub struct TeamRule { $(pub $name: $ty,)* }

        impl Default for TeamRule {
            fn default() -> Self {
                Self { $($name: $default,)* }
            }
        }

        impl serde::Serialize for TeamRule {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                use serde::ser::SerializeMap;
                // Arc compares against the no-argument constructor, not the
                // team-specific rule. Float.equals distinguishes signed zero.
                let prototype = Self::default();
                let mut map = serializer.serialize_map(None)?;
                $(
                    if team_rule!(@diff self, prototype, $name, $ty) {
                        team_rule!(@write map, self, $name, $key, $ty);
                    }
                )*
                map.end()
            }
        }

        impl<'de> serde::Deserialize<'de> for TeamRule {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                use super::json_fields::JsonField;
                let fields = <serde_json::Map<String, serde_json::Value> as serde::Deserialize>
                    ::deserialize(deserializer)?;
                let mut rule = Self::default();
                for (key, value) in fields {
                    match key.as_str() {
                        $($key => rule.$name = <$ty>::read(&value, $key)
                            .map_err(serde::de::Error::custom)?,)*
                        _ => {}
                    }
                }
                Ok(rule)
            }
        }
    };
    (@diff $this:ident, $prototype:ident, $field:ident, f32) => {
        $this.$field.to_bits() != $prototype.$field.to_bits()
    };
    (@diff $this:ident, $prototype:ident, $field:ident, $ty:ident) => {
        $this.$field != $prototype.$field
    };
    (@write $map:ident, $this:ident, $field:ident, $key:literal, f32) => {
        $map.serialize_entry($key, &crate::io::json_value::float_json($this.$field))?
    };
    (@write $map:ident, $this:ident, $field:ident, $key:literal, $ty:ident) => {
        $map.serialize_entry($key, &$this.$field)?
    };
}

macro_rules! team_rule_fields {
    ($visitor:ident) => {
        $visitor! {
            ai_core_spawn: bool = true => "aiCoreSpawn",
            protect_cores: bool = true => "protectCores",
            check_placement: bool = true => "checkPlacement",
            cheat: bool = false => "cheat",
            fill_items: bool = false => "fillItems",
            infinite_resources: bool = false => "infiniteResources",
            prebuild_ai: bool = false => "prebuildAi",
            build_ai: bool = false => "buildAi",
            build_ai_tier: f32 = 1.0 => "buildAiTier",
            rts_ai: bool = false => "rtsAi",
            rts_min_squad: i32 = 4 => "rtsMinSquad",
            rts_max_squad: i32 = 50 => "rtsMaxSquad",
            rts_min_weight: f32 = 1.2 => "rtsMinWeight",
            unit_factory_activation_delay: f32 = 0.0 => "unitFactoryActivationDelay",
            unit_build_speed_multiplier: f32 = 1.0 => "unitBuildSpeedMultiplier",
            unit_damage_multiplier: f32 = 1.0 => "unitDamageMultiplier",
            unit_crash_damage_multiplier: f32 = 1.0 => "unitCrashDamageMultiplier",
            unit_mine_speed_multiplier: f32 = 1.0 => "unitMineSpeedMultiplier",
            unit_cost_multiplier: f32 = 1.0 => "unitCostMultiplier",
            unit_health_multiplier: f32 = 1.0 => "unitHealthMultiplier",
            block_health_multiplier: f32 = 1.0 => "blockHealthMultiplier",
            block_damage_multiplier: f32 = 1.0 => "blockDamageMultiplier",
            build_speed_multiplier: f32 = 1.0 => "buildSpeedMultiplier",
            extra_core_build_radius: f32 = 0.0 => "extraCoreBuildRadius",
        }
    };
}
pub(crate) use team_rule_fields;
team_rule_fields!(team_rule);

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

#[derive(Clone, Debug)]
pub struct TeamRules {
    values: Box<[OnceLock<Box<TeamRule>>; 256]>,
    pub(crate) owner: super::teams::TeamOwner<TeamRules>,
}

impl Default for TeamRules {
    fn default() -> Self {
        Self {
            values: Box::new(std::array::from_fn(|_| OnceLock::new())),
            owner: Default::default(),
        }
    }
}

impl Drop for TeamRules {
    fn drop(&mut self) {
        if let Some(handle) = self.owner.detach() {
            handle.replace(Some(std::mem::take(self)));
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
