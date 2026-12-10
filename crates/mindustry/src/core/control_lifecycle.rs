// Source: core/src/mindustry/core/Control.java (pause, resume, update background pause)
use crate::{
    core::{Logic, runtime_context::RuntimeServices},
    game::State,
};
use std::io;

/// Retained Control lifecycle state; surface recreation does not recreate this state.
#[derive(Default)]
pub struct ControlLifecycle {
    background_paused: bool,
    was_paused: bool,
}

impl ControlLifecycle {
    pub fn pause(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        if services.settings.get_bool_or("backgroundpause", true)
            && !services.net.active()
            && !logic.state.rules.borrow().pause_disabled
        {
            self.background_paused = true;
            self.was_paused = logic.state.is(State::Paused);
            if logic.state.is(State::Playing) {
                logic.set_state(State::Paused, services)?;
            }
        }
        Ok(())
    }

    pub fn resume(
        &mut self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        if logic.state.is(State::Paused)
            && !self.was_paused
            && services.settings.get_bool_or("backgroundpause", true)
            && !services.net.active()
            && !logic.state.rules.borrow().pause_disabled
        {
            logic.set_state(State::Playing, services)?;
        }
        self.background_paused = false;
        Ok(())
    }

    /// Control.update's in-game branch, before the cutscene and pause-key branches.
    pub fn update_background_pause(
        &self,
        logic: &mut Logic,
        services: &mut RuntimeServices<'_>,
    ) -> io::Result<()> {
        if logic.state.is_game()
            && self.background_paused
            && services.settings.get_bool("backgroundpause")
            && !services.net.active()
            && !logic.state.rules.borrow().pause_disabled
        {
            logic.set_state(State::Paused, services)?;
        }
        Ok(())
    }
}
