// Source: core/src/mindustry/core/NetClient.java
// Source: core/src/mindustry/core/NetServer.java
// Source: core/src/mindustry/core/Logic.java (gameOver)
// Source: core/src/mindustry/net/NetworkIO.java
// Source: core/src/mindustry/net/Net.java (showError)
// Source: core/src/mindustry/net/ArcNetProvider.java (client and server listeners)
// Source: core/src/mindustry/core/Control.java (WorldLoadEvent)
// Source: core/src/mindustry/graphics/FogRenderer.java (WorldLoadEvent)
// Source: core/src/mindustry/ui/fragments/PlacementFragment.java (WorldLoadEvent)
// Source: core/src/mindustry/ui/fragments/ChatFragment.java (sendMessage)
// Source: core/src/mindustry/core/Platform.java
// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/dialogs/JoinDialog.java
// Source: core/src/mindustry/ui/dialogs/HostDialog.java
// Source: core/src/mindustry/input/InputHandler.java (getSyncedPlans)
//! Main-thread binding of the application's one Net, Logic, and player store.
//! Socket framing, admission, RPC schemas and world serialization live in core.

mod effect_calls;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
pub(super) mod presence;
mod sound_calls;
#[cfg(not(any(target_os = "android", target_os = "ios")))]
mod steam_admin;

use crate::{
    NativeWindow,
    asset_runtime::{NativeAssetRuntime, NativeAssetState},
    audio_backend::NativeAudio,
    camera::Camera,
    campaign_context::{CampaignEvents, DesktopCampaignHooks, LandingBuildings},
};
use mindustry::{
    EntityId, TeamId,
    arc::{graphics::Color, util::strings::format_byte_count},
    content::{ContentRegistry, Planets, SectorPresets, TechTree},
    core::{
        Logic,
        net_client::{NetClient, get_uuid},
        net_server::{AdminRequestResult, NetServer, fire_network_event},
        runtime_context::{RuntimePlayerUnitResolver, RuntimeServices, UnitFrameContext},
        simulation_events::{ActiveGameService, SimulationEventBus},
    },
    ctype::{ContentKey, ContentType, ContentValue},
    entities::{CombatWorld, combat_world::CreateBullet, entity_pool::EntityHandle},
    game::{
        Saves, Universe,
        event_type::{
            ClientChatEvent, DataPatchLoadEvent, MenuBuilderOptionChooseEvent, MenuOptionChooseEvent,
            PlayerChatEvent, TextInputEvent, UnlockEvent,
        },
    },
    graphics::draw::align,
    io::{
        data::Reads,
        network_io::{self, NetworkReadContext, NetworkReadHooks, NetworkWriteContext},
        player_serialization::PlayerUnitResolver,
        save_runtime::{CustomChunks, SaveClient},
        type_io::{self, Object},
    },
    modding::{data::Asset, data_asset_cache::DataAssetCache, data_manager::DataAssetRuntime},
    net::{
        Host, Net, NetEvent,
        administration::TraceInfo,
        arc_net_provider::{ConnectionId, DisconnectReason},
        host::DEFAULT_PORT,
        net::{
            PACKET_ID_ASSET_REQUIREMENT_STREAM, PACKET_ID_ASSET_STREAM, PACKET_ID_TEXTURE_STREAM,
            PACKET_ID_WORLD_STREAM,
        },
        packets::{AdminAction, ConnectPacketRef, KickReason},
        rpc::RpcPacket,
        rpc_schema::RpcId,
        streamable::Streamable,
    },
    ui::{
        Ui, UiAction,
        menu_builder::{MenuBuilder, MenuResult, NodeBuilder},
    },
};
use std::{
    cell::{Cell, RefCell},
    io,
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};

pub struct NativeNetworkState {
    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    steam_admin_fetch: steam_admin::Fetch,
    pub(crate) cancel_loading: Rc<Cell<bool>>,
    closing: bool,
    fps_start: Instant,
    frames_since_fps: i32,
    pub(super) fps: i32,
}
impl Default for NativeNetworkState {
    fn default() -> Self {
        Self {
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            steam_admin_fetch: steam_admin::Fetch::default(),
            cancel_loading: Rc::new(Cell::new(false)),
            closing: false,
            fps_start: Instant::now(),
            frames_since_fps: 0,
            fps: 0,
        }
    }
}

struct DesktopReadHooks<'a> {
    announcements: mindustry::ui::announcements::Announcements,
    inventory: &'a mut mindustry::ui::fragments::block_inventory_fragment::BlockInventoryFragment,
    app_tasks: &'a crate::native_app_tasks::NativeAppTasks,
    script_runtime: Option<&'a mut mindustry::modding::scripts::Scripts>,
    console_shown: bool,
    events: &'a mut CampaignEvents,
    simulation_events: &'a SimulationEventBus,
    net: &'a mut Net,
    client: &'a mut NetClient,
    server: &'a mut NetServer,
    planets: &'a mut Planets,
    presets: &'a mut SectorPresets,
    universe: &'a mut Universe,
    settings: &'a mut mindustry::arc::settings::Settings,
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    blocks: &'a mut mindustry::graphics::BlockRenderer,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
    camera: &'a mut Camera,
    input: &'a mut mindustry::input::InputHandler,
    frame_size: [u32; 2],
}
impl NetworkReadHooks for DesktopReadHooks<'_> {
    fn campaign_owners(&mut self) -> (&mut Planets, &mut SectorPresets) {
        (self.planets, self.presets)
    }

    fn random_uuid(&mut self) -> String {
        mindustry::service::random_uuid()
    }
    fn data_patch_load_event(&mut self, assets: &mut Vec<Asset>) -> io::Result<()> {
        let mut event = DataPatchLoadEvent { assets };
        for listener in &mut self.events.data_patch_load {
            listener(&mut event)?;
        }
        Ok(())
    }
    fn with_runtime_services(
        &mut self,
        logic: &mut Logic,
        registry: &ContentRegistry,
        resources: Option<(
            &dyn mindustry::graphics::draw::RegionSource,
            &mut mindustry::graphics::minimap_renderer::MinimapRenderer,
            mindustry::ui::announcements::AnnouncementText<'_>,
        )>,
        player_units: &mut dyn PlayerUnitResolver,
        local_player: EntityId,
        action: &mut dyn FnMut(&mut Logic, &mut RuntimeServices<'_>) -> io::Result<()>,
    ) -> io::Result<()> {
        let (regions, minimap, announcement_text) = resources.unwrap();
        let mut services = RuntimeServices {
            announcements: Some(self.announcements.clone()),
            announcement_text: Some(announcement_text),
            events: self.simulation_events.clone(),
            script_runtime: self.script_runtime.as_deref_mut(),
            script_bundle: Some(announcement_text.bundle),
            net: self.net,
            net_server: self.server,
            net_client: Some(self.client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            registry,
            settings: self.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.console_shown,
                username: self.username,
            },
            regions: Some(regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(minimap),
            player_units,
            local_player_id: Some(local_player),
            command_selection: Some(self.input.command_units.clone()),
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
        resources: Option<(
            &dyn mindustry::graphics::draw::RegionSource,
            &mut mindustry::graphics::minimap_renderer::MinimapRenderer,
            mindustry::ui::announcements::AnnouncementText<'_>,
        )>,
        _player_units: &mut dyn PlayerUnitResolver,
    ) -> io::Result<()> {
        let mut camera = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        crate::campaign_context::world_loaded(
            logic,
            self.net,
            self.events,
            Some(&mut SaveClient {
                player_id: local_player,
                camera_position: &mut camera,
                input: self.input,
            }),
            self.planets,
            resources.map(|(_, minimap, _)| minimap),
            self.inventory,
            self.fog_renderer,
            self.app_tasks,
        )?;
        self.camera.x = camera.x;
        self.camera.y = camera.y;
        Ok(())
    }
}

/// A temporary field split, not another owner of application state. The same
/// context is used first by NetworkIO and then by Net's queued RPC delivery.
struct DesktopClientContext<'a> {
    registry: &'a mut ContentRegistry,
    entity_mapping: &'a std::collections::BTreeMap<i16, String>,
    build: i32,
    mods: &'a mindustry::modding::Mods,
    cache: &'a mut DataAssetCache,
    chunks: &'a mut CustomChunks,
    maps: PathBuf,
    local_player: &'a mut EntityId,
    player_units: &'a mut RuntimePlayerUnitResolver,
    events: &'a mut CampaignEvents,
    ui: &'a mut Ui,
    native: Option<&'a mut NativeWindow>,
    audio: Option<&'a mut NativeAudio>,
    assets: &'a mut NativeAssetState,
    camera: &'a mut Camera,
    render_dirty: &'a mut bool,
    universe: &'a mut Universe,
    pending_actions: &'a mut Vec<UiAction>,
    app_tasks: &'a crate::native_app_tasks::NativeAppTasks,
    cancel_loading: Rc<Cell<bool>>,
    server: &'a mut NetServer,
    planets: &'a mut Planets,
    presets: &'a mut SectorPresets,
    simulation_events: SimulationEventBus,
    script_runtime: Option<&'a mut mindustry::modding::scripts::Scripts>,
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    tech_tree: &'a TechTree,
    saves: &'a mut Saves,
    planet_renderer: &'a mut mindustry::graphics::g3d::PlanetRenderer,
    landing_buildings: &'a mut LandingBuildings,
    input: &'a mut mindustry::input::InputHandler,
    mobile_input: Option<&'a mut super::native_mobile_input::NativeMobileInput>,
    blocks: &'a mut mindustry::graphics::BlockRenderer,
    fog_renderer: &'a mut mindustry::graphics::fog_renderer::FogRenderer,
}

struct DesktopServerChatContext<'a> {
    console_shown: bool,
    registry: &'a ContentRegistry,
    cache: &'a DataAssetCache,
    chunks: &'a mut CustomChunks,
    entity_mapping: &'a std::collections::BTreeMap<i16, String>,
    player_units: &'a dyn PlayerUnitResolver,
    planets: &'a mut Planets,
    presets: &'a SectorPresets,
    events: SimulationEventBus,
    script_runtime: Option<&'a mut mindustry::modding::scripts::Scripts>,
    script_bundle: &'a mindustry::ui::Bundle,
    service: Option<&'a mut ActiveGameService>,
    username: &'a str,
    local_player: EntityId,
    chat: &'a mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: Option<&'a mut NativeAudio>,
}

