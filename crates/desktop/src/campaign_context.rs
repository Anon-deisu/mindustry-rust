// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/core/Logic.java
// Source: core/src/mindustry/io/SaveVersion.java
// Source: core/src/mindustry/maps/planet/SerpuloPlanetGenerator.java
use mindustry::{
    EntityId,
    arc::{math::Mathf, settings::Settings},
    content::{
        Blocks, ContentRegistry, Planets, SectorPresets, TechTree,
        runtime_context::{self, RuntimeTechContext},
    },
    core::{
        Logic,
        net_client::NetClient,
        net_server::NetServer,
        runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        sector_loader::{CampaignResources, CampaignRuntimeHooks},
        simulation_events::{ActiveGameService, SimulationEventBus},
    },
    game::{
        Rules, Saves, StateChangeEvent, Universe,
    },
    graphics::{
        BlockRenderer, fog_renderer::FogRenderer, g3d::PlanetRenderer,
    },
    input::input_handler::InputHandler,
    io::{
        save_runtime::{MapRuntimeResources, SaveClient, SaveClientState, SaveRuntimeHooks},
        save_runtime_meta::MetaWriteHooks,
    },
    maps::generators::PlanetGeneratorRuntime,
    net::Net,
    service::AchievementContext,
    type_::{Planet, SectorId, SectorPreset},
    ui::{
        WorldUiReset,
        fragments::{
            block_inventory_fragment::BlockInventoryFragment, placement_fragment::PlacementFragment,
        },
    },
};
use std::io;

// Expanding the field borrows here lets event handlers retain disjoint Control fields.
macro_rules! borrow_services {
    ($hooks:ident, $registry:expr, $resources:expr, $sound:expr) => {{
        let MapRuntimeResources { logic_text, marker_textures, marker_graphics, graphics } = ($resources).reborrow();
        let (regions, minimap, announcement_text) = match graphics {
            Some((regions, minimap, text)) => (Some(regions), Some(minimap as &mut dyn mindustry::graphics::minimap_renderer::MinimapMutation), Some(text)),
            None => (None, None, None),
        };
        RuntimeServices {
            script_events: $hooks.script_events.clone(),
            script_tech_tree: $hooks.tech_tree,
            script_mouse_world: $hooks.script_mouse_world,
            sound: Some($sound),
            logic_text,
            marker_textures,
            marker_graphics,
            announcements: Some($hooks.world_ui.announcements.clone()),
            placement: Some($hooks.world_ui.placement.clone()),
            announcement_text,
            events: $hooks.runtime_events.clone(),
            net: &mut *$hooks.net,
            net_server: &mut *$hooks.net_server,
            net_client: Some(&mut *$hooks.net_client),
            planets: &mut $hooks.planets.all,
            presets: &$hooks.presets.all,
            universe: &mut *$hooks.universe,
            schematics: Some(&mut *$hooks.schematics),
            schematic_errors: Some(&mut *$hooks.schematic_errors),
            registry: $registry,
            settings: &mut *$hooks.settings,
            service: $hooks.service.as_deref_mut(),
            achievement: AchievementContext {
                console_shown: $hooks.achievement.console_shown,
                username: $hooks.achievement.username,
            },
            regions,
            blocks: Some(&mut *$hooks.blocks),
            fog_renderer: Some(&mut *$hooks.fog_renderer),
            minimap,
            player_units: &mut *$hooks.player_units,
            local_player_id: Some($hooks.local_player_id),
            command_selection: Some($hooks.command_selection.clone()),
            cutscene: Some($hooks.cutscene.clone()),
            headless: false,
            effect_viewport: $hooks.effect_viewport,
        }
    }};
}

pub use mindustry::core::control_landing::LandingBuildings;


/// Synchronous listeners receive the same live arguments that the source Arc Events.fire exposes.
#[derive(Default)]
pub struct CampaignEvents {
    pub reset: Vec<Box<dyn FnMut(&mut Logic) -> io::Result<()>>>,
    pub state_changed: Vec<Box<dyn FnMut(&mut Logic, StateChangeEvent) -> io::Result<()>>>,
    pub world_load: Vec<Box<dyn FnMut(&mut Logic) -> io::Result<()>>>,
    pub save_load: Vec<Box<dyn FnMut(&mut Logic, bool) -> io::Result<()>>>,
}

