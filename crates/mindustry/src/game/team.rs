// Source: core/src/mindustry/game/Team.java
use super::{Rules, TeamRule};
use crate::{
    TeamId,
    arc::{graphics::Color, math::Rand},
};
use std::{
    cmp::Ordering,
    fmt,
    hash::{Hash, Hasher},
    sync::{OnceLock, RwLock, RwLockReadGuard},
};

pub const DERELICT: TeamId = 0;
pub const SHARDED: TeamId = 1;
pub const CRUX: TeamId = 2;
pub const MALIS: TeamId = 3;
pub const GREEN: TeamId = 4;
pub const BLUE: TeamId = 5;
pub const NEOPLASTIC: TeamId = 6;

#[derive(Debug)]
pub struct Team {
    pub id: TeamId,
    pub color: Color,
    pub palette: [Color; 3],
    pub palettei: [i32; 3],
    pub ignore_unit_cap: bool,
    emoji: RwLock<String>,
    pub has_palette: bool,
    pub name: String,
}

impl Team {
    pub fn new(id: TeamId, name: impl Into<String>, color: Color) -> Self {
        let mut team = Self {
            id,
            color,
            palette: [color; 3],
            palettei: [0; 3],
            ignore_unit_cap: false,
            emoji: RwLock::new(String::new()),
            has_palette: false,
            name: name.into(),
        };
        team.set_color_palette(color);
        team
    }
    pub fn with_palette(
        id: TeamId,
        name: impl Into<String>,
        color: Color,
        palette: [Color; 3],
    ) -> Self {
        let mut team = Self::new(id, name, color);
        team.set_palette(palette);
        team.color = color;
        team
    }
    pub fn set_color_palette(&mut self, color: Color) {
        let mut middle = color;
        middle.mul(0.75);
        let mut dark = color;
        dark.mul(0.5);
        self.set_palette([color, middle, dark]);
        self.has_palette = false;
    }
    pub fn set_palette(&mut self, palette: [Color; 3]) {
        self.color = palette[0];
        self.palette = palette;
        self.palettei = palette.map(|color| color.rgba() as i32);
        self.has_palette = true;
    }
    pub fn all() -> &'static [Team; 256] {
        static ALL: OnceLock<[Team; 256]> = OnceLock::new();
        ALL.get_or_init(|| {
            let rgb = |value: u32| Color::rgba8888((value << 8) | 255);
            let mut random = Rand::new(8);
            for _ in 0..3 {
                random.next_float();
            }
            std::array::from_fn(|id| match id {
                0 => Self::new(0, "derelict", rgb(0x4d4e58)),
                1 => Self::with_palette(
                    1,
                    "sharded",
                    rgb(0xffd37f),
                    [rgb(0xffd37f), rgb(0xeab678), rgb(0xd4816b)],
                ),
                2 => Self::with_palette(
                    2,
                    "crux",
                    rgb(0xf25555),
                    [rgb(0xfc8e6c), rgb(0xf25555), rgb(0xa04553)],
                ),
                3 => Self::with_palette(
                    3,
                    "malis",
                    rgb(0xa27ce5),
                    [rgb(0xc7a4f5), rgb(0x896fd6), rgb(0x504cba)],
                ),
                4 => Self::new(4, "green", rgb(0x54d67d)),
                5 => Self::new(5, "blue", rgb(0x6c87fd)),
                6 => {
                    let mut team = Self::new(6, "neoplastic", rgb(0xe05438));
                    team.ignore_unit_cap = true;
                    team
                }
                _ => {
                    let color = Color::hsv_to_rgb(
                        360.0 * random.next_float(),
                        100.0 * random.random(0.4, 1.0),
                        100.0 * random.random(0.6, 1.0),
                        1.0,
                    );
                    Self::new(id as TeamId, format!("team#{id}"), color)
                }
            })
        })
    }
    pub fn get(id: i32) -> &'static Self {
        &Self::all()[usize::from(id as u8)]
    }
    pub fn base_teams() -> &'static [Team] {
        &Self::all()[..6]
    }
    pub fn emoji(&self) -> RwLockReadGuard<'_, String> {
        self.emoji.read().unwrap()
    }
    pub fn set_emoji(&self, emoji: String) {
        *self.emoji.write().unwrap() = emoji;
    }
    pub fn rules<'a>(&self, rules: &'a Rules) -> &'a TeamRule {
        rules.teams.get(self.id)
    }
    pub fn data<'a>(&self, teams: &'a mut super::Teams) -> &'a mut super::TeamData {
        teams.get_mut(self.id)
    }
    pub fn cores<'a>(&self, teams: &'a super::Teams) -> &'a [crate::world::BuildingRef] {
        teams.cores(self.id)
    }
    pub fn core<'a>(
        &self,
        teams: &super::Teams,
        world: &'a crate::core::World,
        units: &'a crate::entities::UnitWorld,
    ) -> Option<&'a crate::world::Building> {
        teams
            .get(self.id)
            .and_then(|data| data.core())
            .map(|reference| world.resolve_building_ref(units, reference, None))
    }
    pub fn items<'a>(
        &self,
        teams: &super::Teams,
        world: &'a crate::core::World,
        empty: &'a crate::world::modules::ItemModule,
        units: &'a crate::entities::UnitWorld,
    ) -> &'a crate::world::modules::ItemModule {
        match self.core(teams, world, units) {
            Some(core) => core.items.as_ref().unwrap(),
            None => empty,
        }
    }
    pub fn active(&self, teams: &super::Teams, rules: &Rules) -> bool {
        teams.is_active(self.id, rules)
    }
    pub fn is_alive(&self, teams: &super::Teams) -> bool {
        teams.get(self.id).is_some_and(super::TeamData::is_alive)
    }
    pub fn is_ai(&self, rules: &Rules, campaign: bool) -> bool {
        (rules.waves || rules.attack_mode || campaign)
            && self.id != rules.default_team
            && !rules.pvp
    }
    pub fn is_only_ai(&self, rules: &Rules, campaign: bool, player_count: usize) -> bool {
        self.is_ai(rules, campaign) && player_count == 0
    }
    pub fn needs_flow_field(&self, rules: &Rules, campaign: bool) -> bool {
        self.is_ai(rules, campaign) && !self.rules(rules).rts_ai
    }
    pub fn activate_unit_factories(&self, rules: &Rules, tick: f64) -> bool {
        tick >= f64::from(rules.unit_activation_delay(self.id))
    }
    pub fn localized_key(&self) -> String {
        format!("team.{}.name", self.name)
    }
    pub fn localized<'a>(&'a self, bundle: &'a crate::ui::bundle::Bundle) -> &'a str {
        bundle.get(&self.localized_key()).unwrap_or(&self.name)
    }
    pub fn colored_name(&self, localized_name: &str) -> String {
        format!(
            "{}[#{:08x}]{}[]",
            self.emoji().as_str(),
            self.color.rgba(),
            localized_name
        )
    }
}

