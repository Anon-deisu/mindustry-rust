// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/core/Logic.java
// Source: Arc/arc-core/src/arc/util/TaskQueue.java
//! Closures posted to Core.app, separate from simulation Time.run callbacks.
use super::comp::payload_comp::PayloadUnitIdTask;

#[derive(Clone)]
pub enum ApplicationTask {
    Runnable(std::rc::Rc<dyn Fn()>),
    Script(u64),
    PathDebug(crate::ai::control_pathfinder::PathDebugTask),
    VoteTimeout(std::rc::Rc<crate::net::client_commands::VoteSession>),
    FinishLaunch {
        remaining_posts: u8,
        path: std::path::PathBuf,
        version: crate::core::Version,
    },
    PayloadUnitId(PayloadUnitIdTask),
    SetState(crate::game::State),
    UnitDestroy(super::unit_ref::UnitRef),
    CoreDestroyed(crate::world::BuildingRef),
    CoreChanged(crate::world::BuildingRef),
}

/// Vars.finishLaunch: the launch marker may already have been removed by an earlier finish.
pub fn finish_launch(
    settings: &mut crate::arc::settings::Settings,
    path: &std::path::Path,
    version: &crate::core::Version,
) -> std::io::Result<()> {
    settings.put(
        "lastBuild",
        crate::arc::settings::SettingValue::Int(version.build),
    );
    settings.put(
        "lastBuildString",
        crate::arc::settings::SettingValue::String(version.build_string()),
    );
    if path.try_exists()? {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
