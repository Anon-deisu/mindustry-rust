// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/net/NetworkIO.java
// Source: core/src/mindustry/core/Platform.java
// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
// Source: core/src/mindustry/input/InputHandler.java (getSyncedPlans)
//! Main-thread binding of the application's one Net, Logic, and player store.
//! Socket framing, admission, RPC schemas and world serialization live in core.

use crate::{
    NativeWindow,
    asset_runtime::{NativeAssetRuntime, NativeAssetState},
    audio_backend::NativeAudio,
    camera::Camera,
    campaign_context::{CampaignEvents, DesktopCampaignHooks, LandingBuildings},
};
use mindustry::{
    EntityId, TeamId,
    arc::graphics::Color,
    content::{ContentRegistry, Planets, SectorPresets, TechTree},
    core::{
        Logic, Version,
        net_client::{NetClient, get_uuid},
        net_server::{AdminRequestResult, NetServer},
        runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        simulation_events::{ActiveGameService, SimulationEventBus},
    },
    game::{
        Saves, Universe,
        event_type::{
            MenuBuilderOptionChooseEvent, MenuOptionChooseEvent,
            PlayerChatEvent, TextInputEvent,
        },
    },
    io::{
        data::Reads,
        network_io::{self, NetworkReadContext, NetworkReadHooks, NetworkWriteContext},
        player_serialization::PlayerUnitResolver,
        save_runtime::{CustomChunks, SaveClient},
        type_io::{self, Object},
    },
    modding::{data_asset_cache::DataAssetCache, data_manager::DataAssetRuntime},
    net::{
        Host, Net, NetEvent,
        administration::TraceInfo,
        arc_net_provider::{ConnectionId, DisconnectReason},
        net::{
            PACKET_ID_ASSET_REQUIREMENT_STREAM, PACKET_ID_ASSET_STREAM, PACKET_ID_TEXTURE_STREAM,
            PACKET_ID_WORLD_STREAM,
        },
        packets::{AdminAction, KickReason},
        rpc::RpcPacket,
        rpc_schema::RpcId,
        streamable::Streamable,
    },
    ui::{
        Ui, UiAction,
        dialogs::{
            join_dialog::{JoinCommand, SavedServer},
            restart_dialog::RestartView,
        },
        fragments::loading_fragment::LoadingFragment,
        menu_builder::{MenuBuilder, MenuResult, NodeBuilder},
        menus::MenuCommand,
    },
};
use std::{
    cell::Cell,
    io,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

/// Commands produced while an RPC owns the split desktop context. They run
/// on the same thread when that borrow ends, before the next network event.
enum ClientUiAction {
    Join(JoinCommand),
    Menu(MenuCommand),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LoadingAction {
    Cancel,
    WorldLoaded,
    HideAt(Instant),
}

#[derive(Clone, Default)]
struct NetworkLoading(Rc<Cell<Option<LoadingAction>>>);

impl NetworkLoading {
    fn show(&self, loading: &LoadingFragment, label: &str) {
        // A redirect, restart or new world owns the fragment from this point on.
        self.0.set(None);
        loading.show(label);
        let action = self.0.clone();
        loading.set_button(move || action.set(Some(LoadingAction::Cancel)));
    }

    fn hide_after_disconnect(&self, loading: &LoadingFragment) {
        if loading.captures_input() {
            self.0.set(Some(LoadingAction::HideAt(Instant::now() + run_task_delay(3.0))));
        }
    }

    fn poll_cancel(&self, loading: &LoadingFragment) -> bool {
        match self.0.get() {
            Some(LoadingAction::Cancel) => {
                self.0.set(None);
                true
            }
            Some(LoadingAction::HideAt(due)) if due <= Instant::now() => {
                self.0.set(None);
                loading.hide();
                false
            }
            _ => false,
        }
    }

    // App tasks run after the entire network poll. A later packet in the same
    // poll may already have replaced this world's transfer with a new one.
    fn post_world_hide(&self, logic: &mut Logic, loading: LoadingFragment) {
        let action = self.0.clone();
        action.set(Some(LoadingAction::WorldLoaded));
        logic.world.app_tasks.post(
            mindustry::entities::application_tasks::ApplicationTask::Runnable(Rc::new(move || {
                if action.get() == Some(LoadingAction::WorldLoaded) {
                    action.set(None);
                    loading.hide();
                }
            })),
        );
    }
}

pub struct NativeNetworkState {
    loading: NetworkLoading,
    connect_task: Option<(Instant, ConnectAttempt)>,
    host_task: Option<Instant>,
    close_server_task: Option<Instant>,
    restart_tasks: mindustry::arc::util::time::DelayQueue<TeamId>,
    fps_start: Instant,
    frames_since_fps: i32,
    fps: i32,
}
impl Default for NativeNetworkState {
    fn default() -> Self {
        Self {
            loading: NetworkLoading::default(),
            connect_task: None,
            host_task: None,
            close_server_task: None,
            restart_tasks: Default::default(),
            fps_start: Instant::now(),
            frames_since_fps: 0,
            fps: 0,
        }
    }
}
impl NativeNetworkState {
    pub(super) fn register_game_over(&self, events: &SimulationEventBus) {
        let restart = self.restart_tasks.clone();
        events.on(&mindustry::arc::events::EventListener::<
            mindustry::core::simulation_events::SimulationEvents,
            mindustry::game::event_type::GameOverEvent,
        >::new(move |_, context, event| {
            let winner = event.winner();
            context.state.stats.waves_lasted = context.state.wave;
            // Effect.shake at the camera position has unit attenuation.
            context.actions.cutscene.as_ref().unwrap().shake(5.0, 6.0);
            let team = context.players.player(context.local_player_id.unwrap()).team;
            context.net.generated_call(
                RpcId::GameOver,
                || {
                    context.actions.net_client.as_deref_mut().unwrap().game_over_state(
                        context.state, team, winner, |delay, winner| restart.run(delay, winner),
                    );
                    Ok(())
                },
                || RpcPacket::new(RpcId::GameOver, |output| output.write_u8(winner)),
            )
        }));
    }

    pub fn new(events: &mut CampaignEvents) -> Self {
        let state = Self::default();
        let restart = state.restart_tasks.clone();
        events.reset.push(Box::new(move |_| {
            restart.clear();
            Ok(())
        }));
        state
    }
}

#[derive(Clone)]
struct ConnectAttempt {
    host: String,
    port: u16,
}

struct DesktopReadHooks<'audio, 'a> {
    audio: crate::native_audio_host::NativeAudioAccess<'audio>,
    sound: &'a mut mindustry::audio::SoundControl,
    declared_sounds: mindustry::modding::declared_sounds::DeclaredSounds,
    announcements: mindustry::ui::announcements::Announcements,
    placement: mindustry::ui::fragments::placement_fragment::PlacementCategories,
    events: &'a mut CampaignEvents,
    simulation_events: &'a SimulationEventBus,
    script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    script_mouse_world: (f32, f32),
    tech_tree: &'a mut TechTree,
    net: &'a mut Net,
    client: &'a mut NetClient,
    server: &'a mut NetServer,
    planets: &'a mut Planets,
    presets: &'a SectorPresets,
    universe: &'a mut Universe,
    schematics: &'a mut mindustry::game::SchematicsLibrary,
    schematic_errors: &'a mut mindustry::ui::notifications::ErrorMessage,
    settings: &'a mut mindustry::arc::settings::Settings,
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    console_shown: bool,
    blocks: &'a mut mindustry::graphics::BlockRenderer,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
    camera: &'a mut Camera,
    input: &'a mut mindustry::input::InputHandler,
    frame_size: [u32; 2],
}
impl NetworkReadHooks for DesktopReadHooks<'_, '_> {
    fn block_post_init(&self, block: &mut mindustry::world::Block, items: &mindustry::type_::ItemStore) {
        block.post_init(items, &self.planets.all, mindustry::content::Planets::SUN);
    }

    fn random_uuid(&mut self) -> String {
        mindustry::service::random_uuid()
    }

    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        mut resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
        player_units: &mut dyn PlayerUnitResolver,
        local_player: EntityId,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        let mindustry::io::save_runtime::MapRuntimeResources { logic_text, marker_textures, marker_graphics, graphics } = resources.reborrow();
        let (regions, minimap, announcement_text) = match graphics {
            Some((regions, minimap, text)) => (Some(regions), Some(minimap as &mut dyn mindustry::graphics::minimap_renderer::MinimapMutation), Some(text)),
            None => (None, None, None),
        };
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &self.declared_sounds,
        );
        let script_tech_tree = std::cell::RefCell::new(&mut *self.tech_tree);
        let mut services = RuntimeServices {
            sound: Some(&mut sound),
            logic_text,
            marker_textures,
            marker_graphics,
            announcements: Some(self.announcements.clone()),
            placement: Some(self.placement.clone()),
            announcement_text,
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tech_tree,
            script_mouse_world: self.script_mouse_world,
            events: self.simulation_events.clone(),
            net: self.net,
            net_server: self.server,
            net_client: Some(self.client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            schematics: Some(&mut *self.schematics),
            schematic_errors: Some(&mut *self.schematic_errors),
            registry,
            settings: self.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.console_shown,
                username: self.username,
            },
            regions,
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap,
            player_units,
            local_player_id: Some(local_player),
            command_selection: Some(self.input.command_units.clone()),
            cutscene: Some(self.input.cutscene.clone()),
            headless: false,
            effect_viewport: Some(self.camera.view(self.frame_size[0], self.frame_size[1])),
        };
        action(logic, &mut services)
    }
    fn world_load_event(
        &mut self,
        logic: &mut Logic,
        _registry: &ContentRegistry,
        local_player: EntityId,
        _resources: mindustry::io::save_runtime::MapRuntimeResources<'_>,
        _player_units: &mut dyn PlayerUnitResolver,
    ) -> io::Result<()> {
        let mut camera = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        let result = crate::campaign_context::world_loaded(
            logic,
            self.net,
            self.events,
            Some(&mut SaveClient {
                player_id: local_player,
                camera_position: &mut camera,
                input: self.input,
            }),
        );
        self.camera.x = camera.x;
        self.camera.y = camera.y;
        result
    }
}

/// A temporary field split, not another owner of application state. The same
/// context is used first by NetworkIO and then by Net's queued RPC delivery.
struct DesktopClientContext<'a> {
    registry: &'a mut ContentRegistry,
    waves: &'a mut mindustry::game::Waves,
    entity_mapping: &'a std::collections::BTreeMap<i16, String>,
    mods: &'a mindustry::modding::Mods,
    cache: &'a mut DataAssetCache,
    chunks: &'a mut CustomChunks,
    maps: PathBuf,
    local_player: &'a mut EntityId,
    player_units: &'a mut RuntimePlayerUnitResolver,
    events: &'a mut CampaignEvents,
    ui: &'a mut Ui,
    native: Option<&'a mut NativeWindow>,
    audio: crate::native_audio_host::NativeAudioAccess<'a>,
    sound: &'a mut mindustry::audio::SoundControl,
    assets: &'a mut NativeAssetState,
    camera: &'a mut Camera,
    render_dirty: &'a mut bool,
    universe: &'a mut Universe,
    schematics: &'a mut mindustry::game::SchematicsLibrary,
    pending_actions: &'a mut Vec<ClientUiAction>,
    loading: NetworkLoading,
    restart_tasks: mindustry::arc::util::time::DelayQueue<TeamId>,
    server: &'a mut NetServer,
    planets: &'a mut Planets,
    presets: &'a mut SectorPresets,
    simulation_events: SimulationEventBus,
    script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    script_mouse_world: (f32, f32),
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    tech_tree: &'a mut TechTree,
    saves: &'a mut Saves,
    planet_renderer: &'a mut mindustry::graphics::g3d::PlanetRenderer,
    landing_buildings: &'a mut LandingBuildings,
    input: &'a mut mindustry::input::InputHandler,
    blocks: &'a mut mindustry::graphics::BlockRenderer,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
}

struct DesktopServerChatContext<'a> {
    render: mindustry::core::simulation_events::TileRenderContext<'a>,
    registry: &'a ContentRegistry,
    cache: &'a DataAssetCache,
    chunks: &'a mut CustomChunks,
    entity_mapping: &'a std::collections::BTreeMap<i16, String>,
    player_units: &'a mut dyn PlayerUnitResolver,
    planets: &'a mut Planets,
    presets: &'a SectorPresets,
    events: SimulationEventBus,
    script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    script_mouse_world: (f32, f32),
    tech_tree: &'a mut TechTree,
    bundle: &'a mindustry::ui::Bundle,
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    console_shown: bool,
    local_player: EntityId,
    chat: &'a mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: crate::native_audio_host::NativeAudioAccess<'a>,
    sound: &'a mut mindustry::audio::SoundControl,
    client: &'a mut NetClient,
    universe: &'a mut Universe,
    schematics: &'a mut mindustry::game::SchematicsLibrary,
    schematic_errors: &'a mut mindustry::ui::notifications::ErrorMessage,
    logic_text: mindustry::logic::message_runtime::LogicText<'a>,
    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures<'a>,
    marker_graphics: &'a mut dyn mindustry::graphics::objective_marker_renderer::MarkerGraphics,
    announcements: mindustry::ui::announcements::Announcements,
    placement: mindustry::ui::fragments::placement_fragment::PlacementCategories,
    announcement_text: mindustry::ui::announcements::AnnouncementText<'a>,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
    command_selection: mindustry::input::CommandSelection,
    cutscene: mindustry::input::LogicCutscene,
}

