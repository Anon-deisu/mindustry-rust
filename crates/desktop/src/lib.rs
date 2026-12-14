// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: core/src/mindustry/ClientLauncher.java
mod shader_dialect;
pub mod client_input;
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
mod desktop_input_adapter;
mod native_input_controller;
mod mobile_gestures;
mod native_mobile_input;
mod native_mobile_destroy;
mod native_mobile_render;
mod native_mobile_host;
mod native_mobile_host_frame;
pub mod client_surface;
pub mod client_runtime;
pub mod client_services;
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
mod desktop_services;
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
mod desktop_surface;
mod asset_runtime;
mod startup_launcher;
mod load_renderer_gpu;
mod audio_backend;
mod native_audio_host;
mod native_music;
mod disabled_music;
mod camera;
mod campaign_context;
mod capture_save;
mod construct_gpu;
mod data_patch_editor;
mod map_assets_editor;
mod map_objectives_editor;
mod map_resize_editor;
mod map_processors_editor;
mod map_info_editor;
mod map_assets_runtime;
mod map_assets_icons;
mod floor_icons;
mod map_asset_audio;
pub mod desktop_launcher;
mod effects;
mod editor_image_import;
mod editor_in_game;
mod editor_maps;
mod fog_gpu;
mod font;
mod frame_rate;
mod inspection;
mod light_gpu;
mod map_preview_gpu;
mod launch_render;
mod native_building_config;
mod native_building_selection;
mod native_builder_plan;
mod native_placement;
mod native_payload_draw;
mod native_world_lights;
mod native_campaign;
mod native_campaign_capture;
mod native_command_selection;
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
mod native_file_dialog;
mod native_network;
mod native_minimap;
mod native_control;
mod native_lifecycle;
mod loading_launch;
mod native_draw_group;
mod native_markers;
mod native_text;
mod native_console;
mod native_hud_status;
mod native_tooltips;
mod native_ui_scene;
mod native_editor_input;
mod performance_overlay;
mod planet_gpu;
mod process_metrics;
mod renderer;
mod save_controller;
mod sector_generate;
mod ui_actions;
mod mod_catalog;

use audio_backend::NativeAudio;
use camera::Camera;
use native_input_controller::NativeInputController;
use desktop_launcher::DesktopConfig;
use client_surface::ClientSurface;
use mindustry::{
    audio::{MusicFrame, SoundControl},
    content::ContentRegistry,
    core::{ContentLoader, Logic, State, Version, perf_counter::{self, PerfCounter}},
    game::{Gamemode, Team, Waves},
    graphics::{
        BlockRenderer, MenuRenderer, UnitRenderer,
        draw::{DrawList, RegionSource},
    },
    input::{InputState, Key},
    ui::{Bundle, Ui, UiAction, UiInput},
};
use renderer::Renderer;
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    time::Instant,
};
use crate::client_input::{ClientInput, ElementState, MouseButton, MouseScrollDelta, KeyCode, PhysicalPosition, Touch, TouchPhase, ModifiersState};
use crate::client_runtime::ClientControl;
#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
use winit::event_loop::{ControlFlow, EventLoop};

fn mod_load_messages(report: mindustry::modding::mods::ModLoadReport) -> Vec<String> {
    let mut messages = report.warnings;
    messages.extend(report.failures.into_iter().map(|failure| {
        format!("{}: {}", failure.file.display(), failure.message)
    }));
    messages
}

struct NativeWindow {
    renderer: Renderer,
    surface: std::rc::Rc<dyn ClientSurface>,
}
struct Application {
    config: DesktopConfig,
    save_name_locale: Option<String>,
    ui: Ui,
    native: Option<NativeWindow>,
    startup_renderer: Option<Renderer>,
    input: InputState,
    desktop_zoom_wheel: f32,
    last_frame: Instant,
    native_text_modifiers: ModifiersState,
    native_text_focused_field: Option<u64>,
    frames: u64,
    draw_list: DrawList,
    error: Option<String>,
    logic: Logic,
    control_lifecycle: std::rc::Rc<std::cell::RefCell<mindustry::core::control_lifecycle::ControlLifecycle>>,
    content: ContentRegistry,
    planets: mindustry::content::Planets,
    planet_renderer: mindustry::graphics::g3d::PlanetRenderer,
    sector_presets: mindustry::content::SectorPresets,
    tech_tree: mindustry::content::TechTree,
    loadouts: mindustry::content::Loadouts,
    universe: mindustry::game::Universe,
    saves: mindustry::game::Saves,
    asset_cache: mindustry::modding::data_asset_cache::DataAssetCache,
    custom_chunks: mindustry::io::save_runtime::CustomChunks,
    entity_mapping: std::collections::BTreeMap<i16, String>,
    campaign_events: campaign_context::CampaignEvents,
    landing_buildings: campaign_context::LandingBuildings,
    native_files: save_controller::NativeFileQueue,
    save_tasks: Vec<(Instant, save_controller::SaveControlTask)>,
    ui_actions: ui_actions::NativeUiState,
    mod_catalog: mod_catalog::NativeModCatalog,
    network_state: native_network::NativeNetworkState,
    preview_locks: native_network::MapPreviewLocks,
    native_campaign: native_campaign::NativeCampaignState,
    net: mindustry::net::Net,
    net_client: mindustry::core::net_client::NetClient,
    net_server: mindustry::core::net_server::NetServer,
    mods: mindustry::modding::Mods,
    file_tree: std::rc::Rc<mindustry::core::FileTree>,
    scripts: Option<mindustry::modding::scripts::Scripts>,
    script_events: mindustry::modding::console_event_host::ScriptEventRegistry,
    mod_messages: Vec<String>,
    launch_id_file: PathBuf,
    schematics: mindustry::game::SchematicsLibrary,
    schematic_tags: Vec<String>,
    player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    service: Option<mindustry::core::simulation_events::ActiveGameService>,
    os_username: String,
    serpulo_items: Vec<mindustry::type_::ItemRef>,
    erekir_items: Vec<mindustry::type_::ItemRef>,
    erekir_only_items: Vec<mindustry::type_::ItemRef>,
    waves: Waves,
    blocks: BlockRenderer,
    debug_collision_renderer: mindustry::graphics::debug_collision_renderer::DebugCollisionRenderer,
    camera: Camera,
    map_render_dirty: bool,
    audio: Option<NativeAudio>,
    disabled_music: crate::native_audio_host::DisabledMusicOwner,
    native_assets: asset_runtime::NativeAssetState,
    sound: SoundControl,
    services: Box<dyn client_services::ClientServices>,
    /// Final Arc Scl value, including mobile density policy and user product.
    ui_scale: f32,
    ui_scale_addition: f32,
    fps_cap: i32,
    next_frame: Instant,
    menu_renderer: MenuRenderer,
    fog_renderer: mindustry::graphics::fog_renderer::FogRenderer,
    lights: mindustry::graphics::light_renderer::LightRenderer,
    local_player_id: mindustry::EntityId,
    bindings: mindustry::input::KeyBindings,
    input_controller: NativeInputController,
    mobile_ui_consumed: bool,
    command_gesture: native_command_selection::CommandGesture,
    native_minimap: native_minimap::NativeMinimapState,
    unlock_events: Vec<mindustry::ctype::ContentValue>,
    inspection: inspection::Inspection,
    visual_effects: effects::VisualEffects,
    native_launch: launch_render::NativeLaunchState,
    performance_overlay: performance_overlay::PerformanceOverlay,
    performance_overlay_input_captured: bool,
    performance_overlay_buttons: std::collections::HashSet<MouseButton>,
    performance_overlay_touch: Option<u64>,
    plan_config_touch: Option<u64>,
}