impl DesktopServerChatContext<'_> {
    fn fire_chat(
        &mut self,
        server: &mut NetServer,
        net: &mut Net,
        logic: &mut Logic,
        player: &EntityHandle,
        message: &str,
        settings: &mut mindustry::arc::settings::Settings,
    ) -> io::Result<()> {
        let mut event = PlayerChatEvent {
            player: player.clone(),
            message: message.into(),
        };
        if let Some(scripts) = self.script_runtime.as_deref_mut() {
            mindustry::core::net_server::dispatch_player_chat_script(
                logic,
                net,
                server,
                settings,
                scripts,
                self.registry,
                &mut self.planets.all,
                self.script_bundle,
                Some(self.local_player),
                &event,
            )?;
        }
        server.fire_java_player_chat(net, logic, &event.player, &event.message)?;
        self.events.fire(
            &mut mindustry::core::simulation_events::SimulationEventContext {
                control: None,
                world: &mut logic.world,
                units: mindustry::entities::UnitCombatAccess::new(&mut logic.units),
                combat: Some(mindustry::core::simulation_events::CombatEventScope {
                    combat: &mut logic.combat,
                    detached_bullet: None,
                }),
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                fog_renderer: None,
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
        let size = self.native.as_deref().unwrap().window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = self
            .native
            .as_deref_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut services = RuntimeServices {
            announcements: Some(self.ui.announcements.clone()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: self.script_runtime.as_deref_mut(),
            script_bundle: Some(&self.ui.bundle),
            net,
            net_server: self.server,
            net_client: Some(client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            registry: self.registry,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.menu.console_shown(),
                username: self.username,
            },
            regions: Some(&regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(minimap),
            player_units: self.player_units,
            local_player_id: Some(*self.local_player),
            command_selection: Some(self.input.command_units.clone()),
            headless: false,
            effect_viewport: Some(viewport),
        };
        let mut host = crate::capture_save::CaptureSaveHost {
            saves: self.saves,
            landing_buildings: self.landing_buildings,
            events: self.events,
            planet_renderer: self.planet_renderer,
            tech_tree: self.tech_tree,
            asset_cache: self.cache,
            custom_chunks: self.chunks,
            entity_mapping: self.entity_mapping,
            maps: &self.ui.custom.list.maps,
            build: self.build,
            mods: self.mods,
            input: self.input,
            player_id: *self.local_player,
        };
        logic.sector_capture(
            &mut services,
            Some(&mut |logic, services, reason| host.save(logic, services, reason)),
        )
    }

    fn menu_choice(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityHandle>,
        menu_id: i32,
        option: i32,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let mut event = MenuOptionChooseEvent {
            player: player.clone(),
            menu_id,
            option,
        };
        self.with_services(client, logic, net, |logic, services| {
            fire_network_event(logic, services, &mut event)
        })?;
        self.ui
            .menus
            .menu_choose(logic.players.resolve_handle_mut(&player), menu_id, option);
        Ok(())
    }

    fn text_input_result(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityHandle>,
        text_input_id: i32,
        text: Option<&str>,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let mut event = TextInputEvent {
            player: player.clone(),
            text_input_id,
            text: text.map(str::to_owned),
        };
        self.with_services(client, logic, net, |logic, services| {
            fire_network_event(logic, services, &mut event)
        })?;
        self.ui.menus.text_input_result(
            logic.players.resolve_handle_mut(&player),
            text_input_id,
            text,
        );
        Ok(())
    }

    fn menu_builder_choice(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        player: Option<EntityHandle>,
        menu_id: i32,
        result: &mut MenuResult,
    ) -> io::Result<()> {
        let Some(player) = player else {
            return Ok(());
        };
        let mut event = MenuBuilderOptionChooseEvent {
            player: player.clone(),
            menu_id,
            result: Rc::new(RefCell::new(std::mem::take(result))),
        };
        let fired = self.with_services(client, logic, net, |logic, services| {
            fire_network_event(logic, services, &mut event)
        });
        if fired.is_ok() {
            self.ui.menus.menu_builder_choose(
                logic.players.resolve_handle_mut(&player),
                menu_id,
                &mut event.result.borrow_mut(),
            );
        }
        // Script listeners may retain the event. Only snapshot the result
        // for the outgoing call after all local listeners have finished.
        *result = Rc::unwrap_or_clone(event.result).into_inner();
        fired
    }

    fn load_world(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        input: &mut dyn io::Read,
    ) -> io::Result<()> {
        let linear = self.ui.settings.settings.get_bool("linear");
        let native = self.native.as_deref_mut().unwrap();
        let size = native.window.inner_size();
        let mut runtime = NativeAssetRuntime {
            owner: logic.state.data.clone(),
            renderer: &mut native.renderer,
            audio: self.audio.as_deref_mut(),
            bundle: &mut self.ui.bundle,
            state: self.assets,
            linear,
        };
        network_io::read_world(
            logic,
            input,
            &mut NetworkReadContext {
                registry: self.registry,
                asset_cache: self.cache,
                asset_runtime: Some(&mut runtime),
                custom_chunks: self.chunks,
                custom_map_directory: &self.maps,
                local_player: self.local_player,
                player_units: self.player_units,
                hooks: &mut DesktopReadHooks {
                    announcements: self.ui.announcements.clone(),
                    inventory: &mut self.ui.inventory,
                    app_tasks: self.app_tasks,
                    script_runtime: self.script_runtime.as_deref_mut(),
                    console_shown: self.ui.menu.console_shown(),
                    events: self.events,
                    simulation_events: &self.simulation_events,
                    net,
                    client,
                    server: self.server,
                    planets: self.planets,
                    presets: self.presets,
                    universe: self.universe,
                    settings: &mut self.ui.settings.settings,
                    service: self.service.as_deref_mut(),
                    username: self.username,
                    blocks: self.blocks,
                    fog_renderer: self.fog_renderer,
                    camera: self.camera,
                    input: self.input,
                    frame_size: [size.width, size.height],
                },
                headless: false,
            },
        )?;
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
        let size = self.native.as_deref().unwrap().window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let mut camera_position = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        let mut runtime = self.native.as_deref_mut().map(|native| NativeAssetRuntime {
            owner: logic.state.data.clone(),
            renderer: &mut native.renderer,
            audio: self.audio.as_deref_mut(),
            bundle: &mut self.ui.bundle,
            state: self.assets,
            linear,
        });
        let mut hooks = DesktopCampaignHooks {
            script_runtime: self.script_runtime.as_deref_mut(),
            script_bundle: None,
            planets: self.planets,
            presets: self.presets,
            tech_tree: self.tech_tree,
            settings: &mut self.ui.settings.settings,
            universe: self.universe,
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
                console_shown: self.ui.menu.console_shown(),
                username: self.username,
            },
            blocks: self.blocks,
            fog_renderer: self.fog_renderer,
            local_player_id: *self.local_player,
            command_selection: self.input.command_units.clone(),
            mobile_input: self.mobile_input.as_deref_mut(),
            app_tasks: self.app_tasks,
            world_ui: mindustry::ui::WorldUiReset {
                announcements: self.ui.announcements.clone(),
                labels: &mut self.ui.labels,
                config: &mut self.ui.config,
                inventory: &mut self.ui.inventory,
                placement: &mut self.ui.placement,
                research_dialog: &mut self.ui.research_dialog,
                planet_dialog: &mut self.ui.planet_dialog,
                restart: &mut self.ui.restart,
                hud: &mut self.ui.hud,
            },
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
            runtime
                .as_mut()
                .map(|runtime| runtime as &mut dyn DataAssetRuntime),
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
        sender: Option<EntityHandle>,
    ) -> io::Result<()> {
        present_chat(
            &mut self.ui.chat,
            self.audio.as_deref_mut(),
            logic,
            formatted,
            raw.as_deref(),
            sender.as_ref(),
        );
        if let Some((player, message)) = sender.zip(raw) {
            let mut event = PlayerChatEvent { player, message };
            if let Some(scripts) = self.script_runtime.as_deref_mut() {
                mindustry::core::net_server::dispatch_player_chat_script(
                    logic,
                    net,
                    self.server,
                    &mut self.ui.settings.settings,
                    scripts,
                    self.registry,
                    &mut self.planets.all,
                    &self.ui.bundle,
                    Some(*self.local_player),
                    &event,
                )?;
            }
            self.server.fire_java_player_chat(net, logic, &event.player, &event.message)?;
            self.with_frame(client, logic, net, |world, units, combat, frame| {
                frame.fire_combat_event(world, units, combat, &mut event, None, None, None)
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
        self.with_weather_frame(client, logic, net, |world, units, combat, _, frame| {
            run(world, units, combat, frame)
        })
    }

    fn with_weather_frame<T>(
        &mut self,
        client: &mut NetClient,
        logic: &mut Logic,
        net: &mut Net,
        run: impl FnOnce(
            &mut mindustry::core::World,
            &mut mindustry::entities::UnitWorld,
            &mut mindustry::entities::CombatWorld,
            &mut mindustry::entities::WeatherWorld,
            &mut UnitFrameContext<'_, '_>,
        ) -> io::Result<T>,
    ) -> io::Result<T> {
        self.with_services(client, logic, net, |logic, services| {
            let mut frame = UnitFrameContext {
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
                &mut logic.weather,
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
        let size = self.native.as_deref().unwrap().window.inner_size();
        let viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = self
            .native
            .as_deref_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut services = RuntimeServices {
            announcements: Some(self.ui.announcements.clone()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: self.script_runtime.as_deref_mut(),
            script_bundle: Some(&self.ui.bundle),
            net,
            net_server: self.server,
            net_client: Some(client),
            planets: &mut self.planets.all,
            presets: &self.presets.all,
            universe: self.universe,
            registry: self.registry,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_deref_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.menu.console_shown(),
                username: self.username,
            },
            regions: Some(&regions),
            blocks: Some(self.blocks),
            fog_renderer: Some(self.fog_renderer),
            minimap: Some(minimap),
            player_units: self.player_units,
            local_player_id: Some(*self.local_player),
            command_selection: Some(self.input.command_units.clone()),
            headless: false,
            effect_viewport: Some(viewport),
        };
        run(logic, &mut services, &mut self.ui.editor.editor, self.input)
    }
}

impl super::Application {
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

    /// Shared by a local GameOverEvent and the server's gameOver call.
    pub(super) fn show_restart_dialog(&mut self, winner: TeamId) -> io::Result<()> {
        let team = self.logic.players.player(self.local_player_id).team;
        let high_score = self.campaign_high_score();
        let view = mindustry::ui::dialogs::restart_dialog::RestartView {
            state: &mut self.logic.state,
            saves: &self.saves,
            planets: &self.planets,
            presets: &self.sector_presets,
            network_client: self.net.client(),
            high_score,
        };
        let command = self.ui.show_restart(winner, team, view);
        self.restart_command(command)
    }

    /// Called once per native frame. Network failures use the ordinary UI error
    /// flow; they do not terminate the graphics event loop.
    pub(super) fn update_native_network(&mut self) {
        self.network_state.frames_since_fps += 1;
        if self.network_state.fps_start.elapsed() >= Duration::from_secs(1) {
            self.network_state.fps = self.network_state.frames_since_fps;
            self.network_state.frames_since_fps = 0;
            self.network_state.fps_start = Instant::now();
        }
        if let Err(error) = self.poll_native_network() {
            self.handle_native_network_error(error);
        }
        if let Err(error) = self.pump_network_textures() {
            self.ui.show_error_message(error.to_string());
        }
        self.logic.network_client = self.net.client();
        self.ui.join.network_active = self.net.active();
        self.ui.hud.network_active = self.net.active();
        self.ui.hud.network_server = self.net.server();
        self.ui.hud.player_admin = self.logic.players.player(self.local_player_id).admin;
        self.ui.chat.sync(
            self.net.active(),
            self.ui.hud.shown(),
            self.logic.players.player(self.local_player_id).admin,
            self.native.as_ref().unwrap().renderer.font_metrics(),
        );
        self.ui.hud.waiting_for_players = NetServer::is_waiting_for_players(&mut self.logic);
        self.ui.update_menus(
            self.net.active(),
            self.net.client(),
            self.logic.state.is_game(),
        );
    }

    pub(crate) fn handle_native_network_error(&mut self, error: io::Error) {
        use io::ErrorKind;
        crate::native_log::error!("[Net] {error}");
        let key = match error.kind() {
            ErrorKind::UnexpectedEof | ErrorKind::WriteZero => Some("@error.io"),
            ErrorKind::InvalidData => Some("@error.mismatch"),
            ErrorKind::InvalidInput if self.net_client.is_connecting() => Some("@error.invalidaddress"),
            ErrorKind::InvalidInput => Some("@error.io"),
            ErrorKind::AddrNotAvailable => Some("@error.invalidaddress"),
            ErrorKind::ConnectionRefused
            | ErrorKind::HostUnreachable
            | ErrorKind::NetworkUnreachable
            | ErrorKind::NotFound => Some("@error.unreachable"),
            ErrorKind::TimedOut => Some("@error.timedout"),
            ErrorKind::AlreadyExists | ErrorKind::NotConnected => Some("@error.alreadyconnected"),
            _ => None,
        };
        if let Some(key) = key {
            let text = self.ui.bundle.format("connectfail", &[self.ui.bundle.resolve(key)]);
            self.ui.show_text("", text, align::CENTER);
            self.ui.loading.hide();
        } else {
            self.ui.show_exception("@error.any", &error);
        }
        if self.net.client() || self.net_client.is_connecting() {
            self.ui.join.connection_cancelled();
            if let Err(disconnect) = self.net_client.disconnect_quietly(&mut self.net) {
                crate::native_log::error!("[Net] {disconnect}");
            }
        }
    }

    fn post_client_call(&self, packet: RpcPacket) {
        self.post_native(move |app| {
            if app.net.transmits(packet.id)
                && let Err(error) = app.net.send_rpc(&packet)
            {
                app.handle_native_network_error(error);
            }
            Ok(())
        });
    }

    pub(crate) fn hide_editor_dialog(&mut self) {
        if self.ui.editor.shown {
            self.ui.editor.hide_completed();
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            self.update_platform_presence();
        }
    }

    // AndroidLauncher.handleIntent posts this after parsing the mindustry:// URI.
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(crate) fn platform_confirm_connect(&mut self, host: &str, port: i32) -> io::Result<()> {
        self.ui.menus.confirm(
            "@confirm",
            self.ui.bundle.format("servers.connect.confirm", &[host]),
            mindustry::ui::menus::MenuCommand::ConnectServer {
                host: host.to_owned(),
                port,
            },
        );
        Ok(())
    }

    pub(super) fn begin_native_connect(&mut self, host: String, port: u16) {
        self.ui.loading.show("@connecting");
        let cancel = self.network_state.cancel_loading.clone();
        self.ui.loading.set_button(move || cancel.set(true));
        self.hide_editor_dialog();
        self.run_native_after(2.0, move |app| {
            if let Err(error) = app.start_native_connect(host, port) {
                app.handle_native_network_error(error);
            }
            Ok(())
        });
    }

    pub(super) fn begin_native_host(&mut self, port: u16) {
        self.ui.loading.show("@hosting");
        self.run_native_after(5.0, move |app| {
            app.start_native_host(port);
            Ok(())
        });
    }

    // Control posts the check, not the result: rules and editor visibility
    // may change while the map is finishing its load.
    pub(super) fn register_pvp_autohost(&mut self) {
        let check = self.native_app_tasks.repeating(|app| {
            let state = &app.logic.state;
            if state.rules.pvp
                && !app.net.active()
                && !state.rules.pause_disabled
                && !state.is_editor()
                && !app.ui.editor.shown
            {
                if let Err(error) = app.open_native_host(DEFAULT_PORT as u16) {
                    app.ui.show_exception("@server.error", &error);
                    app.with_simulation(|logic, services| {
                        logic.set_state(mindustry::game::State::Menu, services)
                    })?;
                }
            }
            Ok(())
        });
        self.campaign_events.world_load.push(Box::new(move |logic| {
            logic.world.app_tasks.post(check.clone());
            Ok(())
        }));
    }

    fn open_native_host(&mut self, port: u16) -> io::Result<()> {
        let host = self.network_host_data();
        self.net.host(
            std::net::SocketAddr::from((std::net::Ipv4Addr::UNSPECIFIED, port)),
            host,
        )?;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(provider) = &self.steam_net {
            if let Err(error) = provider.host(&self.ui.settings.settings) {
                self.net.close_server()?;
                return Err(error);
            }
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.run_native_after(60.0, Self::refresh_presence);
        self.logic.players.player_mut(self.local_player_id).admin = true;
        Ok(())
    }

    fn start_native_host(&mut self, port: u16) {
        // Only HostDialog fires HostEvent. PvP auto-hosting leaves the world
        // in its existing state and doesn't force-place the landing buildings.
        let result = (|| {
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            self.fetch_steam_admin(false)?;
            self.open_native_host(port)?;
            self.dispatch_load_event("HostEvent")
                .map_err(|error| io::Error::other(error.to_string()))?;
            self.fire_native_control(true)
        })();
        if let Err(error) = result {
            let key = if error.kind() == io::ErrorKind::AddrInUse {
                "@server.error.addressinuse"
            } else {
                "@server.error"
            };
            self.ui.show_exception(key, &error);
        }
        self.ui.loading.hide();
        self.ui.host.hosted();
    }

    pub(super) fn cancel_native_connect(&mut self) -> io::Result<()> {
        if !self.ui.join.reconnecting() {
            self.net_client.disconnect_quietly(&mut self.net)?;
        }
        self.ui.loading.hide();
        self.ui.join.connection_cancelled();
        Ok(())
    }

    fn start_native_connect(&mut self, host: String, port: u16) -> io::Result<()> {
        self.reset_logic().map_err(io::Error::other)?;
        if self.net.server() {
            self.net.close_server()?;
        }
        self.net_client.disconnect_no_reset(&mut self.net)?;
        self.net_client.begin_connecting();
        self.fire_network_event(&mut mindustry::game::event_type::ClientServerConnectEvent {
            ip: host.clone(),
            port: i32::from(port),
        })?;
        self.net.connect_host(host, port)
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

    pub(crate) fn fire_network_event<E: 'static>(&mut self, event: &mut E) -> io::Result<()> {
        self.with_simulation(|logic, services| fire_network_event(logic, services, event))
    }

    fn synced_preview_plans(&self) -> Vec<mindustry::entities::units::BuildPlan> {
        if !self.net.active() || !self.logic.state.is_game() {
            return Vec::new();
        }
        let handler = &self.desktop_input.handler;
        let mut mobile_plans = Vec::new();
        let plans = if let Some(mobile) = &self.mobile_input {
            mobile.input.get_synced_plans(handler, &mut mobile_plans);
            &mobile_plans
        } else {
            &handler.last_plans
        };
        plans
            .iter()
            .filter_map(|plan| {
                let plan = plan.borrow();
                (!plan.breaking).then(|| plan.clone())
            })
            .take(1000)
            .collect()
    }

    fn poll_native_network(&mut self) -> io::Result<()> {
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.poll_steam_admin();
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.poll_steam_network()?;
        if self.network_state.cancel_loading.replace(false) {
            self.cancel_native_connect()?;
        }
        if !self.network_state.closing && self.net.server() && self.logic.state.is_menu() {
            self.network_state.closing = true;
            self.ui.loading.show("@server.closing");
            self.run_native_after(5.0, |app| {
                if let Err(error) = app.net.close_server() {
                    app.handle_native_network_error(error);
                }
                app.ui.loading.hide();
                app.network_state.closing = false;
                Ok(())
            });
        }
        self.logic.network_client = self.net.client();
        self.net_server
            .update_transport_settings(&mut self.net, &self.ui.settings.settings);
        if self.net.server() {
            self.refresh_network_host()?;
        }
        while let Some(event) = self.net.poll_next(&self.net_server.admins)? {
            match event {
                NetEvent::DosBlacklisted {
                    connection,
                    addresses,
                } => {
                    self.net_server.blacklist_packet_spam(&addresses);
                    crate::native_log::warn!(
                        "[NetServer] Connection {connection} exceeded the packet rate: {}",
                        addresses.join(", ")
                    );
                }
                NetEvent::ConnectFailed { error, .. } => {
                    if self.net_client.is_connecting() {
                        self.handle_native_network_error(error);
                    }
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
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    let uuid = self
                        .steam
                        .uuid()
                        .unwrap_or_else(|| get_uuid(&mut self.ui.settings.settings));
                    #[cfg(any(target_os = "android", target_os = "ios"))]
                    let uuid = get_uuid(&mut self.ui.settings.settings);
                    let mods = self.mods.mod_strings();
                    self.net_client.connected(
                        &mut self.net,
                        &mut self.logic,
                        self.local_player_id,
                        &address.to_string(),
                        &mut self.ui.settings.settings,
                        &self.version,
                        &uuid,
                        &mods,
                        self.ui.menu.platform.mobile,
                        self.ui.bundle.default_locale(),
                        |client, net, logic, settings| {
                            let size = self.native.as_ref().unwrap().window.inner_size();
                            let viewport = self.camera.view(size.width, size.height);
                            let (regions, minimap) = self
                                .native
                                .as_mut()
                                .unwrap()
                                .renderer
                                .runtime_region_parts();
                            let mut services = RuntimeServices {
                                announcements: Some(self.ui.announcements.clone()),
                                announcement_text: Some(
                                    mindustry::ui::announcements::AnnouncementText {
                                        bundle: &self.ui.bundle,
                                        icons: regions.content_icons,
                                    },
                                ),
                                events: self.simulation_events.clone(),
                                script_runtime: self.scripts.as_mut(),
                                script_bundle: Some(&self.ui.bundle),
                                net,
                                net_server: &mut self.net_server,
                                net_client: Some(client),
                                planets: &mut self.planets.all,
                                presets: &self.sector_presets.all,
                                universe: &mut self.universe,
                                registry: &self.content,
                                settings,
                                service: self.service.as_mut(),
                                achievement: mindustry::service::AchievementContext {
                                    console_shown: self.ui.menu.console_shown(),
                                    username: &self.os_username,
                                },
                                regions: Some(&regions),
                                blocks: Some(&mut self.blocks),
                                fog_renderer: Some(&mut self.fog_renderer),
                                minimap: Some(minimap),
                                player_units: &mut self.player_units,
                                local_player_id: Some(self.local_player_id),
                                command_selection: Some(
                                    self.desktop_input.handler.command_units.clone(),
                                ),
                                headless: false,
                                effect_viewport: Some(viewport),
                            };
                            logic.clear_groups(&mut services)
                        },
                    )?;
                    self.ui.chat.clear_messages();
                    if !self.net.client() {
                        continue;
                    }
                    self.ui.join.connected();
                    self.ui.loading.hide();
                    self.ui.loading.show("@connecting.establish");
                    let cancel = self.network_state.cancel_loading.clone();
                    self.ui.loading.set_button(move || cancel.set(true));
                }
                NetEvent::ConnectPacket { connection, packet } => {
                    if let Err(error) = self.receive_connect_packet(connection, packet) {
                        self.net.handle_server_error(connection, &error)?;
                    }
                }
                NetEvent::Rpc {
                    connection: Some(connection),
                    packet,
                } => {
                    if let Err(error) = self.receive_server_rpc(connection, packet) {
                        self.net.handle_server_error(connection, &error)?;
                    }
                }
                NetEvent::Rpc {
                    connection: None,
                    packet,
                } => self.receive_client_packet(packet)?,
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
                        let size = format_byte_count(i64::from(begin.total));
                        self.ui.loading.set_text(self.ui.bundle.format(key, &[&size]));
                        if let Some(stream) = incremental {
                            crate::native_log::info!("Receiving asset data: {size}");
                            self.net_client.begin_asset_stream(stream, &self.asset_cache)?;
                        }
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
                            NetServer::disconnected(logic, services, connection, reason.as_str())
                        })?;
                    } else {
                        self.network_disconnected(reason)?;
                    }
                }
                NetEvent::ProtocolError {
                    error,
                    server: true,
                    address,
                    ..
                } => {
                    // Provider decoding errors have already closed this socket;
                    // its following Disconnected event performs player removal.
                    crate::native_log::error!("[NetServer] Protocol error from {address}: {error}");
                }
                NetEvent::ProtocolError { error, .. } => return Err(error),
            }
        }
        match self.net_client.poll_assets() {
            Ok(Some(packet)) => self.post_client_call(packet),
            Ok(None) => {}
            Err(error) => {
                self.ui.show_exception("@receiving.assets.fail", &error);
                self.net_client.disconnect_quietly(&mut self.net)?;
                return Ok(());
            }
        }
        for message in self.net_server.drain_announcements() {
            present_command(&mut self.ui.chat, self.audio.as_mut(), message);
        }
        // Both snapshot paths use the same getSyncedPlans result, including
        // mobile placements which the local builder has not yet confirmed.
        let plans = self.synced_preview_plans();
        let fps = self.network_state.fps;
        let local_player = self.local_player_id;
        self.with_simulation(|logic, services| {
            NetServer::update_snapshots(logic, services, fps, Some((local_player, &plans)))
        })?;
        let size = self.native.as_ref().unwrap().window.inner_size();
        self.net_client.sync(
            &mut self.net,
            &mut self.logic,
            self.local_player_id,
            &self.desktop_input.handler,
            &plans,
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
        let maps = self.ui.settings.settings.get_data_directory().join("maps");
        let result = run(
            &mut self.net_client,
            &mut self.logic,
            &mut self.net,
            &mut DesktopClientContext {
                registry: &mut self.content,
                entity_mapping: &self.entity_mapping,
                build: self.version.build,
                mods: &self.mods,
                cache: &mut self.asset_cache,
                chunks: &mut self.custom_chunks,
                maps,
                local_player: &mut self.local_player_id,
                player_units: &mut self.player_units,
                events: &mut self.campaign_events,
                ui: &mut self.ui,
                native: self.native.as_mut(),
                audio: self.audio.as_mut(),
                assets: &mut self.native_assets,
                camera: &mut self.camera,
                render_dirty: &mut self.map_render_dirty,
                universe: &mut self.universe,
                pending_actions: &mut self.pending_actions,
                app_tasks: &self.native_app_tasks,
                cancel_loading: self.network_state.cancel_loading.clone(),
                server: &mut self.net_server,
                planets: &mut self.planets,
                presets: &mut self.sector_presets,
                simulation_events: self.simulation_events.clone(),
                script_runtime: self.scripts.as_mut(),
                service: self.service.as_mut(),
                username: &self.os_username,
                tech_tree: &self.tech_tree,
                saves: &mut self.saves,
                planet_renderer: &mut self.planet_renderer,
                landing_buildings: &mut self.landing_buildings,
                input: &mut self.desktop_input.handler,
                mobile_input: self.mobile_input.as_mut(),
                blocks: &mut self.blocks,
                fog_renderer: &mut self.fog_renderer,
            },
        );
        // Release the temporary client context before dispatching the actions
        // generated by this RPC, and finish them before polling another packet.
        for action in std::mem::take(&mut self.pending_actions) {
            match self.handle_native_ui_action(action) {
                Ok(None) => {}
                Ok(Some(_)) => unreachable!("Network callbacks emit menu and join commands"),
                Err(error) => self.ui.show_error_message(error.to_string()),
            }
        }
        result
    }

    fn receive_client_packet(&mut self, packet: RpcPacket) -> io::Result<()> {
        self.with_network_client(|client, logic, net, context| {
            receive_client_rpc(client, logic, net, packet, context)
        })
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
                    )
                })?;
                self.ui.join.connected();
                // setClientLoaded replays through the ordinary receiver. Finish
                // menu events and their replies before handling the next packet.
                for event in self.net.set_client_loaded(true) {
                    let NetEvent::Rpc { packet, .. } = event else {
                        unreachable!("Client loading queue only holds generated RPCs");
                    };
                    self.receive_client_packet(packet)?;
                }
                self.post_client_call(RpcPacket::new(RpcId::ConnectConfirm, |_| Ok(()))?);
                #[cfg(not(any(target_os = "android", target_os = "ios")))]
                self.run_native_after(40.0, Self::refresh_presence);
                self.post_native(|app| {
                    app.ui.loading.hide();
                    Ok(())
                });
                self.net_client.received_snapshot();
                // Control positioned the camera at WorldLoadEvent. Queued
                // setCameraPosition calls delivered above now own its position.
                self.native
                    .as_mut()
                    .unwrap()
                    .renderer
                    .flush_minimap_texture()
                    .map_err(|error| io::Error::other(error.to_string()))?;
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
            mindustry::content::runtime_context::unlocked_with_tech_node_registry(
                logic,
                &self.planets,
                &self.sector_presets,
                &self.content,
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
            mindustry::content::runtime_context::unlocked_with_tech_node_registry(
                logic,
                &self.planets,
                &self.sector_presets,
                &self.content,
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
            return Ok(());
        }
        self.net_client.finish_disconnected();
        self.reset_logic().map_err(io::Error::other)?;
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.update_platform_presence();
        let player = self.logic.players.player_mut(self.local_player_id);
        player.name = Some(self.ui.settings.settings.get_string_or("name", "").into());
        player.color = Color::rgba8888(self.ui.settings.settings.get_int("color-0") as u32);
        if !self.net_client.quiet() {
            self.run_native_after(3.0, |app| {
                app.ui.loading.hide();
                Ok(())
            });
            self.ui.join.connection_cancelled();
            let title = match reason {
                DisconnectReason::Closed => "@disconnect.closed",
                DisconnectReason::Timeout => "@disconnect.timeout",
                DisconnectReason::Error => "@disconnect.error",
            };
            self.ui.show_small(title, "@disconnect.closed");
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
                owner: self.logic.state.data.clone(),
                renderer: &mut self.native.as_mut().unwrap().renderer,
                audio: self.audio.as_mut(),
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
            crate::native_log::error!("[NetClient] Failed to read server texture stream: {error}");
        }
        Ok(())
    }

    fn refresh_network_host(&mut self) -> io::Result<()> {
        let host = self.network_host_data();
        self.net.provider.set_server_data(&host)
    }

    fn network_host_data(&self) -> Host {
        let rules = &self.logic.state.rules;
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
            version: self.version.build,
            version_type: self.version.kind.clone(),
            mode: rules.mode(),
            mode_name: rules.mode_name.clone(),
            ping: 0,
            port: self.ui.settings.settings.get_int_or("port", DEFAULT_PORT),
        }
    }

    fn connected_player(&self, connection: ConnectionId) -> Option<EntityHandle> {
        self.net
            .connections
            .get(&connection)
            .unwrap()
            .player_handle.clone()
    }

    fn receive_connect_packet(
        &mut self,
        connection: ConnectionId,
        packet: ConnectPacketRef,
    ) -> io::Result<()> {
        let mods = self.mods.mod_strings();
        let version = self.version.clone();
        if let Some(player) = self.with_simulation(|logic, services| {
            NetServer::receive_connect_packet(logic, services, connection, packet, &version, &mods)
        })? {
            self.send_network_world(connection, WorldRequest::Initial)?;
            #[cfg(not(any(target_os = "android", target_os = "ios")))]
            self.update_platform_presence();
            self.with_simulation(|logic, services| {
                NetServer::player_connect(logic, services, player)
            })?;
        }
        Ok(())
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
            RpcId::RequestBlockSnapshot => {
                let position = packet.read(|input| input.read_i32())?;
                self.net_server.request_block_snapshot(
                    &mut self.net,
                    &self.logic,
                    connection,
                    position,
                    &self.content,
                )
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
            RpcId::ClientPlanSnapshot => self.net_server.client_plan_snapshot(
                &self.net,
                &mut self.logic,
                connection,
                &packet,
                &self.content,
            ),
            RpcId::ClientSnapshot => self.with_network_client(|client, logic, net, context| {
                context.with_weather_frame(client, logic, net, |world, units, _, weather, frame| {
                    mindustry::net::client_snapshot::read_client_snapshot(
                        frame, world, units, &weather.definitions, connection, &packet,
                    )
                })
            }),
            RpcId::BuildingControlSelect => self.with_simulation(|logic, services| {
                receive_building_control_rpc(logic, services, Some(connection), &packet, None)
            }),
            id if mindustry::net::payload_calls::handles(id) => {
                self.with_simulation(|logic, services| {
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    mindustry::net::payload_calls::read_call(
                        &mut frame,
                        &mut logic.world,
                        &mut logic.units,
                        &mut logic.combat,
                        Some(connection),
                        &packet,
                    )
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
                let actor = self.connected_player(connection);
                self.with_network_client(|client, logic, net, context| {
                    context.menu_choice(client, logic, net, actor, id, option)
                })
            }
            RpcId::TextInputResult => {
                let (id, text) =
                    packet.read(|input| Ok((input.read_i32()?, type_io::read_string(input)?)))?;
                let actor = self.connected_player(connection);
                self.with_network_client(|client, logic, net, context| {
                    context.text_input_result(client, logic, net, actor, id, text.as_deref())
                })
            }
            RpcId::MenuBuilderChoose => {
                let (id, mut result) =
                    packet.read(|input| Ok((input.read_i32()?, MenuResult::read(input)?)))?;
                let actor = self.connected_player(connection);
                self.with_network_client(|client, logic, net, context| {
                    context.menu_builder_choice(client, logic, net, actor, id, &mut result)
                })
            }
            RpcId::AdminRequest => {
                let (target, action, params) = NetServer::read_admin_request(
                    &packet,
                    &self.logic,
                    &self.content,
                    &self.planets,
                    &self.sector_presets,
                )?;
                let actor = self.connected_player(connection).unwrap();
                self.with_simulation(|logic, services| {
                    NetServer::admin_request(logic, services, actor, target, action, &params)
                })?;
                Ok(())
            }
            RpcId::SendChatMessage => {
                let message = packet.read(|input| type_io::read_string(input))?;
                let actor = self.connected_player(connection).unwrap();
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
                let actor = self.connected_player(connection).unwrap();
                self.net_server.ping_location(
                    &mut self.net,
                    &mut self.logic,
                    Some(&actor),
                    Some(self.local_player_id),
                    x,
                    y,
                    text.as_deref(),
                    &self.ui.settings.settings,
                )?;
                self.net.forward_rpc(
                    connection,
                    &location_packet(Some(actor.id()), x, y, text.as_deref())?,
                )
            }
            RpcId::SetPlayerTeamEditor => {
                let team = packet.read(|input| input.read_u8())?;
                let player = self.connected_player(connection).unwrap();
                set_editor_team(&mut self.logic, &player, team);
                self.net
                    .forward_rpc(connection, &editor_team_packet(Some(player.id()), team)?)
            }
            _ => Err(unhandled_rpc(&packet)),
        }
    }

    /// HudFragment's editor buttons use @Remote(called = Loc.both). The
    /// server forwards to everyone except the client that already applied it.
    pub(super) fn submit_editor_team(&mut self, team: TeamId) -> io::Result<()> {
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        let server = self.net.server();
        self.net.generated_call(
            RpcId::SetPlayerTeamEditor,
            || {
                set_editor_team(&mut self.logic, &player, team);
                Ok(())
            },
            || editor_team_packet(server.then_some(player.id()), team),
        )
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
                        self.logic
                            .world
                            .resolve_building_ref(&self.logic.units, reference, None)
                            .tile
                    })
                })?);
        }
        let actor = self.logic.players.player(self.local_player_id).reference.clone();
        let target = self.logic.players.player_group.get_by_id(target);
        if let AdminRequestResult::Trace { player, info } =
            self.with_simulation(|logic, services| {
                NetServer::admin_request(logic, services, actor, target, action, &params)
            })?
        {
            self.ui
                .traces
                .show(self.logic.players.resolve_handle(&player), &info);
        }
        Ok(())
    }

    /// ChatFragment has formatted icons and submitted any location ping.
    /// Programmatic Call.sendChatMessage invocations bypass this UI event.
    pub(super) fn send_client_chat(&mut self, message: &str) -> io::Result<()> {
        self.fire_network_event(&mut ClientChatEvent {
            message: message.into(),
        })?;
        self.submit_chat_message(message)
    }

    pub(super) fn submit_chat_message(&mut self, message: &str) -> io::Result<()> {
        if self.net.client() {
            self.net
                .send_rpc(&RpcPacket::new(RpcId::SendChatMessage, |out| {
                    type_io::write_string(out, Some(message))
                })?)
        } else {
            let actor = self.logic.players.player(self.local_player_id).reference.clone();
            self.receive_chat_message(actor, Some(message))
        }
    }

    fn receive_chat_message(&mut self, actor: EntityHandle, message: Option<&str>) -> io::Result<()> {
        let mut context = DesktopServerChatContext {
            console_shown: self.ui.menu.console_shown(),
            registry: &self.content,
            cache: &self.asset_cache,
            chunks: &mut self.custom_chunks,
            entity_mapping: &self.entity_mapping,
            player_units: &self.player_units,
            planets: &mut self.planets,
            presets: &self.sector_presets,
            events: self.simulation_events.clone(),
            script_runtime: self.scripts.as_mut(),
            script_bundle: &self.ui.bundle,
            service: self.service.as_mut(),
            username: &self.os_username,
            local_player: self.local_player_id,
            chat: &mut self.ui.chat,
            audio: self.audio.as_mut(),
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
                    mindustry::content::runtime_context::unlocked_with_tech_node_registry(
                        logic, planets, presets, registry, key,
                    )
                };
                let mut world = NetworkWriteContext {
                    registry: *registry,
                    asset_cache: *cache,
                    custom_chunks: &mut **chunks,
                    entity_mapping: *entity_mapping,
                    player_units: *player_units,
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
                    |message| present_command(chat, audio.as_deref_mut(), message),
                )
            },
            |server, net, logic, message, settings, context| {
                present_chat(
                    context.chat,
                    context.audio.as_deref_mut(),
                    logic,
                    Some(message.formatted.clone()),
                    Some(&message.message),
                    Some(&message.sender),
                );
                context.fire_chat(server, net, logic, &message.sender, &message.message, settings)
            },
        )?;
        Ok(())
    }

    pub(super) fn submit_location_ping(
        &mut self,
        x: f32,
        y: f32,
        text: Option<&str>,
    ) -> io::Result<()> {
        if !self.net.client() {
            let actor = self.logic.players.player(self.local_player_id).reference.clone();
            self.net_server.ping_location(
                &mut self.net,
                &mut self.logic,
                Some(&actor),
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
                let player = logic.players.player(*context.local_player).reference.clone();
                context.menu_choice(client, logic, net, Some(player), menu_id, option)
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
                let player = logic.players.player(*context.local_player).reference.clone();
                context.text_input_result(client, logic, net, Some(player), id, text)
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
        result: &mut MenuResult,
    ) -> io::Result<()> {
        if self.net.invokes_locally(RpcId::MenuBuilderChoose) {
            self.with_network_client(|client, logic, net, context| {
                let player = logic.players.player(*context.local_player).reference.clone();
                context.menu_builder_choice(client, logic, net, Some(player), id, result)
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

fn present_chat(
    chat: &mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: Option<&mut NativeAudio>,
    logic: &mut Logic,
    formatted: Option<String>,
    raw: Option<&str>,
    sender: Option<&EntityHandle>,
) {
    if let Some(message) = formatted {
        chat.add_message(message);
    }
    if let Some(audio) = audio {
        audio.borrow_mut().play_ui("uiChat");
    }
    if let (Some(sender), Some(raw)) = (sender, raw) {
        let player = logic.players.resolve_handle_mut(sender);
        player.last_text = raw.to_owned();
        player.text_fade_time = 1.0;
    }
}

pub(super) fn present_command(
    chat: &mut mindustry::ui::fragments::chat_fragment::ChatFragment,
    audio: Option<&mut NativeAudio>,
    message: mindustry::net::client_commands::LocalCommandMessage,
) {
    // Player.sendMessage's local branch adds text only; the vote broadcast's
    // Call.sendMessage branch additionally plays uiChat, with no player bubble.
    chat.add_message(message.formatted);
    if message.play_sound {
        if let Some(audio) = audio {
            audio.borrow_mut().play_ui("uiChat");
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
    controlled_type: Option<&mut Option<mindustry::ContentId>>,
) -> io::Result<()> {
    let mut frame = UnitFrameContext {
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
        &mut frame,
        &mut logic.world,
        &mut logic.units,
        &mut logic.combat,
        connection,
        packet,
        controlled_type,
    )
}

fn receive_input_rpc(
    logic: &mut Logic,
    services: &mut RuntimeServices<'_>,
    connection: Option<ConnectionId>,
    packet: &RpcPacket,
) -> io::Result<()> {
    let weathers = &logic.weather.definitions;
    let mut frame = UnitFrameContext {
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
            use mindustry::ctype::ContentType;
            let content = match key.content_type {
                ContentType::Block => &world.blocks[key.id as usize].content,
                ContentType::Item => &world.items[key.id as usize].unlockable,
                ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
                ContentType::Unit => &units.unit_type(key.id).unlockable,
                ContentType::Status => &units.status_effects[key.id as usize].unlockable,
                ContentType::Weather => &weathers[key.id as usize].unlockable,
                ContentType::Planet => &frame.services.planets[key.id as usize].unlockable,
                ContentType::Sector => &frame.services.presets[key.id as usize].unlockable,
                ContentType::Team => {
                    return Ok(frame
                        .services
                        .registry
                        .team_entry(key.id)
                        .ok_or_else(|| {
                            io::Error::new(io::ErrorKind::InvalidData, "Missing TeamEntry owner")
                        })?
                        .tech_node
                        .is_some());
                }
                _ => unreachable!("TypeIO validates UnlockableContent before tech-node lookup"),
            };
            Ok(content.tech_node.is_some())
        },
    )
}

// Source: core/src/mindustry/io/TypeIO.java:559 (readEntity)
fn read_player_handle(input: &mut Reads<&[u8]>, logic: &Logic) -> io::Result<Option<EntityHandle>> {
    mindustry::net::rpc::read_player_handle(input, &logic.world)
}

// Source: core/src/mindustry/ui/fragments/HudFragment.java (setPlayerTeamEditor)
fn editor_team_packet(player: Option<EntityId>, team: TeamId) -> io::Result<RpcPacket> {
    RpcPacket::new(RpcId::SetPlayerTeamEditor, |out| {
        if let Some(player) = player {
            out.write_i32(player)?;
        }
        out.write_u8(team)
    })
}

fn set_editor_team(logic: &mut Logic, player: &EntityHandle, team: TeamId) {
    if logic.state.is_editor() {
        let player = logic.players.resolve_handle_mut(player);
        player.set_team(team, &mut logic.world, &mut logic.units);
        if player.local {
            logic.player_team = team;
        }
    }
}

fn receive_editor_team(logic: &mut Logic, packet: &RpcPacket) -> io::Result<()> {
    let (player, team) =
        packet.read(|input| Ok((read_player_handle(input, logic)?, input.read_u8()?)))?;
    if let Some(player) = player {
        set_editor_team(logic, &player, team);
    }
    Ok(())
}

fn receive_location_ping(
    logic: &mut Logic,
    local_player: EntityId,
    packet: &RpcPacket,
) -> io::Result<()> {
    let (actor, x, y, text) = packet.read(|input| {
        Ok((
            read_player_handle(input, logic)?,
            input.read_f32()?,
            input.read_f32()?,
            type_io::read_string(input)?,
        ))
    })?;
    mindustry::core::net_client::ping_location(
        logic,
        actor.as_ref(),
        Some(local_player),
        x,
        y,
        text.as_deref(),
    );
    Ok(())
}

// Source: TypeIO.readBulletType, ContentLoader.getByID, BulletType.createBullet
fn read_create_bullet(packet: &RpcPacket, combat: &CombatWorld) -> io::Result<Option<CreateBullet>> {
    packet.read(|input| {
        let id = input.read_i16()?;
        let spawn = CreateBullet::new(
            id,
            input.read_u8()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
            input.read_f32()?,
        );
        // Generated handled() reads all arguments before the null-type return.
        // Bullets are unnamed content; their live ordinals belong to CombatWorld.
        Ok(combat.bullet_types.get(id as usize).map(|_| spawn))
    })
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
            .map(UiAction::MenuCommand),
    );
    match packet.id {
        RpcId::SyncVariable
        | RpcId::SetFlag
        | RpcId::CreateMarker
        | RpcId::RemoveMarker
        | RpcId::UpdateMarker
        | RpcId::UpdateMarkerText
        | RpcId::UpdateMarkerTexture => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::logic_media_calls::read_client(logic, services, &packet)
            })?;
        }
        RpcId::ClientPacketReliable
        | RpcId::ClientPacketUnreliable
        | RpcId::ClientBinaryPacketReliable
        | RpcId::ClientBinaryPacketUnreliable => {
            context.with_services(client, logic, net, |logic, services| {
                mindustry::net::custom_packet_calls::read_client_packet(logic, services, &packet)
            })?;
        }
        RpcId::DebugStatusClient | RpcId::DebugStatusClientUnreliable => {
            let (value, last_snapshot) =
                packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
            crate::native_log::info!(
                "[{}] Debug status received. disconnected = {}, connected = {}, added = {}, begunConnecting = {} lastClientSnapshot = {}",
                if packet.id == RpcId::DebugStatusClient {
                    "RELIABLE"
                } else {
                    "UNRELIABLE"
                },
                value & 1 != 0,
                value & 2 != 0,
                value & 4 != 0,
                value & 8 != 0,
                last_snapshot,
            );
        }
        RpcId::SectorCapture => {
            packet.read(|_| Ok(()))?;
            context.sector_capture(client, logic, net)?;
        }
        RpcId::ClearObjectives => {
            packet.read(|_| Ok(()))?;
            logic.state.rules.objectives.clear();
        }
        RpcId::Researched => {
            let (content_type, id) = packet.read(|input| type_io::read_content(input))?;
            let key = ContentKey { content_type, id };
            let content = match content_type {
                ContentType::Block => {
                    if context.registry.name(content_type, id).is_none() {
                        return Ok(());
                    }
                    ContentValue::Block(context.registry.block_reference(id))
                }
                ContentType::Item
                | ContentType::Liquid
                | ContentType::Status
                | ContentType::Unit
                | ContentType::Weather
                | ContentType::Sector
                | ContentType::Planet => {
                    if context.registry.name(content_type, id).is_none() {
                        return Ok(());
                    }
                    ContentValue::Other(key)
                }
                ContentType::Team => {
                    if context.registry.team_entry(id).is_none() {
                        return Ok(());
                    }
                    ContentValue::Other(key)
                }
                _ => return Ok(()),
            };
            let campaign = logic.state.is_campaign();
            let was = if content_type == ContentType::Team {
                context
                    .registry
                    .team_entry(id)
                    .unwrap()
                    .unlockable
                    .unlocked_now_host_rules(campaign, true, &logic.state.rules.researched)
            } else {
                mindustry::content::runtime_context::unlockable_content_value(
                    &logic.world,
                    &logic.units,
                    &logic.weather.definitions,
                    context.planets,
                    context.presets,
                    &content,
                )
                .unlocked_now_host_rules(
                    campaign,
                    true,
                    &logic.state.rules.researched,
                )
            };
            logic.state.rules.researched.insert(content.clone());
            if !was {
                let mut event = UnlockEvent { content };
                context.with_frame(client, logic, net, |world, units, _, frame| {
                    frame.fire_event(world, units, &mut event, None, None)
                })?;
            }
        }
        RpcId::SetTile
        | RpcId::SetFloor
        | RpcId::SetOverlay
        | RpcId::SetTileBlocks
        | RpcId::SetTileFloors
        | RpcId::SetTileOverlays
        | RpcId::FillTileBlocks
        | RpcId::FillTileFloors
        | RpcId::FillTileOverlays
        | RpcId::RemoveTile
        | RpcId::SetTeam
        | RpcId::SetTeams => {
            context.with_editor_services(client, logic, net, |logic, services, editor| {
                let mut frame = UnitFrameContext {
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
                mindustry::net::tile_calls::read_set_tile(
                    editor,
                    &mut logic.world,
                    &mut logic.combat,
                    &mut access,
                    &mut frame,
                    &packet,
                )
            })?;
        }
        RpcId::Effect | RpcId::Effect2 | RpcId::EffectReliable => {
            effect_calls::read(&packet, context, logic, client, net)?;
        }
        RpcId::Sound | RpcId::SoundAt => sound_calls::read(&packet, context)?,
        RpcId::PlayMusic => {
            let (name, interrupt) =
                packet.read(|input| Ok((type_io::read_string(input)?, input.read_bool()?)))?;
            // A null wire name is ignored. Unresolved names still reach SoundControl
            // so an interrupt can stop the current track without starting another.
            if let (Some(name), Some(audio)) = (name, &logic.world.processors.audio) {
                audio.play_music_named(
                    &name, interrupt, &logic.state, context.ui.settings.settings.get_int("musicvol"),
                );
            }
        }
        RpcId::SpawnEffect => {
            let (x, y, rotation, unit_type) = packet.read(|input| {
                let x = input.read_f32()?;
                let y = input.read_f32()?;
                let rotation = input.read_f32()?;
                // TypeIO.readUnitType binds the current content at delivery;
                // ContentLoader.getByID returns null for an absent ordinal.
                let unit_type = logic.units.unit_types.get(&input.read_i16()?).cloned();
                Ok((x, y, rotation, unit_type))
            })?;
            context.with_frame(client, logic, net, |world, _, _, frame| {
                mindustry::ai::WaveSpawner::emit_spawn_effect(
                    world, frame, x, y, rotation, unit_type,
                );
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
                    .menu_builder(builder)?
                    .into_iter()
                    .map(UiAction::MenuCommand),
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
            // Menus.menuBuilderUpdate looks up a null table ID and returns
            // when no matching element exists; the generated Java reader does
            // not reject the nullable wire string.
            let Some(table) = table else {
                return Ok(());
            };
            context.ui.menus.menu_builder_update(id, &table, &builder)?;
        }
        RpcId::HideMenuBuilder => {
            let id = packet.read(|input| input.read_i32())?;
            context.pending_actions.extend(
                context
                    .ui
                    .menus
                    .hide_menu_builder(id)
                    .into_iter()
                    .map(UiAction::MenuCommand),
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
            let (actor, id, option) = packet.read(|input| {
                Ok((
                    read_player_handle(input, logic)?,
                    input.read_i32()?,
                    input.read_i32()?,
                ))
            })?;
            context.menu_choice(client, logic, net, actor, id, option)?;
        }
        RpcId::TextInputResult => {
            let (actor, id, text) = packet.read(|input| {
                Ok((
                    read_player_handle(input, logic)?,
                    input.read_i32()?,
                    type_io::read_string(input)?,
                ))
            })?;
            context.text_input_result(client, logic, net, actor, id, text.as_deref())?;
        }
        RpcId::MenuBuilderChoose => {
            let (actor, id, mut result) = packet.read(|input| {
                Ok((
                    read_player_handle(input, logic)?,
                    input.read_i32()?,
                    MenuResult::read(input)?,
                ))
            })?;
            context.menu_builder_choice(client, logic, net, actor, id, &mut result)?;
        }
        RpcId::Connect => {
            let (ip, port) =
                packet.read(|input| Ok((type_io::read_string(input)?, input.read_i32()?)))?;
            let ip =
                ip.ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Connect.ip is null"))?;
            if !context.ui.menu.platform.steam
                && (ip.starts_with("steam:") || ip.starts_with("steamserver:"))
            {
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
                    .map(UiAction::JoinCommand),
            );
        }
        RpcId::EntitySnapshot => {
            if let Err(error) = context.with_services(client, logic, net, |logic, services| {
                mindustry::net::snapshot::read_entity_snapshot(logic, &packet, services)
            }) {
                crate::native_log::error!("[NetClient] Error reading entity snapshot: {error}");
            }
        }
        RpcId::StateSnapshot => {
            let item_count = logic.world.items.len();
            context.with_services(client, logic, net, |logic, services| {
                mindustry::core::net_client::state_snapshot(logic, &packet, services, item_count)
            })?;
        }
        RpcId::BlockSnapshot => {
            let time = logic.time.time;
            if let Err(error) =
                context.with_weather_frame(client, logic, net, |world, units, combat, weather, frame| {
                    NetClient::block_snapshot(
                        world, units, combat, &weather.definitions, frame, &packet, time,
                    )
                })
            {
                crate::native_log::error!("[NetClient] Error reading block snapshot: {error}");
            }
        }
        RpcId::PingResponse => client.ping_response(packet.read(|input| input.read_i64())?),
        RpcId::HiddenSnapshot => {
            let ids = packet.read(|input| type_io::read_int_seq(input))?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                NetClient::hidden_snapshot(world, units, combat, frame, &ids);
                Ok(())
            })?;
        }
        RpcId::ClientPlanSnapshotReceived => {
            client.client_plan_snapshot_received(logic, &packet, context.registry)?
        }
        RpcId::SetRules => client.apply_rules(logic, &packet, context.registry)?,
        RpcId::SetRule => client.apply_rule(logic, &packet, context.registry)?,
        RpcId::SetObjectives => client.apply_objectives(logic, &packet, context.registry)?,
        RpcId::SetMapArea => {
            context.with_frame(client, logic, net, |world, units, _, frame| {
                NetClient::set_map_area(world, units, frame, &packet)
            })?;
        }
        RpcId::SetPlayerTeamEditor => receive_editor_team(logic, &packet)?,
        RpcId::GameOver => {
            let winner = packet.read(|input| input.read_u8())?;
            let timers = logic.world.timers.clone();
            client.game_over(logic, *context.local_player, winner, |delay, winner| {
                let task = context.app_tasks.repeating(move |app| app.show_restart_dialog(winner));
                timers.run(delay, mindustry::entities::simulation_timers::SimulationTask::Post(task));
            });
        }
        RpcId::UpdateGameOver => client.update_game_over(
            logic,
            Some(*context.local_player),
            false,
            packet.read(|input| input.read_u8())?,
        ),
        RpcId::PlayerDisconnect => {
            let id = packet.read(|input| input.read_i32())?;
            context.with_frame(client, logic, net, |world, units, _, frame| {
                NetClient::player_disconnect(world, units, frame, id)
            })?;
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
                logic.with_script_frame(services, |world, units, combat, scripts, frame| {
                    mindustry::game::objective_runtime::complete_objective_body(
                        world, units, combat, scripts, frame, index, delta,
                    )
                })
            })?;
            if let Some(error) = error {
                crate::native_log::error!("[ObjectiveScript] {error}");
            }
        }
        RpcId::CreateBullet => {
            let Some(spawn) = read_create_bullet(&packet, &logic.combat)? else {
                return Ok(());
            };
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                combat.execute_create_bullet_body(
                    world,
                    spawn,
                    &mut mindustry::entities::UnitCombatAccess::new(units),
                    frame,
                    None,
                    None,
                )
            })?;
        }
        RpcId::LogicExplosion => {
            let (team, x, y, radius, damage, air, ground, pierce, effect) =
                packet.read(|input| {
                    Ok((
                        Some(input.read_u8()?),
                        input.read_f32()?,
                        input.read_f32()?,
                        input.read_f32()?,
                        input.read_f32()?,
                        input.read_bool()?,
                        input.read_bool()?,
                        input.read_bool()?,
                        input.read_bool()?,
                    ))
                })?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::world::blocks::logic::runtime::logic_explosion_body(
                    world, units, combat, frame, team, x, y, radius, damage, air, ground, pierce,
                    effect,
                )
                .map_err(io::Error::other)
            })?;
        }
        RpcId::CreateWeather => {
            let (weather, intensity, duration, wind_x, wind_y) = packet.read(|input| {
                Ok((
                    input.read_i16()?,
                    input.read_f32()?,
                    input.read_f32()?,
                    input.read_f32()?,
                    input.read_f32()?,
                ))
            })?;
            context.with_services(client, logic, net, |logic, _services| {
                logic.weather.create_weather(
                    &mut logic.world,
                    weather,
                    intensity,
                    duration,
                    mindustry::arc::math::Vec2::new(wind_x, wind_y),
                );
                Ok(())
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
            let (tile, player) = packet.read(|input| {
                Ok((
                    type_io::read_tile(input, &logic.world.tiles)?,
                    read_player_handle(input, logic)?,
                ))
            })?;
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::world::blocks::storage::CoreBlock::player_spawn(
                    world,
                    units,
                    combat,
                    frame,
                    tile.as_ref(),
                    player.as_ref(),
                )
            })?;
        }
        RpcId::BuildingControlSelect | RpcId::UnitBuildingControlSelect => {
            context.with_input_services(client, logic, net, |logic, services, input| {
                receive_building_control_rpc(
                    logic,
                    services,
                    None,
                    &packet,
                    Some(&mut input.controlled_type),
                )
            })?;
        }
        RpcId::UnitTetherBlockSpawned => {
            let (position, id) = packet.read(|input| Ok((input.read_i32()?, input.read_i32()?)))?;
            context.with_frame(client, logic, net, |world, _, _, frame| {
                mindustry::world::blocks::units::CargoRuntime::unit_tether_block_spawned(
                    world,
                    frame,
                    (position != -1).then_some(position),
                    id,
                );
                Ok(())
            })?;
        }
        RpcId::AssemblerDroneSpawned | RpcId::AssemblerUnitSpawned => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::assembler_calls::read_client(world, units, combat, frame, &packet)
            })?;
        }
        id if mindustry::net::input_calls::handles(id) => {
            context.with_services(client, logic, net, |logic, services| {
                receive_input_rpc(logic, services, None, &packet)
            })?;
        }
        id if mindustry::net::payload_calls::handles(id) => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::payload_calls::read_call(frame, world, units, combat, None, &packet)
            })?;
        }
        id if mindustry::net::item_transfer_calls::handles(id) => {
            context.with_frame(client, logic, net, |world, units, combat, frame| {
                mindustry::net::item_transfer_calls::read_call(world, units, combat, frame, &packet)
            })?;
        }
        id if mindustry::net::construction_calls::handles(id) => {
            // Weather definitions stay borrowed from this same Logic while its
            // simulation fields are split for the synchronous construction body.
            context.with_services(client, logic, net, |logic, services| {
                let weathers = &logic.weather.definitions;
                let mut frame = UnitFrameContext {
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
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &packet,
                    &|key, world, units, frame| {
                        use mindustry::ctype::ContentType;
                        let content = match key.content_type {
                            ContentType::Block => &world.blocks[key.id as usize].content,
                            ContentType::Item => &world.items[key.id as usize].unlockable,
                            ContentType::Liquid => &world.liquids[key.id as usize].unlockable,
                            ContentType::Unit => &units.unit_type(key.id).unlockable,
                            ContentType::Status => {
                                &units.status_effects[key.id as usize].unlockable
                            }
                            ContentType::Weather => &weathers[key.id as usize].unlockable,
                            ContentType::Planet => {
                                &frame.services.planets[key.id as usize].unlockable
                            }
                            ContentType::Sector => {
                                &frame.services.presets[key.id as usize].unlockable
                            }
                            ContentType::Team => {
                                return Ok(frame
                                    .services
                                    .registry
                                    .team_entry(key.id)
                                    .ok_or_else(|| {
                                        io::Error::new(
                                            io::ErrorKind::InvalidData,
                                            "Missing TeamEntry owner",
                                        )
                                    })?
                                    .tech_node
                                    .is_some());
                            }
                            _ => unreachable!(
                                "TypeIO validates UnlockableContent before tech-node lookup"
                            ),
                        };
                        Ok(content.tech_node.is_some())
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
        // Source: core/src/mindustry/world/Tile.java:919 (buildDestroyed)
        // Source: core/src/mindustry/game/Teams.java:506 (destroyPayload)
        RpcId::BuildDestroyed | RpcId::DestroyPayload => {
            let position = packet.read(|input| input.read_i32())?;
            if let Some(build) = logic.world.current_build_ref(position) {
                context.with_frame(client, logic, net, |world, units, combat, frame| {
                    if packet.id == RpcId::BuildDestroyed {
                        let mut access = mindustry::entities::UnitCombatAccess::new(units);
                        mindustry::world::blocks::defense::block_unit_world::killed(
                            world,
                            combat,
                            &mut access,
                            frame,
                            &build,
                            None,
                            None,
                        )
                    } else {
                        units.destroy_building_unit_payload(world, combat, frame, &build)
                    }
                })?;
            }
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
        RpcId::PingLocation => receive_location_ping(logic, *context.local_player, &packet)?,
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
                    read_player_handle(input, logic)?,
                ))
            })?;
            context.message(client, logic, net, formatted, raw, sender)?;
        }
        RpcId::SetHudText
        | RpcId::SetHudTextReliable
        | RpcId::HideHudText
        | RpcId::Announce
        | RpcId::InfoToast
        | RpcId::InfoPopup
        | RpcId::InfoPopup2
        | RpcId::InfoPopupReliable
        | RpcId::InfoPopupReliable2 => {
            mindustry::net::hud_calls::read_client(
                &mut context.ui.hud,
                &context.ui.announcements,
                &packet,
            )?;
        }
        RpcId::InfoMessage => {
            if let Some(message) = packet.read(|input| type_io::read_string(input))? {
                context.ui.show_text("", message, align::CENTER);
            }
        }
        RpcId::WarningToast => {
            use mindustry::graphics::draw::FontKind;
            let (code, text) = packet
                .read(|input| Ok((input.read_i32()? as u16, type_io::read_string(input)?)))?;
            if !logic.state.is_menu()
                && let (Some(icon), Some(text)) = (char::from_u32(u32::from(code)), text)
                && context
                    .native
                    .as_ref()
                    .unwrap()
                    .renderer
                    .font_metrics()
                    .has_glyph(FontKind::Icon, icon)
            {
                context
                    .ui
                    .announcements
                    .show_toast(&logic.world.app_tasks, icon, text);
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
            let (player, info) = packet.read(|input| read_trace(input, logic))?;
            if let Some(player) = player {
                context
                    .ui
                    .traces
                    .show(logic.players.resolve_handle(&player), &info);
            }
        }
        RpcId::Kick => {
            let reason = packet.read(|input| type_io::read_string(input))?;
            client.disconnect_quietly(net)?;
            context.reset_world(client, logic, net)?;
            context.ui.loading.hide();
            context.ui.join.connection_cancelled();
            context
                .ui
                .show_text("@disconnect", reason.unwrap_or_default(), align::LEFT);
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
            context.ui.loading.hide();
            context.ui.join.connection_cancelled();
            if reason == KickReason::ServerRestarting {
                let task =
                    context
                        .ui
                        .join
                        .reconnect(&logic.world.app_tasks, |generation, address| {
                            context.app_tasks.repeating(move |app| {
                                app.start_reconnect_ping(generation, address.ip, address.port);
                                Ok(())
                            })
                        });
                if let Some(task) = task {
                    context.ui.loading.show("@reconnecting");
                    let cancel = context.cancel_loading.clone();
                    context.ui.loading.set_button(move || {
                        task.cancel();
                        cancel.set(true);
                    });
                }
            } else if !reason.quiet() {
                let reason_text = format!("@{}", reason.text_key());
                if let Some(text) = context.ui.bundle.get(&reason.extra_text_key()) {
                    context.ui.show_text(reason_text, text.to_owned(), align::CENTER);
                } else {
                    context.ui.show_text("@disconnect", reason_text, align::CENTER);
                }
            }
        }
        RpcId::WorldDataBegin => {
            packet.read(|_| Ok(()))?;
            context.with_services(client, logic, net, |logic, services| {
                logic.clear_groups(services)
            })?;
            client.clear_removed_entities();
            context.reset_world(client, logic, net)?;
            client.world_data_begin(net);
            context.ui.loading.show("@connecting.establish");
            let cancel = context.cancel_loading.clone();
            context.ui.loading.set_button(move || cancel.set(true));
        }
        _ => return Err(unhandled_rpc(&packet)),
    }
    Ok(())
}