impl DesktopServerChatContext<'_> {
    fn fire_chat(
        &mut self,
        server: &mut NetServer,
        net: &mut Net,
        logic: &mut Logic,
        player: EntityId,
        message: &str,
        settings: &mut mindustry::arc::settings::Settings,
    ) -> io::Result<()> {
        let declared_sounds = logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &declared_sounds,
        );
        let mut event = PlayerChatEvent::new(logic.players.player(player).reference.clone(), message.into());
        let script_tech_tree = std::cell::RefCell::new(&mut *self.tech_tree);
        self.events.fire(
            &mut mindustry::core::simulation_events::SimulationEventContext {
            game_over_save: None,
                detached_bullets: Vec::new(),
                actions: mindustry::core::simulation_events::ScriptEventActions {
                    effects: &mut logic.effects,
                    unit_physics: &mut logic.physics,
                    net_server: server,
                    net_client: Some(&mut *self.client),
                    universe: &mut *self.universe,
                    schematics: Some(&mut *self.schematics),
                    schematic_errors: Some(&mut *self.schematic_errors),
                    logic_text: self.logic_text,
                    marker_textures: self.marker_textures,
                    marker_graphics: Some(&mut *self.marker_graphics),
                    announcements: Some(self.announcements.clone()),
                    placement: Some(self.placement.clone()),
                    announcement_text: Some(self.announcement_text),
                    fog_renderer: Some(&mut *self.fog_renderer),
                    player_units: &mut *self.player_units,
                    command_selection: Some(self.command_selection.clone()),
                    cutscene: Some(self.cutscene.clone()),
                    regions: Some(self.render.regions),
                    effect_viewport: Some(self.render.viewport),
                },
                scripts: mindustry::modding::console_event_host::ScriptEventScope {
                    registry: self.registry, tech_tree: &script_tech_tree, bundle: self.bundle,
                    mouse_world: self.script_mouse_world, headless: false, events: self.script_events.clone(),
                },
                detached_turrets: Vec::new(),
                universe_draw: None,
                render: Some(self.render.reborrow()),
                sound: Some(&mut sound),
                control: None,
            capture: None,
                world: &mut logic.world,
                units: mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                combat: Some(mindustry::core::simulation_events::CombatEventScope {
                    combat: &mut logic.combat,
                    detached_bullet: None,
                }),
                weather: &mut logic.weather,
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                spawner: &mut logic.spawner,
                fog: &mut logic.fog,
                players: &mut logic.players,
                local_player_id: Some(self.local_player),
                planets: &mut self.planets.all,
                presets: &self.presets.all,
                net,
                settings,
                service: self.service.as_deref_mut(),
                achievement: mindustry::service::AchievementContext {
                    console_shown: self.console_shown,
                    username: self.username,
                },
                detached_units: Vec::new(),
                detached_buildings: Vec::new(),
            },
            &mut event,
        )
    }
}

impl DesktopClientContext<'_> {
    fn sector_capture(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
    ) -> io::Result<()> {
        let size = self.native.as_deref().unwrap().surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        self.native.as_deref_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &declared_sounds,
        );
        let script_tech_tree = std::cell::RefCell::new(&mut *self.tech_tree);
        let mut services = RuntimeServices {
            sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            marker_graphics: Some(resources.marker_graphics),
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons,
            }),
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tech_tree,
            script_mouse_world: self.script_mouse_world,
            events: self.simulation_events.clone(),
            net,
            net_server: self.server,
            net_client: Some(client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            schematics: Some(&mut *self.schematics),
            schematic_errors: Some(&mut self.ui.error_message),
            registry: self.registry,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(), username: self.username,
            },
            regions: Some(resources.regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(resources.minimap),
            player_units: self.player_units,
            local_player_id: Some(*self.local_player),
            command_selection: Some(self.input.command_units.clone()),
            cutscene: Some(self.input.cutscene.clone()),
            headless: false,
            effect_viewport: Some(viewport),
        };
        let mut host = crate::capture_save::CaptureSaveHost {
            modal_pause: &mut self.ui.modal_pause,
            campaign_complete: &mut self.ui.campaign_complete,
            saves: self.saves,
            save_events: self.simulation_events.clone(),
            planet_renderer: self.planet_renderer,
            tech_tree: &script_tech_tree,
            asset_cache: self.cache,
            custom_chunks: self.chunks,
            entity_mapping: self.entity_mapping,
            maps: &self.ui.custom.list.maps,
            mods: self.mods,
            input: self.input,
            player_id: *self.local_player,
        };
        logic.sector_capture(&mut services, Some(&mut host))
        })
    }

    fn menu_choice(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityId>,
        menu_id: i32,
        option: i32,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let reference = logic.players.player(player).reference.clone();
        let mut event = MenuOptionChooseEvent::new(reference.clone(), menu_id, option);
        let listeners = self.ui.menus.listeners();
        self.with_frame(client, logic, net, |world, units, combat, frame| {
            frame.fire_combat_event(world, units, combat, &mut event, None, None, None)?;
            mindustry::modding::console_menu_host::dispatch_menu(
                &listeners, world, units, combat, frame, &reference, menu_id, option,
            )
        })
    }

    fn text_input_result(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityId>,
        text_input_id: i32,
        text: Option<&str>,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let reference = logic.players.player(player).reference.clone();
        let mut event = TextInputEvent::new(reference.clone(), text_input_id, text.map(str::to_owned));
        let listeners = self.ui.menus.listeners();
        self.with_frame(client, logic, net, |world, units, combat, frame| {
            frame.fire_combat_event(world, units, combat, &mut event, None, None, None)?;
            mindustry::modding::console_menu_host::dispatch_text(
                &listeners, world, units, combat, frame, &reference, text_input_id, text,
            )
        })
    }

    fn menu_builder_choice(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityId>,
        menu_id: i32,
        result: &MenuResult,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let reference = logic.players.player(player).reference.clone();
        let mut event = MenuBuilderOptionChooseEvent::new(
            reference.clone(),
            menu_id,
            result.clone(),
        );
        let listeners = self.ui.menus.listeners();
        self.with_frame(client, logic, net, |world, units, combat, frame| {
            frame.fire_combat_event(world, units, combat, &mut event, None, None, None)?;
            mindustry::modding::console_menu_host::dispatch_builder(
                &listeners, world, units, combat, frame, &reference, menu_id, result,
            )
        })
    }

    fn load_world(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        input: &mut dyn io::Read,
    ) -> io::Result<()> {
        let linear = self.ui.settings.settings.get_bool("linear");
        let size = self.native.as_deref().unwrap().surface.inner_size();
        let native = self.native.as_deref_mut().unwrap();
        let mut runtime = NativeAssetRuntime {
            system_language: self.ui.system_locale.split('_').next().unwrap(),
            mobile: self.ui.menu.platform.mobile,
            owner: logic.state.data.clone(),
            renderer: &mut native.renderer,
            audio: self.audio.clone(),
            bundle: &mut self.ui.bundle,
            state: self.assets,
            linear,
        };
        let declared_sounds = logic.declared_sounds.clone();
        network_io::read_world(
            logic,
            input,
            &mut NetworkReadContext {
                registry: self.registry,
                waves: self.waves,
                asset_cache: self.cache,
                asset_runtime: mindustry::io::save_runtime::MapRuntimeAssets::Native(&mut runtime),
                custom_chunks: self.chunks,
                custom_map_directory: &self.maps,
                local_player: self.local_player,
                player_units: self.player_units,
                hooks: &mut DesktopReadHooks {
                    audio: self.audio.clone(),
                    sound: &mut *self.sound,
                    declared_sounds: declared_sounds.clone(),
                    announcements: self.ui.announcements.clone(),
                    placement: self.ui.placement.categories_handle(),
                    events: self.events,
                    simulation_events: &self.simulation_events,
                    script_events: self.script_events.clone(),
                    script_mouse_world: self.script_mouse_world,
                    tech_tree: &mut *self.tech_tree,
                    net,
                    client,
                    server: self.server,
                    planets: self.planets,
                    presets: self.presets,
                    universe: self.universe,
                    schematics: self.schematics,
                    schematic_errors: &mut self.ui.error_message,
                    settings: &mut self.ui.settings.settings,
                    service: self.service.as_deref_mut(),
                    username: self.username,
                    console_shown: self.ui.console.shown(),
                    blocks: self.blocks,
                    fog_renderer: self.fog_renderer,
                    camera: self.camera,
                    input: self.input,
                    frame_size: [size.width, size.height],
                },
                headless: false,
            },
        )?;
        // Finish the world UI before setClientLoaded delivers queued RPCs.
        self.ui.placement.world_loaded(&mut self.input.block);
        *self.render_dirty = true;
        Ok(())
    }

    fn reset_world(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
    ) -> io::Result<()> {
        let linear = self.ui.settings.settings.get_bool("linear");
        let size = self.native.as_deref().unwrap().surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let mut camera_position = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        let native = self.native.as_deref_mut().unwrap();
        let mut runtime = NativeAssetRuntime {
            system_language: self.ui.system_locale.split('_').next().unwrap(),
            mobile: self.ui.menu.platform.mobile,
            owner: logic.state.data.clone(),
            renderer: &mut native.renderer,
            audio: self.audio.clone(),
            bundle: &mut self.ui.bundle,
            state: self.assets,
            linear,
        };
        let script_tech_tree = std::cell::RefCell::new(&mut *self.tech_tree);
        let mut hooks = DesktopCampaignHooks {
            audio: self.audio.clone(),
            sound: &mut *self.sound,
            declared_sounds: logic.declared_sounds.clone(),
            planets: self.planets,
            presets: self.presets,
            tech_tree: &script_tech_tree,
            script_events: self.script_events.clone(),
            script_mouse_world: self.script_mouse_world,
            settings: &mut self.ui.settings.settings,
            universe: self.universe,
            schematics: self.schematics,
            schematic_errors: &mut self.ui.error_message,
            saves: self.saves,
            planet_renderer: self.planet_renderer,
            landing_buildings: self.landing_buildings,
            events: self.events,
            net,
            net_server: self.server,
            net_client: client,
            player_units: self.player_units,
            runtime_events: &self.simulation_events,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(),
                username: self.username,
            },
            blocks: self.blocks,
            fog_renderer: self.fog_renderer,
            local_player_id: *self.local_player,
            command_selection: self.input.command_units.clone(),
            cutscene: self.input.cutscene.clone(),
            world_ui: mindustry::ui::WorldUiReset {
                announcements: self.ui.announcements.clone(),
                placement: self.ui.placement.categories_handle(),
                labels: &mut self.ui.labels,
                config: &mut self.ui.config,
                research_dialog: &mut self.ui.research_dialog,
                planet_dialog: &mut self.ui.planet_dialog,
                restart: &mut self.ui.restart,
                hud: &mut self.ui.hud,
            },
            placement: &mut self.ui.placement,
            inventory: &mut self.ui.inventory,
            effect_viewport: Some(viewport),
        };
        let mut save_client = SaveClient {
            player_id: *self.local_player,
            camera_position: &mut camera_position,
            input: self.input,
        };
        let result = mindustry::io::save_runtime::reset_game_with_hooks(
            logic,
            self.registry,
            self.waves,
            mindustry::io::save_runtime::MapRuntimeAssets::Native(&mut runtime),
            &mut hooks,
            Some(&mut save_client),
        );
        drop(save_client);
        drop(hooks);
        drop(runtime);
        self.camera.x = camera_position.x;
        self.camera.y = camera_position.y;
        result?;
        *self.render_dirty = true;
        Ok(())
    }

    fn message(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        formatted: Option<String>,
        raw: Option<String>,
        sender: Option<EntityId>,
    ) -> io::Result<()> {
        let sender = sender.filter(|id| {
            logic
                .players
                .players
                .get(id)
                .is_some_and(|player| player.added)
        });
        let mut event = sender
            .zip(raw.as_ref())
            .map(|(player, message)| PlayerChatEvent::new(logic.players.player(player).reference.clone(), message.clone()));
        self.audio.with(|audio| present_chat(
            &mut self.ui.chat,
            audio.as_mut(),
            logic,
            formatted,
            raw,
            sender,
            true,
        ));
        if let Some(event) = &mut event {
            self.with_frame(client, logic, net, |world, units, combat, frame| {
                frame.fire_combat_event(world, units, combat, event, None, None, None)
            })?;
        }
        Ok(())
    }

    fn with_frame<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(
            &mut mindustry::core::World,
            &mut mindustry::entities::UnitWorld,
            &mut mindustry::entities::CombatWorld,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_services(client, logic, net, |logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            run(
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                &mut frame,
            )
        })
    }

    fn with_services<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_editor_services(client, logic, net, |logic, services, _editor| {
            run(logic, services)
        })
    }

    fn with_editor_services<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(
            &mut Logic,
            &mut RuntimeServices<'_>,
            &mut mindustry::editor::MapEditor,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_editor_input_services(client, logic, net, |logic, services, editor, _| {
            run(logic, services, editor)
        })
    }

    fn with_input_services<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(
            &mut Logic,
            &mut RuntimeServices<'_>,
            &mut mindustry::input::InputHandler,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_editor_input_services(client, logic, net, |logic, services, _, input| {
            run(logic, services, input)
        })
    }

    fn with_editor_input_services<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(
            &mut Logic,
            &mut RuntimeServices<'_>,
            &mut mindustry::editor::MapEditor,
            &mut mindustry::input::InputHandler,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let size = self.native.as_deref().unwrap().surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        self.native.as_deref_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::with_access(
            self.audio.clone(), &mut *self.sound, &declared_sounds,
        );
        let script_tech_tree = std::cell::RefCell::new(&mut *self.tech_tree);
        let mut services = RuntimeServices {
            sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            marker_graphics: Some(resources.marker_graphics),
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText { bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons }),
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tech_tree,
            script_mouse_world: self.script_mouse_world,
            events: self.simulation_events.clone(),
            net,
            net_server: self.server,
            net_client: Some(client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            schematics: Some(&mut *self.schematics),
            schematic_errors: Some(&mut self.ui.error_message),
            registry: self.registry,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(),
                username: self.username,
            },
            regions: Some(resources.regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(resources.minimap),
            player_units: self.player_units,
            local_player_id: Some(*self.local_player),
            command_selection: Some(self.input.command_units.clone()),
            cutscene: Some(self.input.cutscene.clone()),
            headless: false,
            effect_viewport: Some(viewport),
        };
        run(logic, &mut services, &mut self.ui.editor.editor, self.input)
        })
    }
}

