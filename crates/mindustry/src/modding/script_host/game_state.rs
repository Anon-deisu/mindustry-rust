// Source: core/src/mindustry/core/GameState.java
// Source: core/src/mindustry/game/EventType.java (StateChangeEvent)
use super::{EventObject, GameHost, HostError, HostHandle, HostValue, state_name};
use crate::{ctype::ContentType, game::State};

const STATES: [State; 3] = [State::Paused, State::Playing, State::Menu];

pub(super) fn state_value(state: State) -> HostValue {
    GameHost::handle("mindustry.core.GameState.State", format!("game-state:{}", state_name(state)))
}

fn from_name(name: &str) -> Result<State, HostError> {
    STATES.into_iter().find(|&state| state_name(state) == name)
        .ok_or_else(|| HostError::new(format!("Unknown GameState.State '{name}'")))
}

pub(super) fn named(name: &str) -> Result<HostValue, HostError> {
    from_name(name).map(state_value)
}

fn from_handle(handle: &HostHandle) -> Result<State, HostError> {
    let name = handle.key().strip_prefix("game-state:")
        .ok_or_else(|| HostError::new("Expected GameState.State"))?;
    from_name(name)
}

pub(super) fn state_method(
    handle: &HostHandle,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    match (name, args) {
        ("values", []) => Ok(HostValue::Array(STATES.map(state_value).into())),
        ("valueOf", [HostValue::String(name)]) => named(name),
        ("name" | "toString", []) => Ok(HostValue::String(state_name(from_handle(handle)?).into())),
        ("ordinal", []) => Ok(HostValue::Number(from_handle(handle)? as u8 as f64)),
        _ => Err(HostError::new(format!("No matching State method '{name}'"))),
    }
}

impl GameHost<'_> {
    pub(super) fn game_state_method(
        &self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Object};
        let game = &self.logic.state;
        Ok(match (name, args) {
            ("boss", []) => game.boss().map_or(Null, Self::unit_value),
            ("hasSpawns", []) => Bool(game.has_spawns()),
            ("isCampaign", []) => Bool(game.is_campaign()),
            ("hasSector", []) => Bool(game.has_sector()),
            ("getSector", []) => game.get_sector().map_or(Null, EventObject::sector),
            ("getPlanet", []) => Self::world_content(self.logic.world, ContentType::Planet, game.get_planet()),
            ("isEditor", []) => Bool(game.is_editor()),
            ("isPaused", []) => Bool(game.is_paused()),
            ("isPlaying", []) => Bool(game.is_playing()),
            ("isGame", []) => Bool(game.is_game()),
            ("isMenu", []) => Bool(game.is_menu()),
            ("is", [Object(handle)]) => Bool(game.is(from_handle(handle)?)),
            ("is", [Null]) => Bool(false),
            ("getState", []) => state_value(game.get_state()),
            _ => return Err(HostError::new(format!("No matching GameState method '{name}'"))),
        })
    }
}
