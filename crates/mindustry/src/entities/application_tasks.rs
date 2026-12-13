// Source: core/src/mindustry/entities/comp/PayloadComp.java
// Source: core/src/mindustry/type/Planet.java
// Source: core/src/mindustry/core/NetClient.java (finishConnecting)
// Source: Arc/arc-core/src/arc/util/TaskQueue.java
//! Closures posted to Core.app, separate from simulation Time.run callbacks.
use super::comp::payload_comp::PayloadUnitIdTask;

#[derive(Clone)]
pub enum ApplicationTask {
    TeamCleanup(crate::game::team_cleanup_events::TeamCleanupAppTask),
    CampaignAutoUnlock,
    HudToast(crate::ui::announcements::HudToastTask),
    HudUnlock(crate::ui::announcements::HudUnlockTask),
    Runnable(std::rc::Rc<dyn Fn()>),
    PlanetMeshReady(crate::graphics::g3d::planet_renderer::PlanetMeshReady),
    FinishLaunch { remaining_posts: u8, path: std::path::PathBuf, version: crate::core::Version },
    PayloadUnitId(PayloadUnitIdTask),
    SetState(crate::game::State),
    ClientConnectConfirm,
    UnitDestroy(super::unit_ref::UnitRef),
}

/// Vars.finishLaunch: the launch marker may already have been removed by an earlier finish.
pub fn finish_launch(
    settings: &mut crate::arc::settings::Settings,
    path: &std::path::Path,
    version: &crate::core::Version,
) -> std::io::Result<()> {
    settings.put("lastBuild", crate::arc::settings::SettingValue::Int(version.build));
    settings.put("lastBuildString", crate::arc::settings::SettingValue::String(version.build_string()));
    if path.try_exists()? {
        std::fs::remove_file(path)?;
    }
    Ok(())
}
