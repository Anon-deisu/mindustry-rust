// Source: core/src/mindustry/core/GameState.java
use super::{GameStats, MapMarkers, Rules, Teams};
use crate::{
    ContentId,
    entities::unit_ref::UnitRef,
    maps::Map,
    type_::{MapLocales, SectorId},
    world::blocks::Attributes,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum State {
    Paused = 0,
    Playing = 1,
    #[default]
    Menu = 2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateChangeEvent {
    pub from: State,
    pub to: State,
}

#[derive(Clone, Debug)]
pub struct GameState {
    pub wave: i32,
    pub wavetime: f32,
    pub tick: f64,
    pub update_id: i64,
    pub game_over: bool,
    pub after_game_over: bool,
    pub won: bool,
    pub server_tps: i32,
    pub map: Map,
    pub rules: Rules,
    pub(crate) preview_rules: crate::maps::map_preview_loader::PreviewRules,
    pub stats: GameStats,
    pub markers: MapMarkers,
    pub map_locales: MapLocales,
    pub env_attrs: Attributes,
    pub teams: Teams,
    pub data: crate::modding::data_manager::DataManagerHandle,
    pub enemies: i32,
    pub playtesting_map: Option<Map>,
    state: State,
}

impl Default for GameState {
    fn default() -> Self {
        Self {
            wave: 1,
            wavetime: 0.0,
            tick: 0.0,
            update_id: 0,
            game_over: false,
            after_game_over: false,
            won: false,
            server_tps: -1,
            map: Map::empty(),
            rules: Rules::default(),
            preview_rules: Default::default(),
            stats: GameStats::default(),
            markers: MapMarkers::default(),
            map_locales: MapLocales::default(),
            env_attrs: Attributes::default(),
            teams: Teams::default(),
            data: std::rc::Rc::new(std::cell::RefCell::new(
                crate::modding::data_manager::DataManager::default(),
            )),
            enemies: 0,
            playtesting_map: None,
            state: State::Menu,
        }
    }
}

impl GameState {
    /// Final source assignment; the canonical Logic dispatcher fires StateChangeEvent first.
    pub(crate) fn set_state_value(&mut self, state: State) {
        self.state = state;
    }
    pub fn boss(&self) -> Option<&UnitRef> {
        self.teams.bosses.first()
    }
    /// Fires the event before changing state, matching the Java event ordering.
    pub fn set(&mut self, state: State, mut fire: impl FnMut(StateChangeEvent, &GameState)) {
        if self.state == state {
            return;
        }
        fire(
            StateChangeEvent {
                from: self.state,
                to: state,
            },
            self,
        );
        self.state = state;
    }
    pub fn has_spawns(&self) -> bool {
        self.rules.waves
            && ((!self.teams.cores(self.rules.wave_team).is_empty() && self.rules.attack_mode)
                || !self.rules.spawns.is_empty())
    }
    pub fn is_campaign(&self) -> bool {
        self.rules.sector.is_some()
    }
    pub fn has_sector(&self) -> bool {
        self.rules.sector.is_some()
    }
    pub fn get_sector(&self) -> Option<SectorId> {
        self.rules.sector
    }
    pub fn get_planet(&self) -> ContentId {
        self.rules
            .sector
            .map_or(self.rules.planet, |sector| sector.planet)
    }
    pub fn is_editor(&self) -> bool {
        self.rules.editor
    }
    pub fn is_paused(&self) -> bool {
        self.state == State::Paused
    }
    pub fn is_playing(&self) -> bool {
        self.state == State::Playing
    }
    pub fn is_game(&self) -> bool {
        self.state != State::Menu
    }
    pub fn is_menu(&self) -> bool {
        self.state == State::Menu
    }
    pub fn is(&self, state: State) -> bool {
        self.state == state
    }
    pub fn get_state(&self) -> State {
        self.state
    }
}