fn read_trace(
    input: &mut Reads<&[u8]>,
    logic: &Logic,
) -> io::Result<(Option<EntityHandle>, TraceInfo)> {
    Ok((
        read_player_handle(input, logic)?,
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

#[cfg(test)]
mod tests {
    use super::*;
    use mindustry::{
        core::World,
        world::{Block, BlockClass, BlockStore},
    };

    fn player_logic() -> Logic {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        Logic::new(World::new(blocks, 0, 0), Vec::new(), 0)
    }

    fn create_bullet_packet(id: i16) -> io::Result<RpcPacket> {
        RpcPacket::new(RpcId::CreateBullet, |out| {
            out.write_i16(id)?;
            out.write_u8(201)?;
            for value in [12.5, -34.0, 120.0, -1.0, 0.75, 1.5] {
                out.write_f32(value)?;
            }
            Ok(())
        })
    }

    #[test]
    fn create_bullet_resolves_live_types_and_preserves_wire_fields() -> io::Result<()> {
        use mindustry::entities::bullet::BulletDefinition;
        let mut combat = CombatWorld::default();
        combat.allocate_definition(BulletDefinition::Base(Default::default()));
        for id in [i16::MIN, -2, -1, 1, i16::MAX] {
            assert!(read_create_bullet(&create_bullet_packet(id)?, &combat)?.is_none());
        }
        let first = read_create_bullet(&create_bullet_packet(0)?, &combat)?.unwrap();
        assert_eq!(first.bullet_type, 0);
        combat.allocate_definition(BulletDefinition::Base(Default::default()));
        let spawn = read_create_bullet(&create_bullet_packet(1)?, &combat)?.unwrap();
        assert_eq!((spawn.bullet_type, spawn.team), (1, 201));
        assert_eq!((spawn.position.x, spawn.position.y), (12.5, -34.0));
        assert_eq!((spawn.angle, spawn.damage), (120.0, -1.0));
        assert_eq!((spawn.velocity_scale, spawn.lifetime_scale), (0.75, 1.5));
        Ok(())
    }

    #[test]
    fn create_bullet_reads_all_arguments_even_for_missing_types() -> io::Result<()> {
        let mut packet = create_bullet_packet(-1)?;
        packet.data.pop();
        assert!(matches!(
            read_create_bullet(&packet, &CombatWorld::default()),
            Err(error) if error.kind() == io::ErrorKind::UnexpectedEof
        ));
        Ok(())
    }

    #[test]
    fn forwarded_editor_team_requires_editor_and_synced_player() -> io::Result<()> {
        let mut logic = player_logic();
        let peer = logic.players.create();
        logic.players.player_mut(peer).team = 1;
        logic.players.add(peer);
        let packet = editor_team_packet(Some(peer), 2)?;

        receive_editor_team(&mut logic, &packet)?;
        assert_eq!(logic.players.player(peer).team, 1);

        logic.state.rules.editor = true;
        receive_editor_team(&mut logic, &packet)?;
        assert_eq!(logic.players.player(peer).team, 2);

        logic.players.remove(peer, &mut logic.world, &mut logic.units, &logic.state.rules)
            .map_err(io::Error::other)?;
        logic.players.player_mut(peer).team = 1;
        receive_editor_team(&mut logic, &packet)?;
        assert_eq!(logic.players.player(peer).team, 1);
        Ok(())
    }

    #[test]
    fn forwarded_ping_resolves_player_at_delivery() -> io::Result<()> {
        let mut logic = player_logic();
        let local = logic.players.create();
        let peer = logic.players.create();
        let packet = location_packet(Some(peer), 12.0, 34.0, Some(&"🌐".repeat(21)))?;

        receive_location_ping(&mut logic, local, &packet)?;
        assert_eq!(logic.players.player(peer).ping_time, 0.0);

        logic.players.add(peer);
        receive_location_ping(&mut logic, local, &packet)?;
        let player = logic.players.player(peer);
        assert_eq!(
            (player.ping_x, player.ping_y, player.ping_time),
            (12.0, 34.0, 1.0)
        );
        assert_eq!(player.ping_text, Some(format!("{}...", "🌐".repeat(20))));

        logic.players.remove(peer, &mut logic.world, &mut logic.units, &logic.state.rules)
            .map_err(io::Error::other)?;
        logic.players.player_mut(peer).ping_time = 0.0;
        receive_location_ping(&mut logic, local, &packet)?;
        assert_eq!(logic.players.player(peer).ping_time, 0.0);
        Ok(())
    }
}
