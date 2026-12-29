// Source: server/src/mindustry/server/ServerControl.java (DataPatchLoadEvent)
// Source: core/src/mindustry/io/SaveVersion.java (writeMeta and save events)
// Source: core/src/mindustry/io/SaveIO.java (SaveWriteEvent, SaveLoadEvent, RulesLoadEvent)
// Source: core/src/mindustry/core/Logic.java (reset)
use mindustry::{
    arc::settings::Settings,
    content::{
        ContentRegistry, Planets, SectorPresets, TechTree,
        runtime_context::{RuntimeTechContext, flush_tech_nodes},
    },
    core::Logic,
    game::{Rules, event_type::{DataPatchLoadEvent, RulesLoadEvent}},
    io::{save_runtime::SaveRuntimeHooks, save_runtime_meta::MetaWriteHooks},
    modding::{data::Asset, scripts::Scripts},
    type_::SectorId,
};
use std::io;

pub struct ServerSaveEventContext;
pub struct ServerSaveEventState<'a> {
    pub logic: &'a mut Logic,
    pub registry: &'a ContentRegistry,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub settings: &'a mut Settings,
    pub auto_paused: &'a mut bool,
    pub autosave_count: &'a mut mindustry::arc::util::Interval,
}
impl mindustry::arc::events::EventContext for ServerSaveEventContext {
    type Context<'a> = ServerSaveEventState<'a>;
    type Error = io::Error;
}
pub fn event_bus() -> mindustry::arc::events::Events<ServerSaveEventContext> {
    use mindustry::{
        arc::events::{EventListener, Events},
        game::event_type::SaveLoadEvent,
    };
    let events = Events::new();
    events.on(&EventListener::<
        ServerSaveEventContext,
        mindustry::game::event_type::ResetEvent,
    >::new(|_, context, _| {
        *context.auto_paused = false;
        Ok(())
    }));
    events.on(
        &EventListener::<ServerSaveEventContext, SaveLoadEvent>::new(|_, context, event| {
            mindustry::content::runtime_context::restore_campaign(
                context.logic,
                context.registry,
                context.planets,
                context.presets,
                context.settings,
                event.is_map,
            )
        }),
    );
    events.on(&EventListener::<
        ServerSaveEventContext,
        mindustry::game::event_type::WorldLoadEvent,
    >::new(|_, context, _| {
        context.autosave_count.reset(
            0,
            context.settings.get_int("autosaveSpacing") as f32 * 60.0,
            context.logic.time.time,
        );
        Ok(())
    }));
    events
}

