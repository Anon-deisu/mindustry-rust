// Source: core/src/mindustry/core/Control.java (SectorCaptureEvent and checkAutoUnlocks)
use mindustry::{
    ContentId,
    arc::events::EventListener,
    content::{TechTree, runtime_context::unlockable_content_value_slices},
    core::{Logic, runtime_context::{RuntimeServices, UnitFrameContext},
        simulation_events::SimulationEvents},
    ctype::{ContentValue, RuntimeUnlockContext, UnlockableContent},
    entities::{application_tasks::ApplicationTask, simulation_timers::SimulationTask},
    game::{ObjectiveContext, event_type::{SectorCaptureEvent, UnlockEvent}},
    type_::Sector,
};
use std::io;

impl crate::Application {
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

/// Runs in the original application-task slot. Each unlock publishes before
/// visiting the next node, with all owners available to synchronous listeners.
pub(super) fn check_auto_unlocks(
    tree: &std::cell::RefCell<&mut TechTree>,
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    if services.net.client() {
        return Ok(());
    }
    let mut index = 0;
    while index < tree.borrow().all.len() {
        let content = {
            let tree = tree.borrow();
            let node_id = tree.all[index];
            let content = tree.get(node_id).content.clone();
            let view = AutoUnlockView { logic, services, tree: &tree };
            let unlocked = |content: &ContentValue| {
                view.content(content).unlocked_rules(
                    services.net.client(), &logic.state.rules.borrow().researched,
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
                &logic.world,
                &logic.units,
                &logic.weather.definitions,
                services.planets,
                services.presets,
                &content,
            ).unlock(&mut RuntimeUnlockContext {
                state: &logic.state,
                network_client: services.net.client(),
                settings: services.settings,
                unlocked_event: |content| unlocked = Some(content),
            });
            if let Some(content) = unlocked {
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
                }.fire_combat_event(
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut UnlockEvent::new(content),
                    None,
                    None,
                    None,
                )?;
            }
        }
        index += 1;
    }
    Ok(())
}

struct AutoUnlockView<'a, 'services> {
    logic: &'a Logic,
    services: &'a RuntimeServices<'services>,
    tree: &'a TechTree,
}

impl AutoUnlockView<'_, '_> {
    fn content(&self, content: &ContentValue) -> &UnlockableContent {
        unlockable_content_value_slices(
            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
            self.services.planets, self.services.presets, content,
        )
    }

    fn sector(&self, preset: ContentId) -> std::cell::Ref<'_, Sector> {
        let sector = self.services.presets[preset as usize].sector.unwrap();
        self.services.planets[sector.planet as usize].sectors[sector.id as usize].borrow()
    }
}

impl ObjectiveContext for AutoUnlockView<'_, '_> {
    fn unlocked_host(&self, content: &ContentValue) -> bool {
        self.content(content).unlocked_now_host_rules(
            true, self.services.net.client(), &self.logic.state.rules.borrow().researched,
        )
    }
    fn research_parent(&self, content: &ContentValue) -> Option<ContentValue> {
        self.content(content).tech_node.as_ref()
            .and_then(|node| node.borrow().parent)
            .map(|parent| self.tree.get(parent).content.clone())
    }
    fn content_display(&self, content: &ContentValue) -> String {
        let content = self.content(content);
        format!("{} {}", self.services.announcement_text.as_ref().unwrap().icons.unicode_str(&content.name), content.localized_name)
    }
    fn content_name(&self, content: &ContentValue) -> &str {
        &self.content(content).name
    }
    fn sector_has_save(&self, preset: ContentId) -> bool {
        self.sector(preset).has_save()
    }
    fn sector_captured(&self, preset: ContentId) -> bool {
        self.sector(preset).is_captured(&self.logic.state, self.services.net.client())
    }
    fn sector_has_base(&self, preset: ContentId) -> bool {
        self.sector(preset).has_base(&self.logic.state)
    }
    fn planet_has_base(&self, planet: ContentId) -> bool {
        self.services.planets[planet as usize].sectors.iter().map(mindustry::type_::SectorRef::borrow)
            .any(|sector| sector.has_base(&self.logic.state))
    }
    fn sector_localized_name(&self, preset: ContentId) -> &str {
        &self.services.presets[preset as usize].localized_name
    }
    fn planet_localized_name(&self, planet: ContentId) -> &str {
        &self.services.planets[planet as usize].localized_name
    }
    fn sector_name(&self, preset: ContentId) -> &str {
        &self.services.presets[preset as usize].name
    }
    fn planet_name(&self, planet: ContentId) -> &str {
        &self.services.planets[planet as usize].name
    }
    fn format(&self, key: &str, argument: &str) -> String {
        self.services.announcement_text.as_ref().unwrap().bundle.format(key, &[argument])
    }
}