/// Control.java installs this listener before loaded mod listeners. Every save
/// dispatches the same original SaveWriteEvent through the application bus.
pub(super) fn register_save_write(events: &SimulationEventBus, landing: LandingBuildings) {
    events.on(&mindustry::arc::events::EventListener::<
        mindustry::core::simulation_events::SimulationEvents,
        mindustry::game::event_type::SaveWriteEvent,
    >::new(move |events, context, _| {
        if !context.net.client() && context.state.is_campaign() {
            let planet = &context.planets[context.state.rules.borrow().sector.unwrap().planet as usize];
            planet.save_stats(
                context.planets, context.settings, context.scripts.registry, &context.world.blocks,
            )?;
        }
        context.with_world_action_frame(events, |world, units, combat, frame| {
            landing.force_place_all_parts(world, units.world, combat, frame)
        })
    }));
}

/// Full saves, sector captures and the game-over listener use the same bus.
pub(super) fn save_write_in_frame(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
) -> io::Result<()> {
    let mut frame = UnitFrameContext {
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
    frame.fire_combat_event(
        &mut logic.world, &mut logic.units, &mut logic.combat,
        &mut mindustry::game::event_type::SaveWriteEvent::new(),
        None, None, None,
    )
}

/// SectorInfo preparation and the generator callback stay before metadata serialization.
pub(super) fn prepare_campaign_save(
    logic: &mut Logic,
    registry: &ContentRegistry,
    planets: &mut [Planet],
    presets: &[SectorPreset],
    settings: &mut Settings,
    planet_renderer: &mut PlanetRenderer,
) -> io::Result<()> {
    runtime_context::prepare_campaign_slices(logic, registry, planets, presets, settings)?;
    let key = logic.state.rules.borrow().sector.unwrap();
    let planet = &planets[key.planet as usize];
    if let Some(kind) = &planet.generator {
        let mut result = Ok(());
        PlanetGeneratorRuntime::before_save_write_kind(
            kind,
            &planet.sectors[key.id as usize].borrow(),
            |_| {
                result = planet_renderer.reload_mesh_async(
                    planet,
                    &logic.state,
                    presets,
                    &logic.world,
                    logic.network_client,
                    &logic.world.app_tasks,
                );
            },
        );
        result?;
    }
    Ok(())
}

/// Control's WorldLoadEvent listeners shared by local saves and NetworkIO.
pub fn world_loaded(
    logic: &mut Logic,
    net: &Net,
    events: &mut CampaignEvents,
    client: Option<&mut SaveClient<'_>>,
) -> io::Result<()> {
    if let Some(client) = client {
        let player = logic.players.player_mut(client.player_id);
        if Mathf::zero(player.x) && Mathf::zero(player.y) {
            if let Some(core) = player.best_core(&logic.state, &logic.world, &logic.units) {
                let core = logic.world.resolve_building_ref(&logic.units, &core, None);
                player.x = core.x;
                player.y = core.y;
                client.camera_position.set(core.x, core.y);
            }
        } else {
            client.camera_position.set(player.x, player.y);
        }
        logic.players.add(client.player_id);
        if net.active() && net.server() {
            logic.players.player_mut(client.player_id).admin = true;
        }
    }
    for listener in &mut events.world_load {
        listener(logic)?;
    }
    Ok(())
}

/// SaveRuntime owns Logic and ContentRegistry; the remaining authoritative owners are borrowed here.
pub struct DesktopCampaignHooks<'audio, 'a> {
    pub audio: crate::native_audio_host::NativeAudioAccess<'audio>,
    pub sound: &'a mut mindustry::audio::SoundControl,
    pub declared_sounds: mindustry::modding::declared_sounds::DeclaredSounds,
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub tech_tree: &'a dyn mindustry::modding::console_event_host::ScriptTechTree,
    pub script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    pub script_mouse_world: (f32, f32),
    pub settings: &'a mut Settings,
    pub universe: &'a mut Universe,
    pub schematics: &'a mut mindustry::game::SchematicsLibrary,
    pub schematic_errors: &'a mut mindustry::ui::notifications::ErrorMessage,
    pub saves: &'a mut Saves,
    pub planet_renderer: &'a mut PlanetRenderer,
    pub landing_buildings: &'a mut LandingBuildings,
    pub events: &'a mut CampaignEvents,
    pub net: &'a mut Net,
    pub net_server: &'a mut NetServer,
    pub net_client: &'a mut NetClient,
    pub player_units: &'a mut RuntimePlayerUnitResolver,
    pub runtime_events: &'a SimulationEventBus,
    pub service: Option<&'a mut ActiveGameService>,
    pub achievement: AchievementContext<'a>,
    pub blocks: &'a mut BlockRenderer,
    pub fog_renderer: &'a mut FogRenderer,
    pub local_player_id: EntityId,
    pub command_selection: mindustry::input::CommandSelection,
    pub cutscene: mindustry::input::LogicCutscene,
    pub world_ui: WorldUiReset<'a>,
    pub placement: &'a mut PlacementFragment,
    pub inventory: &'a mut BlockInventoryFragment,
    pub effect_viewport: Option<mindustry::graphics::Viewport>,
}

impl CampaignRuntimeHooks for DesktopCampaignHooks<'_, '_> {
    fn campaign_resources(&mut self) -> CampaignResources<'_> {
        CampaignResources {
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            settings: self.settings,
        }
    }
}

