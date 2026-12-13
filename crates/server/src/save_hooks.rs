// Source: server/src/mindustry/server/ServerControl.java (DataPatchLoadEvent)
// Source: core/src/mindustry/io/SaveVersion.java (writeMeta and save events)
use mindustry::{
    arc::settings::Settings,
    content::{
        ContentRegistry, Planets, SectorPresets,
        runtime_context::{RuntimeTechContext, flush_tech_nodes},
    },
    core::Logic,
    game::Rules,
    io::{save_runtime::SaveRuntimeHooks, save_runtime_meta::MetaWriteHooks},
    type_::SectorId,
};
use std::io;

pub(crate) fn autosave_ticks(settings: &Settings) -> f32 {
    // Config.num() * 60 is evaluated as a Java int before Interval receives it.
    settings.get_int("autosaveSpacing").wrapping_mul(60) as f32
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
                event.is_map(),
                mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
            )
        }),
    );
    events.on(&EventListener::<
        ServerSaveEventContext,
        mindustry::game::event_type::WorldLoadEvent,
    >::new(|_, context, _| {
        context.autosave_count.reset(
            0,
            autosave_ticks(context.settings),
            context.logic.time.time,
        );
        Ok(())
    }));
    events
}

pub struct ServerSaveHooks<'a> {
    pub logic_text: mindustry::logic::message_runtime::LogicText<'a>,
    pub tree: &'a dyn mindustry::modding::console_event_host::ScriptTechTree,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub settings: &'a mut Settings,
    pub bus: &'a mindustry::arc::events::Events<ServerSaveEventContext>,
    pub auto_paused: &'a mut bool,
    pub autosave_count: &'a mut mindustry::arc::util::Interval,
    pub net: &'a mut mindustry::net::Net,
    pub net_server: &'a mut mindustry::core::net_server::NetServer,
    pub universe: &'a mut mindustry::game::Universe,
    pub simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    pub script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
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
        flush_tech_nodes(&self.tree.borrow(), &mut context);
        Ok(())
    }
}
impl SaveRuntimeHooks for ServerSaveHooks<'_> {
    fn with_patch_content(
        &mut self,
        action: &mut dyn for<'owners> FnMut(
            &'owners mut Planets,
            &'owners mut SectorPresets,
        ) -> io::Result<()>,
    ) -> io::Result<()> {
        action(self.planets, self.presets)
    }

    fn block_post_init(&self, block: &mut mindustry::world::Block, items: &mindustry::type_::ItemStore) {
        block.post_init(items, &self.planets.all, mindustry::content::Planets::SUN);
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
            &mut mindustry::game::event_type::WorldLoadEvent::new(),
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
        let declared_sounds = logic.declared_sounds.clone();
        let mut sound = mindustry::audio::playback::SilentSoundPlayback::new(
            &declared_sounds, true,
        );
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            sound: Some(&mut sound),
            marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Headless,
            marker_graphics: None,
            logic_text: self.logic_text,
            announcements: None,
            placement: None,
            announcement_text: None,
            events: self.simulation_events.clone(),
            script_events: self.script_events.clone(),
            script_tech_tree: self.tree,
            script_mouse_world: (0.0, 0.0),
            net: self.net,
            net_server: self.net_server,
            net_client: None,
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            schematics: None,
            schematic_errors: None,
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
            cutscene: None,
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
            &mut mindustry::game::event_type::SaveWriteEvent::new(),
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
            &mut mindustry::game::event_type::SaveLoadEvent::new(is_map),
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
            &mut mindustry::game::event_type::ResetEvent::new(),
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
        registry: &ContentRegistry,
        from_save: bool,
        resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        logic.units.rules = logic.state.rules.clone();
        logic.world.processors.rules = logic.state.rules.clone();
        let mut event = mindustry::game::event_type::RulesLoadEvent::new(
            logic.state.rules.clone(), from_save,
        );
        let result = self.with_runtime_services(logic, registry, resources, &mut |logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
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
            };
            frame.fire_event(&mut logic.world, &mut logic.units, &mut logic.combat, &mut event, None, None)
        });
        logic.units.rules = logic.state.rules.clone();
        logic.world.processors.rules = logic.state.rules.clone();
        result
    }
    fn apply_planet_rules(
        &mut self,
        sector: SectorId,
        rules: &mut Rules,
        registry: &ContentRegistry,
        read: &mindustry::io::json_io::JsonReadContext<'_>,
    ) -> io::Result<()> {
        // SaveVersion metadata follows Logic.reset and precedes entity loading;
        // CampaignRules' controller-reset branch is gated by state.isGame().
        self.planets.all[sector.planet as usize].apply_rules(rules, registry, read, false, false, |_| {
            unreachable!("Save metadata is applied while the reset game is in Menu")
        });
        Ok(())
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
