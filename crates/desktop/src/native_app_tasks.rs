// Source: Arc/arc-core/src/arc/util/Time.java (runTask)
// Source: core/src/mindustry/core/UI.java (loadAnd)
use super::Application;
use mindustry::{
    arc::util::{Time, TimerTask},
    entities::application_tasks::ApplicationTask,
};
use std::{cell::Cell, io, rc::Rc};

type Callback = Box<dyn FnOnce(&mut Application) -> io::Result<()>>;

/// The callback borrows the whole application only after its Logic/RuntimeServices
/// borrow ends, still at that runnable's exact position in the application queue.
#[derive(Clone, Default)]
pub(super) struct NativeAppTasks(Rc<Cell<Option<Callback>>>);

impl NativeAppTasks {
    pub(super) fn repeating(
        &self,
        callback: impl FnOnce(&mut Application) -> io::Result<()> + Clone + 'static,
    ) -> ApplicationTask {
        let target = self.0.clone();
        ApplicationTask::Runnable(Rc::new(move || {
            target.set(Some(Box::new(callback.clone())))
        }))
    }
}

impl Application {
    fn native_task(
        &self,
        callback: impl FnOnce(&mut Self) -> io::Result<()> + 'static,
    ) -> ApplicationTask {
        let target = self.native_app_tasks.0.clone();
        let callback = Cell::new(Some(Box::new(callback) as Callback));
        ApplicationTask::Runnable(Rc::new(move || target.set(callback.take())))
    }

    pub(super) fn post_native(&self, callback: impl FnOnce(&mut Self) -> io::Result<()> + 'static) {
        self.logic.world.app_tasks.post(self.native_task(callback));
    }

    pub(super) fn run_native_after(
        &self,
        ticks: f32,
        callback: impl FnOnce(&mut Self) -> io::Result<()> + 'static,
    ) -> TimerTask {
        Time::run_task(
            &self.logic.world.app_tasks,
            ticks,
            self.native_task(callback),
        )
    }

    pub(super) fn dispatch_native_task(&mut self) -> io::Result<()> {
        if let Some(callback) = self.native_app_tasks.0.take() {
            callback(self)?;
        }
        Ok(())
    }

    pub(super) fn load_and(
        &mut self,
        label: &'static str,
        callback: impl FnOnce(&mut Self) -> io::Result<()> + 'static,
    ) {
        self.ui.loading.show(label);
        self.run_native_after(7.0, move |app| {
            callback(app)?;
            app.ui.loading.hide();
            Ok(())
        });
    }
}