impl super::Application {
    pub(super) fn submit_editor_team(&mut self, team: TeamId) -> io::Result<()> {
        use mindustry::net::input_calls::{InputCall, call_input};
        let player = self.local_player_id;
        self.with_network_client(|client, logic, net, context| {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                call_input(frame, world, units, combat, Some(player), InputCall::SetPlayerTeamEditor { team })
            })
        })
    }

    /// Building.configure keeps the original receiver through local dispatch
    /// and serialization; the shared provider owns lastConfig and ConfigEvent.
    pub(super) fn submit_tile_configuration(
        &mut self,
        building: mindustry::world::BuildingRef,
        value: Object,
    ) -> io::Result<()> {
        self.with_network_client(|client, logic, net, context| {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::input_calls::building_configure(
                    frame, world, units, combat, &building, &value,
                )
            })
        })
    }

    pub(super) fn submit_item_request(
        &mut self,
        mut request: mindustry::game::event_type::WithdrawEvent,
    ) -> io::Result<()> {
        use mindustry::net::input_calls::{InputCall, call_input};
        self.with_network_client(|client, logic, net, context| {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                call_input(frame, world, units, combat, Some(request.player().id()),
                    InputCall::RequestItem {
                        build: Some(request.tile()),
                        item: Some(request.item()),
                        amount: request.amount(),
                    },
                )?;
                // BlockInventoryFragment.takeItem additionally fires the local client event.
                if frame.services.net.client() {
                    frame.fire_event(world, units, combat, &mut request, None, None)?;
                }
                Ok(())
            })
        })
    }

    /// Called once before simulation. Network failures use the ordinary UI error
    /// flow; they do not terminate the graphics event loop.
    pub(super) fn update_native_network(&mut self, delta_seconds: f32) {
        self.network_state.frames_since_fps += 1;
        if self.network_state.fps_start.elapsed() >= Duration::from_secs(1) {
            self.network_state.fps = self.network_state.frames_since_fps;
            self.network_state.frames_since_fps = 0;
            self.network_state.fps_start = Instant::now();
        }
        if let Err(error) = self.poll_native_network(delta_seconds) {
            let mut message = error.to_string();
            if self.net.client() {
                if let Err(disconnect) = self.net_client.disconnect_quietly(&mut self.net) {
                    message.push_str(&format!("\n{disconnect}"));
                }
                if let Err(reset) = self.reset_logic() {
                    message.push_str(&format!("\n{reset}"));
                }
                self.ui.join.connection_failed(message.clone());
                self.ui.loading.hide();
            }
            self.ui.show_error_message(message);
        }
        if let Err(error) = self.pump_network_textures() {
            self.ui.show_error_message(error.to_string());
        }
        self.logic.network_client = self.net.client();
        self.ui.join.network_active = self.net.active();
        self.ui.paused_dialog.network_active = self.net.active();
        self.ui.paused_dialog.network_client = self.net.client();
        self.ui.paused_dialog.network_server = self.net.server();
        // A disconnect can reset the world after this frame's UI sync.
        if !self.ui.menu.platform.mobile && self.ui.paused_dialog.shown {
            self.ui.paused_dialog.sync(&self.logic.state);
        }
        self.ui.hud.network_active = self.net.active();
        self.ui.hud.network_server = self.net.server();
        self.ui.hud.player_admin = self.logic.players.player(self.local_player_id).admin;
        self.ui.chat.sync(
            self.net.active(),
            self.ui.hud.shown(),
            self.logic.players.player(self.local_player_id).admin,
        );
        self.ui.hud.waiting_for_players = NetServer::is_waiting_for_players(&mut self.logic);
        self.ui.update_menus(
            self.net.active(),
            self.net.client(),
            self.logic.state.is_game(),
        );
    }

    pub(super) fn begin_native_connect(&mut self, host: String, port: u16) -> io::Result<()> {
        let player = self.logic.players.player(self.local_player_id);
        if player.name.as_deref().is_none_or(|name| name.trim().is_empty()) {
            self.ui.join.connection_cancelled();
            if self.ui.loading.captures_input() {
                self.ui.loading.hide();
            }
            self.ui.show_info("@noname");
            return Ok(());
        }
        self.ui.join.begin_connecting();
        self.network_state.loading.show(&self.ui.loading, "@connecting");
        self.ui.editor.hide_completed();
        self.network_state.connect_task = Some((
            Instant::now() + run_task_delay(2.0),
            ConnectAttempt { host, port },
        ));
        Ok(())
    }

    pub(super) fn begin_native_host(&mut self) {
        self.ui.host.hosting = true;
        self.ui.loading.show("@hosting");
        self.network_state.host_task = Some(Instant::now() + run_task_delay(5.0));
    }

    fn start_native_host(&mut self) {
        let result = (|| -> io::Result<()> {
            // HostDialog.runHost reads the saved port when the task runs.
            let host = self.network_host_data();
            let port = u16::try_from(host.port).map_err(io::Error::other)?;
            self.net.host(
                std::net::SocketAddr::from((std::net::Ipv4Addr::UNSPECIFIED, port)),
                host,
            )?;
            self.logic.players.player_mut(self.local_player_id).admin = true;
            self.fire_native_control(true)?;
            Ok(())
        })();
        if let Err(error) = result {
            let key = if error.kind() == io::ErrorKind::AddrInUse {
                "@server.error.addressinuse"
            } else {
                "@server.error"
            };
            self.ui.show_exception(key, &error);
        } else {
            self.ui.loading.hide();
        }
        self.ui.host.hosted();
    }

    pub(super) fn poll_network_loading(&mut self) -> io::Result<()> {
        if self.network_state.loading.poll_cancel(&self.ui.loading) {
            self.cancel_native_connect()?;
        }
        Ok(())
    }

    pub(super) fn cancel_native_connect(&mut self) -> io::Result<()> {
        self.network_state.connect_task = None;
        self.ui.loading.hide();
        let probing = self.ui.join.reconnecting;
        self.ui.join.connection_cancelled();
        if !probing {
            self.net_client.disconnect_quietly(&mut self.net)?;
        }
        Ok(())
    }

    // Net.showError: known connection failures are localized; retain the
    // original exception and its details for an unclassified failure.
    pub(super) fn native_connect_failed(&mut self, error: io::Error) {
        self.ui.join.connection_cancelled();
        let key = match error.kind() {
            io::ErrorKind::InvalidInput | io::ErrorKind::AddrNotAvailable => "@error.invalidaddress",
            io::ErrorKind::ConnectionRefused | io::ErrorKind::HostUnreachable
            | io::ErrorKind::NetworkUnreachable | io::ErrorKind::NotFound => "@error.unreachable",
            io::ErrorKind::TimedOut => "@error.timedout",
            io::ErrorKind::AlreadyExists => "@error.alreadyconnected",
            io::ErrorKind::UnexpectedEof => "@error.io",
            _ => {
                self.ui.show_exception("@error.any", &error);
                return;
            }
        };
        self.ui.loading.hide();
        let message = self.ui.bundle.format("connectfail", &[self.ui.bundle.resolve(key)]);
        self.ui.show_info(message);
    }

    fn start_native_connect(&mut self, attempt: ConnectAttempt) -> io::Result<()> {
        self.reset_logic().map_err(io::Error::other)?;
        if self.net.server() {
            self.net.close_server()?;
        }
        self.net_client.disconnect_no_reset(&mut self.net)?;
        self.net_client.begin_connecting();
        // Keep the requested hostname/port, including redirects, before DNS resolution.
        self.ui.join.last_address = Some(SavedServer {
            ip: attempt.host.clone(),
            port: i32::from(attempt.port),
        });
        self.fire_network_event(&mut mindustry::game::event_type::ClientServerConnectEvent::new(
            attempt.host.clone(), i32::from(attempt.port),
        ))?;
        self.net.connect_host(attempt.host, attempt.port)
    }

    fn pump_network_textures(&mut self) -> io::Result<()> {
        loop {
            let event = self
                .native_assets
                .pump_texture_stream(&mut self.native.as_mut().unwrap().renderer)
                .map_err(io::Error::other)?;
            let Some(mut event) = event else {
                return Ok(());
            };
            // One image is published at a time. Synchronous listeners finish
            // before another same-name upload may replace its atlas entry.
            self.fire_network_event(&mut event)?;
        }
    }

    fn fire_network_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_simulation(|logic, services| {
            let mut frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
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
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                event,
                None,
                None,
                None,
            )
        })
    }

    fn poll_native_network(&mut self, delta_seconds: f32) -> io::Result<()> {
        // Consume this frame's inventory taps before processing connection changes.
        for position in self.ui.inventory.snapshot_requests.drain(..) {
            if self.net.transmits(RpcId::RequestBlockSnapshot) {
                self.net.send_rpc(&RpcPacket::new(RpcId::RequestBlockSnapshot, |out| {
                    out.write_i32(position)
                })?)?;
            }
        }
        let now = Instant::now();
        if let Some((_, attempt)) = self.network_state.connect_task.take_if(|(due, _)| *due <= now)
            && let Err(error) = self.start_native_connect(attempt)
        {
            self.net_client.disconnect_quietly(&mut self.net)?;
            self.native_connect_failed(error);
        }
        if self.network_state.host_task.take_if(|due| *due <= now).is_some() {
            self.start_native_host();
        }
        // NetServer.update closes a desktop host on return to the main menu.
        if self.network_state.close_server_task.take_if(|due| *due <= now).is_some() {
            let result = self.net.close_server();
            self.ui.loading.hide();
            result?;
        } else if !self.ui.menu.platform.mobile
            && self.network_state.close_server_task.is_none()
            && self.net.server()
            && self.logic.state.is_menu()
        {
            self.ui.loading.show("@server.closing");
            self.network_state.close_server_task = Some(now + run_task_delay(5.0));
        }
        let restarts = self.network_state.restart_tasks.clone();
        restarts.begin_update(mindustry::arc::math::Mathf::clamp_range(
            delta_seconds * 60.0,
            0.0001,
            4.0,
        ));
        while let Some(winner) = restarts.next_due() {
            let team = self.logic.players.player(self.local_player_id).team;
            let high_score = self.campaign_high_score();
            let view = RestartView {
                state: &mut self.logic.state,
                saves: &self.saves,
                planets: &self.planets,
                presets: &self.sector_presets,
                network_client: self.net.client(),
                high_score,
                pointer: self.input.pointer,
            };
            let UiAction::RestartCommand(command) = self.ui.show_restart(winner, team, view) else {
                unreachable!("RestartDialog.show produces its synchronous win/lose event");
            };
            let result = self.restart_command(command);
            restarts.finish_task();
            if let Err(error) = result {
                restarts.finish_update();
                return Err(error);
            }
        }
        restarts.finish_update();
        self.logic.network_client = self.net.client();
        self.net_server
            .update_transport_settings(&mut self.net, &self.ui.settings.settings);
        if self.net.server() {
            self.refresh_network_host()?;
        }
        while let Some(event) = self.net.poll_next()? {
            match event {
                NetEvent::DosBlacklisted {
                    connection,
                    addresses,
                } => {
                    self.net_server.blacklist_packet_spam(&addresses);
                    eprintln!(
                        "[NetServer] Connection {connection} exceeded the packet rate: {}",
                        addresses.join(", ")
                    );
                }
                NetEvent::ConnectFailed { error, .. } => {
                    self.net_client.disconnect_quietly(&mut self.net)?;
                    self.native_connect_failed(error);
                }
                NetEvent::Connected {
                    connection,
                    server: true,
                    ..
                } => {
                    self.with_simulation(|logic, services| {
                        NetServer::connection_opened(logic, services, connection)
                    })?;
                }
                NetEvent::Connected { address, .. } => {
                    let script_mouse_world = self.script_mouse_world();
                    let uuid = get_uuid(&mut self.ui.settings.settings);
                    let mods = self.mods.mod_strings();
                    self.net_client.connected(
                        &mut self.net,
                        &mut self.logic,
                        self.local_player_id,
                        &address.to_string(),
                        &mut self.ui.settings.settings,
                        &Version::current(),
                        &uuid,
                        &mods,
                        false,
                        &self.ui.system_locale,
                        |client, net, logic, settings| {
                            let size = self.native.as_ref().unwrap().surface.inner_size();
                            let viewport = self.camera.view(size.width, size.height);
                            self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
                            let declared_sounds = logic.declared_sounds.clone();
                            let mut sound = crate::native_audio_host::NativeSoundHost::new(
                                &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
                            );
                            let script_tech_tree = std::cell::RefCell::new(&mut self.tech_tree);
                            let mut services = RuntimeServices {
                                sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            marker_graphics: Some(resources.marker_graphics),
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText { bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons }),
                                script_events: self.script_events.clone(),
                                script_tech_tree: &script_tech_tree,
                                script_mouse_world,
            events: self.simulation_events.clone(),
                                net,
                                net_server: &mut self.net_server,
                                net_client: Some(client),
                                planets: &mut self.planets.all,
                                presets: &self.sector_presets.all,
                                universe: &mut self.universe,
                                schematics: Some(&mut self.schematics),
                                schematic_errors: Some(&mut self.ui.error_message),
                                registry: &self.content,
                                settings,
                                service: self.service.as_mut(),
                                achievement: mindustry::service::AchievementContext {
                                    console_shown: self.ui.console.shown(),
                                    username: &self.os_username,
                                },
                                regions: Some(resources.regions),
                                blocks: Some(&mut self.blocks),
                                fog_renderer: Some(&mut self.fog_renderer),
                                minimap: Some(resources.minimap),
                                player_units: &mut self.player_units,
                                local_player_id: Some(self.local_player_id),
                                command_selection: Some(self.input_controller.handler().command_units.clone()),
                                cutscene: Some(self.input_controller.handler().cutscene.clone()),
                                headless: false,
                                effect_viewport: Some(viewport),
                            };
                            logic.clear_groups(&mut services)
                            })
                        },
                    )?;
                    if !self.net.client() {
                        self.ui.join.connection_cancelled();
                        self.ui.loading.hide();
                        continue;
                    }
                    self.ui.join.connected();
                    self.ui.chat.clear_messages();
                    self.ui.loading.hide();
                    self.network_state.loading.show(&self.ui.loading, "@connecting.establish");
                }
                NetEvent::ConnectPacket { connection, packet } => {
                    let mods = self.mods.mod_strings();
                    if let Some(player) = self.with_simulation(|logic, services| {
                        NetServer::receive_connect_packet(logic, services, connection,
                            packet, &Version::current(), &mods)
                    })?
                    {
                        let player = self.logic.players.player(player).reference.clone();
                        self.send_network_world(connection, WorldRequest::Initial)?;
                        self.with_simulation(|logic, services| {
                            NetServer::player_connected(logic, services, &player)
                        })?;
                    }
                }
                NetEvent::Rpc {
                    connection: Some(connection),
                    packet,
                } => {
                    if let Err(error) = self.receive_server_rpc(connection, packet) {
                        self.net.handle_server_error(connection, &error)?;
                        self.ui.show_error_message(error.to_string());
                    }
                }
                NetEvent::Rpc {
                    connection: None,
                    packet,
                } => {
                    self.with_network_client(|client, logic, net, context| {
                        receive_client_rpc(client, logic, net, packet, context)
                    })?;
                }
                NetEvent::StreamBegin { begin, incremental } => {
                    if matches!(
                        begin.type_id as u8,
                        PACKET_ID_WORLD_STREAM | PACKET_ID_ASSET_STREAM
                    ) {
                        self.ui.loading.show_progress_bar();
                        self.ui.loading.set_progress(0.0);
                        self.ui.loading.snap_progress();
                        let key = if begin.type_id as u8 == PACKET_ID_WORLD_STREAM {
                            "receiving.world"
                        } else {
                            "receiving.assets"
                        };
                        self.ui
                            .loading
                            .set_text(self.ui.bundle.format(key, &[&format_bytes(begin.total)]));
                    }
                    if let Some(stream) = incremental {
                        self.net_client.begin_asset_stream(stream)?;
                    }
                }
                NetEvent::StreamProgress { progress, .. } => {
                    if self.ui.loading.showing_progress() {
                        self.ui.loading.set_progress(progress);
                        self.ui.loading.snap_progress();
                    }
                    self.net_client.reset_timeout();
                }
                NetEvent::Stream(stream) => self.receive_network_stream(stream)?,
                NetEvent::Disconnected {
                    connection,
                    reason,
                    server,
                } => {
                    if server {
                        self.with_simulation(|logic, services| {
                            NetServer::disconnected(logic, services, connection)
                        })?;
                    } else {
                        self.network_disconnected(reason)?;
                    }
                }
                NetEvent::ProtocolError {
                    error,
                    server: true,
                    ..
                } => {
                    // Provider decoding errors have already closed this socket;
                    // its following Disconnected event performs player removal.
                    self.ui.show_error_message(error.to_string());
                }
                NetEvent::ProtocolError { error, .. } => return Err(error),
            }
        }
        self.net_client
            .poll_assets(&mut self.net, &mut self.asset_cache)
            .map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!(
                        "{}\n{error}",
                        self.ui.bundle.resolve("@receiving.assets.fail")
                    ),
                )
            })?;
        let chat = &mut self.ui.chat;
        let audio = &mut self.audio;
        self.net_server
            .update_client_commands(&mut self.net, &self.logic, |message| {
                present_command(chat, audio.as_mut(), message)
            })?;
        // Source: InputHandler.getSyncedPlans and MobileInput.getSyncedPlans.
        // Both read the active controller's actual plan references. Mobile also
        // publishes the plans selected on the touch interface.
        let mut synced_plans = Vec::new();
        if let Some(mobile) = self.input_controller.as_mobile() {
            mobile.controller.get_synced_plans(&mut synced_plans);
        } else {
            synced_plans.extend(
                self.input_controller.handler().last_plans.iter()
                    .filter(|plan| !plan.borrow().breaking).cloned(),
            );
        }
        let plans = synced_plans.iter().map(|plan| plan.borrow().clone()).collect::<Vec<_>>();
        let fps = self.network_state.fps;
        let local_player = self.local_player_id;
        self.with_simulation(|logic, services| {
            NetServer::update_snapshots(logic, services, fps, Some((local_player, &plans)))
        })?;
        let size = self.native.as_ref().unwrap().surface.inner_size();
        self.net_client.sync(
            &mut self.net,
            &mut self.logic,
            self.local_player_id,
            self.input_controller.handler(),
            self.ui.chat.shown,
            self.camera.view(size.width, size.height),
        )?;
        if let Some(key) = self.net_client.update_timeout(&mut self.net, &self.logic)? {
            self.ui.loading.hide();
            self.ui.show_error_message(key);
        }
        Ok(())
    }

    fn with_network_client<T>(
        &mut self,
        run: impl FnOnce(
            &mut NetClient,
            &mut Logic,
            &mut Net,
            &mut DesktopClientContext<'_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        let script_mouse_world = self.script_mouse_world();
        let maps = self.ui.settings.settings.get_data_directory().join("maps");
        let audio = crate::native_audio_host::NativeAudioAccess::new(&mut self.audio, &self.disabled_music);
        let mut pending_actions = Vec::new();
        let result = run(
            &mut self.net_client,
            &mut self.logic,
            &mut self.net,
            &mut DesktopClientContext {
                registry: &mut self.content,
                waves: &mut self.waves,
                entity_mapping: &self.entity_mapping,
                mods: &self.mods,
                cache: &mut self.asset_cache,
                chunks: &mut self.custom_chunks,
                maps,
                local_player: &mut self.local_player_id,
                player_units: &mut self.player_units,
                events: &mut self.campaign_events,
                ui: &mut self.ui,
                native: self.native.as_mut(),
                audio,
                sound: &mut self.sound,
                assets: &mut self.native_assets,
                camera: &mut self.camera,
                render_dirty: &mut self.map_render_dirty,
                universe: &mut self.universe,
                schematics: &mut self.schematics,
                pending_actions: &mut pending_actions,
                loading: self.network_state.loading.clone(),
                restart_tasks: self.network_state.restart_tasks.clone(),
                server: &mut self.net_server,
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                simulation_events: self.simulation_events.clone(),
                script_events: self.script_events.clone(),
                script_mouse_world,
                service: self.service.as_mut(),
                username: &self.os_username,
                tech_tree: &mut self.tech_tree,
                saves: &mut self.saves,
                planet_renderer: &mut self.planet_renderer,
                landing_buildings: &mut self.landing_buildings,
                input: self.input_controller.handler_mut(),
                blocks: &mut self.blocks,
                fog_renderer: &mut self.fog_renderer,
            },
        );
        // Re-enter the ordinary handlers only after DesktopClientContext has
        // released its Logic/Ui/Net borrows. A local batch also covers calls
        // released by setClientLoaded, and cannot retain stale actions across
        // a disconnect/reset or feed unimplemented UI actions back into itself.
        for action in pending_actions {
            let action_result = match action {
                ClientUiAction::Join(command) => self.join_command(command),
                ClientUiAction::Menu(command) => self.menu_command(command),
            };
            if let Err(error) = action_result {
                self.ui.show_error_message(error.to_string());
            }
        }
        result
    }

    fn receive_network_stream(&mut self, stream: Streamable) -> io::Result<()> {
        match stream.type_id as u8 {
            PACKET_ID_WORLD_STREAM => {
                self.with_network_client(|client, logic, net, context| {
                    client.receive_world(
                        net,
                        logic,
                        stream,
                        context,
                        |client, logic, net, input, context| {
                            context.load_world(client, logic, net, input)
                        },
                        |client, logic, net, context| {
                            context.with_services(client, logic, net, |logic, services| {
                                logic.set_state(mindustry::game::State::Playing, services)
                            })
                        },
                        |context| context.ui.join.connected(),
                        receive_client_rpc,
                        |logic, context| {
                            logic.world.app_tasks.post(
                                mindustry::entities::application_tasks::ApplicationTask::ClientConnectConfirm,
                            );
                            context.loading.post_world_hide(logic, context.ui.loading.clone());
                        },
                    )
                })?;
                // A queued high-level call may have kicked or redirected the
                // client during setClientLoaded's synchronous packet delivery.
                if !self.net.client() {
                    return Ok(());
                }
                self.fog_renderer.world_loaded();
                let player = self.logic.players.player(self.local_player_id);
                self.camera.x = player.x;
                self.camera.y = player.y;
            }
            PACKET_ID_ASSET_REQUIREMENT_STREAM => self.net_client.receive_asset_requirements(
                &mut self.net,
                &self.asset_cache,
                stream,
            )?,
            PACKET_ID_TEXTURE_STREAM => self.receive_network_texture(stream)?,
            type_id => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    format!("Unexpected completed network stream {type_id}"),
                ));
            }
        }
        Ok(())
    }

    fn send_network_world(
        &mut self,
        connection: ConnectionId,
        request: WorldRequest,
    ) -> io::Result<()> {
        let unlocked = |logic: &Logic, key| {
            mindustry::content::runtime_context::unlocked_with_tech_node(
                logic,
                &self.planets,
                &self.sector_presets,
                key,
            )
        };
        let mut context = NetworkWriteContext {
            registry: &self.content,
            asset_cache: &self.asset_cache,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            player_units: &self.player_units,
            unlocked_with_tech_node: &unlocked,
        };
        let write = |logic: &mut Logic, player, out: &mut dyn io::Write| {
            network_io::write_world(logic, player, out, &mut context)
        };
        match request {
            WorldRequest::Initial => self.net_server.send_world_and_assets(
                &mut self.net,
                &mut self.logic,
                connection,
                write,
            ),
            WorldRequest::Assets(ids) => self.net_server.request_assets(
                &mut self.net,
                &mut self.logic,
                connection,
                &ids,
                &self.asset_cache,
                write,
            ),
            WorldRequest::Requested => {
                self.net_server
                    .request_world(&mut self.net, &mut self.logic, connection, write)
            }
        }
    }

    pub(super) fn finish_network_reload(
        &mut self,
        reloader: &mut mindustry::net::world_reloader::WorldReloader,
    ) -> io::Result<()> {
        let unlocked = |logic: &Logic, key| {
            mindustry::content::runtime_context::unlocked_with_tech_node(
                logic,
                &self.planets,
                &self.sector_presets,
                key,
            )
        };
        let mut context = NetworkWriteContext {
            registry: &self.content,
            asset_cache: &self.asset_cache,
            custom_chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            player_units: &self.player_units,
            unlocked_with_tech_node: &unlocked,
        };
        reloader.end(
            &mut self.net,
            &mut self.net_server,
            &mut self.logic,
            |logic, player, output| network_io::write_world(logic, player, output, &mut context),
        )
    }

    fn network_disconnected(&mut self, reason: DisconnectReason) -> io::Result<()> {
        if self.net_client.quiet_reset() {
            // disconnect_no_reset also covers the interval before Arc registration.
            // A prior socket's close leaves the new provider attempt alive.
            if self.net.client() && !self.net.provider.is_client() {
                self.net_client.disconnect_quietly(&mut self.net)?;
                let kind = match reason {
                    DisconnectReason::Timeout => io::ErrorKind::TimedOut,
                    DisconnectReason::Closed => io::ErrorKind::UnexpectedEof,
                    DisconnectReason::Error => io::ErrorKind::ConnectionAborted,
                };
                self.native_connect_failed(io::Error::from(kind));
            }
            return Ok(());
        }
        let quiet = self.net_client.quiet();
        self.net_client.disconnect_quietly(&mut self.net)?;
        self.reset_logic().map_err(io::Error::other)?;
        let player = self.logic.players.player_mut(self.local_player_id);
        player.name = Some(self.ui.settings.settings.get_string_or("name", "").into());
        player.color = Color::rgba8888(self.ui.settings.settings.get_int("color-0") as u32);
        // A quiet close still restores the player, but the replacement connection
        // or restart probe already owns the loading fragment and its Cancel button.
        if !quiet {
            self.ui.join.connection_cancelled();
            self.network_state.loading.hide_after_disconnect(&self.ui.loading);
            let title = match reason {
                DisconnectReason::Closed => "@disconnect.closed",
                DisconnectReason::Timeout => "@disconnect.timeout",
                DisconnectReason::Error => "@disconnect.error",
            };
            self.ui.show_info(format!(
                "[accent]{}[]\n{}",
                self.ui.bundle.resolve(title),
                self.ui.bundle.resolve("@disconnect.closed"),
            ));
        }
        Ok(())
    }

    fn receive_network_texture(&mut self, stream: Streamable) -> io::Result<()> {
        // Unlike a failed world transfer, a bad server texture is logged and
        // does not disconnect the client (NetClient's TextureStream listener).
        let result = (|| -> io::Result<()> {
            let mut input = Reads::new(stream.stream);
            let name = input.read_utf()?;
            let length = type_io::array_length(input.read_i32()?)?;
            let png = input.read_bytes(length)?;
            let mut runtime = NativeAssetRuntime {
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
                owner: self.logic.state.data.clone(),
                renderer: &mut self.native.as_mut().unwrap().renderer,
                audio: crate::native_audio_host::NativeAudioAccess::new(&mut self.audio, &self.disabled_music),
                bundle: &mut self.ui.bundle,
                state: &mut self.native_assets,
                linear: self.ui.settings.settings.get_bool("linear"),
            };
            let data = self.logic.state.data.clone();
            if png.is_empty() {
                data.borrow_mut()
                    .remove_texture(name, false, Some(&mut runtime))
            } else {
                data.borrow_mut()
                    .add_texture(name, png, false, Some(&mut runtime))
            }
            .map_err(io::Error::other)
        })();
        if let Err(error) = result {
            eprintln!("[NetClient] Failed to read server texture stream: {error}");
        }
        Ok(())
    }

    fn refresh_network_host(&mut self) -> io::Result<()> {
        let host = self.network_host_data();
        self.net.provider.set_server_data(&host)
    }

    fn network_host_data(&self) -> Host {
        let version = Version::current();
        let rules = &self.logic.state.rules.borrow();
        Host {
            name: self
                .logic
                .players
                .player(self.local_player_id)
                .name
                .as_ref()
                .unwrap()
                .clone(),
            address: String::new(),
            map_name: self.logic.state.map.name().into(),
            description: String::new(),
            wave: self.logic.state.wave,
            players: self.ui.settings.settings.get_int_or(
                "totalPlayers",
                self.logic.players.iter_group().count() as i32,
            ),
            player_limit: self.ui.settings.settings.get_int_or("playerlimit", 0),
            version: version.build,
            version_type: version.kind,
            mode: rules.mode(),
            mode_name: rules.mode_name.clone(),
            ping: 0,
            port: self.ui.settings.settings.get_int_or("port", 6567),
        }
    }

    fn receive_server_rpc(
        &mut self,
        connection: ConnectionId,
        packet: RpcPacket,
    ) -> io::Result<()> {
        match packet.id {
            id if mindustry::net::custom_packet_calls::handles_server(id) => {
                self.with_simulation(|logic, services| {
                    mindustry::net::custom_packet_calls::read_server_packet(
                        logic, services, connection, &packet,
                    )
                })
            }
            RpcId::ConnectConfirm => {
                packet.read(|_| Ok(()))?;
                self.with_simulation(|logic, services| {
                    NetServer::connect_confirm(logic, services, connection)
                })
            }
            RpcId::RequestAssets => {
                let ids = packet.read(|input| type_io::read_shorts(input))?;
                self.send_network_world(connection, WorldRequest::Assets(ids))
            }
            RpcId::RequestWorld => {
                packet.read(|_| Ok(()))?;
                self.send_network_world(connection, WorldRequest::Requested)
            }
            RpcId::Ping => self.net_server.ping(
                &mut self.net,
                connection,
                packet.read(|input| input.read_i64())?,
            ),
            RpcId::RequestBlockSnapshot => self.net_server.request_block_snapshot(
                &mut self.net,
                &self.logic,
                connection,
                &packet,
                &self.content,
            ),
            RpcId::ClientPlanSnapshot => self.net_server.client_plan_snapshot(
                &self.net,
                &mut self.logic,
                connection,
                &packet,
                &self.content,
            ),
            RpcId::ClientSnapshot => self.with_network_client(|client, logic, net, context| {
                context.with_services(client, logic, net, |logic, services| {
                    let mut frame = UnitFrameContext {
                        event_owners: mindustry::core::simulation_events::EventOwners::default(),
                        detached_turrets: Vec::new(),
                        weather: &mut logic.weather,
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    mindustry::net::client_snapshot::read_client_snapshot(
                        &mut frame, &mut logic.world, &mut logic.units, &mut logic.combat,
                        connection, &packet,
                    )
                })
            }),
            RpcId::BuildingControlSelect => {
                self.with_simulation(|logic, services| {
                    receive_building_control_rpc(logic, services, Some(connection), &packet, None)
                })
            }
            id if mindustry::net::input_calls::handles(id) => {
                self.with_simulation(|logic, services| {
                    receive_input_rpc(logic, services, Some(connection), &packet)
                })
            }
            RpcId::MenuChoose => {
                let (id, option) =
                    packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
                let actor = self.net.connections.get(&connection).unwrap().player;
                self.with_network_client(|client, logic, net, context| {
                    context.menu_choice(client, logic, net, actor, id, option)
                })
            }
            RpcId::TextInputResult => {
                let (id, text) =
                    packet.read(|input| Ok((input.read_i32()?, type_io::read_string(input)?)))?;
                let actor = self.net.connections.get(&connection).unwrap().player;
                self.with_network_client(|client, logic, net, context| {
                    context.text_input_result(client, logic, net, actor, id, text.as_deref())
                })
            }
            RpcId::MenuBuilderChoose => {
                let (id, mut result) =
                    packet.read(|input| Ok((input.read_i32()?, MenuResult::read(input)?)))?;
                let actor = self.net.connections.get(&connection).unwrap().player;
                self.with_network_client(|client, logic, net, context| {
                    context.menu_builder_choice(client, logic, net, actor, id, &mut result)
                })
            }
            RpcId::AdminRequest => {
                let (target, action, params) = packet.read(|input| {
                    let target = input.read_i32()?;
                    let ordinal = input.read_u8()?;
                    let action = *AdminAction::ALL.get(ordinal as usize).ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidData, "Unknown AdminAction ordinal")
                    })?;
                    let params = type_io::read_object_bound(
                        input,
                        &|key| mindustry::content::runtime_context::read_tech_node(
                            &self.logic.world, &self.logic.units, &self.logic.weather.definitions,
                            &self.planets.all, &self.sector_presets.all, key,
                        ),
                    )?;
                    Ok((target, action, params))
                })?;
                let mut params = params.resolve_blocks(&self.logic.world.blocks, Some);
                type_io::resolve_object_content(&mut params, &self.content, &self.logic.world.blocks)?;
                mindustry::io::type_io::bind_team_entries(&mut params, &self.logic.world.team_entries)?;
                let params = mindustry::io::type_io::resolve_object_entities(
                    params,
                    &|position| self.logic.world.build_at(position).map(mindustry::world::Building::object_ref),
                    &|id| self.logic.units.unit_ref(id),
                );
                let actor = self.net.connections.get(&connection).unwrap().player.unwrap();
                let target = self
                    .logic
                    .players
                    .players
                    .get(&target)
                    .filter(|player| player.added)
                    .map(|player| player.id);
                self.with_simulation(|logic, services| {
                    admin_request(logic, services, actor, target, action, &params)
                })?;
                Ok(())
            }
            RpcId::SendChatMessage => {
                let message = packet.read(|input| type_io::read_string(input))?;
                let actor = self.net.connections.get(&connection).unwrap().player.unwrap();
                self.receive_chat_message(actor, message.as_deref())
            }
            RpcId::PingLocation => {
                let (x, y, text) = packet.read(|input| {
                    Ok((
                        input.read_f32()?,
                        input.read_f32()?,
                        type_io::read_string(input)?,
                    ))
                })?;
                let actor = self.net.connections.get(&connection).unwrap().player.unwrap();
                self.net_server.ping_location(
                    &mut self.net,
                    &mut self.logic,
                    Some(actor),
                    Some(self.local_player_id),
                    x,
                    y,
                    text.as_deref(),
                    &self.ui.settings.settings,
                )?;
                self.net.forward_rpc(
                    connection,
                    &location_packet(Some(actor), x, y, text.as_deref())?,
                )
            }
            _ => Err(unhandled_rpc(&packet)),
        }
    }

    pub(super) fn submit_admin_request(
        &mut self,
        target: EntityId,
        action: AdminAction,
        team: Option<TeamId>,
    ) -> io::Result<()> {
        let params = team.map_or(Object::Null, Object::Team);
        if self.net.client() {
            return self
                .net
                .send_rpc(&RpcPacket::new(RpcId::AdminRequest, |out| {
                    out.write_i32(target)?;
                    out.write_u8(action as u8)?;
                    type_io::write_object(out, &params, &|reference| {
                        self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile
                    })
                })?);
        }
        let actor = self.local_player_id;
        if let AdminRequestResult::Trace { player, info } =
            self.with_simulation(|logic, services| {
                admin_request(logic, services, actor, Some(target), action, &params)
            })?
        {
            self.ui
                .traces
                .show(self.logic.players.player(player), &info);
        }
        Ok(())
    }

    pub(super) fn submit_chat_message(&mut self, message: &str) -> io::Result<()> {
        if self.net.client() {
            self.net
                .send_rpc(&RpcPacket::new(RpcId::SendChatMessage, |out| {
                    type_io::write_string(out, Some(message))
                })?)
        } else {
            self.receive_chat_message(self.local_player_id, Some(message))
        }
    }

    fn receive_chat_message(&mut self, actor: EntityId, message: Option<&str>) -> io::Result<()> {
        let script_mouse_world = self.script_mouse_world();
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let mut context = DesktopServerChatContext {
            render: mindustry::core::simulation_events::TileRenderContext {
                blocks: &mut self.blocks, minimap: resources.minimap, regions: resources.regions, viewport,
            },
            registry: &self.content,
            cache: &self.asset_cache,
            chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            player_units: &mut self.player_units,
            planets: &mut self.planets,
            presets: &self.sector_presets,
            tech_tree: &mut self.tech_tree,
            bundle: &self.ui.bundle,
            script_events: self.script_events.clone(),
            script_mouse_world,
            events: self.simulation_events.clone(),
            service: self.service.as_mut(),
            username: &self.os_username,
            console_shown: self.ui.console.shown(),
            local_player: self.local_player_id,
            chat: &mut self.ui.chat,
            audio: crate::native_audio_host::NativeAudioAccess::new(&mut self.audio, &self.disabled_music),
            sound: &mut self.sound,
            client: &mut self.net_client,
            universe: &mut self.universe,
            schematics: &mut self.schematics,
            schematic_errors: &mut self.ui.error_message,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            marker_textures: resources.marker_textures,
            marker_graphics: resources.marker_graphics,
            announcements: self.ui.announcements.clone(),
            placement: self.ui.placement.categories_handle(),
            announcement_text: mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons,
            },
            fog_renderer: &mut self.fog_renderer,
            command_selection: self.input_controller.handler().command_units.clone(),
            cutscene: self.input_controller.handler().cutscene.clone(),
        };
        self.net_server.send_chat_message(
            &mut self.net,
            &mut self.logic,
            actor,
            message,
            &mut self.ui.settings.settings,
            &mut context,
            |server, net, logic, player, text, settings, context| {
                context.fire_chat(server, net, logic, player, text, settings)
            },
            |server, net, logic, player, text, settings, context| {
                let DesktopServerChatContext {
                    registry,
                    cache,
                    chunks,
                    entity_mapping,
                    player_units,
                    planets,
                    presets,
                    chat,
                    audio,
                    ..
                } = context;
                let unlocked = |logic: &Logic, key| {
                    mindustry::content::runtime_context::unlocked_with_tech_node(
                        logic, planets, presets, key,
                    )
                };
                let mut world = NetworkWriteContext {
                    registry: *registry,
                    asset_cache: *cache,
                    custom_chunks: &mut **chunks,
                    entity_mapping: *entity_mapping,
                    player_units: &**player_units,
                    unlocked_with_tech_node: &unlocked,
                };
                server.handle_client_command(
                    net,
                    logic,
                    player,
                    text,
                    settings,
                    |net, logic, connection| {
                        mindustry::core::net_server::send_world_data(
                            net,
                            logic,
                            connection,
                            |logic, player, output| {
                                network_io::write_world(logic, player, output, &mut world)
                            },
                        )
                    },
                    |message| audio.with(|audio| present_command(chat, audio.as_mut(), message)),
                )
            },
            |server, net, logic, message, settings, context| {
                context.audio.with(|audio| present_chat(
                    context.chat,
                    audio.as_mut(),
                    logic,
                    Some(message.formatted.clone()),
                    Some(message.message.clone()),
                    Some(message.sender),
                    true,
                ));
                context.fire_chat(server, net, logic, message.sender, &message.message, settings)
            },
        )?;
        Ok(())
        })
    }

    pub(super) fn submit_location_ping(&mut self, x: f32, y: f32, text: &str) -> io::Result<()> {
        self.submit_location_ping_optional(x, y, Some(text))
    }
    pub(super) fn submit_location_ping_optional(&mut self, x: f32, y: f32, text: Option<&str>) -> io::Result<()> {
        if !self.net.client() {
            self.net_server.ping_location(
                &mut self.net,
                &mut self.logic,
                Some(self.local_player_id),
                Some(self.local_player_id),
                x,
                y,
                text,
                &self.ui.settings.settings,
            )?;
        }
        if self.net.active() {
            self.net.send_rpc(&location_packet(
                (!self.net.client()).then_some(self.local_player_id),
                x,
                y,
                text,
            )?)?;
        }
        Ok(())
    }

    pub(super) fn submit_menu_choice(&mut self, menu_id: i32, option: i32) -> io::Result<()> {
        if self.net.invokes_locally(RpcId::MenuChoose) {
            self.with_network_client(|client, logic, net, context| {
                context.menu_choice(
                    client,
                    logic,
                    net,
                    Some(*context.local_player),
                    menu_id,
                    option,
                )
            })?;
        }
        if self.net.transmits(RpcId::MenuChoose) {
            let player = self.net.server().then_some(self.local_player_id);
            self.net
                .send_rpc(&RpcPacket::new(RpcId::MenuChoose, |out| {
                    if let Some(player) = player {
                        out.write_i32(player)?;
                    }
                    out.write_i32(menu_id)?;
                    out.write_i32(option)
                })?)?;
        }
        Ok(())
    }

    pub(super) fn submit_text_input_result(
        &mut self,
        id: i32,
        text: Option<&str>,
    ) -> io::Result<()> {
        if self.net.invokes_locally(RpcId::TextInputResult) {
            self.with_network_client(|client, logic, net, context| {
                context.text_input_result(client, logic, net, Some(*context.local_player), id, text)
            })?;
        }
        if self.net.transmits(RpcId::TextInputResult) {
            let player = self.net.server().then_some(self.local_player_id);
            self.net
                .send_rpc(&RpcPacket::new(RpcId::TextInputResult, |out| {
                    if let Some(player) = player {
                        out.write_i32(player)?;
                    }
                    out.write_i32(id)?;
                    type_io::write_string(out, text)
                })?)?;
        }
        Ok(())
    }

    pub(super) fn submit_menu_builder_choice(
        &mut self,
        id: i32,
        result: &MenuResult,
    ) -> io::Result<()> {
        if self.net.invokes_locally(RpcId::MenuBuilderChoose) {
            self.with_network_client(|client, logic, net, context| {
                context.menu_builder_choice(
                    client,
                    logic,
                    net,
                    Some(*context.local_player),
                    id,
                    result,
                )
            })?;
        }
        if self.net.transmits(RpcId::MenuBuilderChoose) {
            let player = self.net.server().then_some(self.local_player_id);
            self.net
                .send_rpc(&RpcPacket::new(RpcId::MenuBuilderChoose, |out| {
                    if let Some(player) = player {
                        out.write_i32(player)?;
                    }
                    out.write_i32(id)?;
                    result.write(out)
                })?)?;
        }
        Ok(())
    }
}

