// Source: core/src/mindustry/core/Control.java (UnlockEvent)
// Source: core/src/mindustry/ui/fragments/HudFragment.java (showUnlock/showToast)
//! Client unlock actors run synchronously in the original Control listener;
//! only scheduleToast's delayed actor creation crosses the wall timer boundary.
use crate::{
    audio::playback::SoundListener,
    content::runtime_context::unlockable_content_value_slices,
    core::{Logic, runtime_context::RuntimeServices, simulation_events::SimulationEventContext},
    ctype::ContentValue,
    entities::application_tasks::ApplicationTask,
    graphics::draw::TextureRegion,
    ui::announcements::{HudToastTask, HudUnlockTask, ToastSchedule},
};
use std::io;

fn content_icon(context: &SimulationEventContext<'_>, content: &ContentValue) -> TextureRegion {
    unlockable_content_value_slices(
        context.world, context.units.world, &context.weather.definitions,
        context.planets, context.presets, content,
    ).ui_icon.as_ref().unwrap().clone()
}

fn notify_sound(context: &mut SimulationEventContext<'_>) {
    if let Some(sound) = context.sound.as_deref_mut() {
        let view = context.actions.effect_viewport.unwrap();
        let listener = SoundListener {
            x: view.x, y: view.y, width: view.width,
            sfx_volume_percent: context.settings.get_int("sfxvol"), headless: false,
        };
        sound.global(&mut context.world.rng, listener, "uiNotify", 1.0, 1.0, 0.0);
    }
}

pub fn show_hud_unlock_event(
    context: &mut SimulationEventContext<'_>, content: ContentValue,
) -> io::Result<()> {
    if context.state.is_menu() { return Ok(()); }
    // showUnlock plays on every call, even when a full grid ignores the image.
    notify_sound(context);
    let owner = context.actions.announcements.as_ref().unwrap().clone();
    if owner.append_unlock(content_icon(context, &content)) { return Ok(()); }
    let schedule = owner.schedule_notification();
    match schedule {
        ToastSchedule::Immediate => {
            owner.show_unlock_now(content_icon(context, &content), context.actions.announcement_text.unwrap());
        }
        ToastSchedule::Delayed { delay_ticks } => {
            // lastUnlockLayout is set by the callback, not by this reservation.
            let timer = context.world.wall_timers.instance()?;
            let task = context.world.wall_timers.task(ApplicationTask::HudUnlock(HudUnlockTask {
                owner: owner.clone(), content,
            }));
            timer.schedule_task(task, delay_ticks / 60.0, 0.0, 0).map_err(io::Error::other)?;
            owner.notification_scheduled();
        }
    }
    Ok(())
}

pub fn show_hud_content_toast_event(
    context: &mut SimulationEventContext<'_>, content: ContentValue,
    size: f32, bundle_key: &str,
) -> io::Result<()> {
    if context.state.is_menu() { return Ok(()); }
    let owner = context.actions.announcements.as_ref().unwrap().clone();
    let source = context.actions.announcement_text.unwrap();
    let task = HudToastTask::with_content_icon(
        owner, content_icon(context, &content), size,
        source.bundle.get(bundle_key).unwrap().to_owned(),
    );
    schedule_hud_toast_event(context, task)
}

/// Reserve the shared HudFragment slot while the source event is being dispatched.
pub fn schedule_hud_toast_event(
    context: &mut SimulationEventContext<'_>, task: HudToastTask,
) -> io::Result<()> {
    match task.owner.schedule_notification() {
        ToastSchedule::Immediate => {
            notify_sound(context);
            task.show(context.actions.announcement_text.unwrap());
        }
        ToastSchedule::Delayed { delay_ticks } => {
            let owner = task.owner.clone();
            let timer = context.world.wall_timers.instance()?;
            let task = context.world.wall_timers.task(ApplicationTask::HudToast(task));
            timer.schedule_task(task, delay_ticks / 60.0, 0.0, 0).map_err(io::Error::other)?;
            owner.notification_scheduled();
        }
    }
    Ok(())
}

/// Unlike an ordinary Toast, the original unlock timer callback does not play
/// the sound again and does not recheck the game state before adding its actor.
pub fn run_unlock(task: HudUnlockTask, logic: &Logic, services: &RuntimeServices<'_>) {
    let icon = unlockable_content_value_slices(
        &logic.world, &logic.units, &logic.weather.definitions,
        services.planets, services.presets, &task.content,
    ).ui_icon.as_ref().unwrap().clone();
    task.owner.show_unlock_now(icon, services.announcement_text.unwrap());
}
