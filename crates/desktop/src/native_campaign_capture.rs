// Source: core/src/mindustry/core/Control.java (SectorCaptureEvent and checkAutoUnlocks)
use mindustry::{
    ContentId,
    arc::events::EventListener,
    content::{TechTree, runtime_context::unlockable_content_value_slices},
    core::{Logic, runtime_context::{RuntimeServices, UnitFrameContext},
        simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents}},
    ctype::{ContentType, ContentValue, RuntimeUnlockContext, UnlockableContent},
    entities::{application_tasks::ApplicationTask, simulation_timers::SimulationTask},
    game::{Objective, ObjectiveContext, event_type::{ClientLoadEvent, SectorCaptureEvent, UnlockEvent}},
    type_::Sector,
};
use std::io;

/// Control is registered before Renderer/UI and script listeners.
pub(super) fn register_control_unlock_listeners(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, ClientLoadEvent>::new(
            |events, context, _| check_auto_unlocks_in_context(events, context),
        ));
    events.on(&EventListener::<SimulationEvents, UnlockEvent>::new(
            |events, context, event| {
                let content = event.content();
                let show = match &content {
                    ContentValue::Status(reference) => context.units.world.status_effects.resolve(reference).show_unlock(),
                    _ => true,
                };
                if show {
                    mindustry::ui::unlock_runtime::show_hud_unlock_event(context, content.clone())?;
                }
                check_auto_unlocks_in_context(events, context)?;
                if let ContentValue::Other(key) = event.content() {
                    if key.content_type == ContentType::Sector {
                        show_sector_available(context, key.id)?;
                    }
                }
                Ok(())
            },
        ));
}

impl crate::Application {
    /// Input callbacks retain unlocked content until their disjoint UI borrows
    /// end. Publish before the next input/update operation, through the same bus.
    pub(super) fn flush_native_unlock_events(&mut self) -> io::Result<()> {
        let pending = std::mem::take(&mut self.unlock_events);
        for content in pending {
            self.fire_campaign_event(&mut UnlockEvent::new(content))?;
        }
        Ok(())
    }

    pub(super) fn initialize_campaign_capture_listener(&self) {
        self.simulation_events.on(&EventListener::<SimulationEvents, SectorCaptureEvent>::new(
            |_, context, event| {
                context.world.app_tasks.post(ApplicationTask::CampaignAutoUnlock);
                let sector_reference = event.sector();
                let sector = sector_reference.borrow();
                if !context.net.client()
                    && sector.preset.is_some_and(|preset| context.presets[preset as usize].is_last_sector)
                    && event.initial_capture()
                {
                    context.world.timers.run(
                        60.0 * 2.0,
                        SimulationTask::CampaignComplete(event.sector().key().planet),
                    );
                }
                Ok(())
            },
        ));
    }
}

/// The SectorCapture app task and synchronous ClientLoad/Unlock listeners
/// share the original scan. No TechTree borrow survives an UnlockEvent.
pub(super) fn check_auto_unlocks(
    _tree: &std::cell::RefCell<&mut TechTree>,
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    UnitFrameContext {
        event_owners: mindustry::core::simulation_events::EventOwners::default(),
        weather: &mut logic.weather,
        detached_turrets: Vec::new(),
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    }.with_script_event_context(
        &mut logic.world, &mut logic.units, &mut logic.combat,
        check_auto_unlocks_in_context,
    )
}

fn check_auto_unlocks_in_context(
    events: &SimulationEventBus,
    context: &mut SimulationEventContext<'_>,
) -> io::Result<()> {
    if context.net.client() {
        return Ok(());
    }
    let mut index = 0;
    while index < context.scripts.tech_tree.borrow().all.len() {
        let content = {
            let tree = context.scripts.tech_tree.borrow();
            let node_id = tree.all[index];
            let content = tree.get(node_id).content.clone();
            let view = AutoUnlockView { context, tree: &tree };
            let unlocked = |content: &ContentValue| {
                view.content(content).unlocked_rules(
                    context.net.client(), &context.state.rules.borrow().researched,
                )
            };
            (!unlocked(&content)
                && {
                    let parent = tree.get(node_id).parent;
                    parent.is_none_or(|parent| {
                        let content = tree.get(parent).content.clone();
                        unlocked(&content)
                    })
                }
                && tree.get(node_id).requirements.is_empty()
                && {
                    let mut objective_index = 0;
                    loop {
                        let objective = tree.get(node_id).objectives.get(objective_index).cloned();
                        let Some(objective) = objective else { break true };
                        if !objective.complete(&view) {
                            break false;
                        }
                        objective_index += 1;
                    }
                })
                .then(|| tree.get(node_id).content.clone())
        };
        if let Some(content) = content {
            let mut unlocked = None;
            unlockable_content_value_slices(
                &context.world,
                &context.units.world,
                &context.weather.definitions,
                context.planets,
                context.presets,
                &content,
            ).unlock(&mut RuntimeUnlockContext {
                state: &context.state,
                network_client: context.net.client(),
                settings: context.settings,
                unlocked_event: |content| unlocked = Some(content),
            });
            if let Some(content) = unlocked {
                events.fire(context, &mut UnlockEvent::new(content))?;
            }
        }
        index += 1;
    }
    Ok(())
}