enum WorldRequest {
    Initial,
    Assets(Vec<i16>),
    Requested,
}

fn admin_request(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    actor: EntityId,
    target: Option<EntityId>,
    action: AdminAction,
    params: &Object,
) -> io::Result<AdminRequestResult> {
    let RuntimeServices {
        script_events,
        script_tech_tree,
        script_mouse_world,
        sound,
        logic_text,
        marker_textures,
        marker_graphics,
        announcements,
        placement,
        announcement_text,
        events,
        net,
        net_server,
        net_client,
        planets,
        presets,
        universe,
        schematics,
        schematic_errors,
        registry,
        settings,
        service,
        achievement,
        regions,
        blocks,
        fog_renderer,
        minimap,
        player_units,
        local_player_id,
        command_selection,
        cutscene,
        headless,
        effect_viewport,
    } = services;
    net_server.admin_request(
        net,
        logic,
        actor,
        target,
        action,
        params,
        |server, net, logic| {
            let mut services = RuntimeServices {
                script_events: script_events.clone(),
                script_tech_tree: *script_tech_tree,
                script_mouse_world: *script_mouse_world,
                sound: sound.as_mut().map(|sound| &mut **sound as &mut dyn mindustry::audio::playback::SoundPlayback),
                logic_text: *logic_text,
                marker_textures: *marker_textures,
                marker_graphics: match &mut *marker_graphics {
                    Some(graphics) => Some(&mut **graphics), None => None,
                },
            announcements: announcements.clone(),
                placement: placement.clone(),
                announcement_text: *announcement_text,
                events: events.clone(),
                net,
                net_server: server,
                net_client: net_client.as_deref_mut(),
                planets: &mut **planets,
                presets: *presets,
                universe: &mut **universe,
                schematics: schematics.as_deref_mut(),
                schematic_errors: schematic_errors.as_deref_mut(),
                registry: *registry,
                settings: &mut **settings,
                service: service.as_deref_mut(),
                achievement: mindustry::service::AchievementContext {
                    console_shown: achievement.console_shown,
                    username: achievement.username,
                },
                regions: *regions,
                blocks: blocks.as_deref_mut(),
                fog_renderer: fog_renderer.as_deref_mut(),
                minimap: minimap.as_mut().map(|minimap| &mut **minimap as &mut dyn mindustry::graphics::minimap_renderer::MinimapMutation),
                player_units: &mut **player_units,
                local_player_id: *local_player_id,
                command_selection: command_selection.clone(),
                cutscene: cutscene.clone(),
                headless: *headless,
                effect_viewport: *effect_viewport,
            };
            logic.skip_wave(&mut services)
        },
    )
}