impl Application {
    async fn new(config: DesktopConfig, loading: &mut startup_launcher::StartupLoader, services: Box<dyn client_services::ClientServices>) -> Result<Box<Self>, Box<dyn Error>> {
        let mut bundle = Bundle::parse(&fs::read_to_string(
            config.assets.join("bundles/bundle.properties"),
        )?)?;
        let mut settings = mindustry::ui::dialogs::settings_menu_dialog::SettingsMenuDialog::new(&bundle);
        settings.configure_platform(mindustry::ui::dialogs::settings_menu_dialog::SettingsPlatform {
            mobile: loading.startup.mobile,
            ios: loading.startup.ios,
            steam: false,
        });
        settings.settings.set_app_name("MindustryRust");
        if let Some(directory) = &config.data_directory {
            settings.settings.set_data_directory(directory);
        }
        settings.settings.load()?;
        loading.stage_settings("settings", &mut settings.settings).await?;
        loading.stage_settings("bundles", &mut settings.settings).await?;
        let system_locale = system_locale();
        let selected_locale = config
            .locale
            .clone()
            .or_else(|| {
                settings
                    .settings
                    .get_string("locale")
                    .filter(|locale| *locale != "default")
                    .map(str::to_owned)
            });
        let locale = selected_locale.clone().unwrap_or_else(|| system_locale.clone());
        let language = locale.split('_').next().unwrap();
        for variant in if language == locale {
            vec![locale.as_str()]
        } else {
            vec![language, locale.as_str()]
        } {
            let path = config
                .assets
                .join(format!("bundles/bundle_{variant}.properties"));
            if path.is_file() {
                bundle = Bundle::with_parent(variant, bundle);
                bundle.overlay(&fs::read_to_string(path)?)?;
            }
        }
        let mut locales = vec!["en".into()];
        for entry in fs::read_dir(config.assets.join("bundles"))? {
            let name = entry?.file_name();
            let name = name.to_string_lossy();
            if let Some(locale) = name
                .strip_prefix("bundle_")
                .and_then(|s| s.strip_suffix(".properties"))
            {
                locales.push(locale.to_owned());
            }
        }
        settings.loaded();
        settings.settings.defaults(
            "ip",
            mindustry::arc::settings::SettingValue::String("localhost".into()),
        );
        settings.settings.defaults(
            "name",
            mindustry::arc::settings::SettingValue::String(String::new()),
        );
        settings.settings.defaults(
            "color-0",
            mindustry::arc::settings::SettingValue::Int(
                mindustry::ui::dialogs::palette_dialog::PLAYER_COLORS[8].rgba() as i32,
            ),
        );
        settings
            .settings
            .defaults("lastBuild", mindustry::arc::settings::SettingValue::Int(0));
        // ClientLauncher constructs Renderer before Vars.loadSettings sets Scl.product.
        let camera = Camera::new(loading.ui_scale);
        let ui_scale = client_services::ui_scale(
            loading.startup.mobile, loading.display.scale_factor() as f32,
            loading.startup.scale_addition, settings.settings.get_int("uiscale").max(25) as f32 / 100.0,
        );
        let fps_cap = if loading.startup.ios { 0 } else { settings.settings.get_int("fpscap") };
        let contributors = fs::read_to_string(config.assets.join("contributors"))?;
        loading.preferences(ui_scale, fps_cap, settings.settings.key_size(), settings.settings.get_bool("vsync"))?;
        loading.stage_settings("tech", &mut settings.settings).await?;
        loading.load_tech(&config.assets)?;
        loading.stage_settings("assetCache", &mut settings.settings).await?;
        let data_directory = settings.settings.get_data_directory();
        fs::create_dir_all(&data_directory)?;
        let launch_id_file = data_directory.join("launchid.dat");
        let failed_to_launch = launch_id_file.exists();
        if !failed_to_launch {
            fs::write(&launch_id_file, "go away")?;
        }
        loading.launch.marker_created(&launch_id_file);
        fs::create_dir_all(data_directory.join("assetCache"))?;
        let mut asset_cache = mindustry::modding::data_asset_cache::DataAssetCache::new(
            data_directory.join("assetCache"),
        );
        asset_cache.load()?;
        loading.stage_settings("mods", &mut settings.settings).await?;
        let version = Version::current();
        let mut mods = mindustry::modding::Mods::new(
            data_directory.join("mods"), data_directory.join("mods-cache"),
        );
        let mut mod_messages = mod_load_messages(mods.load(
            &mut settings.settings,
            &mindustry::modding::mods::ModLoadOptions {
                version: &version, headless: false, failed_to_launch,
                // Original standalone defaults. No JVM provider is substituted.
                skip_mod_code: false, workshop_files: &[],
            },
        )?);
        let mut file_tree = mindustry::core::FileTree::new(Some(config.assets.clone()));
        mods.build_files(&mut file_tree)?;
        let file_tree = std::rc::Rc::new(file_tree);
        mod_messages.extend(mod_load_messages(mods.load_bundles(&mut bundle)));
        loading.mods_count = Some(mods.mods.len());
        loading.stage_settings("contentcreate", &mut settings.settings).await?;
        let mut loader = ContentLoader::new();
        let mindustry::core::content_loader::BaseContent {
            world,
            statuses,
            unit_types,
            combat,
            mut planets,
            serpulo_items,
            erekir_items,
            erekir_only_items,
        } = loader.create_base_content()?;
        let mut ui = Ui::new(
            bundle, format!("{} (Rust port)", Version::current().combined()),
            world.block_ref(mindustry::content::Blocks::STONE), settings,
        );
        ui.placement.set_mobile(loading.startup.mobile);
        ui.menu.platform.mobile = loading.startup.mobile;
        ui.menu.platform.ios = loading.startup.ios;
        ui.about.ios = loading.startup.ios;
        ui.mod_browser.mobile = loading.startup.mobile;
        ui.mod_browser.ios = loading.startup.ios;
        ui.hud.mobile = loading.startup.mobile;
        ui.chat.mobile = loading.startup.mobile;
        ui.players.mobile = loading.startup.mobile;
        ui.database.mobile = loading.startup.mobile;
        ui.join.mobile = loading.startup.mobile;
        ui.mods.mobile = loading.startup.mobile;
        ui.game_data.mobile = loading.startup.mobile;
        ui.canvas.mobile = loading.startup.mobile;
        ui.paused_dialog.mobile = loading.startup.mobile;
        ui.research_dialog.mobile = loading.startup.mobile;
        ui.difficulty_guide.mobile = loading.startup.mobile;
        ui.planet_dialog.loadouts.mobile = loading.startup.mobile;
        ui.planet_dialog.loadouts.loadout.mobile = loading.startup.mobile;
        ui.system_locale = system_locale;
        ui.language.set_locales(locales);
        ui.load_persistent_ui();
        ui.set_contributors(&contributors);
        loading.stage_settings("sector-presets", &mut ui.settings.settings).await?;
        let mut sector_presets = mindustry::content::SectorPresets::load(
            &mut loader.registry,
            &mut planets.all,
            Some(&config.assets),
            Version::current().build,
            Some(&ui.bundle),
        )?;
        fs::create_dir_all(data_directory.join("saves"))?;
        fs::create_dir_all(data_directory.join("previews"))?;
        fs::create_dir_all(data_directory.join("schematics"))?;
        fs::create_dir_all(data_directory.join("maps"))?;
        mindustry::net::administration::install_config_defaults(&mut ui.settings.settings, false);
        let mut net_server = mindustry::core::net_server::NetServer::new(
            mindustry::net::administration::Administration::load(&ui.settings.settings)?,
            false,
        );
        let schematic_tags = ui.settings.settings.get_json("schematic-tags", Vec::new);
        let saves = mindustry::game::Saves::new(
            data_directory.join("saves"),
            data_directory.join("previews"),
        );
        loading.stage_settings("runtime", &mut ui.settings.settings).await?;
        let mut logic = Logic::new(
            world,
            statuses,
            unit_types,
            combat,
            loader.registry.count(mindustry::ctype::ContentType::Unit),
            &loader.registry,
        );
        NativeAudio::declare_sound_sources(&config.assets, &logic.declared_sounds)?;
        logic.world.wall_timers.set_desktop(!loading.startup.mobile);
        logic.weather.definitions = loader.weather_defs;
        let loadouts = mindustry::content::Loadouts::load(
            &loader.registry, &logic.world, &logic.units,
            &|key| mindustry::content::runtime_context::read_tech_node(
                &logic.world, &logic.units, &logic.weather.definitions,
                &planets.all, &sector_presets.all, key,
            ),
        )?;
        mindustry::content::Blocks::load_turrets(
            &mut logic.world,
            &mut logic.combat,
            &mut logic.units,
            &mut loader.registry,
        )?;
        let visual_effects = effects::VisualEffects::new(&mut logic);
        let mut universe = mindustry::game::Universe::new(&ui.settings.settings, logic.world.items.len());
        let mut schematics = mindustry::game::SchematicsLibrary::new(data_directory.join("schematics"));
        let mut tech_tree = mindustry::content::runtime_context::load_tech_tree(
            &mut logic, &mut planets, &mut sector_presets, &mut ui.settings.settings,
            Some(&ui.bundle), &serpulo_items,
        );
        let mut audio = if config.audio {
            let mut audio = NativeAudio::new_with_tree(
                &config.assets, std::rc::Rc::clone(&file_tree), !mods.ordered_mods().is_empty(),
                &logic.declared_sounds,
            )?;
            if !loading.startup.mobile {
                audio.set_sfx_volume(ui.settings.settings.get_int("sfxvol"));
            }
            Some(audio)
        } else {
            None
        };
        let disabled_music = if audio.is_none() {
            crate::audio_backend::load_empty_generated_sounds(&config.assets, &logic.declared_sounds)?;
            let music = std::rc::Rc::new(std::cell::RefCell::new(
                crate::disabled_music::DisabledMusic::new(
                    &config.assets, std::rc::Rc::clone(&file_tree), !mods.ordered_mods().is_empty(),
                )?,
            ));
            logic.declared_sounds.bind_music(music.clone());
            Some(music)
        } else { None };
        let mut sound = SoundControl::default();
        let local_player_id = logic.players.create();
        logic.players.player_mut(local_player_id).local = true;
        logic.players.player_mut(local_player_id).locale = locale.clone();
        logic.players.player_mut(local_player_id).name =
            Some(ui.settings.settings.get_string("name").unwrap().to_owned());
        logic.players.player_mut(local_player_id).color = mindustry::arc::graphics::Color::rgba8888(
            ui.settings.settings.get_int("color-0") as u32,
        );
        let simulation_events = mindustry::core::simulation_events::SimulationEventBus::new();
        let preview_locks = native_network::MapPreviewLocks::default();
        if !loading.startup.mobile {
            preview_locks.register(&simulation_events);
        }
        let input_controller = NativeInputController::new(loading.startup.mobile, ui_scale, &simulation_events);
        ui.hud.cutscene = input_controller.handler().cutscene.clone();
        let native_minimap = native_minimap::NativeMinimapState::default();
        ui.hints.register(&simulation_events);
        simulation_events.on(&input_controller.handler().cutscene.shake_reset_listener());
        simulation_events.on(&input_controller.handler().plan_config_reset_listener());
        mindustry::core::simulation_events::register_tile_lifecycle(&simulation_events);
        mindustry::core::simulation_events::register_universe_sector_capture(&simulation_events);
        mindustry::world::blocks::campaign::landing_runtime::register_reset_listener(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_destroyed_ghost(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_built(&simulation_events);
        mindustry::core::simulation_events::register_logic_play(&simulation_events);
        mindustry::core::simulation_events::register_logic_world_loaded(&simulation_events);
        mindustry::core::simulation_events::register_logic_unlock(&simulation_events);
        mindustry::core::simulation_events::register_logic_wave(&simulation_events);
        mindustry::core::simulation_events::register_logic_game_over(&simulation_events);
        mindustry::core::campaign_capture::register(&simulation_events);
        mindustry::game::team_cleanup_events::register(&simulation_events);
        mindustry::core::simulation_events::register_logic_block_destroyed_stats(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_destroyed(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_created(&simulation_events);
        mindustry::audio::event_runtime::register(&simulation_events);
        native_minimap::register_control_indicators(&simulation_events, &native_minimap);
        mindustry::core::simulation_events::register_native_control(&simulation_events);
        native_campaign_capture::register_control_unlock_listeners(&simulation_events);
        mindustry::core::simulation_events::register_block_renderer(&simulation_events);
        simulation_events.on(&ui.menus.texture_listener());
        simulation_events.on(&ui.research_dialog.unlock_listener());
        ui.hud.core_info.register(&simulation_events);
        ui.placement.flow.register(&simulation_events);
        if !loading.startup.mobile {
            ui.placement.register_block_header(&simulation_events);
        }
        let os_username = loading.username.clone();
        let mut net = mindustry::net::Net::default();
        let mut net_client = mindustry::core::net_client::NetClient::new();
        let mut player_units = mindustry::core::runtime_context::RuntimePlayerUnitResolver::new();
        let input = InputState::default();
        let mut blocks = BlockRenderer::new();
        let mut fog_renderer = mindustry::graphics::fog_renderer::FogRenderer::new();
        let mut startup_renderer = Renderer::new_with_target(loading.gl.clone(), &config.assets, &file_tree, loading.display.screen_target())?;
        blocks.attach_block_mask_backend(startup_renderer.block_mask_backend());
        loading.stage_settings("scripts", &mut ui.settings.settings).await?;
        let mut scripts = if mods.has_scripts() {
            let mut scripts = mindustry::modding::scripts::Scripts::new()?;
            if !loading.startup.mobile {
                native_console::install_ui_hot_reload_api(&mut scripts)?;
            }
            Some(scripts)
        } else {
            None
        };
        let script_events = mindustry::modding::console_event_host::ScriptEventRegistry::default();
        script_events.bind_menus(ui.menus.clone());
        if let Some(scripts) = &mut scripts {
            script_events.bind_engine(scripts.engine());
            let size = loading.display.inner_size();
            let cursor = camera.world_point(input.pointer, size.width, size.height);
            let mouse_world = (cursor[0], cursor[1]);
            let effect_viewport = camera.view(size.width, size.height);
            let script_tree = std::cell::RefCell::new(&mut tech_tree);
            let declared_sounds = logic.declared_sounds.clone();
            let mut sound_host = crate::native_audio_host::NativeSoundHost::new(
                &mut audio, &mut sound, &declared_sounds, &disabled_music,
            );
            let report = startup_renderer.with_marker_resources(|resources| {
                let mut services = mindustry::core::runtime_context::RuntimeServices {
                    script_events: script_events.clone(),
                    script_tech_tree: &script_tree,
                    script_mouse_world: mouse_world,
                    sound: Some(&mut sound_host),
                    marker_textures: resources.marker_textures,
                    marker_graphics: Some(resources.marker_graphics),
                    logic_text: mindustry::logic::message_runtime::LogicText {
                        bundle: &ui.bundle, icons: resources.icons,
                        system_language: ui.system_locale.split('_').next().unwrap(),
                        mobile: ui.menu.platform.mobile,
                    },
                    announcements: Some(ui.announcements.clone()),
                    placement: Some(ui.placement.categories_handle()),
                    announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                        bundle: &ui.bundle, layout: resources.layout, icons: resources.icons,
                    }),
                    events: simulation_events.clone(),
                    net: &mut net,
                    net_server: &mut net_server,
                    net_client: Some(&mut net_client),
                    planets: &mut planets.all,
                    presets: &sector_presets.all,
                    universe: &mut universe,
                    schematics: Some(&mut schematics),
                    schematic_errors: Some(&mut ui.error_message),
                    registry: &loader.registry,
                    settings: &mut ui.settings.settings,
                    service: None,
                    achievement: mindustry::service::AchievementContext {
                        console_shown: ui.console.shown(), username: &os_username,
                    },
                    regions: Some(resources.regions),
                    blocks: Some(&mut blocks),
                    fog_renderer: Some(&mut fog_renderer),
                    minimap: Some(resources.minimap),
                    player_units: &mut player_units,
                    local_player_id: Some(local_player_id),
                    command_selection: Some(input_controller.handler().command_units.clone()),
                    cutscene: Some(input_controller.handler().cutscene.clone()),
                    headless: false,
                    effect_viewport: Some(effect_viewport),
                };
                let mut host = mindustry::modding::console_host::ConsoleRuntime {
                    logic: &mut logic, services: &mut services, mouse_world,
                };
                scripts.load_mods_with_runtime(&mods, &mut host)
            })?;
            mod_messages.extend(mod_load_messages(report));
            for log in scripts.take_logs()? {
                eprintln!("[{}] {}: {}", log.level, log.source, log.message);
            }
        }
        loading.stage_settings("modcontent", &mut ui.settings.settings).await?;
        let mut waves = Waves::default();
        let mut campaign = mindustry::modding::planet_content::ModCampaignContent {
            planets: &mut planets,
            presets: &mut sector_presets,
            tree: &file_tree,
            build: version.build,
        };
        mod_messages.extend(mod_load_messages(mods.prepare_campaign_content_with_bundle(
            &mut logic.world, Some(&mut logic.units), &mut logic.weather, Some(&mut campaign),
            &mut waves, &mut loader.registry, Some(&mut ui.bundle),
            &mut logic.combat, &mut logic.effects, &logic.declared_sounds, false,
        )?));
        drop(campaign);
        logic.world.unit_stances.load_after_mods(
            &mut loader.registry,
            &logic.world.items,
        )?;
        logic.world.processors.register_blocks(&logic.world.blocks, &loader.registry);
        loading.stage_settings("research", &mut ui.settings.settings).await?;
        {
            let mut context = mindustry::content::runtime_context::RuntimeTechContext {
                world: &mut logic.world, units: &mut logic.units,
                weathers: &mut logic.weather.definitions, planets: &mut planets,
                presets: &mut sector_presets, settings: &mut ui.settings.settings,
                bundle: Some(&ui.bundle),
            };
            mod_messages.extend(mod_load_messages(mods.finish_research(
                &mut tech_tree, &mut context, &loader.registry,
            )));
        }
        {
            let size = loading.display.inner_size();
            let cursor = camera.world_point(input.pointer, size.width, size.height);
            let script_mouse_world = (cursor[0], cursor[1]);
            let effect_viewport = camera.view(size.width, size.height);
            let script_tree = std::cell::RefCell::new(&mut tech_tree);
            let declared_sounds = logic.declared_sounds.clone();
            let mut sound_host = crate::native_audio_host::NativeSoundHost::new(
                &mut audio, &mut sound, &declared_sounds, &disabled_music,
            );
            startup_renderer.with_marker_resources(|resources| {
                let mut services = mindustry::core::runtime_context::RuntimeServices {
                    script_events: script_events.clone(),
                    script_tech_tree: &script_tree,
                    script_mouse_world,
                    sound: Some(&mut sound_host),
                    marker_textures: resources.marker_textures,
                    marker_graphics: Some(resources.marker_graphics),
                    logic_text: mindustry::logic::message_runtime::LogicText {
                        bundle: &ui.bundle, icons: resources.icons,
                        system_language: ui.system_locale.split('_').next().unwrap(),
                        mobile: ui.menu.platform.mobile,
                    },
                    announcements: Some(ui.announcements.clone()),
                    placement: Some(ui.placement.categories_handle()),
                    announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                        bundle: &ui.bundle, layout: resources.layout, icons: resources.icons,
                    }),
                    events: simulation_events.clone(),
                    net: &mut net,
                    net_server: &mut net_server,
                    net_client: Some(&mut net_client),
                    planets: &mut planets.all,
                    presets: &sector_presets.all,
                    universe: &mut universe,
                    schematics: Some(&mut schematics),
                    schematic_errors: Some(&mut ui.error_message),
                    registry: &loader.registry,
                    settings: &mut ui.settings.settings,
                    service: None,
                    achievement: mindustry::service::AchievementContext {
                        console_shown: ui.console.shown(), username: &os_username,
                    },
                    regions: Some(resources.regions),
                    blocks: Some(&mut blocks),
                    fog_renderer: Some(&mut fog_renderer),
                    minimap: Some(resources.minimap),
                    player_units: &mut player_units,
                    local_player_id: Some(local_player_id),
                    command_selection: Some(input_controller.handler().command_units.clone()),
                    cutscene: Some(input_controller.handler().cutscene.clone()),
                    headless: false,
                    effect_viewport: Some(effect_viewport),
                };
                mindustry::modding::console_event_host::fire_simulation_event(
                    &mut logic,
                    &mut services,
                    &mut mindustry::game::event_type::ModContentLoadEvent::new(),
                )
            })?;
            if let Some(scripts) = &mut scripts {
                for log in scripts.take_logs()? {
                    eprintln!("[{}] {}: {}", log.level, log.source, log.message);
                }
            }
        }
        loading.stage_settings("maps", &mut ui.settings.settings).await?;
        let mut maps = Vec::new();
        for name in mindustry::maps::maps::DEFAULT_MAP_NAMES {
            let path = config.assets.join("maps/default").join(format!("{name}.msav"));
            maps.push(mindustry::io::map_io::create_map(&path, false, version.build)?);
        }
        for path in map_files(&data_directory.join("maps"))? {
            match mindustry::io::map_io::create_map(&path, true, version.build) {
                Ok(map) => maps.push(map),
                Err(error) => eprintln!(
                    "Failed to load custom map file '{}': {error}",
                    path.display()
                ),
            }
        }
        // Maps.loadMap sorts the catalog before preview attributes are loaded.
        maps.sort_by(mindustry::maps::Map::compare_to);
        ui.set_maps(maps);
        loading.stage_settings("menu", &mut ui.settings.settings).await?;
        let seed = logic.world.rng.next_long();
        let menu_renderer = MenuRenderer::generate(
            &mut logic.world,
            &mut mindustry::arc::math::Rand::new(seed),
            false,
        );
        loading.stage_settings("audio", &mut ui.settings.settings).await?;
        if let Some(audio) = &mut audio {
            audio.load_content_sounds(&logic.declared_sounds)?;
        }
        loading.stage_settings("control", &mut ui.settings.settings).await?;
        let inspection = if let Some(path) = &config.input_script {
            inspection::Inspection::read(path)?
        } else {
            inspection::Inspection::default()
        };
        let mut campaign_events = campaign_context::CampaignEvents::default();
        let network_state = native_network::NativeNetworkState::new(&mut campaign_events);
        network_state.register_game_over(&simulation_events);
        mindustry::core::simulation_events::register_game_over_save(&simulation_events);
        let mut application = Box::new(Self {
            config,
            // Vars.loadSettings applies the selected locale at startup, before playMap.
            save_name_locale: selected_locale.filter(|_| !loading.startup.mobile),
            ui,
            native: None,
            startup_renderer: Some(startup_renderer),
            input,
            desktop_zoom_wheel: 0.0,
            last_frame: Instant::now(),
            native_text_modifiers: ModifiersState::empty(),
            native_text_focused_field: None,
            frames: 0,
            draw_list: DrawList::new(),
            performance_overlay: performance_overlay::PerformanceOverlay::default(),
            performance_overlay_input_captured: false,
            performance_overlay_buttons: std::collections::HashSet::new(),
            performance_overlay_touch: None,
            plan_config_touch: None,
            error: None,
            logic,
            control_lifecycle: std::rc::Rc::new(std::cell::RefCell::new(Default::default())),
            content: loader.registry,
            planets,
            planet_renderer: mindustry::graphics::g3d::PlanetRenderer::new(),
            sector_presets,
            tech_tree,
            loadouts,
            universe,
            saves,
            asset_cache,
            custom_chunks: mindustry::io::save_runtime::CustomChunks::default(),
            entity_mapping: std::collections::BTreeMap::new(),
            campaign_events,
            landing_buildings: campaign_context::LandingBuildings::default(),
            native_files: save_controller::NativeFileQueue::default(),
            save_tasks: Vec::new(),
            ui_actions: ui_actions::NativeUiState::default(),
            mod_catalog: mod_catalog::NativeModCatalog::default(),
            network_state,
            preview_locks,
            native_campaign: native_campaign::NativeCampaignState::default(),
            net,
            net_client,
            net_server,
            mods,
            file_tree: std::rc::Rc::clone(&file_tree),
            scripts,
            script_events,
            mod_messages,
            launch_id_file,
            schematics,
            schematic_tags,
            player_units,
            simulation_events,
            service: None,
            os_username,
            serpulo_items,
            erekir_items,
            erekir_only_items,
            waves,
            blocks,
            debug_collision_renderer: mindustry::graphics::debug_collision_renderer::DebugCollisionRenderer::default(),
            camera,
            map_render_dirty: false,
            audio,
            disabled_music,
            native_assets: asset_runtime::NativeAssetState::new(file_tree),
            sound,
            services,
            ui_scale,
            ui_scale_addition: loading.startup.scale_addition,
            fps_cap,
            next_frame: Instant::now(),
            menu_renderer,
            fog_renderer,
            lights: mindustry::graphics::light_renderer::LightRenderer::new(),
            local_player_id,
            bindings: mindustry::input::KeyBindings::default(),
            input_controller,
            mobile_ui_consumed: false,
            command_gesture: native_command_selection::CommandGesture::default(),
            native_minimap,
            unlock_events: Vec::new(),
            inspection,
            visual_effects,
            native_launch: launch_render::NativeLaunchState::default(),
        });
        application.initialize_native_hud_status();
        crate::campaign_context::register_save_write(
            &application.simulation_events, application.landing_buildings.clone(),
        );
        application.initialize_native_campaign()?;

        Ok(application)
    }
    fn fire_loading_event<E: 'static>(
        &mut self,
        renderer: &mut Renderer,
        size: crate::client_surface::SurfaceSize,
        event: &mut E,
    ) -> std::io::Result<()> {
        let cursor = self.camera.world_point(self.input.pointer, size.width, size.height);
        let effect_viewport = self.camera.view(size.width, size.height);
        let script_tree = std::cell::RefCell::new(&mut self.tech_tree);
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        renderer.with_marker_resources(|resources| {
            let mut services = mindustry::core::runtime_context::RuntimeServices {
                script_events: self.script_events.clone(),
                script_tech_tree: &script_tree,
                script_mouse_world: (cursor[0], cursor[1]),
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
                events: self.simulation_events.clone(),
                net: &mut self.net,
                net_server: &mut self.net_server,
                net_client: Some(&mut self.net_client),
                planets: &mut self.planets.all,
                presets: &self.sector_presets.all,
                universe: &mut self.universe,
                schematics: Some(&mut self.schematics),
                schematic_errors: Some(&mut self.ui.error_message),
                registry: &self.content,
                settings: &mut self.ui.settings.settings,
                service: self.service.as_mut(),
                achievement: mindustry::service::AchievementContext {
                    console_shown: self.ui.console.shown(), username: &self.os_username,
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
                effect_viewport: Some(effect_viewport),
            };
            mindustry::modding::console_event_host::fire_simulation_event(
                &mut self.logic, &mut services, event,
            )
        })
    }
    async fn create_window(&mut self, loading: &mut startup_launcher::StartupLoader) -> Result<(), Box<dyn Error>> {
        let display = loading.display.clone();
        let window = &display;
        loading.stage_settings("renderer", &mut self.ui.settings.settings).await?;
        // Initial scripts and the first window use the same graphics owners.
        // A resumed window allocates resources for its new OpenGL context.
        let initial_content_load = self.startup_renderer.is_some();
        let mut renderer = match self.startup_renderer.take() {
            Some(renderer) => renderer,
            None => Renderer::new_with_target(loading.gl.clone(), &self.config.assets, &self.file_tree, display.screen_target())?,
        };
        self.blocks.attach_block_mask_backend(renderer.block_mask_backend());
        loading.stage_settings("mod-atlas", &mut self.ui.settings.settings).await?;
        if let Some(packer) = renderer.repack_mod_atlas(
            &self.mods,
            &self.config.assets,
            &mut self.logic.world,
            &mut self.logic.units,
            self.ui.settings.settings.get_bool_or("linear", true),
        )? {
            let mut event = mindustry::game::event_type::AtlasPackEvent::new(packer.clone());
            self.fire_loading_event(&mut renderer, window.inner_size(), &mut event)?;
            packer.borrow_mut().dispose();
            renderer.finish_mod_atlas_pixels();
        }
        loading.stage_settings("mod-icons", &mut self.ui.settings.settings).await?;
        renderer.load_mod_icons(&self.mods)?;
        for loaded in &self.mods.mods {
            let name = format!("mod-icon:{}", loaded.name);
            if mindustry::graphics::draw::RegionSource::has_region(&renderer, &name) {
                self.ui.mods.set_icon(loaded.name.clone(), mindustry::graphics::draw::RegionSource::region(&renderer, &name));
            }
        }
        loading.stage_settings("fonts", &mut self.ui.settings.settings).await?;
        renderer.register_launch_clouds(&self.config.assets)?;
        renderer.load_fonts(
            &self.config.assets,
            self.ui_scale,
            &self.ui.system_locale,
        )?;
        renderer.register_linear_rgba(
            mindustry::ui::dialogs::color_picker::HUE_REGION,
            128,
            1,
            &mindustry::ui::dialogs::color_picker::hue_rgba(),
        )?;
        loading.stage_settings("ui", &mut self.ui.settings.settings).await?;
        // This standalone launcher uses Platform.getWorkshopContent's original
        // empty result; it does not initialize a Steam Workshop provider.
        self.initialize_native_ui(&[])?;
        if let Some(desktop) = self.input_controller.as_desktop_mut() {
            desktop.refresh_schematic_hint(&self.bindings, &self.ui.bundle);
        }
        loading.stage_settings("contentinit", &mut self.ui.settings.settings).await?;
        self.mod_messages.extend(mod_load_messages(self.mods.initialize_content(
            &mut self.logic.world, Some(&mut self.logic.units), &mut self.content,
        )?));
        mindustry::content::runtime_context::initialize_progression(
            &mut self.logic, &self.content, &mut self.planets,
            &mut self.sector_presets, &mut self.ui.settings.settings,
            Some(&self.ui.bundle), &self.tech_tree,
        )?;
        // GlobalVars.init reads the internal mapping after content postInit.
        let logic_ids = self.config.assets.join("logicids.dat");
        if logic_ids.exists() {
            let world = &mut self.logic.world;
            if let Err(error) = fs::File::open(&logic_ids).and_then(|reader| {
                world.processors.globals.load_logic_ids(reader, &self.content, &world.blocks)
            }) {
                eprintln!("Error reading logic ID mapping: {error}");
            }
        }
        if initial_content_load {
            self.logic.world.unit_stances.init_all();
            self.fire_loading_event(
                &mut renderer,
                window.inner_size(),
                &mut mindustry::game::event_type::ContentInitEvent::new(),
            )?;
        }
        loading.stage_settings("saves", &mut self.ui.settings.settings).await?;
        let save_report = self.saves.load_slots(
            &self.content,
            Some(&self.ui.custom.list.maps),
            &mut self.ui.settings.settings,
            &mut self.planets.all,
            &self.sector_presets.all,
            &self.logic.world.blocks, &self.logic.world.items,
            &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal },
        )?;
        loading.save_slots = Some(self.saves.get_save_slots().len());
        self.native_campaign.had_serpulo_remaps |= save_report.had_serpulo_remaps;
        for (path, error) in save_report.failures {
            eprintln!("[Saves] {}: {error}", path.display());
        }
        for message in &self.mod_messages {
            eprintln!("[Mods] {message}");
        }

        loading.stage_settings("contenticons", &mut self.ui.settings.settings).await?;
        renderer.prepare_units(&mut self.logic.units.unit_types)?;
        renderer.prepare_content_icons(&self.logic.world, &self.logic.units.status_effects)?;
        // load_tech_tree initialized builtin localization from the merged bundles
        // before scripts; ContentParser initialized new declarations before fields.
        // Icon loading (including surface reattachment) must retain that metadata.
        // Refresh only persisted unlock state here, including newly declared content.
        for reference in self.logic.world.items.snapshot_membership() {
            let item = self.logic.world.items.resolve_mut(&reference);
            item.load_unlock_settings(&self.ui.settings.settings);
            item.load_icon(&renderer);
        }
        for reference in self.logic.world.liquids.snapshot_membership() {
            let liquid = self.logic.world.liquids.resolve_mut(&reference);
            liquid.load_unlock_settings(&self.ui.settings.settings);
            liquid.load_icon(&renderer);
        }
        for reference in self.logic.units.status_effects.snapshot_membership() {
            let status = self.logic.units.status_effects.resolve_mut(&reference);
            status.load_unlock_settings(&self.ui.settings.settings);
            status.load_icon(&renderer);
        }
        let environment = &self.logic.world.environment;
        self.logic.world.blocks.for_each_active_mut(|block| {
            block.load_unlock_settings(&self.ui.settings.settings);
            block.load_icon(&renderer);
            if block.is_floor() {
                environment.load_floor(block, &renderer);
            } else if block.minfo.source_file.is_some() {
                environment.load_tiled_wall(block, &renderer);
            }
        });
        renderer.prepare_rain_splashes()?;
        for weather in &mut self.logic.weather.definitions {
            weather.load_unlock_settings(&self.ui.settings.settings);
            if let Some(path) = map_assets_icons::load_weather_regions(weather, &renderer) {
                renderer.preload_weather_noise(&path, &self.file_tree)?;
            }
        }
        for planet in &mut self.planets.all {
            planet.load_unlock_settings(&self.ui.settings.settings);
            planet.load_icon(&renderer);
        }
        renderer.prepare_icons(&["terrain"])?;
        let terrain_icon = renderer.icon_region("terrain");
        for preset in &mut self.sector_presets.all {
            preset.load_unlock_settings(&self.ui.settings.settings);
            preset.load_icon(&renderer, Some(&terrain_icon));
        }
        self.logic.world.team_entries.for_each_active_mut(|entry| {
            entry.load_unlock_settings(&self.ui.settings.settings);
            entry.load_icon(&renderer);
        });
        self.logic.units.unit_types.for_each_active_mut(|unit| {
            unit.load_unlock_settings(&self.ui.settings.settings);
        });
        loading.stage_settings("contentload", &mut self.ui.settings.settings).await?;
        mindustry::world::blocks::production::runtime::ProductionRuntime::load(
            &mut self.logic.world,
            &renderer,
        );
        // ContentLoader.initialize runs Content::load once per loader, independently
        // of the earlier Mods pass on the temporary atlas.
        if initial_content_load {
            for reference in self.logic.world.blocks.snapshot_membership() {
                mindustry::world::blocks::distribution::runtime::LogisticsRuntime::load_power_drawer(
                    &mut self.logic.world, &reference, &renderer,
                );
            }
        }
        mindustry::world::blocks::defense::runtime::DefenseRuntime::load_drawers(
            &mut self.logic.world,
            &renderer,
        );
        loading.stage_settings("blockicons", &mut self.ui.settings.settings).await?;
        for missing in renderer.prepare_blocks(&mut self.logic.world, &self.config.assets)? {
            eprintln!("[Icons] {missing}");
        }
        loading.stage_settings("modpatches", &mut self.ui.settings.settings).await?;
        {
            let content_array_fix = self.logic.state.data.borrow().content_array_fix.clone();
            let weather = std::cell::RefCell::new(&mut self.logic.weather);
            let effects = std::cell::RefCell::new(&mut self.logic.effects);
            let effect_reader = |value: &mindustry::io::json_reader::Jval, sounds: &mindustry::modding::declared_assets::EffectSoundContext<'_>, warnings: &mut Vec<String>| {
                mindustry::modding::content_parser::ContentParser::read_effect(
                    value, &mut **effects.borrow_mut(), sounds, warnings, false,
                )
            };
            let planet_name = self.planets.all[self.logic.state.rules.borrow().planet as usize].name.clone();
            let mut patch_context = mindustry::modding::data_patcher::PatchContext {
                world: &mut self.logic.world, units: Some(&mut self.logic.units),
                combat: Some(&mut self.logic.combat), planets: &mut self.planets,
                sector_presets: &mut self.sector_presets, registry: &mut self.content,
                weather: &weather, effects: &effects, waves: &mut self.waves,
                headless: false, editor: self.logic.state.rules.borrow().editor,
                planet: Some(&planet_name),
                block_post_init: &mut |block, items, planets| {
                    block.post_init(items, &planets.all, mindustry::content::Planets::SUN);
                },
                effect_reader: &effect_reader,
                sounds: self.logic.declared_sounds.clone(),
                world_lifecycle: None,
                content_array_fix,
            };
            for message in mod_load_messages(self.mods.load_mod_patches(&mut patch_context)) {
                eprintln!("[Mods] {message}");
            }
        }
        // FileTree.loadMusic enqueues MusicParameter behind ClientLauncher's contentinit
        // task. Its files become loaded assets only after Mods.loadModPatches.
        if let Some(audio) = &mut self.audio {
            audio.finish_content_music();
        } else {
            self.disabled_music.as_ref().unwrap().borrow_mut().finish_content_music();
        }
        loading.stage_settings("uiicons", &mut self.ui.settings.settings).await?;
        renderer.load_content_icons(&self.config.assets)?;
        self.ui.chat.set_icons(renderer.content_icons());
        renderer.prepare_icons(&["warning", "cancel", "tree", "adminSmall", "download", "upload", "units"])?;
        renderer.prepare_effect_regions()?;
        renderer.prepare_large_icons(
            mindustry::ui::dialogs::planet_dialog::PlanetDialog::projection_icon_names(),
        )?;
        loading.stage_settings("planets", &mut self.ui.settings.settings).await?;
        mindustry::graphics::g3d::PlanetRenderer::initialize_mesh_materials(
            &mut self.planets.all,
            &self.logic.world,
        );
        self.planet_renderer.load(
            &self.planets.all,
            &self.logic.state,
            &self.sector_presets.all,
            &self.logic.world,
            self.logic.network_client,
        );
        renderer.sync_planet_meshes(&mut self.planet_renderer)?;
        let (advance, line_height, glyphs) = renderer.logic_font_metrics();
        self.logic
            .world
            .processors
            .set_logic_font(advance, line_height, glyphs);
        loading.stage_settings("world", &mut self.ui.settings.settings).await?;
        renderer.prepare_world(&self.logic.world)?;
        renderer.register_rgba(
            MenuRenderer::SHADOW_REGION,
            self.menu_renderer.width as u32,
            self.menu_renderer.height as u32,
            &self.menu_renderer.shadow_pixels,
        )?;
        self.menu_renderer.cache(&self.logic.world, &renderer);
        let size = window.inner_size();
        self.ui.resize(
            size.width as f32,
            size.height as f32,
            self.ui_scale,
        );
        self.native = Some(NativeWindow {
            renderer,
            surface: display.clone(),
        });
        self.update_native_core_info(0.0);
        self.update_native_hints(0.0, false);
        loading.stage_settings("map-previews", &mut self.ui.settings.settings).await?;
        self.prepare_editor_map_previews()?;
        loading.stage_settings("launch", &mut self.ui.settings.settings).await?;
        eprintln!(
            "[Desktop] OpenGL window, original fonts, sprites and menu cache initialized; visible={}",
            self.config.visible
        );
        self.apply_setting("fullscreen")?;
        self.apply_setting("linear")?;
        self.apply_setting("uiEdgePadding")?;
        if let Some(path) = self.config.map.take() {
            let map = mindustry::io::map_io::read_map_info(&path, &self.logic.world, &self.content)?;
            let rules = self.map_rules(&map, Gamemode::Survival)?;
            self.play_map(map, rules, false)?;
        }
        if self.scripts.as_ref().is_some_and(|scripts| scripts.has_errored()) {
            self.ui.show_error_message("@mod.scripts.disable");
        }
        if self.mods.has_content_errors() {
            self.ui.show_error_message(self.mod_messages.join("\n"));
        }
        self.show_startup_mod_dependencies();
        self.last_frame = Instant::now();
        loading.settings_keys = self.ui.settings.settings.key_size();
        Ok(())
    }
    fn pointer_motion(
        &mut self,
        position: PhysicalPosition,
        event_loop: &ClientControl,
    ) {
        let size = self.native.as_ref().unwrap().surface.inner_size();
        self.input.pointer = [position.x as f32, size.height as f32 - position.y as f32];
        if let Some(desktop) = self.input_controller.as_desktop_mut() {
            // A UI action can pick up a schematic before the next input poll.
            desktop.sample_mouse_world(self.input.pointer, size.width, size.height);
        }
        let event = UiInput::PointerMoved {
            x: self.input.pointer[0],
            y: self.input.pointer[1],
        };
        if self.input_performance_overlay(&event) {
            if event == UiInput::PointerDown { self.mark_mobile_ui_consumed(); }
            return;
        }
        self.ui_input_unhandled(event, event_loop);
        self.native_command_pointer_motion();
    }
    fn pointer_button(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ClientControl,
    ) {
        let event = match (button, state) {
            (MouseButton::Left, ElementState::Pressed) => Some(UiInput::PointerDown),
            (MouseButton::Left, ElementState::Released) => Some(UiInput::PointerUp),
            (MouseButton::Right, ElementState::Pressed) => Some(UiInput::PointerRightDown),
            (MouseButton::Right, ElementState::Released) => Some(UiInput::PointerRightUp),
            (MouseButton::Middle, ElementState::Pressed) => Some(UiInput::PointerMiddleDown),
            (MouseButton::Middle, ElementState::Released) => Some(UiInput::PointerMiddleUp),
            _ => None,
        };
        // A cancelled drag still owns its physical release; a fresh press
        // starts a new gesture if focus loss prevented that release arriving.
        let owned_button = self.performance_overlay_buttons.remove(&button);
        let owned_release = state == ElementState::Released && owned_button;
        let overlay_handled = match event.as_ref() {
            Some(event) => self.input_performance_overlay(event),
            None => self.performance_overlay.captures_pointer(self.input.pointer),
        };
        let desktop_release = button == MouseButton::Left && state == ElementState::Released
            && self.input_controller.as_desktop().is_some();
        if overlay_handled || owned_release {
            if desktop_release {
                self.release_desktop_touch_focus();
            }
            if state == ElementState::Pressed {
                self.performance_overlay_buttons.insert(button);
            }
            self.performance_overlay_input_captured = true;
            self.leave_native_tooltips();
            // A world press released over the panel must not remain held. Panel
            // presses never enter InputState, so their releases stay out too.
            if state == ElementState::Released {
                if let Some(key) = mouse_key(button).filter(|key| self.input.pressed(*key)) {
                    self.input.key_up(key);
                    // The desktop release poll finishes a rectangle started in the world.
                    self.command_gesture = native_command_selection::CommandGesture::default();
                }
            }
            return;
        }
        let scene_handled = state == ElementState::Pressed
            && mouse_key(button).is_some_and(|key| {
                let plan_handled = self.input_controller.handler().plan_config.borrow()
                    .consumes_pointer_down(key == Key::MouseLeft, self.input.pointer);
                plan_handled || self.command_scene_pointer_down_handled(key)
            });
        if let Some(key) = mouse_key(button) {
            if state == ElementState::Pressed {
                self.input.key_down(key);
                if self.open_desktop_pause(key, event_loop) {
                    return;
                }
            } else {
                self.input.key_up(key);
            }
        }
        self.button_native_tooltips(state, button);
        if let Some(event) = event {
            if state == ElementState::Pressed && self.ui.logic_dialog.shown {
                // The last motion may have gone to an overlaid EffectsDialog.
                self.ui.logic_dialog.set_pointer(self.input.pointer);
            }
            self.ui_input_unhandled(event, event_loop);
        } else if state == ElementState::Pressed && self.ui.wants_key_capture() {
            // Side buttons have no scene click event, but are bindable like other buttons.
            if let Some(key) = mouse_key(button) {
                self.ui_input_unhandled(UiInput::KeyBindingEvent(key), event_loop);
            }
        }
        // A higher actor may have handled the up before the pressed cell.
        if desktop_release {
            self.release_desktop_touch_focus();
        }
        if let Some(key) = mouse_key(button) {
            if let Err(error) = self.native_command_pointer_button(state, key, scene_handled) {
                self.fail(event_loop, error);
            }
        }
    }
    fn release_desktop_touch_focus(&mut self) {
        self.ui.hud.cancel_skip_touch_focus();
        self.ui.inventory.cancel_touch_focus();
        if self.ui.config.has_touch_focus() {
            self.ui.config.cancel_touch_focus();
        }
    }
    fn desktop_scroll_focus(&self) -> bool {
        let point = self.input.pointer;
        if self.ui.players.has_scroll_focus(point) {
            return true;
        }
        let plan = self.input_controller.handler().plan_config.borrow();
        if self.native_minimap_has_mouse() {
            true
        } else if plan.is_shown() && plan.has_config_mouse(point) {
            plan.has_scroll_focus(point)
        } else if self.ui.inventory.has_mouse(point) {
            false
        } else if self.ui.config.is_shown() && self.ui.config.has_config_mouse(point) {
            self.ui.config.has_scroll_focus(point)
        } else {
            self.ui.hud.shown() && (self.ui.placement.has_scroll_focus(point)
                || self.ui.hud.editor_blocks.has_scroll_focus(point))
        }
    }
    fn pointer_scroll(&mut self, delta: MouseScrollDelta, event_loop: &ClientControl) {
        let (horizontal, amount) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x, y),
            MouseScrollDelta::PixelDelta(p) => (p.x as f32 / 40.0, p.y as f32 / 40.0),
        };
        // Arc scene scrolling is positive down/right; winit wheel deltas are opposite.
        let event = UiInput::Scroll { amount: -amount };
        if self.input_performance_overlay(&event) {
            return;
        }
        self.input.scroll_event_x = -horizontal;
        if self.input_controller.as_desktop().is_some() {
            // KeyboardDevice.scrolled replaces the axis, including a reversal
            // before pollInputPlayer. Scene scroll ownership only gates zoom.
            self.input.scroll = amount;
            if self.logic.state.is_game()
                && self.ui.player_list_binding_available() && !self.ui.chat.shown && !self.ui.console.shown()
                && (!self.desktop_scroll_focus()
                    || self.input.down(&self.bindings, mindustry::input::Binding::DiagonalPlacement))
            {
                self.desktop_zoom_wheel = amount;
            }
        } else {
            self.input.scroll += amount;
        }
        self.ui_input_unhandled(event, event_loop);
    }
    fn input_performance_overlay(&mut self, event: &UiInput) -> bool {
        let native = self.native.as_ref().unwrap();
        let size = native.surface.inner_size();
        self.performance_overlay.sync_settings(&self.ui.settings.settings);
        let consumed = self.performance_overlay.input(
            event,
            self.input.pointer,
            native.renderer.font_metrics(),
            [size.width as f32, size.height as f32],
            self.ui_scale,
            self.ui.bundle.locale(),
            &mut self.ui.settings.settings,
        );
        if consumed {
            if *event == UiInput::PointerDown {
                self.clear_native_overlay_focus();
            }
            // Preserve ownership through this frame even if a later event
            // moves the pointer outside the panel before input polling.
            self.performance_overlay_input_captured = true;
            if matches!(event,
                UiInput::PointerMoved { .. } | UiInput::PointerDown | UiInput::PointerUp
                | UiInput::PointerRightDown | UiInput::PointerRightUp
                | UiInput::PointerMiddleDown | UiInput::PointerMiddleUp)
            {
                self.ui.cancel_menu_pointer();
            }
            self.leave_native_tooltips();
            if *event == UiInput::PointerUp && self.plan_config_touch.is_none() {
                self.input_controller.handler().plan_config.borrow_mut().cancel_touch_focus();
            }
            self.ui.hints.sync_pointer(self.input.pointer, false);
            if self.ui.hints.has_touch_focus() {
                let _ = self.ui.hints.input(event);
            }
        }
        consumed
    }
    fn cancel_performance_overlay_pointer(&mut self) {
        self.performance_overlay.cancel_pointer(&mut self.ui.settings.settings);
        self.performance_overlay_touch = None;
    }
    fn touch_performance_overlay(&mut self, touch: &Touch) -> bool {
        
        let captured = self.performance_overlay_touch == Some(touch.id);
        if !captured && (self.performance_overlay_touch.is_some() || touch.phase != TouchPhase::Started) {
            return false;
        }
        let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
        self.input.pointer = [touch.location.x as f32, height - touch.location.y as f32];
        if captured {
            self.performance_overlay_input_captured = true;
        }
        match touch.phase {
            TouchPhase::Started => {
                if self.input_performance_overlay(&UiInput::PointerDown) {
                    self.performance_overlay_touch = Some(touch.id);
                    return true;
                }
                false
            }
            TouchPhase::Moved => {
                self.input_performance_overlay(&UiInput::PointerMoved {
                    x: self.input.pointer[0], y: self.input.pointer[1],
                });
                true
            }
            TouchPhase::Ended => {
                self.input_performance_overlay(&UiInput::PointerUp);
                self.performance_overlay_touch = None;
                true
            }
            TouchPhase::Cancelled => {
                self.cancel_performance_overlay_pointer();
                true
            }
        }
    }
    fn cancel_plan_config_pointer(&mut self) {
        self.plan_config_touch = None;
        self.input_controller.handler().plan_config.borrow_mut().cancel_touch_focus();
    }
    fn touch_native_plan_config(&mut self, touch: &Touch, event_loop: &ClientControl) -> bool {
        
        let captured = self.plan_config_touch == Some(touch.id);
        let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
        let point = [touch.location.x as f32, height - touch.location.y as f32];
        if !captured {
            if touch.phase != TouchPhase::Started || self.plan_config_touch.is_some() {
                return false;
            }
            self.input.pointer = point;
            if !self.logic.state.is_game() || self.ui.has_dialog() || self.native_minimap_has_mouse()
                || !self.input_controller.handler().plan_config.borrow().consumes_pointer_down(true, point)
            {
                return false;
            }
            self.plan_config_touch = Some(touch.id);
        }
        self.input.pointer = point;
        if touch.phase == TouchPhase::Cancelled {
            self.cancel_plan_config_pointer();
            return true;
        }
        // A higher scene actor may cover a retained touch before its release.
        if self.performance_overlay.captures_pointer(point) || self.ui.has_dialog() || self.native_minimap_has_mouse() {
            if touch.phase == TouchPhase::Ended {
                self.cancel_plan_config_pointer();
            }
            return true;
        }
        self.ui_input_unhandled(UiInput::PointerMoved { x: point[0], y: point[1] }, event_loop);
        match touch.phase {
            TouchPhase::Started => self.ui_input_unhandled(UiInput::PointerDown, event_loop),
            TouchPhase::Moved => {},
            TouchPhase::Ended => {
                self.ui_input_unhandled(UiInput::PointerUp, event_loop);
                self.plan_config_touch = None;
            }
            TouchPhase::Cancelled => unreachable!(),
        }
        true
    }
    // Control.update uses Binding.menu to open PausedDialog. Check the owner
    // of the press before a child dialog, chat or the minimap can close.
    fn open_desktop_pause(&mut self, key: Key, event_loop: &ClientControl) -> bool {
        use mindustry::input::{Binding, BindingValue};
        if self.bindings.get(Binding::Menu) != BindingValue::Key(key)
            || !self.input.tapped(key)
            || self.input_controller.as_desktop().is_none()
            || !self.logic.state.is_game()
            || self.desktop_keyboard_captured()
        {
            return false;
        }
        self.ui.paused_dialog.sync(&self.logic.state);
        self.ui.paused_dialog.set_pointer(self.input.pointer);
        // Control.update samples Saves before opening the menu. The local dialog
        // pauses immediately and its shown callback persists campaign stats.
        if !self.ui.paused_dialog.network_active {
            self.update_save_playtime((&self.logic.state).into());
        }
        let actions = self.ui.paused_dialog.show();
        self.dispatch_ui_actions(actions, event_loop);
        true
    }
    fn physical_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
        text: Option<&str>,
        event_loop: &ClientControl,
    ) {
        // SdlInput emits keyDown only on a physical press. Repeated typing
        // must not supply the second direction of a two-key axis.
        let key = key_code(code);
        if let Some(key) = key {
            if state == ElementState::Released {
                self.input.key_up(key);
            } else if !repeat {
                self.input.key_down(key);
            }
        }
        if state == ElementState::Pressed && self.ui.wants_key_capture() {
            if let Some(key) = key.filter(|_| !repeat) {
                self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
            }
            return;
        }
        if let Some(key) = key {
            if self.native_console_key(key, state == ElementState::Pressed, repeat) {
                return;
            }
            if state == ElementState::Pressed && !repeat && self.open_desktop_pause(key, event_loop) {
                return;
            }
        }
        // ContentInfoDialog listens for the current block-info binding on keyDown.
        if self.ui.content_info.shown && state == ElementState::Pressed && !repeat {
            use mindustry::input::{Binding, BindingValue};
            if let Some(key) = key.filter(|&key| {
                self.bindings.get(Binding::BlockInfo) == BindingValue::Key(key)
            }) {
                self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
                return;
            }
        }
        // Campaign keys use the normal modal input route before text input.
        if state == ElementState::Pressed && !repeat
            && (self.ui.research_dialog.shown || self.ui.planet_dialog.shown)
        {
            if let Some(key) = key_code(code) {
                use mindustry::input::{Binding, BindingValue};
                if [Binding::Research, Binding::PlanetMap].into_iter()
                    .any(|binding| self.bindings.get(binding) == BindingValue::Key(key))
                {
                    self.native_campaign.binding_handled = false;
                    self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
                    if std::mem::take(&mut self.native_campaign.binding_handled) {
                        return;
                    }
                }
            }
        }
        let field_focus = self.native_text_focus();
        let modifiers = self.text_modifiers();
        if !field_focus && self.ui.error_message.details_expanded()
            && state == ElementState::Pressed && !repeat && !modifiers.alt
            && (modifiers.control || (cfg!(target_os = "macos") && modifiers.command))
            && matches!(code, KeyCode::KeyA | KeyCode::KeyC | KeyCode::Insert)
        {
            self.ui_input(UiInput::TextField(
                mindustry::arc::scene::ui::text_field::TextFieldInput::KeyDown {
                    key: native_text::text_key(code).unwrap(), modifiers,
                },
            ), event_loop);
            return;
        }
        if !field_focus && self.ui.editor.objectives.accepts_shortcuts()
            && !self.ui.logic_dialog.shown && state == ElementState::Pressed && !repeat
            && (modifiers.control || modifiers.command) && matches!(code, KeyCode::KeyC | KeyCode::KeyV)
        {
            self.ui_input(UiInput::TextField(
                mindustry::arc::scene::ui::text_field::TextFieldInput::KeyDown {
                    key: native_text::text_key(code).unwrap(), modifiers,
                },
            ), event_loop);
            return;
        }
        if field_focus {
            self.ui_input(UiInput::TextField(
                mindustry::arc::scene::ui::text_field::TextFieldInput::Modifiers(modifiers),
            ), event_loop);
            self.ui_input(UiInput::TextField(
                mindustry::arc::scene::ui::text_field::TextFieldInput::Tick {
                    now_millis: native_text::text_clock_millis(),
                },
            ), event_loop);
            if let Some(key) = native_text::text_key(code) {
                use mindustry::arc::scene::ui::text_field::{TextFieldInput, TextFieldKey};
                if state == ElementState::Released {
                    self.ui_input(UiInput::TextField(TextFieldInput::KeyUp(key)), event_loop);
                } else if !repeat || matches!(key,
                    TextFieldKey::Backspace | TextFieldKey::Delete | TextFieldKey::Enter | TextFieldKey::Tab)
                {
                    self.ui_input(UiInput::TextField(TextFieldInput::KeyDown { key, modifiers }), event_loop);
                }
                // Printable letters still arrive through the text event below.
                if !matches!(key, TextFieldKey::A | TextFieldKey::C | TextFieldKey::V | TextFieldKey::X | TextFieldKey::Z) {
                    return;
                }
            } else if state == ElementState::Released {
                self.ui_input(UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::KeyUpOther,
                ), event_loop);
            } else if !repeat {
                self.ui_input(UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::KeyDownOther { modifiers },
                ), event_loop);
            }
        }
        if state == ElementState::Pressed {
            if code == KeyCode::Backspace && !field_focus {
                self.ui_input(UiInput::KeyBackspace, event_loop);
            }
            if (!modifiers.control || modifiers.alt) && !(cfg!(target_os = "macos") && modifiers.command) {
                if let Some(text) = text {
                    let text: String = text.chars().filter(|ch| !ch.is_control()).collect();
                    if !text.is_empty() {
                        self.ui_input(UiInput::Text(text), event_loop);
                    }
                }
            }
        }
        if field_focus && native_text::text_key(code).is_some() {
            return;
        }
        if state == ElementState::Pressed && !repeat {
            match code {
                KeyCode::Escape => self.ui_input(UiInput::KeyEscape, event_loop),
                KeyCode::Enter | KeyCode::NumpadEnter => self.ui_input(
                    if self.input.pressed(Key::ShiftLeft) || self.input.pressed(Key::ShiftRight) {
                        UiInput::KeyShiftEnter
                    } else {
                        UiInput::KeyEnter
                    },
                    event_loop,
                ),
                KeyCode::ArrowLeft => self.ui_input(UiInput::KeyLeft, event_loop),
                KeyCode::ArrowRight => self.ui_input(UiInput::KeyRight, event_loop),
                KeyCode::Home => self.ui_input(UiInput::KeyHome, event_loop),
                KeyCode::End => self.ui_input(UiInput::KeyEnd, event_loop),
                KeyCode::Delete => self.ui_input(UiInput::KeyDelete, event_loop),
                KeyCode::KeyA
                    if self.input.pressed(Key::ControlLeft)
                        || self.input.pressed(Key::ControlRight) =>
                {
                    self.ui_input(UiInput::SelectAll, event_loop)
                }
                KeyCode::ArrowUp => self.ui_input(UiInput::KeyUp, event_loop),
                KeyCode::ArrowDown => self.ui_input(UiInput::KeyDown, event_loop),
                KeyCode::Tab => self.ui_input(UiInput::KeyTab, event_loop),
                KeyCode::F5 => self.ui_input(UiInput::KeyF5, event_loop),
                _ => {}
            }
        }
    }
    fn fail(&mut self, event_loop: &ClientControl, error: impl std::fmt::Display) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    fn ui_input(&mut self, event: UiInput, event_loop: &ClientControl) {
        if self.input_performance_overlay(&event) {
            if event == UiInput::PointerDown { self.mark_mobile_ui_consumed(); }
            return;
        }
        self.ui_input_unhandled(event, event_loop);
    }
    fn ui_input_unhandled(&mut self, event: UiInput, event_loop: &ClientControl) {
        if event == UiInput::PointerDown {
            self.clear_native_pointer_focus();
        }
        if let Err(error) = self.sync_native_modal_pause() { self.fail(event_loop, error); return; }
        if self.input_native_console(&event) {
            if event == UiInput::PointerDown { self.mark_mobile_ui_consumed(); }
            self.sync_native_text_focus();
            return;
        }
        self.input_native_tooltips(&event);
        self.ui_input_inner(event, event_loop);
        if let Err(error) = self.sync_native_modal_pause() { self.fail(event_loop, error); return; }
        if let Err(error) = self.flush_native_unlock_events() { self.fail(event_loop, error); }
        self.sync_native_tooltips();
        self.sync_native_text_focus();
    }
    fn input_native_plan_config(&mut self, event: UiInput) -> bool {
        let plan_visibility = visibility(&self.logic);
        let plan_advanced = advanced_launch_unlocked(&self.logic);
        {
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            let mut fragment = self.input_controller.handler().plan_config.borrow_mut();
            let was_shown = fragment.is_shown();
            if matches!(event, UiInput::Scroll { .. }) {
                fragment.sync_pointer(self.input.pointer);
            }
            let consumed = fragment.input(
                event.clone(), &self.logic.world, &self.logic.units, &unlock,
                &mindustry::world::plan_configuration::PlanConfigurationContext {
                    rules: &self.logic.state.rules.borrow(),
                    visibility: Some(&plan_visibility),
                    advanced_launch_pad_unlocked: plan_advanced,
                    planet: Some(self.logic.state.get_planet()),
                    sun: mindustry::content::Planets::SUN,
                },
            );
            if was_shown && !fragment.is_shown() {
                self.ui.config.hide_config();
            }
            consumed
        }
    }
    fn ui_input_inner(&mut self, event: UiInput, event_loop: &ClientControl) {
        if self.ui.paused_dialog.shown && self.input_controller.as_desktop().is_some() {
            self.ui.paused_dialog.set_pointer(self.input.pointer);
        }
        self.refresh_native_command_panel();
        let hint_uncovered = !self.native_non_hint_mouse_captured();
        self.ui.hints.sync_pointer(self.input.pointer, hint_uncovered);
        // Scene keeps a touch accepted on down until its release, including a
        // release outside the actor or one that closes the actor itself.
        let pointer_down = event == UiInput::PointerDown;
        let pointer_up = event == UiInput::PointerUp;
        if pointer_down && (!hint_uncovered || self.ui.hints.has_mouse(self.input.pointer)) {
            self.mark_mobile_ui_consumed();
        }
        // Scene delivers a pressed item button its drag/up before hit routing.
        let plan_focused = self.input_controller.handler().plan_config.borrow().has_touch_focus();
        let mut focused_plan_consumed = false;
        if plan_focused && matches!(&event, UiInput::PointerMoved { .. } | UiInput::PointerUp) {
            if self.ui.has_dialog() || self.native_minimap_has_mouse() {
                if event == UiInput::PointerUp {
                    self.input_controller.handler().plan_config.borrow_mut().cancel_touch_focus();
                }
            } else {
                focused_plan_consumed = self.input_native_plan_config(event.clone());
            }
            if event == UiInput::PointerUp { return; }
        }
        // Scene touch focus delivers an accepted Skip press's drags/up to that
        // listener even after the pointer moves over another scene actor.
        if self.ui.hints.has_touch_focus()
            && matches!(&event, UiInput::PointerMoved { .. } | UiInput::PointerUp)
        {
            if let Some(actions) = self.ui.hints.input(&event) {
                self.play_scene_click(pointer_up, &actions);
                self.dispatch_ui_actions(actions, event_loop);
            }
            if event == UiInput::PointerUp { return; }
        }
        self.ui
            .prepare(self.native.as_ref().unwrap().renderer.font_metrics());
        match self.input_context_ui(event.clone()) {
            Ok(Some((actions, saves))) => {
                if pointer_down { self.mark_mobile_ui_consumed(); }
                self.play_scene_click(pointer_up, &actions);
                // UI.showConfirm hides the dialog before invoking the save callback.
                if !saves.is_empty() && self.input_controller.as_desktop().is_some() {
                    if let Err(error) = self.sync_native_modal_pause() { self.fail(event_loop, error); return; }
                }
                if let Err(error) = self.prepare_map_rules() {
                    self.ui.show_error_message(error);
                    return;
                }
                for (kind, command) in saves {
                    if let Err(error) = self.handle_save_command(kind, command) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                self.dispatch_ui_actions(actions, event_loop);
                return;
            }
            Ok(None) => {}
            Err(error) => {
                if pointer_down { self.mark_mobile_ui_consumed(); }
                self.ui.show_error_message(error.to_string());
                return;
            }
        }
        let mut actions = Vec::new();
        if self.logic.state.is_game() && !self.ui.has_dialog() {
            let mobile_view = self.mobile_ui_view();
            if let Some(desktop) = self.input_controller.as_desktop_mut() {
                let native = self.native.as_ref().unwrap();
                let uncovered = hint_uncovered && !self.ui.hints.has_mouse(self.input.pointer);
                let (consumed, save) = desktop.schematic_controls_input(
                    &event, self.input.pointer, native.surface.inner_size().width as f32,
                    self.ui_scale,
                    self.ui.hud.shown(), uncovered, native.renderer.font_metrics(),
                );
                if consumed {
                    if save {
                        let actions = vec![UiAction::SaveCapturedSchematic];
                        self.play_scene_click(pointer_up, &actions);
                        self.dispatch_ui_actions(actions, event_loop);
                    }
                    return;
                }
            } else if let Some(mobile) = self.input_controller.as_mobile_mut() {
                match mobile.ui_input(
                    &event, self.input.pointer, &mobile_view, &mut self.logic,
                    self.local_player_id, &mut self.ui.settings.settings,
                ) {
                    Ok((consumed, save)) => {
                        if let Some(schematic) = save {
                            self.ui.schematics.show_capture_save(schematic);
                        }
                        if consumed {
                            if pointer_down { self.mark_mobile_ui_consumed(); }
                            return;
                        }
                    }
                    Err(error) => {
                        if pointer_down { self.mark_mobile_ui_consumed(); }
                        self.ui.show_error_message(error.to_string());
                        return;
                    }
                }
            }
            let plan_consumed = if plan_focused && matches!(&event, UiInput::PointerMoved { .. }) {
                focused_plan_consumed
            } else {
                self.input_native_plan_config(event.clone())
            };
            if plan_consumed {
                if pointer_down { self.mark_mobile_ui_consumed(); }
                return;
            }
            let (_, can_withdraw) = self.inventory_access();
            let inventory_release = pointer_up && self.input_controller.as_desktop().is_some()
                && self.ui.inventory.has_touch_focus();
            let inventory_click = inventory_release && self.ui.inventory.releases_over_item(self.input.pointer);
            let player = self.logic.players.player(self.local_player_id).reference.clone();
            let inventory_consumed = self.with_input_simulation(
                |controller, input, _, _, inventory, _, logic, services| {
                if matches!(event, UiInput::Scroll { .. }) {
                    return Ok(inventory.has_mouse(input.pointer));
                }
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                    players: &mut logic.players, effects: &mut logic.effects,
                    spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
                };
                    Ok(inventory.input(
                        event.clone(), input.pointer, &mut frame, &player, controller.handler_mut(),
                        &mut logic.world, &mut logic.units, can_withdraw,
                    ))
                },
            );
            match inventory_consumed {
                Ok(hit) if hit || inventory_release => {
                    if pointer_down { self.mark_mobile_ui_consumed(); }
                    // Arc ClickListener.clicked runs even when the item callback
                    // skips withdrawal (held, paused, out of range, or full).
                    if inventory_click {
                        self.ui.button_clicked = true;
                        self.play_scene_click(true, &[]);
                    }
                    return;
                }
                Ok(_) => {},
                Err(error) => { self.ui.show_error_message(error.to_string()); return; }
            }
            let visibility = visibility(&self.logic);
            let advanced = advanced_launch_unlocked(&self.logic);
            let config_consumed = {
                if matches!(event, UiInput::Scroll { .. }) {
                    self.ui.config.sync_pointer(self.input.pointer);
                }
                let unlock = mindustry::ctype::RuntimeUnlockContext {
                    state: &self.logic.state,
                    network_client: self.logic.network_client,
                    settings: &mut self.ui.settings.settings,
                    unlocked_event: |key| self.unlock_events.push(key),
                };
                self.ui.config.input(
                    event.clone(),
                    &mut self.logic.world,
                    &unlock,
                    &mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                        units: &self.logic.units,
                        game: &self.logic.state,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked: advanced,
                        planet: self.logic.state.get_planet(),
                        sun: mindustry::content::Planets::SUN,
                    },
                )
            };
            actions.extend(
                self.ui
                    .config
                    .take_actions()
                    .into_iter()
                    .map(UiAction::BuildingConfig),
            );
            if config_consumed {
                if pointer_down { self.mark_mobile_ui_consumed(); }
                self.play_scene_click(pointer_up, &actions);
                self.dispatch_ui_actions(actions, event_loop);
                return;
            }
            if self.logic.state.is_editor() && self.ui.hud.shown() && self.input_controller.as_desktop().is_some() {
                let renderer = &self.native.as_ref().unwrap().renderer;
                match self.ui.hud.editor_blocks.input(
                    &event, self.input.pointer, &self.logic, &mut self.input_controller.handler_mut().block,
                    &mut self.ui.settings.settings, renderer.font_metrics(), renderer,
                    &mut actions, &mut self.ui.button_clicked,
                ) {
                    Ok(Some(added)) => {
                        if let Some(audio) = &mut self.audio {
                            let (volume, pitch) = if added { (0.6, 2.0) } else { (0.35, 0.67) };
                            audio.play_sound(audio.sound_id("uiFavorite"), volume, pitch, 0.0, false, true);
                        }
                    }
                    Ok(None) => {}
                    Err(error) => { self.ui.show_error_message(error.to_string()); return; }
                }
            }
            self.refresh_native_command_panel();
            if self.ui.hud.shown() {
                let command_actions = self.ui.placement.command_panel_input(event.clone());
                if let Err(error) = self.apply_native_command_panel_actions(command_actions) {
                    self.ui.show_error_message(error.to_string());
                    return;
                }
            }
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            let core = self
                .logic
                .players
                .player(self.local_player_id)
                .core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|build| build.items.as_ref());
            let context = mindustry::ui::fragments::placement_fragment::PlacementContext {
                logic: &self.logic,
                unlock: &unlock,
                visibility: &visibility,
                core,
                player_is_builder: self
                    .logic
                    .players
                    .player(self.local_player_id)
                    .is_builder(&self.logic.world, &self.logic.units),
                advanced_launch_pad_unlocked: advanced_launch_unlocked(&self.logic),
                sun_id: mindustry::content::Planets::SUN,
            };
            if self.input_controller.as_desktop().is_some() && self.ui.hud.shown()
                && matches!(&event, UiInput::PointerDown | UiInput::PointerUp)
            {
                self.ui.hud.sync_pointer(self.input.pointer);
                // ClickListener.clicked plays before the disabled check in Element.clicked.
                if pointer_up && self.ui.hud.releases_over_skip() {
                    self.ui.button_clicked = true;
                }
            }
            actions.extend(self.ui.placement.input(
                event.clone(),
                &self.input,
                &mut self.input_controller.handler_mut().block,
                &context,
                |name| self.native.as_ref().unwrap().renderer.content_icons().unicode(name),
                self.ui.hud.shown(),
                &mut self.ui.button_clicked,
            ));
        }
        let (game_actions, save_commands) =
            self.ui
                .input_game_with_saves(event, &mut self.logic, &self.saves);
        actions.extend(game_actions);
        self.play_scene_click(pointer_up, &actions);
        for (kind, command) in save_commands {
            if let Err(error) = self.handle_save_command(kind, command) {
                self.ui.show_error_message(error.to_string());
            }
        }
        if let Err(error) = self.prepare_map_rules() {
            self.ui.show_error_message(error);
            return;
        }
        self.dispatch_ui_actions(actions, event_loop);
    }
    // ClickListener.touchUp precedes the listener action and BaseDialog.hidden.
    // A release can change local state only, or dispatch several commands.
    fn play_scene_click(&mut self, pointer_up: bool, actions: &[UiAction]) {
        let clicked = self.ui.take_button_click();
        if self.input_controller.is_mobile() || !pointer_up { return; }
        // Other scene buttons report their release through a command. Sliders,
        // text input and menu callbacks do not identify a button press.
        let command_button = actions.iter().any(|action| !matches!(action,
            UiAction::SettingsChanged(_) | UiAction::TextFieldCommand(_) | UiAction::MenuCommand(_)
                | UiAction::HostCommand(_)
        ));
        if (clicked || command_button) && let Some(audio) = &mut self.audio {
            audio.play_ui("uiButton");
        }
    }
    fn dispatch_ui_actions(&mut self, actions: Vec<UiAction>, event_loop: &ClientControl) {
        for action in actions {
            if let Err(error) = self.sync_native_modal_pause() { self.fail(event_loop, error); return; }
            if let Err(error) = self.flush_native_unlock_events() { self.fail(event_loop, error); return; }
            if let UiAction::TextFieldCommand(command) = action {
                match self.handle_native_text_command(command) {
                    Ok(native_text::NativeTextDispatch::Input(event)) => self.ui_input(event, event_loop),
                    Ok(native_text::NativeTextDispatch::Consumed) => {},
                    Ok(native_text::NativeTextDispatch::TraverseFocus { .. } | native_text::NativeTextDispatch::Typed(_)) => {
                        unreachable!("Scene owns TextField traversal and typed listeners")
                    },
                    Err(error) => self.ui.show_error_message(error.to_string()),
                }
                continue;
            }
            if (self.input_controller.is_mobile() || matches!(&action, UiAction::HostCommand(_)))
                && let Some(audio) = &mut self.audio
            {
                audio.play_ui("uiButton");
            }
            let action = match self.handle_native_ui_action(action) {
                Ok(Some(action)) => action,
                Ok(None) => continue,
                Err(error) => {
                    self.show_native_ui_error(error.as_ref());
                    continue;
                }
            };
            let action = match self.handle_native_building_config_action(action) {
                Ok(Some(action)) => action,
                Ok(None) => continue,
                Err(error) => {
                    self.ui.show_error_message(error.to_string());
                    continue;
                }
            };
            let action = match self.handle_native_campaign_action(action) {
                Ok(Some(action)) => action,
                Ok(None) => continue,
                Err(error) => {
                    self.ui.show_error_message(error.to_string());
                    continue;
                }
            };
            match action {
                UiAction::Quit => event_loop.exit(),
                UiAction::SkipHint => self.update_native_hints(0.0, true),
                UiAction::SkipWave => {
                    if let Err(error) = self.with_simulation(|logic, services| logic.skip_wave(services)) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::ShowBlockInfo(reference) => {
                    let unlocked = !self.logic.state.is_campaign()
                        || self.logic.state.rules.borrow().researched.contains(
                            &mindustry::ctype::ContentValue::Block(reference.clone()),
                        );
                    self.ui.show_block_info(&mut self.logic.world, &reference, unlocked, false);
                }
                UiAction::OpenUri(ref uri) => {
                    if self.services.open_uri(uri).is_err() {
                        self.ui.show_error_message("@linkfail");
                        if let Err(error) = self.copy_text(uri) {
                            self.ui.show_error_message(error.to_string());
                        }
                    }
                }
                UiAction::CopyToClipboard(text) => match self.copy_text(&text) {
                    Ok(()) => self.ui.show_info_fade("@copied"),
                    Err(error) => self.ui.show_error_message(error.to_string()),
                },
                UiAction::RulesClipboard(command) => {
                    use mindustry::ui::dialogs::custom_rules_dialog::RulesClipboardCommand;
                    match command {
                        RulesClipboardCommand::Read => match self.clipboard_text() {
                            Ok(text) => self.ui.set_rules_clipboard_available(text.as_deref()),
                            Err(error) => self.ui.show_error_message(error.to_string()),
                        },
                        RulesClipboardCommand::Copy => {
                            let result = self
                                .ui
                                .copy_rules_clipboard(&self.content, &self.logic.world.blocks, &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile)
                                .map_err(|error| -> Box<dyn Error> { error.into() })
                                .and_then(|text| self.copy_text(&text));
                            match result {
                                Ok(()) => self.ui.rules_clipboard_copied(),
                                Err(error) => self.ui.show_error_message(error.to_string()),
                            }
                        }
                        RulesClipboardCommand::Paste => match self.clipboard_text() {
                            Ok(Some(text)) => {
                                if let Err(error) =
                                    self.ui.paste_rules_clipboard(&text, &self.content, &self.logic.world.blocks, &|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None).tile, &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal })
                                {
                                    eprintln!("[Rules] {error}");
                                    self.ui.show_error_message("@rules.invaliddata");
                                }
                            }
                            Ok(None) => self.ui.set_rules_clipboard_available(None),
                            Err(error) => self.ui.show_error_message(error.to_string()),
                        },
                    }
                }
                UiAction::SettingsChanged(change) => {
                    if let Err(error) = self.apply_setting(&change.name) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::SetPaused(paused) => {
                    let state = if paused {
                        State::Paused
                    } else {
                        State::Playing
                    };
                    if let Err(error) =
                        self.with_simulation(|logic, services| logic.set_state(state, services))
                    {
                        self.fail(event_loop, error);
                    }
                }
                UiAction::PauseCommand(
                    mindustry::ui::dialogs::paused_dialog::PauseCommand::ResetGame,
                ) => {
                    self.ui.inventory.force_hide();
                    if let Err(error) = self.reset_saved_game() {
                        self.fail(event_loop, error);
                    }
                }
                UiAction::PauseCommand(
                    mindustry::ui::dialogs::paused_dialog::PauseCommand::SaveAndReset,
                ) => {
                    if let Err(error) = self.run_exit_save(true) {
                        self.fail(event_loop, error);
                    }
                }
                UiAction::PlayMap { .. } => {
                    let (map, rules) = self.ui.custom.play.take_selection();
                    if let Err(error) = self.play_map(map, rules, false) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::PanToCore(reference) => {
                    let building = self.logic.world.resolve_building_ref(&self.logic.units, &reference, None);
                    let target = mindustry::arc::math::Vec2::new(building.x, building.y);
                    if let Some(position) = self.input_controller.pan_camera(target, self.native_launch.renderer.is_cutscene()) {
                        self.camera.x = position.x;
                        self.camera.y = position.y;
                    }
                }
                UiAction::TogglePause => {
                    if let Err(error) = self.toggle_control_pause() { self.fail(event_loop, error); }
                }
                action => {
                    eprintln!("UI action not integrated: {action:?}");
                }
            }
        }
        if let Err(error) = self.sync_native_modal_pause() { self.fail(event_loop, error); return; }
        if let Err(error) = self.flush_native_unlock_events() { self.fail(event_loop, error); }
    }
    fn copy_text(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        self.services.set_clipboard_text(text)?;
        Ok(())
    }
    fn clipboard_text(&mut self) -> Result<Option<String>, Box<dyn Error>> {
        Ok(self.services.clipboard_text()?)
    }
    fn toggle_control_pause(&mut self) -> std::io::Result<()> {
        if self.logic.state.rules.borrow().pause_disabled {
            self.ui.hud.core_info.show_pause_disabled();
            Ok(())
        } else {
            let state = if self.logic.state.is_paused() { State::Playing } else { State::Paused };
            self.with_simulation(|logic, services| logic.set_state(state, services))
        }
    }

    fn reset_logic(&mut self) -> std::io::Result<()> {
        self.with_save_runtime(|runtime| runtime.reset_game())
    }
    fn fire_client_load(&mut self) -> std::io::Result<()> {
        // Maps' ClientLoadEvent listener sorts again with the preview teams.
        self.ui.custom.list.maps.sort_by(mindustry::maps::Map::compare_to);
        self.with_simulation(|logic, services| {
            mindustry::modding::console_event_host::fire_simulation_event(
                logic, services, &mut mindustry::game::event_type::ClientLoadEvent::new(),
            )
        })?;
        self.script_events.finish_client_load();
        self.logic.world.app_tasks.post(mindustry::entities::application_tasks::ApplicationTask::FinishLaunch {
            remaining_posts: 4,
            path: self.launch_id_file.clone(),
            version: Version::current(),
        });
        Ok(())
    }
    fn with_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        self.with_editor_simulation(|_, logic, services| action(logic, services))
    }
    fn with_editor_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut mindustry::ui::dialogs::map_editor_dialog::MapEditorDialog,
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        self.with_ui_simulation(|editor, _, logic, services| action(editor, logic, services))
    }
    fn sync_native_modal_pause(&mut self) -> std::io::Result<()> {
        self.ui.sync_desktop_menu(self.input.pointer);
        let input = self.ui.modal_pause_input();
        let network_active = self.net.active();
        self.with_ui_simulation(|_, modal_pause, logic, services| {
            modal_pause.sync(input, logic, network_active, services)
        })?;
        let hidden = self.ui.take_base_dialog_hides();
        if let Some(audio) = &mut self.audio {
            for _ in 0..hidden {
                audio.play_ui("uiBack");
            }
        }
        Ok(())
    }
    fn with_ui_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut mindustry::ui::dialogs::map_editor_dialog::MapEditorDialog,
            &mut mindustry::ui::ModalPauseState,
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        self.with_ui_maps_simulation(|editor, pause, _, logic, services| action(editor, pause, logic, services))
    }
    fn with_ui_maps_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut mindustry::ui::dialogs::map_editor_dialog::MapEditorDialog,
            &mut mindustry::ui::ModalPauseState,
            &[mindustry::maps::Map],
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        self.with_ui_input_maps_simulation(|editor, pause, maps, _, _, logic, services| {
            action(editor, pause, maps, logic, services)
        })
    }
    fn with_console_runtime<R>(
        &mut self,
        action: impl FnOnce(&mut mindustry::modding::console_host::ConsoleRuntime<'_, '_>) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        let mouse_world = self.script_mouse_world();
        self.with_simulation(|logic, services| {
            action(&mut mindustry::modding::console_host::ConsoleRuntime {
                logic, services, mouse_world,
            })
        })
    }
    fn script_mouse_world(&self) -> (f32, f32) {
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let point = self.camera.world_point(self.input.pointer, size.width, size.height);
        (point[0], point[1])
    }
    fn with_ui_input_maps_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut mindustry::ui::dialogs::map_editor_dialog::MapEditorDialog,
            &mut mindustry::ui::ModalPauseState,
            &[mindustry::maps::Map],
            &InputState,
            &mindustry::input::KeyBindings,
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        let script_mouse_world = self.script_mouse_world();
        let script_tree = std::cell::RefCell::new(&mut self.tech_tree);
        self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tree,
            script_mouse_world,
            sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText { bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons }),
            events: self.simulation_events.clone(),
            net: &mut self.net,
            net_server: &mut self.net_server,
            net_client: Some(&mut self.net_client),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            schematics: Some(&mut self.schematics),
            schematic_errors: Some(&mut self.ui.error_message),
            registry: &self.content,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(),
                username: &self.os_username,
            },
            regions: Some(resources.regions),
            effect_viewport: Some(effect_viewport),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(resources.minimap),
            marker_graphics: Some(resources.marker_graphics),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.input_controller.handler().command_units.clone()),
            cutscene: Some(self.input_controller.handler().cutscene.clone()),
            headless: false,
        };
        action(&mut self.ui.editor, &mut self.ui.modal_pause, &self.ui.custom.list.maps, &self.input, &self.bindings, &mut self.logic, &mut services)
        })
    }
    // Split native input state from the canonical simulation service borrows.
    fn with_input_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut NativeInputController,
            &InputState,
            &mindustry::input::KeyBindings,
            &mut mindustry::ui::fragments::block_config_fragment::BlockConfigFragment,
            &mut mindustry::ui::fragments::block_inventory_fragment::BlockInventoryFragment,
            &mut Vec<mindustry::ctype::ContentValue>,
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        let script_mouse_world = self.script_mouse_world();
        let script_tree = std::cell::RefCell::new(&mut self.tech_tree);
        let result = self.native.as_mut().unwrap().renderer.with_marker_resources(|resources| {
        let declared_sounds = self.logic.declared_sounds.clone();
        let mut sound = crate::native_audio_host::NativeSoundHost::new(
            &mut self.audio, &mut self.sound, &declared_sounds, &self.disabled_music,
        );
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            script_events: self.script_events.clone(),
            script_tech_tree: &script_tree,
            script_mouse_world,
            sound: Some(&mut sound),
            marker_textures: resources.marker_textures,
            logic_text: mindustry::logic::message_runtime::LogicText {
                bundle: &self.ui.bundle, icons: resources.icons,
                system_language: self.ui.system_locale.split('_').next().unwrap(),
                mobile: self.ui.menu.platform.mobile,
            },
            announcements: Some(self.ui.announcements.clone()),
            placement: Some(self.ui.placement.categories_handle()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText { bundle: &self.ui.bundle, layout: resources.layout, icons: resources.icons }),
            events: self.simulation_events.clone(),
            net: &mut self.net,
            net_server: &mut self.net_server,
            net_client: Some(&mut self.net_client),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            schematics: Some(&mut self.schematics),
            schematic_errors: Some(&mut self.ui.error_message),
            registry: &self.content,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: self.ui.console.shown(),
                username: &self.os_username,
            },
            regions: Some(resources.regions),
            effect_viewport: Some(effect_viewport),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(resources.minimap),
            marker_graphics: Some(resources.marker_graphics),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.input_controller.handler().command_units.clone()),
            cutscene: Some(self.input_controller.handler().cutscene.clone()),
            headless: false,
        };
        action(
            &mut self.input_controller, &self.input, &self.bindings,
            &mut self.ui.config, &mut self.ui.inventory, &mut self.unlock_events,
            &mut self.logic, &mut services,
        )
        })?;
        // The inventory callback has released its UI and renderer borrows.
        if let Some(request) = self.input_controller.handler_mut().pending_withdrawal.take() {
            self.submit_item_request(request)?;
        }
        Ok(result)
    }
    pub(crate) fn refresh_ui_scale(&mut self, density: f32) {
        self.ui_scale = client_services::ui_scale(
            self.ui.menu.platform.mobile, density, self.ui_scale_addition,
            self.ui.settings.settings.get_int("uiscale").max(25) as f32 / 100.0,
        );
    }

    fn apply_setting(&mut self, name: &str) -> Result<(), Box<dyn Error>> {
        let settings = &self.ui.settings.settings;
        match name {
            "fpscap" => {
                self.fps_cap = if self.ui.menu.platform.ios { 0 } else { settings.get_int("fpscap") };
                self.next_frame = Instant::now();
            }
            "uiEdgePadding" => {
                let padding = settings.get_int("uiEdgePadding") as f32;
                self.ui.menu.platform.margin_top = padding;
                self.ui.menu.platform.margin_bottom = padding;
                self.ui.menu.platform.margin_left = padding;
                self.ui.menu.platform.margin_right = padding;
            }
            "vsync" => {
                if let Some(native) = &self.native {
                    native.surface.set_vsync(settings.get_bool("vsync"))?;
                }
            }
            "fullscreen" => {
                if let Some(native) = &self.native {
                    native.surface.set_fullscreen(settings.get_bool("fullscreen"));
                }
            }
            "linear" => {
                if let Some(native) = &mut self.native {
                    native.renderer.set_linear(settings.get_bool("linear"));
                }
            }
            "sfxvol" => {
                if let Some(audio) = &mut self.audio {
                    audio.set_sfx_volume(settings.get_int("sfxvol"));
                }
            }
            _ => {}
        }
        self.ui.settings.settings.autosave()?;
        Ok(())
    }
    fn prepare_map_rules(&mut self) -> Result<(), String> {
        self.ui.prepare_map_rules(
            &self.logic.state.rules,
            &self.content,
            &mut self.waves,
            &mindustry::io::json_io::JsonReadContext {
                building: &|position| self.logic.world.current_build_ref(position),
                marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                    &self.native.as_ref().unwrap().renderer,
                ),
                unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
            },
        )
    }
    fn map_rules(
        &mut self,
        map: &mindustry::maps::Map,
        mode: Gamemode,
    ) -> Result<mindustry::game::Rules, String> {
        map.play_rules(
            mode,
            &self.logic.state.rules,
            &self.content,
            &mut self.waves,
            &mindustry::io::json_io::JsonReadContext {
                building: &|position| self.logic.world.current_build_ref(position),
                marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(
                    &self.native.as_ref().unwrap().renderer,
                ),
                unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal,
            },
        )
    }
    fn play_map(
        &mut self,
        map: mindustry::maps::Map,
        rules: mindustry::game::Rules,
        playtesting: bool,
    ) -> Result<(), Box<dyn Error>> {
        self.ui.inventory.force_hide();
        self.load_custom_map(map, rules, playtesting)?;
        self.fog_renderer.world_loaded();
        self.with_simulation(|logic, services| logic.play(services))?;
        if self.ui.settings.settings.get_bool("savecreate") && !self.logic.world.is_invalid_map() && self.logic.state.playtesting_map.is_none() {
            use mindustry::service::date_format;
            let now = mindustry::arc::util::Time::millis();
            let date = match self.save_name_locale.as_deref() {
                Some(locale) => date_format::format_new_save_date_for_locale(now, locale)?,
                None => date_format::format_new_save_date(now)?,
            };
            let name = format!("{} {}", self.logic.state.map.name(), date);
            self.add_game_save(name)?;
        }
        self.fire_native_control(false)?;
        self.map_render_dirty = true;
        self.reset_world_placement();
        self.ui.hud.core_info.reset_used();
        Ok(())
    }
    fn reset_world_placement(&mut self) {
        if let Some(desktop) = self.input_controller.as_desktop_mut() {
            desktop.reset_builder_plans();
        }
        self.ui
            .placement
            .world_loaded(&mut self.input_controller.handler_mut().block);
        self.ui.placement.reset();
    }
    fn inventory_access(&self) -> (bool, bool) {
        match self
            .ui
            .inventory
            .target()
            .map(|reference| self.logic.world.resolve_building_ref(&self.logic.units, reference, None))
        {
            Some(build) => {
                let block = self.logic.world.resolve_block(&build.block);
                (
                    self.logic
                        .world
                        .logistics
                        .is_accessible(block)
                        .unwrap_or_else(|| block.is_accessible()),
                    build.can_withdraw(),
                )
            }
            None => (false, false),
        }
    }
    // BlockInventoryFragment's table acts after Logic and the input handler.
    fn update_block_inventory(&mut self, delta_seconds: f32) -> std::io::Result<()> {
        let (accessible, can_withdraw) = self.inventory_access();
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        let ticks = self.logic.time.delta;
        self.with_input_simulation(|controller, _, _, _, inventory, _, logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                players: &mut logic.players, effects: &mut logic.effects,
                spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
            };
            inventory.update_interaction(
                delta_seconds, ticks, &mut frame, &player, controller.handler_mut(),
                &mut logic.world, &mut logic.units, accessible, can_withdraw,
            );
            Ok(())
        })?;
        // with_input_simulation dispatches the request after releasing the UI borrow.
        self.ui.inventory.refresh_items(&self.logic.world, &self.logic.units, ticks);
        Ok(())
    }
    fn update_minimap(&mut self, delta_ticks: f32) -> Result<(), Box<dyn Error>> {
        let world = &self.logic.world;
        let rules = &self.logic.state.rules.borrow();
        let darkness = |x, y| map_darkness(world, rules, &self.planets, x, y);
        self.native.as_mut().unwrap().renderer.update_minimap(
            &mindustry::graphics::minimap_renderer::MinimapWorld {
                world,
                rules,
                darkness: &darkness,
            },
            delta_ticks,
            self.logic.state.is_game(),
        )
    }
    fn update_input(
        &mut self,
        delta: f32,
        event_loop: &ClientControl,
    ) -> Result<(), Box<dyn Error>> {
        if let Some(mobile) = self.input_controller.as_mobile_mut() {
            mobile.controller.update_state(&self.logic.state, &mut self.ui.config);
        } else {
            self.input_controller.as_desktop_mut().unwrap().update_state(&self.logic.state);
        }
        self.poll_mobile_long_press()?;
        if self.input_controller.as_mobile().is_some() {
            self.update_mobile_input(delta, event_loop)
        } else {
            self.update_desktop_input(delta, event_loop)
        }
    }
    fn desktop_keyboard_captured(&self) -> bool {
        self.ui.has_dialog() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus()
            || self.ui.minimapfrag.shown() || self.native_text_focus()
            || self.ui.chat.shown || self.ui.console.shown()
    }
    fn update_desktop_input(
        &mut self,
        delta: f32,
        event_loop: &ClientControl,
    ) -> Result<(), Box<dyn Error>> {
        // Control.update polls these bindings in menus as well as in-game.
        if self.input.tap(&self.bindings, mindustry::input::Binding::Fullscreen) {
            self.ui.settings.settings.toggle("fullscreen");
            self.apply_setting("fullscreen")?;
        }
        let keyboard_captured = self.desktop_keyboard_captured();
        if !keyboard_captured && self.input.tap(&self.bindings, mindustry::input::Binding::PerformanceMetrics) {
            self.ui.settings.settings.toggle("showperformance");
        }
        if !self.logic.state.is_game() {
            return Ok(());
        }
        let desktop = self.input_controller.as_desktop_mut().unwrap();
        // Capture the queue before sync_player_unit records the new unit and
        // before this frame's clear, drag cancellation or break selection.
        desktop.update_builder_plans(
            self.logic.players.player(self.local_player_id), &mut self.logic.world, &mut self.logic.units,
        );
        desktop.double_tap_mine = self.ui.settings.settings.get_bool("doubletapmine");
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let cursor = desktop.sample_mouse_world(self.input.pointer, size.width, size.height);
        let visibility = visibility(&self.logic);
        let advanced = advanced_launch_unlocked(&self.logic);
        let overlay_captured = self.performance_overlay_input_captured
            || self.performance_overlay_touch.is_some()
            || self.performance_overlay.captures_pointer(self.input.pointer);
        let scene_has_field = self.native_text_focus() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus() || self.ui.chat.shown;
        // DesktopInput polls groups before opening HUD dialogs. The player list
        // is a table. Its popups are dialogs. Pointer capture is separate.
        let command_has_dialog = !self.ui.player_list_binding_available();
        self.update_native_hud_bindings(scene_has_field, self.ui.has_dialog() || overlay_captured)?;
        let hud_shown = self.ui.hud.shown();
        let modal = self.ui.has_dialog() || overlay_captured;
        // Control updates command mode before PlacementFragment polls BlockSelect01..10.
        let was_command_mode = self.input_controller.handler().command_mode;
        let locked = self.input_controller.as_desktop_mut().unwrap().begin_command_selection(
            &self.input, &self.bindings, scene_has_field, command_has_dialog,
            self.logic.players.player(self.local_player_id), &self.logic.world, &self.logic.units,
            &self.logic.state, &self.ui.settings.settings, self.native_launch.renderer.is_cutscene(),
        );
        let command_mode = self.input_controller.handler().command_mode;
        if command_mode != was_command_mode {
            self.refresh_native_command_panel();
        }
        let grid_active = hud_shown && !keyboard_captured && !modal && !command_mode;
        let minimap_has_mouse = self.native_minimap_has_mouse();
        let desktop_hint_has_mouse = self.native_desktop_hint_has_mouse();
        let (mouse_captured, info, pick) = {
            let can_pick_with_dialog = !self.ui.has_dialog()
                || self.ui.players.shown && self.ui.player_list_binding_available();
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            let core = self
                .logic
                .players
                .player(self.local_player_id)
                .core(&self.logic.state, &self.logic.world, &self.logic.units)
                .and_then(|build| build.items.as_ref());
            let context = mindustry::ui::fragments::placement_fragment::PlacementContext {
                logic: &self.logic,
                unlock: &unlock,
                visibility: &visibility,
                core,
                player_is_builder: self
                    .logic
                    .players
                    .player(self.local_player_id)
                    .is_builder(&self.logic.world, &self.logic.units),
                advanced_launch_pad_unlocked: advanced,
                sun_id: mindustry::content::Planets::SUN,
            };
            self.ui.placement.rebuild(&context);
            let pick = if hud_shown && !overlay_captured
                && can_pick_with_dialog
                && !command_mode
                && self.input.tap(&self.bindings, mindustry::input::Binding::Pick)
            {
                self.ui.placement.update_pick(&context, self.local_player_id, cursor)?
            } else {
                None
            };
            if let Some(pick) = &pick {
                let handler = self.input_controller.handler_mut();
                handler.block = Some(pick.block.clone());
                if let Some(rotation) = pick.rotation {
                    handler.rotation = rotation;
                }
            }
            let grid_changed = pick.is_some() || self.ui.placement.grid_update(
                &self.input,
                &self.bindings,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis() as i64,
                !grid_active,
                &mut self.input_controller.handler_mut().block,
                &context,
            );
            let covered = modal || minimap_has_mouse
                || self.input_controller.handler().plan_config.borrow().has_config_mouse(self.input.pointer)
                || self.ui.config.has_config_mouse(self.input.pointer)
                || self.ui.inventory.has_mouse(self.input.pointer)
                || self.ui.console.captures_pointer(self.input.pointer);
            self.ui.hud.sync_pointer(self.input.pointer);
            self.ui.placement.sync_grid_pointer(self.input.pointer, &context, hud_shown && !covered);
            let selected = self.input_controller.handler().block.as_ref();
            let captured = covered || keyboard_captured || desktop_hint_has_mouse
                || self.ui.hud.has_mouse(self.input.pointer, &self.logic)
                || hud_shown && self.ui.hud_unit_info.has_mouse(self.input.pointer)
                || hud_shown && self.ui.placement.has_mouse(self.input.pointer, selected, &context)
                || self.ui.hints.has_mouse(self.input.pointer);
            // PlacementFragment.gridUpdate handles selection/category keys before BlockInfo.
            let info = if grid_active && !grid_changed
                && self.input.tap(&self.bindings, mindustry::input::Binding::BlockInfo)
            {
                self.ui.placement.block_info_target(&context, self.local_player_id, cursor, captured, selected)
            } else {
                None
            };
            (captured, info, pick)
        };
        if let Some(pick) = pick {
            self.logic.world.resolve_block_mut(&pick.block).last_config = pick.config;
        }
        if let Some(value) = info {
            self.show_placement_info(&value)?;
        }
        let mut scene_has_dialog = self.ui.has_dialog() || overlay_captured;
        if !scene_has_dialog && !scene_has_field
            && self.input.tap(&self.bindings, mindustry::input::Binding::SchematicMenu)
        {
            self.ui.schematics.show();
            // DesktopInput returns before world selection on the opening tap.
            scene_has_dialog = true;
        }
        let mut position = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        // PlayerListFragment is a HUD table, not a Dialog. Keep its pointer
        // capture, but allow camera controls to end spectating with the list up.
        let camera_dialog = !self.ui.player_list_binding_available() || overlay_captured;
        self.input_controller.as_desktop_mut().unwrap().update_camera(
            &self.input, &self.bindings, scene_has_field, camera_dialog, mouse_captured,
            self.ui.chat.shown, delta * 60.0, [size.width as f32, size.height as f32],
            &mut position, mindustry::arc::math::Vec2::new(cursor[0], cursor[1]),
            self.logic.players.player(self.local_player_id), &mut self.logic.world,
            &mut self.logic.units, &mut self.logic.state, &mut self.ui.settings.settings,
            locked,
        );
        self.camera.x = position.x;
        self.camera.y = position.y;
        self.update_native_minimap_input()?;
        let minimap_shown = self.ui.minimapfrag.shown();
        let scene_has_keyboard = scene_has_field || scene_has_dialog || minimap_shown;
        let command_view = self.camera.view(size.width, size.height);
        self.input_controller.as_desktop_mut().unwrap().update_command_selection(
            &self.input, &self.bindings, scene_has_field, command_has_dialog,
            &self.logic.world, &self.logic.units, &self.logic.state, &self.ui.settings.settings,
            self.logic.players.player(self.local_player_id).team, command_view, &mut position,
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as i64,
        );
        self.camera.x = position.x;
        self.camera.y = position.y;
        self.update_native_command_panel_shortcuts(scene_has_keyboard)?;
        let zoom = self.input_controller.as_desktop().unwrap().camera_zoom_amount(
            &self.input,
            &self.bindings,
            camera_dialog,
            self.desktop_scroll_focus(),
            self.desktop_zoom_wheel,
            self.ui.chat.shown,
            self.logic.players.player(self.local_player_id)
                .is_builder(&self.logic.world, &self.logic.units),
            self.input_controller.handler().block.as_ref()
                .is_some_and(|block| self.logic.world.resolve_block(block).rotate),
        );
        if zoom != 0.0 {
            let bounds = Camera::scale_bounds(
                &self.ui.settings.settings, self.ui_scale, &self.input_controller.handler().cutscene,
            );
            self.camera.zoom(zoom, bounds);
        }
        if !mouse_captured && !scene_has_keyboard
            && self.input.tap(&self.bindings, mindustry::input::Binding::Ping)
        {
            self.request_location_ping(mindustry::ui::menus::PingTarget::WorldCursor)?;
        }
        // DesktopInput checks dialogs again after HUD bindings, before keyRelease(select).
        let command_rect_has_dialog = !self.ui.player_list_binding_available();
        let player = self.logic.players.player(self.local_player_id).reference.clone();
        let events = self.with_input_simulation(
            |controller, input, bindings, config, _, unlock_events, logic, services| {
                let desktop = controller.as_desktop_mut().unwrap();
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    event_owners: mindustry::core::simulation_events::EventOwners::default(),
                    detached_turrets: Vec::new(),
                    weather: &mut logic.weather,
                    state: &mut logic.state, paths: &mut logic.pathfinder, fog: &mut logic.fog,
                    players: &mut logic.players, effects: &mut logic.effects,
                    spawner: &mut logic.spawner, unit_physics: &mut logic.physics, services,
                };
                desktop.update(
                    input, bindings, mindustry::arc::math::Vec2::new(cursor[0], cursor[1]),
                    mouse_captured, scene_has_field, scene_has_keyboard, minimap_shown, scene_has_dialog,
                    command_rect_has_dialog, locked, delta * 60.0, &player,
                    &mut logic.world, &mut logic.units, &mut logic.combat, &mut frame,
                    &visibility, advanced, mindustry::content::Planets::SUN, config,
                    |key| unlock_events.push(key),
                )
            },
        )?;
        for event in events {
            match event {
                mindustry::input::DesktopInputEvent::TappedBuilding(reference) => {
                    let visibility = crate::visibility(&self.logic);
                    let environment = mindustry::world::build::BuildEnvironment {
                        state: &self.logic.state,
                        fog: &self.logic.fog,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked: advanced_launch_unlocked(&self.logic),
                        sun_id: mindustry::content::Planets::SUN,
                    };
                    if !self.input_controller.as_desktop_mut().unwrap().resume_construction(
                        &reference,
                        self.logic.players.player(self.local_player_id),
                        &mut self.logic.world,
                        &mut self.logic.units,
                        &environment,
                    ) {
                        self.with_simulation(|logic, services| {
                            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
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
                            mindustry::world::blocks::defense::runtime::DefenseRuntime::tapped_door(
                                &mut logic.world,
                                &mut logic.units,
                                &mut logic.combat,
                                &mut frame,
                                &reference,
                            )
                            .map(|_| ())
                        })?;
                    }
                }
                mindustry::input::DesktopInputEvent::ShowInventory(id) => {
                    let block = self
                        .logic
                        .world
                        .resolve_block(&self.logic.world.buildings[&id].block);
                    let accessible = self
                        .logic
                        .world
                        .logistics
                        .is_accessible(block)
                        .unwrap_or_else(|| block.is_accessible());
                    self.ui
                        .inventory
                        .show_for(&self.logic.world, &self.logic.units, id, accessible);
                }
                mindustry::input::DesktopInputEvent::HideInventory => self.ui.inventory.hide(),
                mindustry::input::DesktopInputEvent::ShowPlanConfig(plan) => {
                    self.ui.inventory.hide();
                    self.ui.config.hide_config();
                    let visibility = crate::visibility(&self.logic);
                    let advanced = advanced_launch_unlocked(&self.logic);
                    let unlock = mindustry::ctype::RuntimeUnlockContext {
                        state: &self.logic.state,
                        network_client: self.logic.network_client,
                        settings: &mut self.ui.settings.settings,
                        unlocked_event: |key| self.unlock_events.push(key),
                    };
                    self.input_controller.handler().plan_config.borrow_mut().show_config(
                        &plan, &self.logic.world, &self.logic.units, &unlock,
                        &mindustry::world::plan_configuration::PlanConfigurationContext {
                            rules: &self.logic.state.rules.borrow(),
                            visibility: Some(&visibility),
                            advanced_launch_pad_unlocked: advanced,
                            planet: Some(self.logic.state.get_planet()),
                            sun: mindustry::content::Planets::SUN,
                        },
                    );
                }
                mindustry::input::DesktopInputEvent::HidePlanConfig => {
                    self.input_controller.handler().plan_config.borrow_mut().hide();
                }
                _ => {}
            }
        }
        let config_actions = self
            .ui
            .config
            .take_actions()
            .into_iter()
            .map(UiAction::BuildingConfig)
            .collect();
        self.dispatch_ui_actions(config_actions, event_loop);
        if !self.logic.state.is_paused() {
            self.native_minimap.update_indicators(delta * 60.0);
        }
        self.flush_native_unlock_events()?;
        self.update_control_background_pause()?;
        let scene_has_field = self.native_text_focus() || self.ui.config.has_keyboard_focus()
            || self.input_controller.handler().plan_config.borrow().has_keyboard_focus() || self.ui.chat.shown;
        let scene_has_dialog = self.ui.has_dialog() || overlay_captured;
        // Control.update's pause binding is distinct from DesktopInput.pauseBuilding.
        if !self.net.client() && self.input.tap(&self.bindings, mindustry::input::Binding::Pause)
            && !(self.logic.state.is_campaign() && self.logic.state.after_game_over)
            && !self.native_launch.renderer.is_cutscene() && !scene_has_dialog
            && !scene_has_field && !self.ui.restart.shown
            && matches!(self.logic.state.get_state(), State::Playing | State::Paused)
        {
            self.toggle_control_pause()?;
        }
        // Poll after the modal has owned this frame's world input. The same
        // tap must not also place the selected schematic or open chat.
        if self.ui.schematics.shown && self.input.tap(&self.bindings, mindustry::input::Binding::Chat)
            && self.native_text_focused_field.is_some()
            && self.native_text_focused_field == self.ui.schematics.focused_text_field_id()
        {
            let allowed = self.logic.state.rules.borrow().schematics_allowed;
            if let Some(command) = self.ui.schematics.use_search_result(self.schematics.all(), allowed) {
                self.dispatch_ui_actions(vec![UiAction::SchematicCommand(command)], event_loop);
                self.sync_native_text_focus();
            }
        }
        // Control.update keeps a lost campaign paused until a new sector is entered.
        if self.logic.state.is_campaign() && self.logic.state.after_game_over {
            self.with_simulation(|logic, services| logic.set_state(State::Paused, services))?;
        }
        Ok(())
    }
    fn sync_audio_listener(&mut self) {
        let Some(audio) = &mut self.audio else {
            return;
        };
        let width = self
            .native
            .as_ref()
            .map(|native| native.surface.inner_size().width)
            .unwrap_or(self.config.width);
        audio.set_camera(
            self.camera.x,
            self.camera.y,
            width as f32 / self.camera.scale,
        );
        audio.set_sfx_volume(self.ui.settings.settings.get_int("sfxvol"));
    }
    fn update_audio(&mut self, delta: f32) {
        self.keep_editor_audio_silent();
        let planet = &self.planets.all[self.logic.state.get_planet() as usize];
        let music_id = |name: &str| match &self.audio {
            Some(audio) => audio.music_id(name),
            None => self.disabled_music.as_ref().unwrap().borrow().music_id(name),
        };
        let state = &self.logic.state;
        let core_health = self
            .logic
            .players
            .player(self.local_player_id)
            .core(state, &self.logic.world, &self.logic.units)
            .map(|build| build.healthf());
        let frame = MusicFrame {
            delta: self.logic.time.delta,
            tick: self.logic.time.time,
            now_millis: mindustry::arc::util::time::Time::millis(),
            is_game: state.is_game(),
            is_menu: state.is_menu(),
            is_paused: state.is_paused(),
            dialog_shown: self.ui.has_dialog(),
            editor: state.is_editor(),
            editor_shown: self.ui.editor.shown,
            planet_shown: self.ui.planet_dialog.shown,
            menu_music: Some(music_id("menu")),
            editor_music: Some(music_id("editor")),
            planet_launch_music: Some(music_id(
                &self.planets.all[self.ui.planet_dialog.state.planet as usize].launch_music,
            )),
            disable_music: state.rules.borrow().disable_music,
            always_play_music: state.rules.borrow().always_play_music
                || self.ui.settings.settings.get_bool("alwaysmusic")
                || planet.always_play_music,
            has_boss: state.boss().is_some(),
            core_health_fraction: core_health,
            wave: state.wave,
            enemies: state.enemies,
            music_volume_percent: self.ui.settings.settings.get_int("musicvol"),
            rule_music_volume: state.rules.borrow().music_volume,
            ambient_volume_percent: self.ui.settings.settings.get_int("ambientvol"),
            ambient_music: None,
            dark_music: None,
            boss_music: None,
        };
        match &mut self.audio {
            Some(audio) => {
                audio.with_random(&mut self.logic.world.rng, |audio| {
                    self.sound.update_with(audio, &frame, |kind, audio| {
                        crate::native_music::resolve_tracks(kind, audio, &mut self.logic.state.rules.borrow_mut(), planet)
                    });
                });
                self.sound.update_ambient(
                    |sound, x, y| mindustry::audio::SoundBackend::calc_falloff(audio, sound, x, y),
                    &self.logic.world, &self.logic.units, &self.logic.state,
                );
                audio.with_random(&mut self.logic.world.rng, |audio| audio.update(delta));
            }
            None => {
                let silent = mindustry::audio::playback::SilentSoundPlayback::new(
                    &self.logic.declared_sounds, false,
                );
                let size = self.native.as_ref().unwrap().surface.inner_size();
                let listener = mindustry::audio::playback::SoundListener {
                    x: self.camera.x, y: self.camera.y,
                    width: size.width as f32 / self.camera.scale,
                    sfx_volume_percent: 0, headless: false,
                };
                self.disabled_music.as_ref().unwrap().borrow_mut().with_random(
                    &mut self.logic.world.rng, &silent, listener, |audio| {
                        self.sound.update_with(audio, &frame, |kind, audio| {
                            crate::native_music::resolve_tracks(kind, audio, &mut self.logic.state.rules.borrow_mut(), planet)
                        });
                    },
                );
                self.sound.update_ambient(
                    |_, x, y| silent.falloff(listener, x, y),
                    &self.logic.world, &self.logic.units, &self.logic.state,
                );
            }
        }
    }
    fn redraw(&mut self, event_loop: &ClientControl) -> Result<(), Box<dyn Error>> {
        // Winit performs the original launcher's FPS wait between redraws.
        // Finish the previous update here so its Other stage retains that wait.
        PerfCounter::Update.end();
        let stages = PerfCounter::DISPLAYED.into_iter()
            .filter(|counter| *counter != PerfCounter::Other)
            .map(PerfCounter::latest_value_ns).sum::<i64>();
        PerfCounter::Other.add(PerfCounter::Update.latest_value_ns() - stages);
        perf_counter::check_updates();
        perf_counter::next_frame();
        PerfCounter::Frame.end();
        PerfCounter::Frame.begin();
        PerfCounter::Update.begin();
        let result = self.redraw_frame(event_loop);
        PerfCounter::Render.finish_parts();
        PerfCounter::Ui.finish_parts();
        result
    }
    fn redraw_frame(&mut self, event_loop: &ClientControl) -> Result<(), Box<dyn Error>> {
        let mut captures = Vec::new();
        let mut traces = Vec::new();
        for event in self.inspection.take(self.frames) {
            match event {
                inspection::InspectionEvent::Move(x, y) => {
                    self.pointer_motion(PhysicalPosition::new(x, y), event_loop)
                }
                inspection::InspectionEvent::Scroll(amount) => {
                    self.pointer_scroll(MouseScrollDelta::LineDelta(0.0, amount), event_loop);
                }
                inspection::InspectionEvent::Button(button, state) => {
                    self.pointer_button(state, button, event_loop)
                }
                inspection::InspectionEvent::Key(code, state) => {
                    self.physical_key(code, state, false, None, event_loop)
                }
                inspection::InspectionEvent::Text(text) => {
                    self.ui_input(UiInput::Text(text), event_loop)
                }
                inspection::InspectionEvent::Capture(path) => captures.push(path),
                inspection::InspectionEvent::Trace(label) => traces.push(label),
                inspection::InspectionEvent::Atlas { name, capture } => {
                    let observation = self.native.as_ref().unwrap().renderer.inspect_atlas(
                        &name, capture.as_deref().map(Path::new),
                    )?;
                    eprintln!("[AtlasTrace] frame={} {observation}", self.frames);
                }
                inspection::InspectionEvent::Block(name) => {
                    inspection::trace_block(self.frames, &name, &self.logic.world, &self.content);
                }
            }
        }
        let now = Instant::now();
        let delta = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        self.next_frame = if (1..=240).contains(&self.fps_cap) {
            now + std::time::Duration::from_secs_f64(1.0 / self.fps_cap as f64)
        } else {
            now
        };
        self.sync_native_modal_pause()?;
        self.update_native_ui()?;
        self.sync_native_modal_pause()?;
        self.update_native_console();
        self.update_native_chat();
        self.sync_native_text_focus();
        if self.native_text_focus() {
            self.ui_input(UiInput::TextField(
                mindustry::arc::scene::ui::text_field::TextFieldInput::Tick {
                    now_millis: native_text::text_clock_millis(),
                },
            ), event_loop);
        }
        self.performance_overlay.sync_settings(&self.ui.settings.settings);
        self.logic.players.player_mut(self.local_player_id).typing = self.ui.chat.shown;
        if self.ui_actions.exit_requested {
            event_loop.exit();
            return Ok(());
        }
        // Logic runs before Control in ClientLauncher. Keep the view before
        // ordinary follow for the first frame a processor takes the camera.
        let camera_start = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        self.update_input(delta, event_loop)?;
        let camera_after_input = [self.camera.x, self.camera.y];
        self.flush_native_unlock_events()?;
        self.sync_native_modal_pause()?;
        self.update_native_campaign(delta)?;
        self.sync_native_modal_pause()?;
        self.sync_native_modal_pause()?;
        self.update_simulation_with_capture_save(delta)?;
        if let Some(desktop) = self.input_controller.as_desktop_mut()
            && self.logic.state.is_game()
        {
            // Campaign transitions can position the camera on a newly loaded world.
            let origin = if [self.camera.x, self.camera.y] == camera_after_input {
                camera_start
            } else {
                mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y)
            };
            if let Some(position) = desktop.update_logic_camera(
                origin, self.native_launch.renderer.is_cutscene(), self.logic.time.delta,
            ) {
                self.camera.x = position.x;
                self.camera.y = position.y;
            }
        }
        if let Some(mobile) = self.input_controller.as_mobile_mut() {
            mobile.drain_simulation_events();
        }
        if !self.logic.player_errors.is_empty() {
            let errors = self
                .logic
                .player_errors
                .drain(..)
                .map(|error| error.to_string())
                .collect::<Vec<_>>()
                .join("\n");
            return Err(errors.into());
        }
        if !self.logic.logic_errors.is_empty() {
            let errors = self
                .logic
                .logic_errors
                .drain(..)
                .map(|(id, error)| format!("Logic processor {id}: {error}"))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(errors.into());
        }
        if !self.logic.payload_errors.is_empty() {
            let errors = self
                .logic
                .payload_errors
                .drain(..)
                .map(|(id, error)| format!("Payload entity {id}: {error}"))
                .collect::<Vec<_>>()
                .join("\n");
            return Err(errors.into());
        }
        for label in traces {
            self.trace_input(&label);
        }
        for event in self.logic.fog_render_events.drain(..) {
            self.fog_renderer.handle_event(event);
        }
        PerfCounter::Ui.begin_part();
        self.ui.sync_game(&self.logic.state);
        self.ui.paused_dialog.objective_description =
            self.campaign_objective_description().map(str::to_owned);
        PerfCounter::Ui.end_part();
        self.sync_audio_listener();
        self.visual_effects.consume(
            &mut self.logic,
            &mut self.audio,
            &self.input_controller.handler().cutscene,
            mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y),
        );
        self.update_audio(delta);
        PerfCounter::Ui.begin_part();
        self.update_native_wave_binding()?;
        if self.logic.state.is_game() && self.ui.inventory.visible {
            self.update_block_inventory(delta)?;
        }
        self.update_native_core_info(delta);
        let chat_was_shown = self.ui.chat.shown;
        self.ui.update(delta, self.logic.state.is_menu());
        if chat_was_shown && !self.ui.chat.shown {
            // A delayed send can close the field after this frame's input pass.
            self.logic.players.player_mut(self.local_player_id).typing = false;
            self.sync_native_text_focus();
        }
        self.update_editor_input(delta)?;
        self.ui.effects.update(self.logic.time.delta, delta, self.input.pointer);
        self.ui.update_canvas(&self.logic, delta * 60.0);
        self.ui.update_logic_dialog(&self.logic, delta * 60.0);
        PerfCounter::Ui.end_part();
        if !self.logic.state.is_menu() {
            self.update_minimap(delta * 60.0)?;
        }
        self.update_save_controller(delta * 60.0)?;
        let actions = self.ui.take_actions();
        self.dispatch_ui_actions(actions, event_loop);
        self.draw_list.commands.clear();
        self.draw_list.world_requests.clear();
        self.draw_list.lights.clear();
        self.draw_list.builder_plans.clear();
        self.draw_list.payload_transfers.clear();
        self.draw_list.payload_holders.clear();
        self.draw_list.payload_references.clear();
        let mut builder_plan_textures = Vec::new();
        let cutscene = &self.input_controller.handler().cutscene;
        let scale_bounds = Camera::scale_bounds(&self.ui.settings.settings, self.ui_scale, cutscene);
        self.camera.update(self.logic.time.delta, cutscene, scale_bounds);
        self.update_native_launch(self.logic.time.delta)?;
        let native = self.native.as_mut().unwrap();
        native.renderer.set_screen_target(native.surface.screen_target());
        native
            .renderer
            .sync_planet_meshes(&mut self.planet_renderer)?;
        let size = native.surface.inner_size();
        if size.width == 0 || size.height == 0 {
            self.run_desktop_load_tasks()?;
            return Ok(());
        }
        PerfCounter::Render.begin_part();
        self.preview_locks.check(&self.net, &self.logic.state);
        if !self.logic.state.is_menu() {
            let cutscene = &self.input_controller.handler().cutscene;
            cutscene.prepare_shake(
                self.logic.time.delta,
                self.ui.settings.settings.get_int_or("screenshake", 4),
                &mut self.logic.world.rng,
            );
            let offset = cutscene.shake_offset();
            self.camera.x += offset.x;
            self.camera.y += offset.y;
        }
        let pixelator = if !self.logic.state.is_menu()
            && self.ui.settings.settings.get_bool("pixelate")
        {
            let frame = mindustry::graphics::pixelator::Pixelator::draw_pixelate(
                self.camera.display_view(size.width, size.height),
                self.camera.target_scale,
                scale_bounds,
                [size.width, size.height],
                self.native_launch.renderer.is_cutscene(),
                self.native_launch.renderer.land_scale(self.camera.scale),
            );
            self.camera.x = frame.view.x;
            self.camera.y = frame.view.y;
            self.camera.target_scale = frame.target_scale;
            self.camera.pixelated_view = Some(frame.view);
            Some(frame)
        } else {
            self.camera.pixelated_view = None;
            None
        };
        let world_view = pixelator.as_ref().map_or_else(
            || self.camera.view(size.width, size.height),
            |frame| frame.view,
        );
        // UI positions must use the same final projection as this frame's core,
        // after camera following, zoom, shake and pixelator snapping.
        if self.logic.state.is_game() {
            // Arc's root restores the margins subtracted in updateTablePosition.
            // Both native controllers use absolute screen pixels for drawing and hits.
            self.ui.inventory.layout(
                &self.logic.world, &self.logic.units,
                self.ui_scale,
                &native.renderer,
                |x, y| [
                    ((x - world_view.x) / world_view.width + 0.5) * size.width as f32,
                    ((y - world_view.y) / world_view.height + 0.5) * size.height as f32,
                ],
            );
        }
        let lighting = mindustry::graphics::light_renderer::Lighting {
            lighting: self.logic.state.is_game() && self.logic.state.rules.borrow().lighting,
            ambient_light: self.logic.state.rules.borrow().ambient_light,
            draw_light: self.ui.settings.settings.get_bool("drawlight"),
            enable_light: self.logic.state.is_game() && self.logic.state.rules.borrow().lighting,
            screen_width: size.width,
            screen_height: size.height,
        };
        if self.logic.state.is_menu() {
            self.menu_renderer
                .draw_background(delta * 60.0, &mut self.draw_list);
            let def = self
                .logic
                .units
                .unit_types
                .values()
                .find(|unit| unit.name == self.menu_renderer.flyer_type)
                .expect("Original menu flyer content loaded");
            let mut flyer = mindustry::entities::comp::unit_comp::Unit::new(-1, def, 1, &self.logic.world.processors.registry.item_builtin_reference(mindustry::content::Items::COPPER));
            flyer.added = false;
            flyer.elevation = 1.0;
            flyer.rotation = self.menu_renderer.flyer_rotation;
            for position in self.menu_renderer.flyer_positions(def.speed) {
                flyer.x = position[0];
                flyer.y = position[1];
                UnitRenderer::draw_shadow(
                    &mut flyer,
                    def,
                    &self.logic.world,
                    &native.renderer,
                    &mut self.draw_list,
                    delta * 60.0,
                );
                UnitRenderer::draw_flying(
                    &flyer,
                    def,
                    &native.renderer,
                    &mut self.draw_list,
                    self.menu_renderer.time,
                    self.ui.settings.settings.get_bool("linear"),
                );
            }
            let view =
                self.menu_renderer
                    .view(size.width as f32, size.height as f32, self.ui_scale);
            let scale =
                self.menu_renderer
                    .scaling(size.width as f32, size.height as f32, self.ui_scale);
            Camera {
                x: view.x,
                y: view.y,
                scale,
                target_scale: scale,
                pixelated_view: None,
            }
            .project(&mut self.draw_list, size.width, size.height);
            self.menu_renderer.draw_darkness(
                size.width as f32,
                size.height as f32,
                &mut self.draw_list,
            );
        } else {
            for position in self.logic.world.environment.take_recache_tiles() {
                self.blocks.floor.recache_tile(
                    mindustry::arc::math::geom::Point2::x(position) as i32,
                    mindustry::arc::math::geom::Point2::y(position) as i32,
                );
            }
            if self.map_render_dirty {
                native.renderer.prepare_world(&self.logic.world)?;
                // BlockRenderer reload ran synchronously at WorldLoadEvent.
                self.map_render_dirty = false;
            }
            let view = world_view;
            self.blocks.check_changes(&mut self.logic.world);
            self.blocks.lod.update(size.width as f32, view.width);
            self.blocks.laser_opacity =
                self.ui.settings.settings.get_int("lasersopacity") as f32 / 100.0;
            self.blocks.bridge_opacity =
                self.ui.settings.settings.get_int("bridgeopacity") as f32 / 100.0;
            let effects_enabled = self.ui.settings.settings.get_bool("effects");
            let environment_min_scale = if self.input_controller.handler().cutscene.active() {
                1.5
            } else {
                1.5 / self.ui.settings.settings.get_float_or("minzoomingamemultiplier", 1.0)
            } * self.ui_scale;
            native.renderer.append_environment(
                self.logic.state.rules.borrow().env,
                self.logic.state.rules.borrow().fog,
                [self.logic.world.unit_width(), self.logic.world.unit_height()],
                mindustry::type_::weather::render::WeatherView {
                    camera: view,
                    screen_width: size.width as f32,
                    screen_height: size.height as f32,
                    min_scale: environment_min_scale,
                    time: self.logic.world.time,
                },
                &mut self.draw_list,
            );
            let marker_global_time = self.logic.time.global_time;
            crate::native_markers::draw_channel(
                &mut self.logic, &mut native.renderer, &self.planets, &self.sector_presets, &self.ui.bundle,
                mindustry::game::MarkerChannel::World,
                mindustry::graphics::objective_marker_renderer::MarkerDrawContext {
                    settings: &self.ui.settings.settings,
                    system_language: self.ui.system_locale.split('_').next().unwrap(),
                    mobile: self.input_controller.is_mobile(),
                    global_time: marker_global_time,
                    ui_scale: self.ui_scale,
                    label: mindustry::entities::comp::world_label_comp::WorldLabelDrawContext {
                        ui_scale: self.ui_scale,
                        camera_scale: self.camera.scale,
                        pixelate: self.ui.settings.settings.get_bool("pixelate"),
                    },
                }, &mut self.draw_list,
            )?;
            native.renderer.begin_logic_payload_frame(&self.logic.world, &self.logic.units);
            let payload_lod = self.blocks.lod;
            let payload_ui_scale = self.ui_scale;
            {
            let block_display = renderer::block_cache_frame::NativeBlockDisplay(&self.ui.bundle);
            let block_draw_context = mindustry::graphics::block_draw::BuildingDrawContext {
                fog: &self.logic.fog,
                campaign: self.logic.state.is_campaign(),
                rules: &self.logic.state.rules.borrow(),
                editor: self.logic.state.is_editor(),
                animate_shields: self.ui.settings.settings.get_bool("animatedwater"),
                delta: delta * 60.0,
                paused: self.logic.state.is_paused(),
                laser_opacity: self.blocks.laser_opacity,
                bridge_opacity: self.blocks.bridge_opacity,
                ui_scale: payload_ui_scale,
                display: &block_display,
            };
                let mut effect_sound = crate::native_audio_host::NativeSoundHost::new(
                    &mut self.audio, &mut self.sound, &self.logic.declared_sounds, &self.disabled_music,
                );
                let effect_listener = mindustry::audio::playback::SoundListener {
                    x: view.x, y: view.y, width: view.width,
                    sfx_volume_percent: self.ui.settings.settings.get_int("sfxvol"), headless: false,
                };
                let mut block_graphics = renderer::block_cache_frame::NativeBlockGraphics {
                    renderer: &mut native.renderer,
                    screen_size: [size.width, size.height],
                    draw_displays: !self.ui.settings.settings.get_bool("hidedisplays"),
                };
            self.blocks.draw_world_fog(
                &mut self.logic.world,
                &mut self.logic.units,
                &mut block_graphics,
                view,
                &mut self.draw_list,
                &self.logic.fog,
                &self.logic.state.rules.borrow(),
                &self.logic.state,
                self.ui.settings.settings.get_bool("blockstatus"),
                self.logic.player_team,
                self.logic.state.is_campaign(),
                self.logic.time.delta,
                self.logic.state.is_paused(),
                self.logic.state.is_editor(),
                self.ui.settings.settings.get_bool("animatedwater"),
                &mut |world, units, event| {
                    self.visual_effects.emit_environment(
                        event,
                        world,
                        units,
                        &self.logic.combat,
                        &mut self.logic.effects,
                        view,
                        effects_enabled,
                        &mut effect_sound,
                        effect_listener,
                    )
                },
                &mut |world, renderer, tile| {
                    renderer.renderer.minimap_building_visible(world, tile, self.logic.state.is_game());
                },
                &mut |world, units, renderer, random, draw| {
                    renderer::block_cache_frame::draw_payloads(
                        world, units, renderer, random, draw, &self.logic.state, payload_lod,
                        &self.ui.settings.settings, &self.ui.bundle, payload_ui_scale,
                        [size.width, size.height], self.logic.time.delta,
                    )
                },
                &block_draw_context,
            )?;
            }
            native_world_lights::draw(
                &mut self.logic.world, &mut self.logic.units, &self.blocks,
                &native.renderer, delta * 60.0, &mut self.draw_list,
                &mut self.lights, &lighting, &self.blocks.lod,
            );
            let command_white = RegionSource::region(&native.renderer, "white");
            let command_block_select = RegionSource::region(&native.renderer, "block-select");
            let command_download = native.renderer.icon_region("download");
            let command_upload = native.renderer.icon_region("upload");
            mindustry::input::command_selection_render::draw_commanded(
                &mut self.draw_list,
                self.input_controller.handler(),
                &self.logic.world,
                &self.logic.units,
                self.logic.world.time,
                &mindustry::input::command_selection_render::CommandSelectionRegions {
                    white: &command_white,
                    block_select: &command_block_select,
                    download: &command_download,
                    upload: &command_upload,
                },
            );
            let draw_ui_scale = self.ui_scale;
            native_draw_group::draw_entities(
                &mut self.logic,
                &mut native.renderer,
                &self.blocks.lod,
                &mut self.draw_list,
                &mut self.lights,
                &lighting,
                view,
                &self.ui.settings.settings,
                draw_ui_scale,
                self.camera.scale,
                &mut self.blocks.random,
                &self.ui.bundle,
                [size.width, size.height],
                self.native_launch.renderer.weather_alpha,
            )?;
            builder_plan_textures = native_builder_plan::draw_building_plans(
                &self.logic, self.input_controller.handler(), self.local_player_id,
                &mut native.renderer,
                mindustry::graphics::schematic_renderer::PlanRenderOptions {
                    player_team: Some(self.logic.player_team),
                    bridge_opacity: self.blocks.bridge_opacity,
                    laser_opacity: self.blocks.laser_opacity,
                    lod: self.blocks.lod,
                },
                &mut self.draw_list,
            )?;
            let plan_options = mindustry::graphics::schematic_renderer::PlanRenderOptions {
                player_team: Some(self.logic.player_team),
                bridge_opacity: self.blocks.bridge_opacity,
                laser_opacity: self.blocks.laser_opacity,
                lod: self.blocks.lod,
            };
            let pointer = self.input_controller.as_mobile().map_or(self.input.pointer, |mobile| mobile.pointer);
            let command_cursor = match &mut self.input_controller {
                NativeInputController::Desktop(desktop) => {
                    desktop.update_camera_projection(view);
                    desktop.sample_mouse_world(pointer, size.width, size.height)
                }
                NativeInputController::Mobile(_) => [
                    view.x + (pointer[0] / size.width as f32 - 0.5) * view.width,
                    view.y + (pointer[1] / size.height as f32 - 0.5) * view.height,
                ],
            };
            if self.input_controller.as_desktop().is_some()
                && self.ui.settings.settings.get_bool_or("showotherbuildplans", true)
            {
                builder_plan_textures.extend(native_builder_plan::draw_other_build_plans(
                    &mut self.logic, self.local_player_id, &mut native.renderer, plan_options,
                    view, command_cursor, self.ui.settings.settings.get_bool("pixelate"),
                    self.ui_scale, &mut self.draw_list,
                )?);
            }
            builder_plan_textures.extend(native_builder_plan::draw_player_plans(
                &self.logic, self.input_controller.handler(), self.local_player_id,
                &mut native.renderer, plan_options, view, &mut self.draw_list,
            )?);
            if let Some(desktop) = self.input_controller.as_desktop() {
                let (textures, held) = native_builder_plan::draw_placement_plans(
                    &self.logic, desktop, command_cursor, self.local_player_id, &mut native.renderer,
                    plan_options, &mut self.draw_list,
                )?;
                builder_plan_textures.extend(textures);
                if let Some(plan) = held {
                    native_placement::draw_place(
                        &mut self.logic, &plan, self.local_player_id,
                        &self.ui.config, &native.renderer, &self.blocks.lod,
                        self.blocks.laser_opacity, &self.ui.bundle,
                        self.ui.settings.settings.get_bool("pixelate"), self.ui_scale, &mut self.draw_list,
                    );
                }
            } else if let Some(mobile) = self.input_controller.as_mobile_mut() {
                let cursor = mindustry::arc::math::Vec2::new(
                    view.x + (mobile.pointer[0] / size.width as f32 - 0.5) * view.width,
                    view.y + (mobile.pointer[1] / size.height as f32 - 0.5) * view.height,
                );
                builder_plan_textures.extend(native_mobile_render::draw_bottom(
                    &self.logic, &mut mobile.controller, self.local_player_id,
                    &mut native.renderer, plan_options, cursor, &mut self.draw_list,
                )?);
            }
            if self.ui.settings.settings.get_bool("drawhitboxes") {
                self.debug_collision_renderer.draw(
                    &self.logic.world,
                    &mut self.logic.units,
                    &self.logic.combat,
                    &self.logic.state.rules.borrow(),
                    self.logic.state.is_editor(),
                    view,
                    &mut self.draw_list,
                );
            }
            self.append_native_building_configuration();
            if let Some(desktop) = self.input_controller.as_desktop() {
                desktop.draw_break_selection(
                    &self.logic, self.local_player_id, &self.input, &self.bindings,
                    mindustry::arc::math::Vec2::new(command_cursor[0], command_cursor[1]),
                    &self.native.as_ref().unwrap().renderer, &mut self.draw_list,
                );
                if !self.desktop_keyboard_captured()
                    && !self.logic.players.player(self.local_player_id).dead(&self.logic.world, &self.logic.units)
                {
                    desktop.draw_schematic_selection(
                        &self.logic.world, &self.input, &self.bindings,
                        mindustry::arc::math::Vec2::new(command_cursor[0], command_cursor[1]),
                        self.camera.scale, &mut self.draw_list,
                    );
                }
            } else if let Some(mobile) = self.input_controller.as_mobile() {
                native_mobile_render::draw_top(
                    &self.logic, &mobile.controller, self.local_player_id,
                    &self.native.as_ref().unwrap().renderer,
                    mindustry::arc::math::Vec2::new(command_cursor[0], command_cursor[1]),
                    self.camera.scale, mindustry::input::DesktopInput::MAX_SCHEMATIC_SIZE,
                    &mut self.draw_list,
                );
            }
            self.draw_list.z = mindustry::graphics::Layer::OVERLAY_UI;
            mindustry::input::command_selection_render::draw_unit_selection(
                &mut self.draw_list,
                self.input_controller.handler(),
                &self.logic.world,
                &self.logic.units,
                self.logic.players.player(self.local_player_id).team,
                &self.logic.state.rules.borrow(),
                mindustry::arc::math::Vec2::new(command_cursor[0], command_cursor[1]),
                self.logic.world.time,
            );
            if !self.performance_overlay.captures_pointer(pointer) {
                self.append_native_item_selection();
            }
            if let Some(mobile) = self.input_controller.as_mobile_mut() {
                builder_plan_textures.extend(native_mobile_render::draw_over_select(
                    &mut self.logic, &mut mobile.controller, self.local_player_id,
                    &mut self.native.as_mut().unwrap().renderer, plan_options,
                    &self.ui.config, &mut self.draw_list,
                )?);
            } else if self.input_controller.handler().dropping_item {
                self.append_native_held_item(command_cursor)?;
            }
            self.append_native_launch();
            if pixelator.is_some() {
                self.camera.project_view(&mut self.draw_list, size.width, size.height, world_view);
            } else {
                self.camera.project(&mut self.draw_list, size.width, size.height);
            }
        }
        let native = self.native.as_mut().unwrap();
        for request in self.draw_list.lights.drain(..) {
            self.lights.enqueue(&lighting, &request);
        }
        // The light callback reads the original markers at its sorted Layer.light
        // slot. Keep ordinary light requests in their original owner until then.
        if self.logic.state.is_menu() {
            self.lights.clear();
            native.renderer.prepare_light(None, world_view, size.width, size.height, lighting.ambient_light)?;
        }
        let marker_camera_scale = self.camera.scale;
        // World commands now retain the snapped projection. Pixelator's native
        // blit executes at Layer.end; UI command generation uses the restored
        // actual camera, as UI.draw follows Renderer.draw in the original loop.
        if let Some(frame) = &pixelator {
            self.camera.x = frame.previous_position[0];
            self.camera.y = frame.previous_position[1];
            self.camera.target_scale = frame.previous_scale;
        }
        if !self.logic.state.is_menu() {
            let offset = self.input_controller.handler().cutscene.shake_offset();
            self.camera.x -= offset.x;
            self.camera.y -= offset.y;
        }
        PerfCounter::Render.end_part();
        PerfCounter::Ui.begin_part();
        // Scene.act follows Renderer.draw. Camera.project still uses the matrix
        // that drew the world, even after restoring shake and Pixelator position.
        if self.input_controller.as_desktop().is_some() && self.logic.state.is_game() && self.ui.config.visible {
            let visibility = visibility(&self.logic);
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            self.ui.config.update(
                delta, &self.logic.world, &unlock,
                &mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                    units: &self.logic.units,
                    game: &self.logic.state,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: advanced_launch_unlocked(&self.logic),
                    planet: self.logic.state.get_planet(),
                    sun: mindustry::content::Planets::SUN,
                },
                self.ui_scale,
                [self.ui.menu.platform.margin_left, self.ui.menu.platform.margin_bottom],
                |x, y| [
                    ((x - world_view.x) / world_view.width + 0.5) * size.width as f32,
                    ((y - world_view.y) / world_view.height + 0.5) * size.height as f32,
                ],
            );
            self.ui.config.sync_pointer(self.input.pointer);
        }
        self.update_native_hints(delta, false);
        self.native_launch.act_overlay(delta, self.logic.state.is_menu());
        let planet_presented = self.draw_context_ui(delta * 60.0);
        PerfCounter::Ui.end_part();
        let planet_presented = planet_presented?;
        let native = self.native.as_mut().unwrap();
        let fog = if self.logic.state.is_game() && self.logic.state.rules.borrow().fog {
            self.fog_renderer.prepare(
                &self.logic.world,
                &self.logic.units,
                &self.logic.fog,
                &self.logic.state.rules.borrow(),
                self.logic.player_team,
            )
        } else {
            None
        };
        if !planet_presented {
            let mut block_frame = renderer::block_cache_frame::BlockFrame {
                blocks: &mut self.blocks,
                world: &mut self.logic.world,
                units: &mut self.logic.units,
                combat: &self.logic.combat,
                game: &mut self.logic.state,
                lights: &mut self.lights,
                lighting,
                marker_context: mindustry::graphics::objective_marker_renderer::MarkerDrawContext {
                    settings: &self.ui.settings.settings,
                    system_language: self.ui.system_locale.split('_').next().unwrap(),
                    mobile: self.input_controller.is_mobile(),
                    global_time: self.logic.time.global_time,
                    ui_scale: self.ui_scale,
                    label: mindustry::entities::comp::world_label_comp::WorldLabelDrawContext {
                        ui_scale: self.ui_scale,
                        camera_scale: marker_camera_scale,
                        pixelate: self.ui.settings.settings.get_bool("pixelate"),
                    },
                },
                planets: &self.planets,
                presets: &self.sector_presets,
                fog: &self.logic.fog,
                player_team: self.logic.player_team,
                view: world_view,
                settings: &self.ui.settings.settings,
                bundle: &self.ui.bundle,
                ui_scale: self.ui_scale,
                screen_size: [size.width, size.height],
                delta: self.logic.time.delta,
            };
            let mut weather_frame = renderer::weather_gpu::WeatherFrame {
                definitions: &mut self.logic.weather,
                weather_alpha: &self.native_launch.renderer.weather_alpha,
                min_scale: if self.input_controller.handler().cutscene.active() {
                    1.5
                } else {
                    1.5 / self.ui.settings.settings.get_float_or("minzoomingamemultiplier", 1.0)
                } * self.ui_scale,
            };
            native.renderer.draw_world_with_blocks(
                &mut self.draw_list,
                size.width,
                size.height,
                fog.as_ref()
                    .map(|frame| (frame, world_view)),
                pixelator.as_ref().map(|frame| frame.buffer_size),
                &mut block_frame,
                &mut weather_frame,
            )?;
        }
        for texture in builder_plan_textures {
            native.renderer.remove_logic_pixels(&texture);
        }
        self.frames += 1;
        for path in captures {
            native
                .renderer
                .capture(Path::new(&path), size.width, size.height)?;
        }
        if self.frames == 1 {
            eprintln!(
                "[Desktop] First native frame rendered: {}x{}",
                size.width, size.height
            );
        }
        if self.config.frame_limit == Some(self.frames) {
            if let Some(path) = &self.config.capture {
                native.renderer.capture(path, size.width, size.height)?;
            }
            event_loop.exit();
        }
        self.update_native_network(delta);
        self.sync_native_modal_pause()?;
        self.run_native_app_tasks()?;
        self.run_desktop_load_tasks()?;
        let native = self.native.as_ref().unwrap();
        native.surface.present()?;
        self.performance_overlay.presented();
        self.input.end_frame();
        self.desktop_zoom_wheel = 0.0;
        self.performance_overlay_input_captured = false;
        self.ui.settings.settings.autosave()?;
        Ok(())
    }
    fn trace_input(&self, label: &str) {
        let inventory: Vec<_> = self
            .logic
            .players
            .player(self.local_player_id)
            .core(&self.logic.state, &self.logic.world, &self.logic.units)
            .and_then(|core| core.items.as_ref())
            .map(|items| {
                self.logic
                    .world
                    .items
                    .iter()
                    .map(|item| (&item.name, items.get(&item.reference())))
                    .collect()
            })
            .unwrap_or_default();
        let builds: Vec<_> = self
            .logic
            .world
            .construction
            .states
            .iter()
            .map(|(id, state)| {
                let building = &self.logic.world.buildings[id];
                (
                    building.tile_x(),
                    building.tile_y(),
                    state.current.clone(),
                    state.previous.clone(),
                    state.progress,
                    state.active_deconstruct,
                )
            })
            .collect();
        let blocks: Vec<_> = self
            .logic
            .world
            .buildings
            .values()
            .map(|building| {
                (
                    building.tile_x(),
                    building.tile_y(),
                    self.logic.world.resolve_block(&building.block).name.as_str(),
                    building.team,
                    building.health,
                )
            })
            .collect();
        let plans: Vec<_> = self
            .logic
            .players
            .player(self.local_player_id)
            .unit(&self.logic.world, &self.logic.units)
            .map(|unit| {
                unit.plans
                    .iter()
                    .map(|plan| {
                        let plan = plan.borrow();
                        (plan.x, plan.y, plan.block.clone(), plan.breaking)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let carried = self
            .logic
            .players
            .player(self.local_player_id)
            .unit(&self.logic.world, &self.logic.units)
            .map(|unit| (unit.x, unit.y, unit.stack.clone()));
        let turrets: Vec<_> = self
            .logic
            .world
            .defense
            .turrets
            .states
            .iter()
            .map(|(id, turret)| (*id, turret.total_ammo, turret.target.as_ref()))
            .collect();
        let units: Vec<_> = self
            .logic
            .units
            .units
            .values()
            .map(|unit| {
                (
                    unit.id,
                    unit.type_id(),
                    unit.team,
                    unit.x,
                    unit.y,
                    unit.health,
                )
            })
            .collect();
        eprintln!(
            "[InputTrace] label={label:?} frame={} tick={} player={:?} selected={:?} carried={carried:?} turrets={turrets:?} wave={} enemies={} bullets={} units={units:?} inventory={inventory:?} construction={builds:?} plans={plans:?} buildings={blocks:?}",
            self.frames,
            self.logic.state.tick,
            self.logic.players.player(self.local_player_id).unit_id(),
            self.input_controller.handler().block,
            self.logic.state.wave,
            self.logic.state.enemies,
            self.logic.combat.bullets.len()
        );
        // Observe existing module/state values without starting flow sampling or
        // changing configuration. The original BuildingRef selects subclass state.
        for building in self.logic.world.buildings.values() {
            use mindustry::world::blocks::distribution::runtime::LogisticsState;
            let reference = building.object_ref();
            let state = self.logic.world.logistics.states.get_ref(&reference);
            let source_item = match state {
                Some(LogisticsState::ItemSource(state)) => Some((state.output_item.clone(), state.counter)),
                _ => None,
            };
            let source_liquid = match state {
                Some(LogisticsState::LiquidSource(state)) => Some(state.source.clone()),
                _ => None,
            };
            let conveyor = match state {
                Some(LogisticsState::Conveyor(state)) => {
                    Some((&state.ids[..state.len], &state.xs[..state.len], &state.ys[..state.len]))
                }
                _ => None,
            };
            let void_flow = match state {
                Some(LogisticsState::ItemVoid(state)) => Some((
                    state.flow_items.total(),
                    self.logic.world.items.iter().map(|item| (
                        item.id(),
                        state.flow_items.has_flow_item(&item.reference()),
                        state.flow_items.get_flow_rate(&item.reference()),
                    )).collect::<Vec<_>>(),
                )),
                _ => None,
            };
            if building.items.is_some() || building.liquids.is_some()
                || source_item.is_some() || source_liquid.is_some()
                || conveyor.is_some() || void_flow.is_some()
            {
                let items = building.items.as_ref().map(|module| (
                    module.total(),
                    self.logic.world.items.iter().filter_map(|item| {
                        let amount = module.get(&item.reference());
                        (amount != 0).then_some((item.id(), item.name.as_str(), amount))
                    }).collect::<Vec<_>>(),
                ));
                let liquids = building.liquids.as_ref().map(|module| (
                    module.current(),
                    module.sum(&self.logic.world.liquids, |_, amount| amount),
                    self.logic.world.liquids.iter().filter_map(|liquid| {
                        let amount = module.get(&liquid.reference());
                        (amount != 0.0).then_some((liquid.id(), liquid.name.as_str(), amount))
                    }).collect::<Vec<_>>(),
                ));
                let liquid_flow = building.liquids.as_ref().map(|module| {
                    self.logic.world.liquids.iter().map(|liquid| (
                        liquid.id(),
                        liquid.name.as_str(),
                        module.has_flow_liquid(&liquid.reference()),
                        module.get_flow_rate(&liquid.reference()),
                    )).collect::<Vec<_>>()
                });
                eprintln!(
                    "[BuildingTrace] label={label:?} frame={} object={} id={} tile=({}, {}) block={:?} enabled={} items={items:?} liquids={liquids:?} item_source={source_item:?} liquid_source={source_liquid:?} conveyor={conveyor:?} item_void_flow={void_flow:?} liquid_flow={liquid_flow:?}",
                    self.frames, reference.object_id(), building.id,
                    building.tile_x(), building.tile_y(),
                    self.logic.world.resolve_block(&building.block).name, building.enabled,
                );
            }
        }
        eprintln!(
            "[UiTrace] label={label:?} frame={} state={:?} menu_visible={} menu_group={:?} database_shown={} content_info_shown={} content={:?} save_shown={} save_busy={} load_shown={} load_busy={} settings_shown={} pause_dialog_shown={} ui_paused={}",
            self.frames,
            self.logic.state.get_state(),
            self.ui.menu.visible,
            self.ui.menu.current_menu,
            self.ui.database.shown,
            self.ui.content_info.shown,
            self.ui.content_info.content_name(&self.logic.world, &self.logic.units),
            self.ui.save_dialog.shown,
            self.ui.save_dialog.is_busy(),
            self.ui.load_dialog.shown,
            self.ui.load_dialog.is_busy(),
            self.ui.settings.shown,
            self.ui.paused_dialog.shown,
            self.ui.paused,
        );
    }
}

impl Application {
    fn resume_surface(&mut self) { self.logic.world.wall_timers.resume(); }
    fn detach_surface(&mut self) {
        self.cancel_mobile_input();
        self.cancel_performance_overlay_pointer();
        self.cancel_plan_config_pointer();
        self.ui.cancel_menu_pointer();
        self.logic.world.wall_timers.pause();
        self.native.take();
    }
    fn client_input(&mut self, event: ClientInput, event_loop: &ClientControl) {
        match event {
            ClientInput::CloseRequested => event_loop.exit(),
            ClientInput::Resize { width, height } => {
                if width != 0 && height != 0 {
                    let native = self.native.as_mut().unwrap();
                    native.surface.resize(width, height);
                    self.ui.resize(width as f32, height as f32, self.ui_scale);
                }
            }
            ClientInput::ScaleChanged(scale_factor) => {
                self.refresh_ui_scale(scale_factor as f32);
                let size = self.native.as_ref().unwrap().surface.inner_size();
                self.ui.resize(size.width as f32, size.height as f32, self.ui_scale);
            }
            ClientInput::PointerMoved(position) => self.pointer_motion(position, event_loop),
            ClientInput::PointerLeft => {
                self.cancel_performance_overlay_pointer();
                self.cancel_plan_config_pointer();
                self.leave_native_tooltips();
            }
            ClientInput::Touch(touch) if self.input_controller.is_mobile() => {
                if let Err(error) = self.touch_mobile(touch, event_loop) {
                    self.fail(event_loop, error);
                }
            }
            ClientInput::Touch(touch) => {
                if !self.touch_performance_overlay(&touch) && !self.touch_native_plan_config(&touch, event_loop) {
                    match self.touch_native_minimap(&touch) {
                        Ok(false) => {
                            use mindustry::ui::menu_builder::PaneTouchPhase;
                            let phase = match touch.phase {
                                TouchPhase::Started => PaneTouchPhase::Started,
                                TouchPhase::Moved => PaneTouchPhase::Moved,
                                TouchPhase::Ended => PaneTouchPhase::Ended,
                                TouchPhase::Cancelled => PaneTouchPhase::Cancelled,
                            };
                            let height = self.native.as_ref().unwrap().surface.inner_size().height as f32;
                            let point = [touch.location.x as f32, height - touch.location.y as f32];
                            self.input.pointer = point;
                            self.ui.prepare(self.native.as_ref().unwrap().renderer.font_metrics());
                            let actions = self.ui.input_menu_touch(touch.id, point, phase);
                            self.play_scene_click(phase == PaneTouchPhase::Ended, &actions);
                            self.dispatch_ui_actions(actions, event_loop);
                            self.sync_native_text_focus();
                        }
                        Ok(true) => {},
                        Err(error) => self.fail(event_loop, error),
                    }
                    self.touch_native_tooltips(touch);
                } else { self.ui.cancel_menu_pointer(); }
            }
            ClientInput::Button {state,button} => self.pointer_button(state,button,event_loop),
            ClientInput::Scroll(delta) => self.pointer_scroll(delta,event_loop),
            ClientInput::Key {code,state,repeat,text} => self.physical_key(code,state,repeat,text.as_deref(),event_loop),
            ClientInput::Modifiers(modifiers) => {
                self.native_text_modifiers=modifiers;
                if self.native_text_focus() {
                    self.ui_input(UiInput::TextField(mindustry::arc::scene::ui::text_field::TextFieldInput::Modifiers(self.text_modifiers())),event_loop);
                }
            }
            ClientInput::FocusLost => {
                self.cancel_mobile_input();
                self.cancel_performance_overlay_pointer();
                self.cancel_plan_config_pointer();
                if self.input_controller.as_desktop().is_some() {
                    self.ui.inventory.cancel_touch_focus();
                    self.ui.config.cancel_touch_focus();
                }
                self.ui.cancel_menu_pointer();
                self.leave_native_tooltips();
                if self.native_text_focus() || self.ui.logic_dialog.shown {
                    self.ui_input(UiInput::TextField(mindustry::arc::scene::ui::text_field::TextFieldInput::NativeFocusLost),event_loop);
                }
                self.clear_native_overlay_focus();
                self.native_text_modifiers=ModifiersState::empty();
                self.input.release_all();
            }
            ClientInput::ImePreedit {text,cursor} => {
                if self.native_text_focus() { self.ui_input(UiInput::TextField(mindustry::arc::scene::ui::text_field::TextFieldInput::ImePreedit{text,cursor}),event_loop); }
            }
            ClientInput::ImeCommit(text) => {
                let event=if self.native_text_focus() {UiInput::TextField(mindustry::arc::scene::ui::text_field::TextFieldInput::ImeCommit(text))} else {UiInput::Text(text)};
                self.ui_input(event,event_loop);
            }
            ClientInput::ImeCancel => {
                if self.native_text_focus() {self.ui_input(UiInput::TextField(mindustry::arc::scene::ui::text_field::TextFieldInput::ImeCancel),event_loop);}
            }
            ClientInput::RedrawRequested => {
                if Instant::now()>=self.next_frame { if let Err(error)=self.redraw(event_loop) {self.fail(event_loop,error);} }
            }
        }
    }
    fn dispose_client(&mut self) {
        if let Some(mobile) = self.input_controller.as_mobile() {
            mobile.unregister(&self.simulation_events);
        }
        self.cancel_performance_overlay_pointer();
        if self.error.is_none() {
            if let Err(error) = mindustry::entities::application_tasks::finish_launch(
                &mut self.ui.settings.settings, &self.launch_id_file, &Version::current(),
            ) {
                self.error = Some(error.to_string());
            }
        }
        let result = if !self.ui.menu.platform.mobile && self.native.is_some() {
            self.dispose_desktop_saves()
        } else {
            self.ui.settings.settings.force_save()
        };
        if let Err(error) = result {
            self.error = Some(error.to_string());
        }
        self.logic.world.wall_timers.dispose();
    }
}

fn mouse_key(button: MouseButton) -> Option<Key> {
    Some(match button {
        MouseButton::Left => Key::MouseLeft,
        MouseButton::Right => Key::MouseRight,
        MouseButton::Middle => Key::MouseMiddle,
        MouseButton::Back => Key::MouseBack,
        MouseButton::Forward => Key::MouseForward,
        _ => return None,
    })
}
fn key_code(code: KeyCode) -> Option<Key> {
    Some(match code {
        KeyCode::KeyA => Key::A,
        KeyCode::KeyB => Key::B,
        KeyCode::KeyC => Key::C,
        KeyCode::KeyD => Key::D,
        KeyCode::KeyE => Key::E,
        KeyCode::KeyF => Key::F,
        KeyCode::KeyG => Key::G,
        KeyCode::KeyH => Key::H,
        KeyCode::KeyI => Key::I,
        KeyCode::KeyJ => Key::J,
        KeyCode::KeyK => Key::K,
        KeyCode::KeyL => Key::L,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyO => Key::O,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyT => Key::T,
        KeyCode::KeyU => Key::U,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyW => Key::W,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyY => Key::Y,
        KeyCode::KeyZ => Key::Z,
        KeyCode::Digit0 => Key::Num0,
        KeyCode::Digit1 => Key::Num1,
        KeyCode::Digit2 => Key::Num2,
        KeyCode::Digit3 => Key::Num3,
        KeyCode::Digit4 => Key::Num4,
        KeyCode::Digit5 => Key::Num5,
        KeyCode::Digit6 => Key::Num6,
        KeyCode::Digit7 => Key::Num7,
        KeyCode::Digit8 => Key::Num8,
        KeyCode::Digit9 => Key::Num9,
        KeyCode::ArrowLeft => Key::Left,
        KeyCode::ArrowRight => Key::Right,
        KeyCode::ArrowUp => Key::Up,
        KeyCode::ArrowDown => Key::Down,
        KeyCode::BracketLeft => Key::LeftBracket,
        KeyCode::BracketRight => Key::RightBracket,
        KeyCode::Comma => Key::Comma,
        KeyCode::Period => Key::Period,
        KeyCode::Backquote => Key::Backtick,
        KeyCode::Backslash => Key::Backslash,
        KeyCode::Equal => Key::Equals,
        KeyCode::Minus => Key::Minus,
        KeyCode::NumpadAdd => Key::Plus,
        KeyCode::NumpadMultiply => Key::Asterisk,
        KeyCode::Quote => Key::Apostrophe,
        KeyCode::Semicolon => Key::Semicolon,
        KeyCode::Slash => Key::Slash,
        KeyCode::AudioVolumeMute => Key::Mute,
        KeyCode::CapsLock => Key::CapsLock,
        KeyCode::ContextMenu => Key::Application,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::Pause => Key::Pause,
        KeyCode::Power => Key::Power,
        KeyCode::PrintScreen => Key::PrintScreen,
        KeyCode::ScrollLock => Key::ScrollLock,
        KeyCode::F1 => Key::F1,
        KeyCode::F2 => Key::F2,
        KeyCode::F3 => Key::F3,
        KeyCode::F4 => Key::F4,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F7 => Key::F7,
        KeyCode::F8 => Key::F8,
        KeyCode::F9 => Key::F9,
        KeyCode::F10 => Key::F10,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::ShiftLeft => Key::ShiftLeft,
        KeyCode::ShiftRight => Key::ShiftRight,
        KeyCode::ControlLeft => Key::ControlLeft,
        KeyCode::ControlRight => Key::ControlRight,
        KeyCode::AltLeft => Key::AltLeft,
        KeyCode::AltRight => Key::AltRight,
        KeyCode::SuperLeft | KeyCode::SuperRight => Key::Sym,
        KeyCode::Escape => Key::Escape,
        KeyCode::Space => Key::Space,
        KeyCode::Tab => Key::Tab,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Del,
        KeyCode::Home => Key::Home,
        KeyCode::End => Key::End,
        KeyCode::Insert => Key::Insert,
        KeyCode::Unidentified => return None,
    })
}
fn map_files(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files.extend(map_files(&path)?);
        } else if path.extension().and_then(|s| s.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("msav")) {
            files.push(path);
        }
    }
    Ok(files)
}

fn system_locale() -> String {
    mindustry::core::system_locale::system_locale()
}

fn map_darkness(
    world: &mindustry::core::World,
    rules: &mindustry::game::Rules,
    planets: &mindustry::content::Planets,
    x: i32,
    y: i32,
) -> f32 {
    match rules.sector {
        Some(key) => {
            let planet = &planets.all[key.planet as usize];
            world.get_darkness_sector(x, y, rules, &planet.sectors[key.id as usize].borrow(), planet)
        }
        None => world.get_darkness(x, y, rules),
    }
}
fn visibility(logic: &Logic) -> mindustry::world::meta::VisibilityContext {
    logic.build_visibility()
}
fn advanced_launch_unlocked(logic: &Logic) -> bool {
    logic.advanced_launch_pad_unlocked()
}

#[cfg(all(feature = "desktop-host", any(target_os = "windows", target_os = "macos", target_os = "linux", target_os = "freebsd", target_os = "openbsd", target_os = "netbsd", target_os = "dragonfly")))]
pub fn run_desktop() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|arg| arg == "--help") {
        println!(
            "Mindustry Rust native desktop\n\n--assets <directory>  Official staged assets (default: target/assets)\n--locale <code>       Bundle locale\n-width <pixels> -height <pixels> -maximized <true|false>\n-gl <major.minor> -coreGl -compatibilityGl -antialias\n--hidden --frames <count> --capture <png>  Render inspection\n--capture-loading <directory>  Observe real loading frames (PNG + task JSON)"
        );
        return Ok(());
    }
    let config = DesktopConfig::parse(std::env::args().skip(1))?;
    let mut launcher = startup_launcher::ClientLauncher::new(config);
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut launcher)?;
    launcher.result()
}
