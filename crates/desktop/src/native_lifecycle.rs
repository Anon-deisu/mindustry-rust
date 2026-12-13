// Source: core/src/mindustry/core/Control.java (application lifecycle and update)
// Source: core/src/mindustry/ClientLauncher.java (mobile launch marker)
use mindustry::{core::Version, game::State};
use std::io;

impl crate::Application {
    /// The retained Control state belongs to Application, never its drawable.
    pub(crate) fn pause_control_lifecycle(&mut self) -> io::Result<()> {
        let lifecycle = self.control_lifecycle.clone();
        self.with_simulation(|logic, services| lifecycle.borrow_mut().pause(logic, services))
    }

    pub(crate) fn resume_control_lifecycle(&mut self) -> io::Result<()> {
        let lifecycle = self.control_lifecycle.clone();
        self.with_simulation(|logic, services| lifecycle.borrow_mut().resume(logic, services))
    }

    /// Control.update: background enforcement precedes the cutscene exception.
    /// The caller continues with pause binding and campaign-loss handling.
    pub(crate) fn update_control_background_pause(&mut self) -> io::Result<()> {
        let lifecycle = self.control_lifecycle.clone();
        let cutscene = self.native_launch.renderer.is_cutscene();
        self.with_simulation(|logic, services| {
            lifecycle.borrow().update_background_pause(logic, services)?;
            if logic.state.is_game() && logic.state.is_paused() && cutscene {
                logic.set_state(State::Playing, services)?;
            }
            Ok(())
        })
    }

    /// ClientLauncher.pause invokes this on mobile before its finished gate.
    /// Loading-time access is supplied separately by the retained loader state.
    pub(crate) fn finish_mobile_launch(&mut self) -> io::Result<()> {
        mindustry::entities::application_tasks::finish_launch(
            &mut self.ui.settings.settings,
            &self.launch_id_file,
            &Version::current(),
        )
    }
}