/// Original Control's SectorPreset-unlock availability notifications follow
/// the recursive auto-unlock scan and inspect the current objectives.
fn show_sector_available(context: &mut SimulationEventContext<'_>, preset: ContentId) -> io::Result<()> {
    let mut index = 0;
    while index < context.scripts.tech_tree.borrow().all.len() {
        let content = {
            let tree = context.scripts.tech_tree.borrow();
            let node = tree.get(tree.all[index]);
            let view = AutoUnlockView { context, tree: &tree };
            (!view.content(&node.content).unlocked_rules(
                context.net.client(), &context.state.rules.borrow().researched,
            ) && node.objectives.iter().any(|objective| matches!(objective, Objective::SectorComplete { preset: target } if *target == preset))
                && node.objectives.iter().all(|objective| objective.complete(&view)))
                .then(|| node.content.clone())
        };
        if let Some(content) = content {
            mindustry::ui::unlock_runtime::show_hud_content_toast_event(
                context, content, 40.0, "available",
            )?;
        }
        index += 1;
    }
    Ok(())
}

struct AutoUnlockView<'a, 'context> {
    context: &'a SimulationEventContext<'context>,
    tree: &'a TechTree,
}

impl AutoUnlockView<'_, '_> {
    fn content(&self, content: &ContentValue) -> &UnlockableContent {
        unlockable_content_value_slices(
            &self.context.world, &self.context.units.world, &self.context.weather.definitions,
            self.context.planets, self.context.presets, content,
        )
    }

    fn sector(&self, preset: ContentId) -> std::cell::Ref<'_, Sector> {
        let sector = self.context.presets[preset as usize].sector.unwrap();
        self.context.planets[sector.planet as usize].sectors[sector.id as usize].borrow()
    }
}

impl ObjectiveContext for AutoUnlockView<'_, '_> {
    fn unlocked_host(&self, content: &ContentValue) -> bool {
        self.content(content).unlocked_now_host_rules(
            true, self.context.net.client(), &self.context.state.rules.borrow().researched,
        )
    }
    fn research_parent(&self, content: &ContentValue) -> Option<ContentValue> {
        self.content(content).tech_node.as_ref()
            .and_then(|node| node.borrow().parent)
            .map(|parent| self.tree.get(parent).content.clone())
    }
    fn content_display(&self, content: &ContentValue) -> String {
        let content = self.content(content);
        format!("{} {}", self.context.actions.announcement_text.as_ref().unwrap().icons.unicode_str(&content.name), content.localized_name)
    }
    fn content_name(&self, content: &ContentValue) -> &str {
        &self.content(content).name
    }
    fn sector_has_save(&self, preset: ContentId) -> bool {
        self.sector(preset).has_save()
    }
    fn sector_captured(&self, preset: ContentId) -> bool {
        self.sector(preset).is_captured(&self.context.state, self.context.net.client())
    }
    fn sector_has_base(&self, preset: ContentId) -> bool {
        self.sector(preset).has_base(&self.context.state)
    }
    fn planet_has_base(&self, planet: ContentId) -> bool {
        self.context.planets[planet as usize].sectors.iter().map(mindustry::type_::SectorRef::borrow)
            .any(|sector| sector.has_base(&self.context.state))
    }
    fn sector_localized_name(&self, preset: ContentId) -> &str {
        &self.context.presets[preset as usize].localized_name
    }
    fn planet_localized_name(&self, planet: ContentId) -> &str {
        &self.context.planets[planet as usize].localized_name
    }
    fn sector_name(&self, preset: ContentId) -> &str {
        &self.context.presets[preset as usize].name
    }
    fn planet_name(&self, planet: ContentId) -> &str {
        &self.context.planets[planet as usize].name
    }
    fn format(&self, key: &str, argument: &str) -> String {
        self.context.actions.announcement_text.as_ref().unwrap().bundle.format(key, &[argument])
    }
}