impl Clone for Team {
    fn clone(&self) -> Self {
        Self {
            id: self.id,
            color: self.color,
            palette: self.palette,
            palettei: self.palettei,
            ignore_unit_cap: self.ignore_unit_cap,
            emoji: RwLock::new(self.emoji().clone()),
            has_palette: self.has_palette,
            name: self.name.clone(),
        }
    }
}

impl PartialEq for Team {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl Eq for Team {}
impl PartialOrd for Team {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Team {
    fn cmp(&self, other: &Self) -> Ordering {
        self.id.cmp(&other.id)
    }
}
impl Hash for Team {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
impl fmt::Display for Team {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.name)
    }
}
impl crate::logic::Senseable for Team {
    fn sense(&self, sensor: crate::logic::LAccess, _globals: &crate::logic::GlobalVars) -> f64 {
        match sensor {
            crate::logic::LAccess::Id => f64::from(self.id),
            crate::logic::LAccess::Color => self.color.to_double_bits(),
            _ => f64::NAN,
        }
    }
    fn sense_object(&self, sensor: crate::logic::LAccess) -> crate::logic::senseable::SensedObject {
        if sensor == crate::logic::LAccess::Name {
            crate::logic::senseable::SensedObject::Object(Some(crate::logic::LogicObject::string(
                &self.name,
            )))
        } else {
            crate::logic::senseable::SensedObject::NoSensed
        }
    }
}
