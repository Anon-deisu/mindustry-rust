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
    game::Rules,
    io::{save_runtime::SaveRuntimeHooks, save_runtime_meta::MetaWriteHooks},
    modding::{
        data::Asset,
        script_host::{GameHost, HostEvent, HostHandle, HostValue},
        scripts::Scripts,
    },
    type_::SectorId,
};
use std::io;

/// Server and save listeners use the running script realm, including its
/// original Vars.state and Core.settings objects, synchronously at each event.
pub fn dispatch_script_event(
    scripts: &mut Scripts,
    host: &mut GameHost<'_>,
    class: &str,
    flag: Option<bool>,
) -> io::Result<()> {
    let key = match flag {
        Some(value) => format!("event:{class}:{value}"),
        None => format!("event:{class}"),
    };
    scripts
        .dispatch_host_event(
            host,
            HostEvent {
                class: class.into(),
                trigger: None,
                payload: HostValue::Object(HostHandle::new(
                    format!("mindustry.game.EventType.{class}"),
                    key,
                )),
            },
        )
        .map_err(io::Error::other)
}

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

/// Event data is the canonical rules in ServerSaveEventState.logic, not a clone.
pub struct ServerRulesLoadEvent {
    pub from_save: bool,
}
pub struct ServerSaveHooks<'a> {
    pub announcement_text: mindustry::ui::announcements::AnnouncementText<'a>,
    pub tree: &'a TechTree,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub settings: &'a mut Settings,
    pub scripts: &'a mut Scripts,
    pub assets: &'a [Asset],
    pub bus: &'a mindustry::arc::events::Events<ServerSaveEventContext>,
    pub auto_paused: &'a mut bool,
    pub autosave_count: &'a mut mindustry::arc::util::Interval,
    pub net: &'a mut mindustry::net::Net,
    pub net_server: &'a mut mindustry::core::net_server::NetServer,
    pub universe: &'a mut mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub player_units: &'a mut mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    pub username: &'a str,
}
impl ServerSaveHooks<'_> {
    fn script_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        class: &str,
        flag: Option<bool>,
    ) -> io::Result<()> {
        let mut cursor = 0;
        let mut host = GameHost::new(
            logic,
            registry,
            self.settings,
            self.announcement_text.bundle,
            Some(self.net),
            None,
            true,
            self.scripts.event_hub(),
            &mut cursor,
        );
        dispatch_script_event(self.scripts, &mut host, class, flag)
    }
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
        self.script_event(logic, registry, "WorldLoadEvent", None)?;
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
        self.script_event(logic, registry, "SaveWriteEvent", None)?;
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
        self.script_event(logic, registry, "SaveLoadEvent", Some(is_map))?;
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
        self.with_runtime_services(logic, registry, None, &mut |logic, services| {
            logic.flush_script_events(services)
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
            &mut mindustry::game::event_type::ResetEvent,
        )
    }
    fn reset_completed(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        mut event: mindustry::game::StateChangeEvent,
    ) -> io::Result<()> {
        self.with_runtime_services(logic, registry, None, &mut |logic, services| {
            logic.flush_script_events(services)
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
            &mut event,
        )?;
        self.settings.manual_save()
    }
    fn rules_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        from_save: bool,
    ) -> io::Result<()> {
        self.script_event(logic, registry, "RulesLoadEvent", Some(from_save))?;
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
            &mut ServerRulesLoadEvent { from_save },
        )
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
        let mut bytes = secure_uuid_bytes();
        bytes[6] = (bytes[6] & 15) | 64;
        bytes[8] = (bytes[8] & 63) | 128;
        format!(
            "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
            bytes[0],
            bytes[1],
            bytes[2],
            bytes[3],
            bytes[4],
            bytes[5],
            bytes[6],
            bytes[7],
            bytes[8],
            bytes[9],
            bytes[10],
            bytes[11],
            bytes[12],
            bytes[13],
            bytes[14],
            bytes[15]
        )
    }
    fn data_patch_load_event(&mut self, assets: &mut Vec<Asset>) -> io::Result<()> {
        for asset in self.assets {
            if let Some(index) = assets.iter().position(|value| {
                value.base().asset_type == asset.base().asset_type
                    && value.base().path.eq_ignore_ascii_case(&asset.base().path)
            }) {
                assets[index] = asset.clone();
            } else {
                assets.push(asset.clone());
            }
        }
        Ok(())
    }
}

// UUID.randomUUID uses the platform secure entropy source, not the map's RNG.
fn secure_uuid_bytes() -> [u8; 16] {
    #[cfg(not(any(windows, unix)))]
    compile_error!("The headless secure UUID entropy backend is not implemented for this target");
    let mut bytes = [0u8; 16];
    #[cfg(windows)]
    {
        #[link(name = "bcrypt")]
        unsafe extern "system" {
            fn BCryptGenRandom(
                algorithm: *mut std::ffi::c_void,
                buffer: *mut u8,
                length: u32,
                flags: u32,
            ) -> i32;
        }
        let status = unsafe { BCryptGenRandom(std::ptr::null_mut(), bytes.as_mut_ptr(), 16, 2) };
        assert!(
            status >= 0,
            "BCryptGenRandom failed with NTSTATUS {status:#x}"
        );
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        std::fs::File::open("/dev/urandom")
            .and_then(|mut input| input.read_exact(&mut bytes))
            .expect("UUID secure entropy source");
    }
    bytes
}