pub type RulesLoadListener = Box<dyn for<'a> FnMut(&mut RulesLoadEvent<'a>) -> io::Result<()>>;
pub type DataPatchLoadListener = Box<dyn for<'a> FnMut(&mut DataPatchLoadEvent<'a>) -> io::Result<()>>;
pub struct ServerSaveHooks<'a> {
    pub announcement_text: mindustry::ui::announcements::AnnouncementText<'a>,
    pub tree: &'a TechTree,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub settings: &'a mut Settings,
    pub scripts: &'a mut Scripts,
    pub bus: &'a mindustry::arc::events::Events<ServerSaveEventContext>,
    pub rules_load: &'a mut [RulesLoadListener],
    pub data_patch_load: &'a mut [DataPatchLoadListener],
    pub auto_paused: &'a mut bool,
    pub autosave_count: &'a mut mindustry::arc::util::Interval,
    pub net: &'a mut mindustry::net::Net,
    pub net_server: &'a mut mindustry::core::net_server::NetServer,
    pub universe: &'a mut mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub player_units: &'a mut mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    pub username: &'a str,
}
impl MetaWriteHooks for ServerSaveHooks<'_> {
    // SaveVersion.writeMeta: headless ? 0 : control.saves.getTotalPlaytime().
    fn save_playtime(&self) -> i64 {
        0
    }
    fn prepare_campaign(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        mindustry::content::runtime_context::prepare_campaign(
            logic,
            registry,
            self.planets,
            self.presets,
            self.settings,
        )
    }
    fn flush_tech_nodes(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
    ) -> io::Result<()> {
        let mut context = RuntimeTechContext {
            world: &mut logic.world,
            units: &mut logic.units,
            weathers: &mut logic.weather.definitions,
            planets: self.planets,
            presets: self.presets,
            settings: self.settings,
            bundle: None,
        };
        flush_tech_nodes(self.tree, &mut context);
        Ok(())
    }
}
impl SaveRuntimeHooks for ServerSaveHooks<'_> {
    fn campaign_owners(&mut self) -> (&mut Planets, &mut SectorPresets) {
        (self.planets, self.presets)
    }

    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        _client: Option<&mut mindustry::io::save_runtime::SaveClient<'_>>,
        _resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        self.bus.fire(
            &mut ServerSaveEventState {
                logic,
                registry,
                planets: self.planets,
                presets: self.presets,
                settings: self.settings,
                auto_paused: self.auto_paused,
                autosave_count: self.autosave_count,
            },
            &mut mindustry::game::event_type::WorldLoadEvent,
        )
    }
    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        _resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
        action: &mut dyn FnMut(
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            announcements: None,
            announcement_text: Some(self.announcement_text),
            events: self.simulation_events.clone(),
            script_runtime: Some(self.scripts),
            script_bundle: Some(self.announcement_text.bundle),
            net: self.net,
            net_server: self.net_server,
            net_client: None,
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            registry,
            settings: self.settings,
            service: None,
            achievement: mindustry::service::AchievementContext {
                console_shown: false,
                username: self.username,
            },
            regions: None,
            blocks: None,
            fog_renderer: None,
            minimap: None,
            player_units: self.player_units,
            local_player_id: None,
            command_selection: None,
            headless: true,
            effect_viewport: None,
        };
        action(logic, &mut services)
    }
    fn save_write_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        _resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        self.with_runtime_services(logic, registry, None, &mut |logic, services| {
            logic.dispatch_save_write(services)
        })?;
        self.bus.fire(
            &mut ServerSaveEventState {
                logic,
                registry,
                planets: self.planets,
                presets: self.presets,
                settings: self.settings,
                auto_paused: self.auto_paused,
                autosave_count: self.autosave_count,
            },
            &mut mindustry::game::event_type::SaveWriteEvent,
        )
    }
    fn save_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        is_map: bool,
        _client: Option<mindustry::io::save_runtime::SaveClientState>,
        _resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        self.with_runtime_services(logic, registry, None, &mut |logic, services| {
            logic.dispatch_save_load(services, is_map)
        })?;
        self.bus.fire(
            &mut ServerSaveEventState {
                logic,
                registry,
                planets: self.planets,
                presets: self.presets,
                settings: self.settings,
                auto_paused: self.auto_paused,
                autosave_count: self.autosave_count,
            },
            &mut mindustry::game::event_type::SaveLoadEvent { is_map },
        )?;
        Ok(())
    }
    fn reset_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        _client: Option<&mut mindustry::io::save_runtime::SaveClient<'_>>,
    ) -> io::Result<()> {
        self.bus.fire(
            &mut ServerSaveEventState {
                logic,
                registry,
                planets: self.planets,
                presets: self.presets,
                settings: self.settings,
                auto_paused: self.auto_paused,
                autosave_count: self.autosave_count,
            },
            &mut mindustry::game::event_type::ResetEvent,
        )
    }
    fn reset_completed(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        mut event: mindustry::game::StateChangeEvent,
    ) -> io::Result<()> {
        self.bus.fire(
            &mut ServerSaveEventState {
                logic,
                registry,
                planets: self.planets,
                presets: self.presets,
                settings: self.settings,
                auto_paused: self.auto_paused,
                autosave_count: self.autosave_count,
            },
            &mut event,
        )?;
        self.settings.manual_save()
    }
    fn rules_load_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        from_save: bool,
    ) -> io::Result<()> {
        let mut event = RulesLoadEvent {
            rules: &mut logic.state.rules,
            from_save,
        };
        for listener in &mut *self.rules_load {
            listener(&mut event)?;
        }
        Ok(())
    }
    fn apply_planet_rules(
        &mut self,
        sector: SectorId,
        rules: &mut Rules,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        // SaveVersion metadata follows Logic.reset and precedes entity loading;
        // CampaignRules' controller-reset branch is gated by state.isGame().
        self.planets.all[sector.planet as usize]
            .apply_rules_with_registry(rules, false, false, registry, |_| {})
            .map_err(io::Error::other)
    }
    fn random_uuid(&mut self) -> String {
        mindustry::service::random_uuid()
    }
    fn data_patch_load_event(&mut self, assets: &mut Vec<Asset>) -> io::Result<()> {
        let mut event = DataPatchLoadEvent { assets };
        for listener in &mut *self.data_patch_load {
            listener(&mut event)?;
        }
        Ok(())
    }
}