fn present_chat(
    chat: &mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: Option<&mut NativeAudio>,
    logic: &mut Logic,
    formatted: Option<String>,
    raw: Option<String>,
    sender: Option<EntityId>,
    play_sound: bool,
) {
    if let Some(message) = formatted {
        chat.add_message(message);
    }
    if play_sound {
        if let Some(audio) = audio {
            audio.play_ui("uiChat");
        }
    }
    if let (Some(sender), Some(raw)) = (sender, raw) {
        if let Some(player) = logic.players.players.get_mut(&sender) {
            player.last_text = raw;
            player.text_fade_time = 1.0;
        }
    }
}

fn present_command(
    chat: &mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: Option<&mut NativeAudio>,
    message: mindustry::net::client_commands::LocalCommandMessage,
) {
    // Player.sendMessage's local branch adds text only; the vote broadcast's
    // Call.sendMessage branch additionally plays uiChat, with no player bubble.
    chat.add_message(message.formatted);
    if message.play_sound {
        if let Some(audio) = audio {
            audio.play_ui("uiChat");
        }
    }
}

/// Both native server and client dispatch reach the generated input-call reader.
/// It owns caller decoding, the original body, then the schema's reliable forward.
fn receive_building_control_rpc(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
    controlled_type: Option<&mut Option<mindustry::ctype::ContentRef>>,
) -> io::Result<()> {
    let mut frame = UnitFrameContext {
        event_owners: mindustry::core::simulation_events::EventOwners::default(),
        detached_turrets: Vec::new(),
        weather: &mut logic.weather,
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    mindustry::net::building_control_calls::read_call(
        &mut frame, &mut logic.world, &mut logic.units, &mut logic.combat,
        connection, packet, controlled_type,
    )
}

fn receive_input_rpc(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let mut frame = UnitFrameContext {
        event_owners: mindustry::core::simulation_events::EventOwners::default(),
        detached_turrets: Vec::new(),
        weather: &mut logic.weather,
        state: &mut logic.state,
        paths: &mut logic.pathfinder,
        fog: &mut logic.fog,
        players: &mut logic.players,
        effects: &mut logic.effects,
        spawner: &mut logic.spawner,
        unit_physics: &mut logic.physics,
        services,
    };
    mindustry::net::input_calls::read_input_call(
        &mut frame,
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        connection,
        packet,
        &|key, world, units, frame| {
            mindustry::content::runtime_context::read_tech_node(
                world, units, &frame.weather.definitions, frame.services.planets, frame.services.presets, key,
            )
        },
    )
}

fn receive_client_rpc(
    client: &mut NetClient,
    logic: &mut Logic,
    net: &mut Net,
    packet: RpcPacket,
    context: &mut DesktopClientContext<'_>,
) -> io::Result<()> {
    context.pending_actions.extend(
        context
            .ui
            .menus
            .update(net.active(), net.client(), logic.state.is_game())
            .into_iter()
            .map(ClientUiAction::Menu),
    );
    match packet.id {
        RpcId::Effect | RpcId::Effect2 | RpcId::EffectReliable => {
            context.with_services(client, logic, net, |logic, services| {
                let (effect, x, y, rotation, color, data) = packet.read(|input| {
                    let effect = input.read_u16()?;
                    let x = input.read_f32()?;
                    let y = input.read_f32()?;
                    let rotation = input.read_f32()?;
                    let color = type_io::read_color(input)?;
                    let data = if packet.id == RpcId::Effect2 {
                        type_io::read_object_net(
                            input, &logic.world, &logic.units, services.registry,
                            &|key| mindustry::content::runtime_context::read_tech_node(
                                &logic.world, &logic.units, &logic.weather.definitions,
                                services.planets, services.presets, key,
                            ),
                        )?
                    } else {
                        Object::Null
                    };
                    Ok((effect, x, y, rotation, color, data))
                })?;
                mindustry::net::effect_calls::receive_effect(
                    logic, services, effect, x, y, rotation, color, data,
                );
                Ok(())
            })?;
        }
        RpcId::Sound => {
            context.with_services(client, logic, net, |logic, services| {
                let (sound, volume, pitch, pan) = packet.read(|input| {
                    let sound = services.logic_sound_id(i32::from(input.read_i16()?));
                    Ok((sound, input.read_f32()?, input.read_f32()?, input.read_f32()?))
                })?;
                mindustry::net::audio_calls::sound(
                    &mut logic.world.rng, services, sound, volume, pitch, pan,
                );
                Ok(())
            })?;
        }
        RpcId::SoundAt => {
            context.with_services(client, logic, net, |logic, services| {
                let (sound, x, y, volume, pitch) = packet.read(|input| {
                    let sound = services.logic_sound_id(i32::from(input.read_i16()?));
                    Ok((sound, input.read_f32()?, input.read_f32()?, input.read_f32()?, input.read_f32()?))
                })?;
                mindustry::net::audio_calls::sound_at(
                    &mut logic.world.rng, services, sound, x, y, volume, pitch,
                );
                Ok(())
            })?;
        }
        RpcId::PlayMusic => {
            let (music_name, interrupt) = packet.read(|input| {
                Ok((type_io::read_string_utf16(input)?, input.read_bool()?))
            })?;
            context.with_services(client, logic, net, |logic, services| {
                let rule_music_volume = logic.state.rules.borrow().music_volume;
                mindustry::net::audio_calls::play_music(
                    &mut logic.world.rng, services, music_name.as_deref(),
                    interrupt, rule_music_volume,
                );
                Ok(())
            })?;
        }
        RpcId::SetHudText | RpcId::SetHudTextReliable => {
            let message = packet.read(|read| type_io::read_string(read))?;
            mindustry::net::hud_calls::set_hud_text(&mut context.ui.hud, message);
        }
        RpcId::HideHudText => {
            packet.read(|_| Ok(()))?;
            mindustry::net::hud_calls::hide_hud_text(&mut context.ui.hud);
        }
        RpcId::Announce => {
            let message = packet.read(|read| type_io::read_string(read))?;
            context.native.as_deref_mut().unwrap().renderer.with_marker_resources(|resources| {
                mindustry::net::hud_calls::announce(
                    &context.ui.announcements, message,
                    mindustry::ui::announcements::AnnouncementText {
                        bundle: &context.ui.bundle, layout: resources.layout, icons: resources.icons,
                    },
                );
            });
        }
        RpcId::CreateMarker | RpcId::RemoveMarker | RpcId::UpdateMarker
        | RpcId::UpdateMarkerText | RpcId::UpdateMarkerTexture => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::logic_media_calls::read_marker_call(logic, services, &packet)
            })?;
        }
        RpcId::SetFlag => {
            let (flag, add) = packet.read(|input| {
                Ok((type_io::read_string(input)?, input.read_bool()?))
            })?;
            mindustry::net::logic_media_calls::set_flag_body(&logic.state.rules.borrow(), flag, add)?;
        }
        RpcId::InfoPopup | RpcId::InfoPopup2
        | RpcId::InfoPopupReliable | RpcId::InfoPopupReliable2 => {
            context.with_services(client, logic, net, |_, services| {
                mindustry::net::hud_calls::read_info_popup(&packet, services)
            })?;
        }
        RpcId::InfoToast => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::hud_calls::read_info_toast(&packet, logic.state.is_menu(), services)
            })?;
        }
        RpcId::WarningToast => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::hud_calls::read_warning_toast(&packet, logic, services)
            })?;
        }
        RpcId::SyncVariable => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::logic_media_calls::read_sync_variable(logic, services, &packet)
            })?;
        }
        RpcId::ClientPacketReliable | RpcId::ClientPacketUnreliable => {
            let (packet_type, contents) = packet.read(|input| {
                Ok((type_io::read_string(input)?, type_io::read_string(input)?))
            })?;
            client.client_packet(
                logic, net,
                mindustry::net::custom_packet_calls::packet_key(packet_type.as_deref())?,
                contents.as_deref(),
            )?;
        }
        RpcId::ClientBinaryPacketReliable | RpcId::ClientBinaryPacketUnreliable => {
            let (packet_type, contents) = packet.read(|input| {
                Ok((type_io::read_string(input)?, type_io::read_bytes(input)?))
            })?;
            client.client_binary_packet(
                logic, net,
                mindustry::net::custom_packet_calls::packet_key(packet_type.as_deref())?,
                contents,
            )?;
        }
        RpcId::DebugStatusClient | RpcId::DebugStatusClientUnreliable => {
            let (value, last_snapshot) = packet.read(|input| {
                Ok((input.read_i32()?, input.read_i32()?))
            })?;
            eprintln!(
                "[{}] Debug status received. disconnected = {}, connected = {}, added = {}, begunConnecting = {} lastClientSnapshot = {}",
                if packet.id == RpcId::DebugStatusClient { "RELIABLE" } else { "UNRELIABLE" },
                value & 1 != 0, value & 2 != 0, value & 4 != 0, value & 8 != 0, last_snapshot,
            );
        }
        RpcId::SectorCapture => {
            packet.read(|_| Ok(()))?;
            context.sector_capture(client, logic, net)?;
        }
        RpcId::ClearObjectives => {
            packet.read(|_| Ok(()))?;
            logic.state.rules.borrow_mut().objectives.clear();
        }
        RpcId::SetMapArea => {
            context.with_frame(client, logic, net, |world, units, _, frame| {
                mindustry::net::map_area_calls::read_set_map_area(world, units, frame, &packet)
            })?;
        }
        RpcId::FillTileBlocks
        | RpcId::FillTileFloors
        | RpcId::FillTileOverlays
        | RpcId::SetTileBlocks
        | RpcId::SetTileFloors
        | RpcId::SetTileOverlays => {
            context.with_editor_services(client, logic, net, |logic, services, editor| {
                mindustry::net::tile_calls::read_bulk_tiles(editor, logic, services, &packet)
            })?;
        }
        RpcId::SetTeams => {
            let (positions, team) = packet.read(|input| {
                Ok((type_io::read_ints(input)?, input.read_u8()?))
            })?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                let mut access = mindustry::entities::UnitCombatAccess::new(units);
                mindustry::world::blocks::power::team_change::set_teams_runtime(
                    world, combat, &mut access, frame, Some(&positions), team,
                )
            })?;
        }
        RpcId::DestroyPayload => {
            let building = packet.read(|input| {
                Ok(logic.world.current_build_ref(input.read_i32()?))
            })?;
            if let Some(building) = building {
                context.with_frame(client, logic, net, |world, units, combat, frame| {
                    units.destroy_building_unit_payload(world, combat, frame, &building)
                })?;
            }
        }
        RpcId::SetTile | RpcId::RemoveTile | RpcId::SetFloor | RpcId::SetOverlay
        | RpcId::SetTeam | RpcId::BuildDestroyed => {
            context.with_editor_services(client, logic, net, |logic, services, editor| {
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                let mut access = mindustry::entities::UnitCombatAccess::new(&mut logic.units);
                mindustry::net::tile_calls::read_single_tile(
                    editor,
                    &mut logic.world,
                    &mut logic.combat,
                    &mut access,
                    &mut frame,
                    &packet,
                )
            })?;
        }
        RpcId::SpawnEffect => {
            let (x, y, rotation, unit_type) = packet.read(|input| {
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                let rotation = input.read_f32()?;
                // TypeIO.readUnitType binds the current content at delivery;
                // ContentLoader.getByID returns null for an absent ordinal.
                let unit_type = logic.units.unit_types.get(&input.read_i16()?).map(|definition| definition.reference());
                Ok((x, y, rotation, unit_type))
            })?;
            context.with_frame(client, logic, net, |world, _, _, frame| {
                mindustry::ai::WaveSpawner::emit_spawn_effect(world, frame, x, y, rotation, unit_type);
                Ok(())
            })?;
        }
        RpcId::Menu | RpcId::FollowUpMenu => {
            let (id, title, message, options) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    type_io::read_string(input)?,
                    type_io::read_string(input)?,
                    type_io::read_string_array(input)?,
                ))
            })?;
            if packet.id == RpcId::Menu {
                context.ui.menus.menu(id, title, message, Some(options));
            } else {
                context
                    .ui
                    .menus
                    .follow_up_menu(id, title, message, Some(options));
            }
        }
        RpcId::HideFollowUpMenu => context
            .ui
            .menus
            .hide_follow_up_menu(packet.read(|input| input.read_i32())?),
        RpcId::MenuBuilder => {
            let builder = packet.read(|input| {
                Ok(MenuBuilder {
                    id: input.read_i32()?,
                    token: input.read_i64()?,
                    title: type_io::read_string(input)?,
                    hide_on_click: input.read_bool()?,
                    hide_existing: input.read_bool()?,
                    fill_screen: input.read_bool()?,
                    ui: NodeBuilder::read(input)?,
                })
            })?;
            context.pending_actions.extend(
                context
                    .ui
                    .menus
                    .menu_builder(builder)
                    .into_iter()
                    .map(ClientUiAction::Menu),
            );
        }
        RpcId::MenuBuilderUpdate => {
            let (id, table, builder) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    type_io::read_string(input)?,
                    NodeBuilder::read(input)?,
                ))
            })?;
            let table = table.ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::InvalidData,
                    "MenuBuilderUpdate.tableId is null",
                )
            })?;
            context.ui.menus.menu_builder_update(id, &table, &builder);
        }
        RpcId::HideMenuBuilder => {
            let id = packet.read(|input| input.read_i32())?;
            context.pending_actions.extend(
                context
                    .ui
                    .menus
                    .hide_menu_builder(id)
                    .into_iter()
                    .map(ClientUiAction::Menu),
            );
        }
        RpcId::TextInput | RpcId::TextInput2 => {
            let (id, title, message, length, default, numeric, allow_empty) =
                packet.read(|input| {
                    let id = input.read_i32()?;
                    let title = type_io::read_string(input)?;
                    let message = type_io::read_string(input)?;
                    let length = input.read_i32()?;
                    let default = type_io::read_string(input)?;
                    let numeric = input.read_bool()?;
                    let allow_empty = packet.id == RpcId::TextInput2 && input.read_bool()?;
                    Ok((id, title, message, length, default, numeric, allow_empty))
                })?;
            context
                .ui
                .menus
                .text_input(id, title, message, length, default, numeric, allow_empty);
        }
        RpcId::OpenURI => context.ui.menus.open_uri(
            packet.read(|input| type_io::read_string(input))?,
            &context.ui.bundle,
        ),
        RpcId::CopyToClipboard => context.ui.menus.copy_to_clipboard(
            packet.read(|input| type_io::read_string(input))?,
            &context.ui.bundle,
        ),
        RpcId::MenuChoose => {
            let (actor, id, option) = packet
                .read(|input| Ok((input.read_i32()?, input.read_i32()?, input.read_i32()?)))?;
            let actor = logic
                .players
                .players
                .get(&actor)
                .filter(|player| player.added)
                .map(|player| player.id);
            context.menu_choice(client, logic, net, actor, id, option)?;
        }
        RpcId::TextInputResult => {
            let (actor, id, text) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    input.read_i32()?,
                    type_io::read_string(input)?,
                ))
            })?;
            let actor = logic
                .players
                .players
                .get(&actor)
                .filter(|player| player.added)
                .map(|player| player.id);
            context.text_input_result(client, logic, net, actor, id, text.as_deref())?;
        }
        RpcId::MenuBuilderChoose => {
            let (actor, id, mut result) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    input.read_i32()?,
                    MenuResult::read(input)?,
                ))
            })?;
            let actor = logic
                .players
                .players
                .get(&actor)
                .filter(|player| player.added)
                .map(|player| player.id);
            context.menu_builder_choice(client, logic, net, actor, id, &mut result)?;
        }
        RpcId::Connect => {
            let (ip, port) =
                packet.read(|input| Ok((type_io::read_string(input)?, input.read_i32()?)))?;
            let ip =
                ip.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Connect.ip is null"))?;
            if ip.starts_with("steam:") || ip.starts_with("steamserver:") {
                return Ok(());
            }
            client.disconnect_quietly(net)?;
            context.reset_world(client, logic, net)?;
            context.pending_actions.extend(
                context
                    .ui
                    .join
                    .connect_to(ip, port, &context.ui.bundle)
                    .into_iter()
                    .map(ClientUiAction::Join),
            );
        }
        RpcId::EntitySnapshot => {
            if let Err(error) = context.with_services(client, logic, net, |logic, services| {
                mindustry::net::snapshot::read_entity_snapshot(logic, &packet, services)
            }) {
                eprintln!("[NetClient] Error reading entity snapshot: {error}");
            }
        }
        RpcId::StateSnapshot => {
            let item_count = logic.world.items.len();
            if let Err(error) = context.with_services(client, logic, net, |logic, services| {
                mindustry::core::net_client::state_snapshot(logic, &packet, services, item_count)
            }) {
                eprintln!("[NetClient] Error reading state snapshot: {error}");
            }
        }
        RpcId::BlockSnapshot => {
            let header = mindustry::io::save_runtime::content_header(&*context.registry);
            let time = logic.time.time;
            if let Err(error) = context.with_services(client, logic, net, |logic, services| {
                let registry = services.registry;
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                let mut entities = mindustry::io::map_io::MapEntityContext {
                    units: &mut logic.units,
                    combat: &mut logic.combat,
                    lifecycle: &mut frame,
                    header: &header,
                    time,
                    read_buildings: None,
                };
                // blockSnapshot has no NetClient-owned state. The real client
                // remains borrowed by services for synchronous read callbacks.
                NetClient::block_snapshot(&mut logic.world, registry, &header, &packet, &mut entities)
            }) {
                eprintln!("[NetClient] Error reading block snapshot: {error}");
            }
        }
        RpcId::PingResponse => client.ping_response(packet.read(|input| input.read_i64())?),
        RpcId::HiddenSnapshot => {
            let ids = packet.read(|input| type_io::read_int_seq(input))?;
            context.with_services(client, logic, net, |logic, services| {
                NetClient::hidden_snapshot(logic, &ids, services);
                Ok(())
            })?;
        }
        RpcId::ClientPlanSnapshotReceived => {
            client.client_plan_snapshot_received(logic, &packet, context.registry)?
        }
        RpcId::SetRules => client.apply_rules(logic, &packet, context.registry, mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&context.native.as_ref().unwrap().renderer))?,
        RpcId::SetRule => {
            let (rule, json_data) = packet.read(|input| {
                Ok((type_io::read_string(input)?, type_io::read_string(input)?))
            })?;
            let result = match (rule.as_deref(), json_data.as_deref()) {
                (Some(rule), Some(json_data)) => mindustry::net::rule_calls::set_rule(
                    &mut logic.state.rules.borrow_mut(), rule, json_data, context.registry,
                    &mindustry::io::json_io::JsonReadContext {
                        building: &|position| logic.world.current_build_ref(position),
                        marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                            &context.native.as_ref().unwrap().renderer,
                        ),
                        unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal,
                    },
                ),
                _ => Err(io::Error::new(io::ErrorKind::InvalidData, "Null SetRule argument")),
            };
            // NetClient.setRule catches field/JSON errors and reports them locally.
            if let Err(error) = result {
                eprintln!("Failed to read rule: {error}");
            }
        }
        RpcId::SetObjectives => {
            let objectives = packet.read(|input| type_io::read_objectives(
                input, context.registry,
                &mindustry::io::json_io::JsonReadContext {
                    building: &|position| logic.world.current_build_ref(position),
                    marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                        &context.native.as_ref().unwrap().renderer,
                    ),
                    unit_internal: &|reference| logic.units.resolve_unit_type(reference).internal,
                },
            ))?;
            mindustry::net::rule_calls::set_objectives(
                &mut logic.state.rules.borrow_mut(), objectives,
            );
        }
        RpcId::GameOver => {
            let winner = packet.read(|input| input.read_u8())?;
            client.game_over(logic, *context.local_player, winner, |delay, winner| {
                context.restart_tasks.run(delay, winner)
            });
        }
        RpcId::UpdateGameOver => client.update_game_over(
            logic,
            Some(*context.local_player),
            false,
            packet.read(|input| input.read_u8())?,
        ),
        RpcId::Researched => {
            use mindustry::ctype::{ContentKey, ContentType};

            let (content_type, id) = packet.read(|input| type_io::read_content(input))?;
            // ContentLoader.getByID may return null. Logic.researched accepts only UnlockableContent.
            if id as usize >= context.registry.count(content_type)
                || !matches!(content_type,
                    ContentType::Item | ContentType::Block | ContentType::Liquid
                    | ContentType::Status | ContentType::Unit | ContentType::Weather
                    | ContentType::Sector | ContentType::Planet | ContentType::Team)
            {
                return Ok(());
            }
            let content = context.registry.value(ContentKey { content_type, id });
            let was = mindustry::content::runtime_context::unlockable_content_value(
                &logic.world, &logic.units, &logic.weather.definitions,
                context.planets, context.presets, &content,
            ).unlocked_now_host_rules(
                logic.state.is_campaign(), net.client(), &logic.state.rules.borrow().researched,
            );
            logic.state.rules.borrow().researched.insert(content.clone());
            if !was {
                let mut event = mindustry::game::event_type::UnlockEvent::new(content);
                context.with_frame(client, logic, net, |world, units, combat, frame| {
                    frame.fire_combat_event(world, units, combat, &mut event, None, None, None)
                })?;
            }
        }
        RpcId::PlayerDisconnect => {
            client.player_disconnect(logic, packet.read(|input| input.read_i32())?)?
        }
        RpcId::UnitDeath | RpcId::UnitDestroy => {
            let id = packet.read(|input| input.read_i32())?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                if packet.id == RpcId::UnitDeath {
                    mindustry::core::net_client::unit_death(world, units, combat, frame, id)
                } else {
                    mindustry::core::net_client::unit_destroy(world, units, combat, frame, id)
                }
            })?;
        }
        RpcId::CompleteObjective => {
            let index = packet.read(|input| input.read_i32())?;
            let delta = logic.time.delta;
            let error = context.with_services(client, logic, net, |logic, services| {
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                mindustry::game::objective_runtime::complete_objective_body(
                    &mut logic.world, &mut logic.units, &mut logic.combat, &mut frame,
                    index, delta,
                )
            })?;
            if let Some(error) = error { eprintln!("[ObjectiveScript] {error}"); }
        }
        RpcId::CreateWeather => {
            let (weather, intensity, duration, wind_x, wind_y) = packet.read(|input| {
                let weather = logic.weather.current_reference(input.read_i16()?);
                Ok((weather, input.read_f32()?, input.read_f32()?, input.read_f32()?, input.read_f32()?))
            })?;
            mindustry::net::weather_calls::create_weather_body(
                &mut logic.world, weather.unwrap(), intensity, duration, wind_x, wind_y,
            );
        }
        RpcId::CreateBullet => {
            let spawn = packet.read(|input| {
                let mut spawn = mindustry::entities::BulletSpawn::new(
                    input.read_i16()?,
                    input.read_u8()?,
                    input.read_f32()?,
                    input.read_f32()?,
                    input.read_f32()?,
                );
                spawn.damage = input.read_f32()?;
                spawn.velocity_scale = input.read_f32()?;
                spawn.lifetime_scale = input.read_f32()?;
                Ok(spawn)
            })?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                combat.execute_create_bullet_body(
                    world,
                    spawn,
                    &mut mindustry::entities::UnitCombatAccess::new(units),
                    frame,
                )
            })?;
        }
        RpcId::LandingPadLanded => {
            let position = packet.read(|input| input.read_i32())?;
            context.with_frame(client, logic, net, |world, _, combat, frame| {
                mindustry::world::blocks::campaign::landing_runtime::landed(
                    world,
                    combat,
                    frame,
                    (position != -1).then_some(position),
                )
            })?;
        }
        RpcId::PlayerSpawn => {
            let (position, player) =
                packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
            let player = match logic.world.sync_entities.get_by_id(player) {
                Some(mindustry::entities::sync_group::SyncEntity::Player(player)) => Some(player),
                _ => None,
            };
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::world::blocks::storage::CoreBlock::player_spawn(
                    world,
                    units,
                    combat,
                    frame,
                    (position != -1).then_some(position),
                    player.as_ref(),
                )
            })?;
        }
        RpcId::BuildingControlSelect | RpcId::UnitBuildingControlSelect => {
            context.with_input_services(client, logic, net, |logic, services, input| {
                receive_building_control_rpc(
                    logic, services, None, &packet, Some(&mut input.controlled_type),
                )
            })?;
        }
        RpcId::UnitBlockSpawn => {
            let position = packet.read(|input| input.read_i32())?;
            mindustry::world::blocks::units::UnitDefinition::unit_block_spawned(
                &mut logic.world,
                &mut logic.units,
                (position != -1).then_some(position),
            );
        }
        RpcId::AssemblerDroneSpawned => {
            let (position, id) = packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
            context.with_frame(client, logic, net, |world, _, _, frame| {
                mindustry::world::blocks::units::UnitDefinition::assembler_drone_spawned(
                    world, frame, (position != -1).then_some(position), id,
                );
                Ok(())
            })?;
        }
        RpcId::AssemblerUnitSpawned => {
            let position = packet.read(|input| input.read_i32())?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::world::blocks::units::UnitDefinition::assembler_unit_spawned(
                    world, units, combat, frame, (position != -1).then_some(position),
                )
                .map(|_| ())
                .map_err(io::Error::other)
            })?;
        }
        RpcId::UnitTetherBlockSpawned => {
            let (position, id) = packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
            context.with_frame(client, logic, net, |world, _, _, frame| {
                mindustry::world::blocks::units::CargoRuntime::unit_tether_block_spawned(
                    world, frame, (position != -1).then_some(position), id,
                );
                Ok(())
            })?;
        }
        id if mindustry::net::input_calls::handles(id) => {
            context.with_services(client, logic, net, |logic, services| {
                receive_input_rpc(logic, services, None, &packet)
            })?;
        }
        RpcId::LogicExplosion => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::logic_calls::read_logic_explosion(
                    world, units, combat, frame, &packet,
                )
            })?;
        }
        id if mindustry::net::item_transfer_calls::handles(id) => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::item_transfer_calls::read_call(
                    world, units, combat, frame, &packet,
                )
            })?;
        }
        id if mindustry::net::construction_calls::handles(id) => {
            // Weather definitions stay borrowed from this same Logic while its
            // simulation fields are split for the synchronous construction body.
            context.with_services(client, logic, net, |logic, services| {
                let mut frame = UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                mindustry::net::construction_calls::read_call(
                    &mut logic.world, &mut logic.units, &mut logic.combat,
                    &mut frame, &packet,
                    &|key, world, units, frame| {
                        mindustry::content::runtime_context::read_tech_node(
                            world, units, &frame.weather.definitions, frame.services.planets, frame.services.presets, key,
                        )
                    },
                )
            })?;
        }
        RpcId::UnitSpawn => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::snapshot::read_unit_spawn(logic, &packet, services)
            })?;
        }
        RpcId::RemoveWorldLabel => {
            let id = packet.read(|input| input.read_i32())?;
            let mut label_context = mindustry::net::world_label_context::NetworkWorldLabelContext {
                net,
                client: Some(client),
            };
            mindustry::entities::world_labels::WorldLabels::remove_from_rpc(
                &mut logic.world,
                id,
                &mut label_context,
            );
        }
        RpcId::UnitDespawn | RpcId::UnitSafeDeath | RpcId::UnitCapDeath | RpcId::UnitEnvDeath => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::core::net_client::unit_lifecycle_rpc(
                    world, units, combat, frame, &packet,
                )
            })?;
        }
        RpcId::BuildHealthUpdate => client
            .build_health_update(logic, &packet.read(|input| type_io::read_int_seq(input))?)?,
        RpcId::SetPosition => {
            let (x, y) = packet.read(|input| Ok((input.read_f32()?, input.read_f32()?)))?;
            client.set_position(logic, *context.local_player, x, y);
        }
        RpcId::SetCameraPosition => {
            let (x, y) = packet.read(|input| Ok((input.read_f32()?, input.read_f32()?)))?;
            context.camera.x = x;
            context.camera.y = y;
        }
        RpcId::PingLocation => {
            let (actor, x, y, text) = packet.read(|input| {
                Ok((
                    input.read_i32()?,
                    input.read_f32()?,
                    input.read_f32()?,
                    type_io::read_string(input)?,
                ))
            })?;
            mindustry::core::net_client::ping_location(
                logic,
                (actor != -1).then_some(actor),
                Some(*context.local_player),
                x,
                y,
                text.as_deref(),
            );
        }
        RpcId::SendMessage => {
            context.message(
                client,
                logic,
                net,
                packet.read(|input| type_io::read_string(input))?,
                None,
                None,
            )?;
        }
        RpcId::SendMessage2 => {
            let (formatted, raw, sender) = packet.read(|input| {
                Ok((
                    type_io::read_string(input)?,
                    type_io::read_string(input)?,
                    input.read_i32()?,
                ))
            })?;
            context.message(
                client,
                logic,
                net,
                formatted,
                raw,
                (sender != -1).then_some(sender),
            )?;
        }
        RpcId::InfoMessage => {
            if let Some(message) = packet.read(|input| type_io::read_string(input))? {
                context.ui.show_info(message);
            }
        }
        RpcId::Label
        | RpcId::Label2
        | RpcId::Label3
        | RpcId::LabelReliable
        | RpcId::LabelReliable2
        | RpcId::LabelReliable3 => {
            use mindustry::entities::comp::world_label_comp::WorldLabel;
            let (message, id, duration, x, y, flags) = packet.read(|input| {
                let message = type_io::read_string(input)?;
                let id = if matches!(packet.id, RpcId::Label | RpcId::LabelReliable) {
                    -1
                } else {
                    input.read_i32()?
                };
                let duration = input.read_f32()?;
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                let flags = if matches!(packet.id, RpcId::Label3 | RpcId::LabelReliable3) {
                    input.read_i32()?
                } else {
                    i32::from(
                        WorldLabel::FLAG_BACKGROUND
                            | WorldLabel::FLAG_AUTOSCALE
                            | WorldLabel::FLAG_OUTLINE,
                    )
                };
                Ok((message, id, duration, x, y, flags))
            })?;
            context.ui.show_label(
                &mut logic.world,
                message.as_deref(),
                id,
                duration,
                x,
                y,
                flags,
                &mut mindustry::net::world_label_context::NetworkWorldLabelContext {
                    net,
                    client: Some(client),
                },
            );
        }
        RpcId::TraceInfo => {
            let (player, info) = packet.read(read_trace)?;
            if let Some(player) = logic
                .players
                .players
                .get(&player)
                .filter(|player| player.added)
            {
                context.ui.traces.show(player, &info);
            }
        }
        RpcId::Kick => {
            let reason = packet.read(|input| type_io::read_string(input))?;
            client.disconnect_quietly(net)?;
            context.reset_world(client, logic, net)?;
            context.ui.loading.hide();
            context.ui.join.connection_cancelled();
            // Arc Label.setTextInternal treats a null string as empty.
            context.ui.full_text.show("@disconnect", reason.unwrap_or_default());
        }
        RpcId::Kick2 => {
            let reason = packet.read(|input| {
                let ordinal = input.read_u8()?;
                KickReason::ALL
                    .get(ordinal as usize)
                    .copied()
                    .ok_or_else(|| {
                        io::Error::new(io::ErrorKind::InvalidData, "Unknown KickReason ordinal")
                    })
            })?;
            client.disconnect_quietly(net)?;
            context.reset_world(client, logic, net)?;
            if reason == KickReason::ServerRestarting {
                if context.ui.join.reconnect() {
                    context.loading.show(&context.ui.loading, "@reconnecting");
                }
                return Ok(());
            }
            context.ui.join.connection_cancelled();
            context.ui.loading.hide();
            if !reason.quiet() {
                let title = format!("@{}", reason.text_key());
                if let Some(text) = context.ui.bundle.get(&reason.extra_text_key()) {
                    context.ui.full_text.show(title, text);
                } else {
                    context.ui.full_text.show("@disconnect", title);
                }
            }
        }
        RpcId::WorldDataBegin => {
            packet.read(|_| Ok(()))?;
            context.with_services(client, logic, net, |logic, services| {
                logic.clear_groups(services)
            })?;
            context.reset_world(client, logic, net)?;
            client.world_data_begin(net);
            context.loading.show(&context.ui.loading, "@connecting.establish");
        }
        _ => return Err(unhandled_rpc(&packet)),
    }
    Ok(())
}