impl MetaWriteHooks for DesktopCampaignHooks<'_, '_> {
    fn save_playtime(&self) -> i64 {
        self.saves.get_total_playtime()
    }

    fn prepare_campaign(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
    ) -> io::Result<()> {
        prepare_campaign_save(
            logic,
            registry,
            &mut self.planets.all,
            &self.presets.all,
            self.settings,
            self.planet_renderer,
        )
    }
    fn flush_tech_nodes(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
    ) -> io::Result<()> {
        runtime_context::flush_tech_nodes(
            &*self.tech_tree.borrow(),
            &mut RuntimeTechContext {
                world: &mut logic.world,
                units: &mut logic.units,
                planets: self.planets,
                weathers: &mut logic.weather.definitions,
                presets: self.presets,
                settings: self.settings,
                bundle: None,
            },
        );
        Ok(())
    }
}

impl SaveRuntimeHooks for DesktopCampaignHooks<'_, '_> {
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
        _registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
        _resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        world_loaded(logic, self.net, self.events, client)
    }

    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        mut resources: MapRuntimeResources<'_>,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &self.declared_sounds,
        );
        let mut services = borrow_services!(self, registry, resources, &mut sound);
        action(logic, &mut services)
    }

    fn reset_completed(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        event: StateChangeEvent,
    ) -> io::Result<()> {
        self.saves.state_changed(event.to());
        // A map rotation can enter Playing again before the next Scene.act.
        let hud = &*self.world_ui.hud;
        self.world_ui.announcements.update(
            0.0, logic.state.is_menu(), hud.shown, hud.shown(),
        );
        for listener in &mut self.events.state_changed {
            listener(logic, event.clone())?;
        }
        self.settings.manual_save()
    }

    fn reset_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        client: Option<&mut SaveClient<'_>>,
    ) -> io::Result<()> {
        if let Some(client) = client {
            let player = logic.players.player_mut(client.player_id);
            client.input.reset(player);
            player
                .reset(&mut logic.world, &mut logic.units, &logic.state.rules.borrow())
                .map_err(io::Error::other)?;
        }
        self.landing_buildings.reset();
        self.world_ui.reset();
        self.placement.reset();
        self.inventory.force_hide();
        self.saves.reset_save();
        for listener in &mut self.events.reset {
            listener(logic)?;
        }
        Ok(())
    }

    fn save_write_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        mut resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &self.declared_sounds,
        );
        let mut services = borrow_services!(self, registry, resources, &mut sound);
        save_write_in_frame(logic, &mut services)
    }
    fn save_load_event(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        is_map: bool,
        client: Option<SaveClientState>,
        mut resources: MapRuntimeResources<'_>,
    ) -> io::Result<()> {
        runtime_context::restore_campaign(
            logic,
            registry,
            self.planets,
            self.presets,
            self.settings,
            is_map,
            resources.marker_textures,
        )?;
        if let Some(client) = client {
            let player = logic.players.player(client.player_id).reference.clone();
            let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
                self.audio.clone(), &mut *self.sound, &self.declared_sounds,
            );
            let mut services = borrow_services!(self, registry, resources, &mut sound);
            let mut frame = UnitFrameContext {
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
                services: &mut services,
            };
            InputHandler::check_unit(
                client.controlled_type.clone(),
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                &mut frame,
                &player,
            )?;
        }
        for listener in &mut self.events.save_load {
            listener(logic, is_map)?;
        }
        Ok(())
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
        // PendingRules.apply runs after Logic.reset and before entities are read: state is menu.
        self.planets.all[sector.planet as usize].apply_rules(rules, registry, read, false, false, |_| {});
        Ok(())
    }
    fn random_uuid(&mut self) -> String {
        mindustry::service::random_uuid()
    }

}