fn read_trace(input: &mut Reads<&[u8]>) -> io::Result<(EntityId, TraceInfo)> {
    let player = input.read_i32()?;
    Ok((
        player,
        TraceInfo {
            ip: type_io::read_string(input)?.unwrap_or_else(|| "null".into()),
            uuid: type_io::read_string(input)?.unwrap_or_else(|| "null".into()),
            locale: type_io::read_string(input)?.unwrap_or_else(|| "null".into()),
            modded: input.read_bool()?,
            mobile: input.read_bool()?,
            times_joined: input.read_i32()?,
            times_kicked: input.read_i32()?,
            ips: type_io::read_strings(input)?
                .into_iter()
                .map(|s| s.unwrap_or_else(|| "null".into()))
                .collect(),
            names: type_io::read_strings(input)?
                .into_iter()
                .map(|s| s.unwrap_or_else(|| "null".into()))
                .collect(),
        },
    ))
}

fn location_packet(
    player: Option<EntityId>,
    x: f32,
    y: f32,
    text: Option<&str>,
) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::PingLocation, |out| {
        if let Some(player) = player {
            out.write_i32(player)?;
        }
        out.write_f32(x)?;
        out.write_f32(y)?;
        type_io::write_string(out, text)
    })
}

fn unhandled_rpc(packet: &RpcPacket) -> io::Error {
    io::Error::new(
        io::ErrorKind::Unsupported,
        format!(
            "No native receiver for {} ({})",
            packet.schema().signature,
            packet.schema().source
        ),
    )
}

// Source: Arc/arc-core/src/arc/util/Strings.java:formatByteCount
fn format_bytes(bytes: i32) -> String {
    if -1000 < bytes && bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut bytes = i64::from(bytes);
    let mut unit = 0;
    while bytes <= -999_950 || bytes >= 999_950 {
        bytes /= 1000;
        unit += 1;
    }
    format!(
        "{:.1} {}B",
        bytes as f64 / 1000.0,
        ['k', 'M', 'G', 'T', 'P', 'E'][unit]
    )
}

// Time.runTask delegates to Timer, which truncates seconds to milliseconds.
fn run_task_delay(ticks: f32) -> Duration {
    Duration::from_millis((ticks / 60.0 * 1000.0) as u64)
}
