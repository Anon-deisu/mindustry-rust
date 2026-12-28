// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: core/src/mindustry/ClientLauncher.java
mod asset_runtime;
mod audio_backend;
mod camera;
mod campaign_context;
mod capture_save;
mod construct_gpu;
mod data_patch_editor;
mod desktop_launcher;
mod editor_image_import;
mod editor_in_game;
mod editor_maps;
mod effects;
mod fog_gpu;
mod font;
mod inspection;
mod intel_gpu_check;
mod launch_render;
mod light_gpu;
mod load_renderer_gpu;
mod map_asset_audio;
mod map_assets_editor;
mod map_assets_icons;
mod map_assets_runtime;
mod map_info_editor;
mod map_objectives_editor;
mod map_preview_gpu;
mod map_processors_editor;
mod map_resize_editor;
mod mod_catalog;
mod native_app_tasks;
mod native_builder_plan;
mod native_building_config;
mod native_building_selection;
mod native_campaign;
mod native_command_selection;
mod native_control;
mod native_draw_group;
mod native_file_dialog;
mod native_minimap;
mod native_network;
mod native_payload_draw;
mod native_text;
mod native_tooltips;
mod native_ui_scene;
mod performance_overlay;
mod planet_gpu;
mod process_metrics;
mod renderer;
mod save_controller;
mod sector_generate;
mod startup_launcher;
mod ui_actions;

use audio_backend::NativeAudio;
use camera::Camera;
use desktop_launcher::DesktopConfig;
use glow::HasContext;
use glutin::{
    context::PossiblyCurrentContext,
    prelude::*,
    surface::{Surface, SwapInterval, WindowSurface},
};
use mindustry::{
    audio::{MusicFrame, SoundControl},
    content::ContentRegistry,
    core::{ContentLoader, Logic, State, Version},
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
    num::NonZeroU32,
    path::{Path, PathBuf},
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

fn mod_load_messages(report: mindustry::modding::mods::ModLoadReport) -> Vec<String> {
    let mut messages = report.warnings;
    messages.extend(
        report
            .failures
            .into_iter()
            .map(|failure| format!("{}: {}", failure.file.display(), failure.message)),
    );
    messages
}

struct NativeWindow {
    renderer: Renderer,
    context: std::rc::Rc<PossiblyCurrentContext>,
    surface: std::rc::Rc<Surface<WindowSurface>>,
    window: std::rc::Rc<Window>,
}
struct Application {
    config: DesktopConfig,
    ui: Ui,
    native: Option<NativeWindow>,
    input: InputState,
    last_frame: Instant,
    native_text_modifiers: winit::keyboard::ModifiersState,
    native_text_focused_field: Option<u64>,
    frames: u64,
    draw_list: DrawList,
    error: Option<String>,
    pending_actions: Vec<UiAction>,
    logic: Logic,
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
    native_app_tasks: native_app_tasks::NativeAppTasks,
    ui_actions: ui_actions::NativeUiState,
    mod_catalog: mod_catalog::NativeModCatalog,
    network_state: native_network::NativeNetworkState,
    native_campaign: native_campaign::NativeCampaignState,
    net: mindustry::net::Net,
    net_client: mindustry::core::net_client::NetClient,
    net_server: mindustry::core::net_server::NetServer,
    mods: mindustry::modding::Mods,
    file_tree: std::rc::Rc<mindustry::core::FileTree>,
    scripts: Option<mindustry::modding::scripts::Scripts>,
    script_event_cursor: usize,
    mod_messages: Vec<String>,
    launch_id_file: PathBuf,
    failed_to_launch: bool,
    schematics: mindustry::game::SchematicsLibrary,
    schematic_tags: Vec<String>,
    player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver,
    simulation_events: mindustry::core::simulation_events::SimulationEventBus,
    service: Option<mindustry::core::simulation_events::ActiveGameService>,
    os_username: String,
    serpulo_items: Vec<mindustry::ContentId>,
    erekir_items: Vec<mindustry::ContentId>,
    erekir_only_items: Vec<mindustry::ContentId>,
    waves: Waves,
    blocks: BlockRenderer,
    debug_collision_renderer: mindustry::graphics::debug_collision_renderer::DebugCollisionRenderer,
    camera: Camera,
    map_render_dirty: bool,
    audio: Option<NativeAudio>,
    native_assets: asset_runtime::NativeAssetState,
    sound: SoundControl,
    audio_wave_events: std::rc::Rc<std::cell::Cell<u32>>,
    audio_reset_pending: std::rc::Rc<std::cell::Cell<bool>>,
    clipboard: Option<arboard::Clipboard>,
    ui_scale: f32,
    fps_cap: i32,
    next_frame: Instant,
    menu_renderer: MenuRenderer,
    fog_renderer: mindustry::graphics::fog_renderer::FogRenderer,
    lights: mindustry::graphics::light_renderer::LightRenderer,
    local_player_id: mindustry::EntityId,
    bindings: mindustry::input::KeyBindings,
    desktop_input: mindustry::input::DesktopInput,
    command_gesture: native_command_selection::CommandGesture,
    /// The first active touch is forwarded through the desktop left-button
    /// path.  Additional contacts remain available to the tooltip dispatcher
    /// without releasing the primary game pointer.
    touch_pointer: Option<u64>,
    touch_pointer_position: [f32; 2],
    unlock_events: Vec<mindustry::ctype::ContentValue>,
    inspection: inspection::Inspection,
    visual_effects: effects::VisualEffects,
    native_launch: launch_render::NativeLaunchState,
    performance_overlay: performance_overlay::PerformanceOverlay,
    native_minimap: native_minimap::NativeMinimapState,
}

impl Application {
    fn pump_script_events(&mut self) -> std::io::Result<()> {
        let Some(mut scripts) = self.scripts.take() else {
            return Ok(());
        };
        let hub = scripts.event_hub();
        let mut host = mindustry::modding::script_host::GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.ui.settings.settings,
            &self.ui.bundle,
            Some(&mut self.net),
            Some(self.local_player_id),
            false,
            hub,
            &mut self.script_event_cursor,
        );
        let size = self.native.as_ref().unwrap().window.inner_size();
        let mouse = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        host.mouse_world = Some((mouse[0], mouse[1]));
        let result = scripts
            .pump_events(&mut host)
            .map_err(std::io::Error::other);
        self.scripts = Some(scripts);
        result
    }

    async fn new(
        config: DesktopConfig,
        loading: &mut startup_launcher::StartupLoader,
    ) -> Result<Box<Self>, Box<dyn Error>> {
        loading.stage("settings").await?;
        let mut bundle = Bundle::parse(&fs::read_to_string(
            config.assets.join("bundles/bundle.properties"),
        )?)?;
        let mut settings =
            mindustry::ui::dialogs::settings_menu_dialog::SettingsMenuDialog::new(&bundle);
        settings.settings.set_app_name("MindustryRust");
        if let Some(directory) = &config.data_directory {
            settings.settings.set_data_directory(directory);
        }
        settings.settings.load()?;
        loading
            .stage_settings("bundles", &mut settings.settings)
            .await?;
        let system_locale = system_locale();
        let locale = config
            .locale
            .clone()
            .or_else(|| {
                settings
                    .settings
                    .get_string("locale")
                    .filter(|locale| *locale != "default")
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| system_locale.clone());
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
        let ui_scale = settings.settings.get_int("uiscale") as f32 / 100.0;
        let fps_cap = settings.settings.get_int("fpscap");
        let contributors = fs::read_to_string(config.assets.join("contributors"))?;
        loading.preferences(
            ui_scale,
            fps_cap,
            settings.settings.key_size(),
            settings.settings.get_bool("vsync"),
        )?;
        loading
            .stage_settings("tech", &mut settings.settings)
            .await?;
        loading.load_tech(&config.assets)?;
        loading
            .stage_settings("assetCache", &mut settings.settings)
            .await?;
        let data_directory = settings.settings.get_data_directory();
        fs::create_dir_all(&data_directory)?;
        let intel_marker = data_directory.join("was_intel_gpu");
        let vendor = unsafe { loading.gl.get_parameter_string(glow::VENDOR) };
        intel_gpu_check::init(&vendor, &intel_marker);
        if intel_gpu_check::was_intel(&intel_marker) && loading.gl.version().major < 3 {
            eprintln!("[GL] Intel GPU detected. OpenGL 3 support is disabled on this launch.");
        }
        let launch_id_file = data_directory.join("launchid.dat");
        let failed_to_launch = launch_id_file.exists();
        if !failed_to_launch {
            fs::write(&launch_id_file, "go away")?;
        }
        fs::create_dir_all(data_directory.join("assetCache"))?;
        let mut asset_cache = mindustry::modding::data_asset_cache::DataAssetCache::new(
            data_directory.join("assetCache"),
        );
        asset_cache.load()?;
        loading
            .stage_settings("mods", &mut settings.settings)
            .await?;
        let version = Version::custom();
        let mut mods = mindustry::modding::Mods::new(
            data_directory.join("mods"),
            data_directory.join("mods-cache"),
        );
        let mut mod_messages = mod_load_messages(mods.load(
            &mut settings.settings,
            &mindustry::modding::mods::ModLoadOptions {
                version: &version,
                headless: false,
                failed_to_launch,
                // Original standalone defaults. No JVM provider is substituted.
                skip_mod_code: false,
                workshop_files: &[],
            },
        )?);
        let mut file_tree = mindustry::core::FileTree::new(Some(config.assets.clone()));
        mods.build_files(&mut file_tree)?;
        let file_tree = std::rc::Rc::new(file_tree);
        mod_messages.extend(mod_load_messages(mods.load_bundles(&mut bundle)));
        loading.mods_count = Some(mods.mods.len());
        loading
            .stage_settings("contentcreate", &mut settings.settings)
            .await?;
        let mut loader = ContentLoader::new();
        let mindustry::core::content_loader::BaseContent {
            world,
            statuses,
            mut planets,
            serpulo_items,
            erekir_items,
            erekir_only_items,
        } = loader.create_base_content()?;
        let mut ui = Ui::new(
            bundle,
            Version::custom().combined(),
            world.block_ref(mindustry::content::Blocks::STONE),
            settings,
        );
        ui.system_locale = system_locale;
        ui.language.set_locales(locales);
        ui.load_persistent_ui();
        ui.set_contributors(&contributors);
        loading
            .stage_settings("sector-presets", &mut ui.settings.settings)
            .await?;
        let mut sector_presets = mindustry::content::SectorPresets::load(
            &mut loader.registry,
            &mut planets.all,
            Some(&config.assets),
            Version::custom().build,
            Some(&ui.bundle),
        )?;
        let loadouts = mindustry::content::Loadouts::load(&loader.registry, &world)?;
        fs::create_dir_all(data_directory.join("saves"))?;
        fs::create_dir_all(data_directory.join("previews"))?;
        fs::create_dir_all(data_directory.join("schematics"))?;
        fs::create_dir_all(data_directory.join("maps"))?;
        mindustry::net::administration::install_config_defaults(&mut ui.settings.settings, false);
        let net_server = mindustry::core::net_server::NetServer::new(
            mindustry::net::administration::Administration::load(&ui.settings.settings)?,
            false,
        );
        let schematic_tags = ui.settings.settings.get_json("schematic-tags", Vec::new);
        let saves = mindustry::game::Saves::new(
            data_directory.join("saves"),
            data_directory.join("previews"),
        );
        loading
            .stage_settings("runtime", &mut ui.settings.settings)
            .await?;
        let mut logic = Logic::new(
            world,
            statuses,
            loader.registry.count(mindustry::ctype::ContentType::Unit),
        );
        logic.weather.definitions = loader.weather_defs;
        mindustry::content::Bullets::load(&mut logic.combat);
        let units = mindustry::content::UnitTypes::load(
            &loader.registry,
            &mut logic.combat,
            &logic.world.liquids,
        );
        logic.units.unit_types = units
            .all
            .into_iter()
            .map(|unit| (unit.id, std::sync::Arc::new(unit)))
            .collect();
        mindustry::content::Blocks::load_turrets(
            &mut logic.world,
            &mut logic.combat,
            &mut logic.units,
            &mut loader.registry,
        )?;
        loading
            .stage_settings("scripts", &mut ui.settings.settings)
            .await?;
        let mut scripts = if mods.has_scripts() {
            Some(mindustry::modding::scripts::Scripts::new()?)
        } else {
            None
        };
        let mut script_event_cursor = 0;
        if let Some(scripts) = &mut scripts {
            let mut host = mindustry::modding::script_host::GameHost::new(
                &mut logic,
                &loader.registry,
                &mut ui.settings.settings,
                &ui.bundle,
                None,
                None,
                false,
                scripts.event_hub(),
                &mut script_event_cursor,
            );
            mod_messages.extend(mod_load_messages(
                scripts.load_mods_with_runtime(&mods, &mut host)?,
            ));
            for log in scripts.take_logs()? {
                eprintln!("[{}] {}: {}", log.level, log.source, log.message);
            }
        }
        loading
            .stage_settings("modcontent", &mut ui.settings.settings)
            .await?;
        mod_messages.extend(mod_load_messages(
            mods.prepare_content_with_bundle_and_campaign(
                &mut logic.world,
                Some(&mut logic.units),
                &mut loader.registry,
                Some(&mut ui.bundle),
                Some(
                    &mut mindustry::modding::content_parser::CampaignContentOwners {
                        planets: &mut planets,
                        presets: &mut sector_presets,
                        assets: Some(&config.assets),
                        file_tree: Some(file_tree.as_ref()),
                        build: Version::custom().build,
                    },
                ),
                Some(&mut logic.combat),
            )?,
        ));
        let base_weather_count = logic.weather.definitions.len();
        logic.weather.definitions.extend(
            loader
                .registry
                .weather_definitions()
                .into_iter()
                .filter(|weather| weather.id as usize >= base_weather_count),
        );
        loading
            .stage_settings("research", &mut ui.settings.settings)
            .await?;
        let universe =
            mindustry::game::Universe::new(&ui.settings.settings, logic.world.items.len());
        let mut tech_tree = mindustry::content::runtime_context::load_tech_tree(
            &mut logic,
            &mut planets,
            &mut sector_presets,
            &mut ui.settings.settings,
            Some(&ui.bundle),
            &serpulo_items,
        );
        {
            let mut context = mindustry::content::runtime_context::RuntimeTechContext {
                world: &mut logic.world,
                units: &mut logic.units,
                weathers: &mut logic.weather.definitions,
                planets: &mut planets,
                presets: &mut sector_presets,
                settings: &mut ui.settings.settings,
                bundle: Some(&ui.bundle),
            };
            mod_messages.extend(mod_load_messages(mods.finish_research(
                &mut tech_tree,
                &mut context,
                &loader.registry,
            )));
        }
        loading
            .stage_settings("maps", &mut ui.settings.settings)
            .await?;
        let mut maps = Vec::new();
        for name in mindustry::maps::maps::DEFAULT_MAP_NAMES {
            let path = config
                .assets
                .join("maps/default")
                .join(format!("{name}.msav"));
            let mut map =
                mindustry::io::map_io::read_map_info(&path, &logic.world, &loader.registry)?;
            map.custom = false;
            maps.push(map);
        }
        for path in map_files(&data_directory.join("maps"))? {
            match mindustry::io::map_io::read_map_info(&path, &logic.world, &loader.registry) {
                Ok(map) => maps.push(map),
                Err(error) => eprintln!(
                    "Failed to load custom map file '{}': {error}",
                    path.display()
                ),
            }
        }
        ui.set_maps(maps);
        loading
            .stage_settings("menu", &mut ui.settings.settings)
            .await?;
        let seed = logic.world.rng.next_long();
        let menu_renderer = MenuRenderer::generate(
            &mut logic.world,
            &mut mindustry::arc::math::Rand::new(seed),
            false,
        );
        loading
            .stage_settings("audio", &mut ui.settings.settings)
            .await?;
        let audio = if config.audio {
            Some(NativeAudio::new_with_tree(
                &config.assets,
                std::rc::Rc::clone(&file_tree),
                !mods.ordered_mods().is_empty(),
            )?)
        } else {
            None
        };
        let mut sound = SoundControl::default();
        if let Some(audio) = &audio {
            audio.register_logic_sounds(&mut logic.world.processors.globals);
            sound.reload(|name| audio.music_id(name));
        }
        loading
            .stage_settings("control", &mut ui.settings.settings)
            .await?;
        let inspection = if let Some(path) = &config.input_script {
            inspection::Inspection::read(path)?
        } else {
            inspection::Inspection::default()
        };
        let local_player_id = logic.players.create();
        logic.players.player_mut(local_player_id).local = true;
        logic.players.player_mut(local_player_id).locale = locale.clone();
        logic.players.player_mut(local_player_id).name =
            Some(ui.settings.settings.get_string("name").unwrap().to_owned());
        logic.players.player_mut(local_player_id).color = mindustry::arc::graphics::Color::rgba8888(
            ui.settings.settings.get_int("color-0") as u32,
        );
        let visual_effects = effects::VisualEffects::new(&mut logic);
        let native_minimap = native_minimap::NativeMinimapState::default();
        let simulation_events = mindustry::core::simulation_events::SimulationEventBus::new();
        let audio_wave_events = std::rc::Rc::new(std::cell::Cell::<u32>::new(0));
        let wave_events = std::rc::Rc::clone(&audio_wave_events);
        simulation_events.on(&mindustry::arc::events::EventListener::<
            mindustry::core::simulation_events::SimulationEvents,
            mindustry::game::event_type::WaveEvent,
        >::new(move |_, _, _| {
            wave_events.set(wave_events.get().saturating_add(1));
            Ok(())
        }));
        let audio_reset_pending = std::rc::Rc::new(std::cell::Cell::new(false));
        let reset_pending = std::rc::Rc::clone(&audio_reset_pending);
        simulation_events.on(&mindustry::arc::events::EventListener::<
            mindustry::core::simulation_events::SimulationEvents,
            mindustry::game::event_type::ResetEvent,
        >::new(move |_, _, _| {
            reset_pending.set(true);
            Ok(())
        }));
        mindustry::core::simulation_events::register_universe_sector_capture(&simulation_events);
        mindustry::world::blocks::campaign::landing_runtime::register_reset_listener(
            &simulation_events,
        );
        mindustry::core::simulation_events::register_logic_block_built(&simulation_events);
        mindustry::core::simulation_events::register_logic_play(&simulation_events);
        mindustry::core::simulation_events::register_logic_unlock(&simulation_events);
        mindustry::core::simulation_events::register_logic_world_loaded(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_destroyed(&simulation_events);
        mindustry::core::simulation_events::register_logic_unit_created(&simulation_events);
        mindustry::core::simulation_events::register_logic_campaign_stats(&simulation_events);
        mindustry::core::simulation_events::register_native_control(&simulation_events);
        simulation_events.on(&ui.announcements.unlock_listener());
        native_minimap::register_control_indicators(&simulation_events, &native_minimap);
        simulation_events.on(&ui.menus.texture_listener());
        simulation_events.on(&ui.research_dialog.unlock_listener());
        ui.placement.flow.register(&simulation_events);
        let os_username = std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" })?;
        let mut campaign_events = campaign_context::CampaignEvents::default();
        let network_state = native_network::NativeNetworkState::new(&mut campaign_events);
        let mut application = Box::new(Self {
            config,
            ui,
            native: None,
            input: InputState::default(),
            last_frame: Instant::now(),
            native_text_modifiers: winit::keyboard::ModifiersState::empty(),
            native_text_focused_field: None,
            frames: 0,
            draw_list: DrawList::new(),
            performance_overlay: performance_overlay::PerformanceOverlay::default(),
            native_minimap,
            error: None,
            pending_actions: Vec::new(),
            logic,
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
            native_app_tasks: native_app_tasks::NativeAppTasks::default(),
            ui_actions: ui_actions::NativeUiState::default(),
            mod_catalog: mod_catalog::NativeModCatalog::default(),
            network_state,
            native_campaign: native_campaign::NativeCampaignState::default(),
            net: mindustry::net::Net::default(),
            net_client: mindustry::core::net_client::NetClient::new(),
            net_server,
            mods,
            file_tree,
            scripts,
            script_event_cursor,
            mod_messages,
            launch_id_file,
            failed_to_launch,
            schematics: mindustry::game::SchematicsLibrary::new(data_directory.join("schematics")),
            schematic_tags,
            player_units: mindustry::core::runtime_context::RuntimePlayerUnitResolver::new(),
            simulation_events,
            service: None,
            os_username,
            serpulo_items,
            erekir_items,
            erekir_only_items,
            waves: Waves::default(),
            blocks: BlockRenderer::new(),
            debug_collision_renderer:
                mindustry::graphics::debug_collision_renderer::DebugCollisionRenderer::default(),
            camera: Camera::default(),
            map_render_dirty: false,
            audio,
            native_assets: asset_runtime::NativeAssetState::default(),
            sound,
            audio_wave_events,
            audio_reset_pending,
            clipboard: None,
            ui_scale,
            fps_cap,
            next_frame: Instant::now(),
            menu_renderer,
            fog_renderer: mindustry::graphics::fog_renderer::FogRenderer::new(),
            lights: mindustry::graphics::light_renderer::LightRenderer::new(),
            local_player_id,
            bindings: mindustry::input::KeyBindings::default(),
            desktop_input: mindustry::input::DesktopInput::default(),
            command_gesture: native_command_selection::CommandGesture::default(),
            touch_pointer: None,
            touch_pointer_position: [0.0; 2],
            unlock_events: Vec::new(),
            inspection,
            visual_effects,
            native_launch: launch_render::NativeLaunchState::default(),
        });
        application.initialize_native_campaign()?;

        Ok(application)
    }
    async fn create_window(
        &mut self,
        loading: &mut startup_launcher::StartupLoader,
    ) -> Result<(), Box<dyn Error>> {
        let display = loading.display.clone();
        let window = &display.window;
        loading
            .stage_settings("renderer", &mut self.ui.settings.settings)
            .await?;
        let mut renderer = Renderer::new(loading.gl.clone(), &self.config.assets, &self.file_tree)?;
        loading
            .stage_settings("mod-atlas", &mut self.ui.settings.settings)
            .await?;
        renderer.repack_mod_atlas(
            &self.mods,
            &self.config.assets,
            &mut self.logic.world,
            &mut self.logic.units,
            self.ui.settings.settings.get_bool_or("linear", true),
        )?;
        loading
            .stage_settings("mod-icons", &mut self.ui.settings.settings)
            .await?;
        renderer.load_mod_icons(&self.mods)?;
        for loaded in &self.mods.mods {
            let name = format!("mod-icon:{}", loaded.name);
            if mindustry::graphics::draw::RegionSource::has_region(&renderer, &name) {
                self.ui.mods.set_icon(
                    loaded.name.clone(),
                    mindustry::graphics::draw::RegionSource::region(&renderer, &name),
                );
            }
        }
        loading
            .stage_settings("fonts", &mut self.ui.settings.settings)
            .await?;
        renderer.register_launch_clouds(&self.config.assets)?;
        renderer.load_fonts(
            &self.config.assets,
            window.scale_factor() as f32 * self.ui_scale,
            &self.ui.system_locale,
        )?;
        renderer.register_linear_rgba(
            mindustry::ui::dialogs::color_picker::HUE_REGION,
            128,
            1,
            &mindustry::ui::dialogs::color_picker::hue_rgba(),
        )?;
        loading
            .stage_settings("ui", &mut self.ui.settings.settings)
            .await?;
        // This standalone launcher uses Platform.getWorkshopContent's original
        // empty result; it does not initialize a Steam Workshop provider.
        self.initialize_native_ui(&[])?;
        loading
            .stage_settings("contentinit", &mut self.ui.settings.settings)
            .await?;
        self.mod_messages.extend(mod_load_messages(
            self.mods.initialize_content(
                &mut self.logic.world,
                Some(&mut self.logic.units),
                &mut self.content,
                Some(&self.logic.combat),
            )?,
        ));
        mindustry::content::runtime_context::initialize_progression(
            &mut self.logic,
            &self.content,
            &mut self.planets,
            &mut self.sector_presets,
            &mut self.ui.settings.settings,
            Some(&self.ui.bundle),
            &self.tech_tree,
        )?;
        self.logic.world.processors.globals.init_logic_ids(
            &self.config.assets,
            &self.content,
            &self.logic.world.blocks,
        );
        loading
            .stage_settings("saves", &mut self.ui.settings.settings)
            .await?;
        let save_report = self.saves.load_slots(
            &self.content,
            Some(&self.ui.custom.list.maps),
            &mut self.ui.settings.settings,
            &mut self.planets.all,
            &self.sector_presets.all,
            &self.logic.world.blocks,
        )?;
        loading.save_slots = Some(self.saves.get_save_slots().len());
        for (path, error) in save_report.failures {
            eprintln!("[Saves] {}: {error}", path.display());
        }
        for message in &self.mod_messages {
            eprintln!("[Mods] {message}");
        }

        loading
            .stage_settings("contenticons", &mut self.ui.settings.settings)
            .await?;
        renderer.prepare_units(&mut self.logic.units.unit_types)?;
        renderer.prepare_content_icons(&self.logic.world, &self.logic.units.status_effects)?;
        for item in &mut self.logic.world.items {
            item.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            item.load_icon(&renderer);
        }
        for liquid in &mut self.logic.world.liquids {
            liquid.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            liquid.load_icon(&renderer);
        }
        for status in &mut self.logic.units.status_effects {
            status.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            status.load_icon(&renderer);
        }
        self.logic.world.blocks.for_each_active_mut(|block| {
            block.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            block.load_icon(&renderer);
        });
        self.logic.world.refresh_ore_names(Some(&self.ui.bundle));
        for weather in &mut self.logic.weather.definitions {
            weather.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            weather.load_icon(&renderer);
            if let mindustry::type_::WeatherKind::Particle(particle) = &weather.kind {
                if particle.draw_noise {
                    renderer.preload_weather_noise(
                        &format!("sprites/{}.png", particle.noise_path),
                        &self.file_tree,
                    )?;
                }
            }
        }
        for planet in &mut self.planets.all {
            planet.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            planet.load_icon(&renderer);
        }
        renderer.prepare_icons(&["terrain"])?;
        let terrain_icon = renderer.icon_region("terrain");
        for preset in &mut self.sector_presets.all {
            preset.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            preset.load_icon(&renderer, Some(&terrain_icon));
        }
        for unit in self.logic.units.unit_types.values_mut() {
            std::sync::Arc::get_mut(unit)
                .expect("Unit initialization owns its content")
                .load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
        }
        loading
            .stage_settings("contentload", &mut self.ui.settings.settings)
            .await?;
        mindustry::world::blocks::production::runtime::ProductionRuntime::load(
            &mut self.logic.world,
            &renderer,
        );
        mindustry::world::blocks::defense::runtime::DefenseRuntime::load_drawers(
            &mut self.logic.world,
            &renderer,
        );
        loading
            .stage_settings("blockicons", &mut self.ui.settings.settings)
            .await?;
        for missing in renderer.prepare_blocks(&mut self.logic.world, &self.config.assets)? {
            eprintln!("[Icons] {missing}");
        }
        loading
            .stage_settings("modpatches", &mut self.ui.settings.settings)
            .await?;
        {
            let mut patch_context = mindustry::modding::data_patcher::PatchContext::from_logic(
                &mut self.logic,
                &mut self.content,
                (&mut self.planets, &mut self.sector_presets),
                false,
            );
            for message in mod_load_messages(self.mods.load_mod_patches(&mut patch_context)) {
                eprintln!("[Mods] {message}");
            }
        }
        loading
            .stage_settings("uiicons", &mut self.ui.settings.settings)
            .await?;
        renderer.load_content_icons(&self.config.assets)?;
        renderer.prepare_icons(&["warning", "cancel", "adminSmall", "download", "upload", "units"])?;
        renderer.prepare_effect_regions()?;
        renderer.prepare_large_icons(
            mindustry::ui::dialogs::planet_dialog::PlanetDialog::projection_icon_names(),
        )?;
        loading
            .stage_settings("planets", &mut self.ui.settings.settings)
            .await?;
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
        loading
            .stage_settings("world", &mut self.ui.settings.settings)
            .await?;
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
            window.scale_factor() as f32 * self.ui_scale,
        );
        self.native = Some(NativeWindow {
            renderer,
            context: display.context.clone(),
            surface: display.surface.clone(),
            window: display.window.clone(),
        });
        loading
            .stage_settings("map-previews", &mut self.ui.settings.settings)
            .await?;
        self.prepare_editor_map_previews()?;
        loading
            .stage_settings("launch", &mut self.ui.settings.settings)
            .await?;
        eprintln!(
            "[Desktop] OpenGL window, original fonts, sprites and menu cache initialized; visible={}",
            self.config.visible
        );
        self.apply_setting("fullscreen")?;
        self.apply_setting("linear")?;
        self.apply_setting("uiEdgePadding")?;
        if let Some(path) = self.config.map.take() {
            self.play_map(&path, Gamemode::Survival)?;
        }
        if self
            .scripts
            .as_ref()
            .is_some_and(|scripts| scripts.has_errored())
        {
            self.ui.show_error_message("@mod.scripts.disable");
        }
        if self.mods.has_content_errors() {
            self.ui.show_error_message(self.mod_messages.join("\n"));
        }
        // Control's ClientLoadEvent reports the previous launch after the UI is ready.
        if self.failed_to_launch
            && self
                .ui
                .settings
                .settings
                .get_bool_or("modcrashdisable", true)
            && !self.mods.mods.is_empty()
        {
            self.run_native_after(4.0, |app| {
                app.ui.show_info("@mods.initfailed");
                Ok(())
            });
        }
        self.show_startup_mod_dependencies();
        self.logic.world.app_tasks.post(
            mindustry::entities::application_tasks::ApplicationTask::FinishLaunch {
                remaining_posts: 4,
                path: self.launch_id_file.clone(),
                version: Version::custom(),
            },
        );
        self.last_frame = Instant::now();
        loading.settings_keys = self.ui.settings.settings.key_size();
        Ok(())
    }
    fn pointer_motion(
        &mut self,
        position: winit::dpi::PhysicalPosition<f64>,
        event_loop: &ActiveEventLoop,
    ) {
        let height = self.native.as_ref().unwrap().window.inner_size().height;
        self.input.pointer = [position.x as f32, height as f32 - position.y as f32];
        self.ui_input(
            UiInput::PointerMoved {
                x: self.input.pointer[0],
                y: self.input.pointer[1],
            },
            event_loop,
        );
        self.native_command_pointer_motion();
    }
    fn pointer_button(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) {
        let scene_handled = state == ElementState::Pressed
            && mouse_key(button).is_some_and(|key| {
                self.native_minimap_pointer_down_handled(key)
                    || self.command_scene_pointer_down_handled(key)
            });
        if let Some(key) = mouse_key(button) {
            if state == ElementState::Pressed {
                self.input.key_down(key);
            } else {
                self.input.key_up(key);
            }
        }
        self.button_native_tooltips(state, button);
        if button == MouseButton::Left {
            self.ui_input(
                if state == ElementState::Pressed {
                    UiInput::PointerDown
                } else {
                    UiInput::PointerUp
                },
                event_loop,
            );
        } else if button == MouseButton::Right && state == ElementState::Pressed {
            self.ui_input(UiInput::PointerRightDown, event_loop);
        } else if button == MouseButton::Right && state == ElementState::Released {
            self.ui_input(UiInput::PointerRightUp, event_loop);
        } else if button == MouseButton::Middle && state == ElementState::Pressed {
            self.ui_input(UiInput::PointerMiddleDown, event_loop);
        }
        if let Some(key) = mouse_key(button) {
            if let Err(error) = self.native_command_pointer_button(state, key, scene_handled) {
                self.fail(event_loop, error);
            }
        }
    }
    /// Forward the primary touch through the same input, scene and command
    /// gesture path as a left mouse button.  The source DesktopInput receives
    /// touchDown/tap callbacks, while the old native bridge only updated
    /// tooltips and never reached InputState or Scene.
    fn touch_pointer_input(&mut self, touch: &winit::event::Touch, event_loop: &ActiveEventLoop) {
        use winit::event::TouchPhase;
        let point = self.input.pointer;
        match touch.phase {
            TouchPhase::Started => {
                if self.touch_pointer.is_some() {
                    self.input.pointer = self.touch_pointer_position;
                    return;
                }
                self.touch_pointer = Some(touch.id);
                self.touch_pointer_position = point;
                self.ui_input(
                    UiInput::PointerMoved {
                        x: point[0],
                        y: point[1],
                    },
                    event_loop,
                );
                let scene_handled = self.command_scene_pointer_down_handled(Key::MouseLeft);
                self.input.key_down(Key::MouseLeft);
                self.ui_input(UiInput::PointerDown, event_loop);
                if let Err(error) = self.native_command_pointer_button(
                    ElementState::Pressed,
                    Key::MouseLeft,
                    scene_handled,
                ) {
                    self.fail(event_loop, error);
                }
            }
            TouchPhase::Moved => {
                if self.touch_pointer != Some(touch.id) {
                    self.input.pointer = self.touch_pointer_position;
                    return;
                }
                self.touch_pointer_position = point;
                self.ui_input(
                    UiInput::PointerMoved {
                        x: point[0],
                        y: point[1],
                    },
                    event_loop,
                );
                self.native_command_pointer_motion();
            }
            TouchPhase::Ended | TouchPhase::Cancelled => {
                if self.touch_pointer != Some(touch.id) {
                    self.input.pointer = self.touch_pointer_position;
                    return;
                }
                self.input.key_up(Key::MouseLeft);
                self.ui_input(UiInput::PointerUp, event_loop);
                self.touch_pointer = None;
                if let Err(error) = self.native_command_pointer_button(
                    ElementState::Released,
                    Key::MouseLeft,
                    false,
                ) {
                    self.fail(event_loop, error);
                }
            }
        }
    }
    fn pointer_scroll(&mut self, delta: MouseScrollDelta, event_loop: &ActiveEventLoop) {
        let (horizontal, amount) = match delta {
            MouseScrollDelta::LineDelta(x, y) => (x, y),
            MouseScrollDelta::PixelDelta(p) => (p.x as f32 / 40.0, p.y as f32 / 40.0),
        };
        self.input.scroll_event_x = horizontal;
        self.input.scroll += amount;
        self.ui_input(UiInput::Scroll { amount }, event_loop);
    }
    fn physical_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
        text: Option<&str>,
        event_loop: &ActiveEventLoop,
    ) {
        if state == ElementState::Pressed && self.ui.wants_key_capture() {
            if let Some(key) = key_code(code) {
                self.ui_input(UiInput::KeyBindingEvent(key), event_loop);
            }
            return;
        }
        if let Some(key) = key_code(code) {
            if state == ElementState::Pressed {
                self.input.key_down(key);
            } else {
                self.input.key_up(key);
            }
        }
        let field_focus = self.native_text_focus();
        let modifiers = self.text_modifiers();
        if self.ui.editor.shown && !repeat && matches!(code, KeyCode::ShiftLeft | KeyCode::AltLeft) {
            let held = self.input.pressed(Key::ShiftLeft) || self.input.pressed(Key::AltLeft);
            if !held || (!field_focus && self.ui.editor_selection_active()) {
                self.ui.editor.set_pick_shortcut(held);
            }
        }
        if !field_focus
            && self.ui.editor.objectives.accepts_shortcuts()
            && !self.ui.logic_dialog.shown
            && state == ElementState::Pressed
            && !repeat
            && (modifiers.control || modifiers.command)
            && matches!(code, KeyCode::KeyC | KeyCode::KeyV)
        {
            self.ui_input(
                UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::KeyDown {
                        key: native_text::text_key(code).unwrap(),
                        modifiers,
                    },
                ),
                event_loop,
            );
            return;
        }
        if field_focus {
            self.ui_input(
                UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::Modifiers(modifiers),
                ),
                event_loop,
            );
            self.ui_input(
                UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::Tick {
                        now_millis: native_text::text_clock_millis(),
                    },
                ),
                event_loop,
            );
            if let Some(key) = native_text::text_key(code) {
                use mindustry::arc::scene::ui::text_field::{TextFieldInput, TextFieldKey};
                if state == ElementState::Released {
                    self.ui_input(UiInput::TextField(TextFieldInput::KeyUp(key)), event_loop);
                } else if !repeat
                    || matches!(
                        key,
                        TextFieldKey::Backspace
                            | TextFieldKey::Delete
                            | TextFieldKey::Enter
                            | TextFieldKey::Tab
                    )
                {
                    self.ui_input(
                        UiInput::TextField(TextFieldInput::KeyDown { key, modifiers }),
                        event_loop,
                    );
                }
                // Printable letters still arrive through the text event below.
                if !matches!(
                    key,
                    TextFieldKey::A
                        | TextFieldKey::C
                        | TextFieldKey::V
                        | TextFieldKey::X
                        | TextFieldKey::Z
                ) {
                    return;
                }
            } else if state == ElementState::Released {
                self.ui_input(
                    UiInput::TextField(
                        mindustry::arc::scene::ui::text_field::TextFieldInput::KeyUpOther,
                    ),
                    event_loop,
                );
            }
        }
        if state == ElementState::Pressed {
            if code == KeyCode::Backspace && !field_focus {
                self.ui_input(UiInput::KeyBackspace, event_loop);
            }
            if (!modifiers.control || modifiers.alt)
                && !(cfg!(target_os = "macos") && modifiers.command)
            {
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
            // MapEditorDialog.doInput() is an update-time shortcut path in
            // the Java client.  Forward its key edge before the generic UI
            // key cases, preserving Ctrl/Shift so undo/redo and mode/grid
            // shortcuts can be handled by the editor itself.
            if self.ui.editor.shown
                && !self.ui.editor.menu_shown
                && !self.ui.editor.has_keyboard_focus()
                && !field_focus
                && matches!(
                    code,
                    KeyCode::KeyV
                        | KeyCode::KeyI
                        | KeyCode::KeyL
                        | KeyCode::KeyB
                        | KeyCode::KeyE
                        | KeyCode::KeyG
                        | KeyCode::KeyR
                        | KeyCode::KeyZ
                        | KeyCode::KeyY
                        | KeyCode::KeyS
                        | KeyCode::Digit1
                        | KeyCode::Digit2
                        | KeyCode::Digit3
                        | KeyCode::Digit4
                        | KeyCode::Digit5
                        | KeyCode::Digit6
                        | KeyCode::Digit7
                        | KeyCode::Digit8
                        | KeyCode::Digit9
                )
            {
                if let Some(key) = key_code(code) {
                    self.ui_input(
                        UiInput::EditorKey {
                            key,
                            control: modifiers.control || modifiers.command,
                            shift: modifiers.shift,
                        },
                        event_loop,
                    );
                }
            }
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
                KeyCode::F11 => {
                    let window = &self.native.as_ref().unwrap().window;
                    window.set_fullscreen(if window.fullscreen().is_some() {
                        None
                    } else {
                        Some(Fullscreen::Borderless(None))
                    });
                }
                _ => {}
            }
        }
    }
    fn fail(&mut self, event_loop: &ActiveEventLoop, error: impl std::fmt::Display) {
        self.error = Some(error.to_string());
        event_loop.exit();
    }
    fn ui_input(&mut self, event: UiInput, event_loop: &ActiveEventLoop) {
        self.input_native_tooltips(&event);
        self.ui_input_inner(event, event_loop);
        self.sync_native_tooltips();
        self.sync_native_text_focus();
    }
    fn ui_input_inner(&mut self, event: UiInput, event_loop: &ActiveEventLoop) {
        self.ui
            .prepare(self.native.as_ref().unwrap().renderer.font_metrics());
        match self.input_context_ui(event.clone()) {
            Ok(Some((actions, saves))) => {
                if let Err(error) = self.ui.prepare_map_rules(
                    &self.content,
                    &self.logic.world.blocks,
                    &mut self.waves,
                ) {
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
                self.ui.show_error_message(error.to_string());
                return;
            }
        }
        if let Ok(true) = self.input_native_minimap(&event) {
            return;
        }
        let mut actions = Vec::new();
        if self.ui.controls.shown {
            let actions = self.ui.input_controls(event, &self.bindings);
            self.dispatch_ui_actions(actions, event_loop);
            return;
        }
        if self.logic.state.is_game() && !self.ui.has_dialog() {
            let (_, can_withdraw) = self.inventory_access();
            let player = self
                .logic
                .players
                .player(self.local_player_id)
                .reference
                .clone();
            let inventory_consumed =
                self.with_input_simulation(|desktop, _, _, _, inventory, _, logic, services| {
                    let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    inventory.input(
                        event.clone(),
                        &mut frame,
                        &player,
                        &mut desktop.handler,
                        &mut logic.world,
                        &mut logic.units,
                        can_withdraw,
                    )
                });
            match inventory_consumed {
                Ok(true) => return,
                Ok(false) => {}
                Err(error) => {
                    self.ui.show_error_message(error.to_string());
                    return;
                }
            }
            let visibility = visibility(&self.logic);
            let advanced = advanced_launch_unlocked(&self.logic);
            let config_consumed = {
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
                self.dispatch_ui_actions(actions, event_loop);
                return;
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
            actions.extend(self.ui.placement.input(
                event.clone(),
                &self.input,
                &mut self.desktop_input.handler.block,
                &context,
                |name| {
                    self.native
                        .as_ref()
                        .unwrap()
                        .renderer
                        .content_icons()
                        .unicode(name)
                },
            ));
        }
        let (game_actions, save_commands) =
            self.ui
                .input_game_with_saves(event, &mut self.logic, &self.saves);
        actions.extend(game_actions);
        for (kind, command) in save_commands {
            if let Err(error) = self.handle_save_command(kind, command) {
                self.ui.show_error_message(error.to_string());
            }
        }
        if let Err(error) =
            self.ui
                .prepare_map_rules(&self.content, &self.logic.world.blocks, &mut self.waves)
        {
            self.ui.show_error_message(error);
            return;
        }
        self.dispatch_ui_actions(actions, event_loop);
    }
    fn dispatch_ui_actions(&mut self, actions: Vec<UiAction>, event_loop: &ActiveEventLoop) {
        for action in actions {
            if let UiAction::TextFieldCommand(command) = action {
                match self.handle_native_text_command(command) {
                    Ok(native_text::NativeTextDispatch::Input(event)) => {
                        self.ui_input(event, event_loop)
                    }
                    Ok(native_text::NativeTextDispatch::Consumed) => {}
                    Ok(
                        native_text::NativeTextDispatch::TraverseFocus { .. }
                        | native_text::NativeTextDispatch::Typed(_),
                    ) => {
                        unreachable!("Scene owns TextField traversal and typed listeners")
                    }
                    Err(error) => self.ui.show_error_message(error.to_string()),
                }
                continue;
            }
            if let Some(audio) = &mut self.audio {
                audio.play_ui("uiButton");
            }
            let action = match self.handle_native_ui_action(action) {
                Ok(Some(action)) => action,
                Ok(None) => continue,
                Err(error) => {
                    self.ui.show_error_message(error.to_string());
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
                UiAction::SkipWave => {
                    if let Err(error) =
                        self.with_simulation(|logic, services| logic.skip_wave(services))
                    {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::ShowBlockInfo(reference) => {
                    let unlocked =
                        !self.logic.state.is_campaign()
                            || self.logic.state.rules.researched.contains(
                                &mindustry::ctype::ContentValue::Block(reference.clone()),
                            );
                    self.ui
                        .show_block_info(&mut self.logic.world, &reference, unlocked, false);
                }
                UiAction::OpenUri(ref uri) => {
                    if open_url(uri).is_err() {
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
                                .copy_rules_clipboard(&self.content, &self.logic.world.blocks)
                                .map_err(|error| -> Box<dyn Error> { error.into() })
                                .and_then(|text| self.copy_text(&text));
                            match result {
                                Ok(()) => self.ui.rules_clipboard_copied(),
                                Err(error) => self.ui.show_error_message(error.to_string()),
                            }
                        }
                        RulesClipboardCommand::Paste => match self.clipboard_text() {
                            Ok(Some(text)) => {
                                if let Err(error) = self.ui.paste_rules_clipboard(
                                    &text,
                                    &self.content,
                                    &self.logic.world.blocks,
                                ) {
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
                UiAction::PlayMap { path, mode } => {
                    if let Err(error) = self.play_map(&path, mode) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::TogglePause => {
                    let state = if self.logic.state.is_paused() {
                        State::Playing
                    } else {
                        State::Paused
                    };
                    if let Err(error) =
                        self.with_simulation(|logic, services| logic.set_state(state, services))
                    {
                        self.fail(event_loop, error);
                    }
                }
                action => {
                    eprintln!("UI action pending core integration: {action:?}");
                }
            }
        }
    }
    fn copy_text(&mut self, text: &str) -> Result<(), Box<dyn Error>> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?);
        }
        self.clipboard.as_mut().unwrap().set_text(text)?;
        Ok(())
    }
    fn clipboard_text(&mut self) -> Result<Option<String>, Box<dyn Error>> {
        if self.clipboard.is_none() {
            self.clipboard = Some(arboard::Clipboard::new()?);
        }
        match self.clipboard.as_mut().unwrap().get_text() {
            Ok(text) => Ok(Some(text)),
            Err(arboard::Error::ContentNotAvailable) => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
    fn reset_logic(&mut self) -> std::io::Result<()> {
        self.with_save_runtime(|runtime| runtime.reset_game())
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
        let input = self.ui.modal_pause_input();
        let network_active = self.net.active();
        self.with_ui_simulation(|_, modal_pause, logic, services| {
            modal_pause.sync(input, logic, network_active, services)
        })
    }
    fn sync_native_ui_state(&mut self) {
        let network_active = self.net.active();
        let network_client = self.net.client();
        let network_server = self.net.server();
        let save_autosave = self
            .saves
            .get_current()
            .is_some_and(|slot| slot.is_autosave(&self.ui.settings.settings));
        let content_errors = self.mods.has_content_errors()
            || self
                .scripts
                .as_ref()
                .is_some_and(|scripts| scripts.has_errored());
        self.ui.paused_dialog.network_active = network_active;
        self.ui.paused_dialog.network_client = network_client;
        self.ui.paused_dialog.network_server = network_server;
        self.ui.paused_dialog.save_autosave = save_autosave;
        self.ui.menu.content_errors = content_errors;
        self.sync_native_chat_world_size();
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
        self.with_ui_maps_simulation(|editor, pause, _, logic, services| {
            action(editor, pause, logic, services)
        })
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
        let size = self.native.as_ref().unwrap().window.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = self
            .native
            .as_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            announcements: Some(self.ui.announcements.clone()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: self.scripts.as_mut(),
            script_bundle: Some(&self.ui.bundle),
            net: &mut self.net,
            net_server: &mut self.net_server,
            net_client: Some(&mut self.net_client),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: false,
                username: &self.os_username,
            },
            regions: Some(&regions),
            effect_viewport: Some(effect_viewport),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(minimap),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.desktop_input.handler.command_units.clone()),
            headless: false,
        };
        action(
            &mut self.ui.editor,
            &mut self.ui.modal_pause,
            &self.ui.custom.list.maps,
            &mut self.logic,
            &mut services,
        )
    }
    // Split native input state from the canonical simulation service borrows.
    fn with_input_simulation<R>(
        &mut self,
        action: impl FnOnce(
            &mut mindustry::input::DesktopInput,
            &InputState,
            &mindustry::input::KeyBindings,
            &mut mindustry::ui::fragments::block_config_fragment::BlockConfigFragment,
            &mut mindustry::ui::fragments::block_inventory_fragment::BlockInventoryFragment,
            &mut Vec<mindustry::ctype::ContentValue>,
            &mut Logic,
            &mut mindustry::core::runtime_context::RuntimeServices<'_>,
        ) -> std::io::Result<R>,
    ) -> std::io::Result<R> {
        let size = self.native.as_ref().unwrap().window.inner_size();
        let effect_viewport = self.camera.view(size.width, size.height);
        let (regions, minimap) = self
            .native
            .as_mut()
            .unwrap()
            .renderer
            .runtime_region_parts();
        let mut services = mindustry::core::runtime_context::RuntimeServices {
            announcements: Some(self.ui.announcements.clone()),
            announcement_text: Some(mindustry::ui::announcements::AnnouncementText {
                bundle: &self.ui.bundle,
                icons: regions.content_icons,
            }),
            events: self.simulation_events.clone(),
            script_runtime: self.scripts.as_mut(),
            script_bundle: Some(&self.ui.bundle),
            net: &mut self.net,
            net_server: &mut self.net_server,
            net_client: Some(&mut self.net_client),
            planets: &mut self.planets.all,
            presets: &self.sector_presets.all,
            universe: &mut self.universe,
            registry: &self.content,
            settings: &mut self.ui.settings.settings,
            service: self.service.as_mut(),
            achievement: mindustry::service::AchievementContext {
                console_shown: false,
                username: &self.os_username,
            },
            regions: Some(&regions),
            effect_viewport: Some(effect_viewport),
            blocks: Some(&mut self.blocks),
            fog_renderer: Some(&mut self.fog_renderer),
            minimap: Some(minimap),
            player_units: &mut self.player_units,
            local_player_id: Some(self.local_player_id),
            command_selection: Some(self.desktop_input.handler.command_units.clone()),
            headless: false,
        };
        action(
            &mut self.desktop_input,
            &self.input,
            &self.bindings,
            &mut self.ui.config,
            &mut self.ui.inventory,
            &mut self.unlock_events,
            &mut self.logic,
            &mut services,
        )
    }
    fn apply_setting(&mut self, name: &str) -> Result<(), Box<dyn Error>> {
        let settings = &self.ui.settings.settings;
        match name {
            "fpscap" => self.fps_cap = settings.get_int("fpscap"),
            "uiEdgePadding" => {
                let padding = settings.get_int("uiEdgePadding") as f32;
                self.ui.menu.platform.margin_top = padding;
                self.ui.menu.platform.margin_bottom = padding;
                self.ui.menu.platform.margin_left = padding;
                self.ui.menu.platform.margin_right = padding;
            }
            "vsync" => {
                if let Some(native) = &self.native {
                    native.surface.set_swap_interval(
                        &native.context,
                        if settings.get_bool("vsync") {
                            SwapInterval::Wait(NonZeroU32::new(1).unwrap())
                        } else {
                            SwapInterval::DontWait
                        },
                    )?;
                }
            }
            "fullscreen" => {
                if let Some(native) = &self.native {
                    native
                        .window
                        .set_fullscreen(if settings.get_bool("fullscreen") {
                            Some(Fullscreen::Borderless(None))
                        } else {
                            None
                        });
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
    fn play_map(&mut self, path: &Path, mode: Gamemode) -> Result<(), Box<dyn Error>> {
        self.visual_effects.reset(&mut self.audio);
        self.ui.inventory.force_hide();
        let edited_rules = self.ui.custom.play.rules().cloned();
        self.load_custom_map(path, mode, edited_rules)?;
        self.fog_renderer.world_loaded();
        self.refresh_minimap()?;
        self.with_simulation(|logic, services| logic.play(services))?;
        if self.ui.settings.settings.get_bool("savecreate")
            && !self.logic.world.is_invalid_map()
            && self.logic.state.playtesting_map.is_none()
        {
            let date = mindustry::service::date_format::format_new_save_date(
                mindustry::arc::util::Time::millis(),
            )?;
            let name = format!("{} {}", self.logic.state.map.name(), date);
            self.add_game_save(name)?;
        }
        self.fire_native_control(false)?;
        self.map_render_dirty = true;
        self.ui
            .placement
            .world_loaded(&mut self.desktop_input.handler.block);
        self.ui.placement.reset();
        self.ui.hud.core_items.reset_used();
        Ok(())
    }
    fn inventory_access(&self) -> (bool, bool) {
        match self.ui.inventory.target().map(|reference| {
            self.logic
                .world
                .resolve_building_ref(&self.logic.units, reference, None)
        }) {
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
    fn refresh_minimap(&mut self) -> Result<(), Box<dyn Error>> {
        let world = &self.logic.world;
        let rules = &self.logic.state.rules;
        let planets = &self.planets;
        let darkness = |x, y| map_darkness(world, rules, planets, x, y);
        self.native.as_mut().unwrap().renderer.minimap_world_loaded(
            &mindustry::graphics::minimap_renderer::MinimapWorld {
                world,
                rules,
                darkness: &darkness,
            },
        )
    }
    fn update_minimap(&mut self, delta_ticks: f32) -> Result<(), Box<dyn Error>> {
        let world = &self.logic.world;
        let rules = &self.logic.state.rules;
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
    fn refresh_fog_discovered_buildings(&mut self) {
        let discovered = std::mem::take(&mut self.logic.fog_discovered_buildings);
        if discovered.is_empty() {
            return;
        }
        let world = &self.logic.world;
        let minimap = &mut self.native.as_mut().unwrap().renderer.minimap;
        for id in discovered {
            let building = &world.buildings[&id];
            let tile = world.tile_at(building.tile).unwrap();
            minimap.update_pixel(tile);
            if world.resolve_block(&building.block).draw_cached {
                self.blocks
                    .floor
                    .recache_tile(building.tile_x(), building.tile_y());
            }
        }
    }
    fn update_input(
        &mut self,
        delta: f32,
        event_loop: &ActiveEventLoop,
    ) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() {
            self.ui.inventory.snapshot_requests.clear();
            return Ok(());
        }
        self.desktop_input.double_tap_mine = self.ui.settings.settings.get_bool("doubletapmine");
        let size = self.native.as_ref().unwrap().window.inner_size();
        let (accessible, can_withdraw) = self.inventory_access();
        let (camera_x, camera_y, camera_scale) = (self.camera.x, self.camera.y, self.camera.scale);
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        let scale = self.native.as_ref().unwrap().window.scale_factor() as f32 * self.ui_scale;
        let margins = [
            self.ui.menu.platform.margin_left,
            self.ui.menu.platform.margin_bottom,
        ];
        self.with_input_simulation(|desktop, _, _, _, inventory, _, logic, services| {
            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            inventory.update(
                delta * 60.0,
                &mut frame,
                &player,
                &mut desktop.handler,
                &mut logic.world,
                &mut logic.units,
                accessible,
                can_withdraw,
                scale,
                margins,
                |x, y| {
                    [
                        (x - camera_x) * camera_scale + size.width as f32 * 0.5,
                        (y - camera_y) * camera_scale + size.height as f32 * 0.5,
                    ]
                },
            )?;
            Ok(())
        })?;
        if self.net.client() {
            let requests = std::mem::take(&mut self.ui.inventory.snapshot_requests);
            for position in requests {
                self.net.send_rpc(&mindustry::net::rpc::RpcPacket::new(
                    mindustry::net::rpc_schema::RpcId::RequestBlockSnapshot,
                    |output| output.write_i32(position),
                )?)?;
            }
        }
        let camera = &self.camera;
        let cursor = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        let visibility = visibility(&self.logic);
        let advanced = advanced_launch_unlocked(&self.logic);
        let minimap_mouse = self.native_minimap_has_mouse();
        let keyboard_captured =
            self.ui.has_dialog() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        let (mouse_captured, placement_shortcut_actions) = {
            let unlock = mindustry::ctype::RuntimeUnlockContext {
                state: &self.logic.state,
                network_client: self.logic.network_client,
                settings: &mut self.ui.settings.settings,
                unlocked_event: |key| self.unlock_events.push(key),
            };
            self.ui.config.update(
                delta,
                &self.logic.world,
                &unlock,
                &mindustry::ui::fragments::block_config_fragment::BuildingConfigContext {
                    units: &self.logic.units,
                    game: &self.logic.state,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: advanced,
                    planet: self.logic.state.get_planet(),
                    sun: mindustry::content::Planets::SUN,
                },
                self.native.as_ref().unwrap().window.scale_factor() as f32 * self.ui_scale,
                [
                    self.ui.menu.platform.margin_left,
                    self.ui.menu.platform.margin_bottom,
                ],
                |x, y| {
                    [
                        (x - camera.x) * camera.scale + size.width as f32 * 0.5,
                        (y - camera.y) * camera.scale + size.height as f32 * 0.5,
                    ]
                },
            );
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
            self.ui.placement.grid_update(
                &self.input,
                &self.bindings,
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)?
                    .as_millis() as i64,
                keyboard_captured,
                &mut self.desktop_input.handler.block,
                &context,
            );
            let shortcut_actions = if keyboard_captured {
                Vec::new()
            } else {
                self.ui.placement.shortcut_update(
                    &self.input,
                    &self.bindings,
                    [cursor[0], cursor[1]],
                    self.local_player_id,
                    false,
                    &mut self.desktop_input.handler.block,
                    &context,
                )
            };
            (
                keyboard_captured
                    || minimap_mouse
                    || self.ui.placement.has_mouse(
                        self.input.pointer,
                        self.desktop_input.handler.block.as_ref(),
                        &context,
                    )
                    || self.ui.config.has_config_mouse(self.input.pointer)
                    || self.ui.inventory.has_mouse(self.input.pointer),
                shortcut_actions,
            )
        };
        if !placement_shortcut_actions.is_empty() {
            self.dispatch_ui_actions(placement_shortcut_actions, event_loop);
        }
        let scene_has_field =
            self.native_text_focus() || self.ui.config.has_keyboard_focus() || self.ui.chat.shown;
        let mut scene_has_dialog = self.ui.has_dialog();
        let mut position = mindustry::arc::math::Vec2::new(self.camera.x, self.camera.y);
        let locked = self.desktop_input.update_camera(
            &self.input,
            &self.bindings,
            scene_has_field,
            scene_has_dialog,
            mouse_captured,
            self.ui.chat.shown,
            delta * 60.0,
            [size.width as f32, size.height as f32],
            &mut position,
            mindustry::arc::math::Vec2::new(cursor[0], cursor[1]),
            self.logic.players.player(self.local_player_id),
            &mut self.logic.world,
            &mut self.logic.units,
            &mut self.logic.state,
            &mut self.ui.settings.settings,
            self.native_launch.renderer.is_cutscene(),
        );
        // DesktopInput.update handles the global game shortcuts before the
        // remaining command/input phases. These bindings are consumed only
        // when no other dialog has the keyboard, matching the desktop input
        // handler's scene gate.
        if self.net.active()
            && self
                .input
                .tap(&self.bindings, mindustry::input::Binding::PlayerList)
            && (!scene_has_field || self.ui.players.shown)
            && (!scene_has_dialog || self.ui.players.shown)
        {
            self.ui.players.toggle();
        }
        if !scene_has_field && !scene_has_dialog {
            if self
                .input
                .tap(&self.bindings, mindustry::input::Binding::PlanetMap)
                && self.logic.state.is_campaign()
            {
                self.show_campaign()?;
            }
            if self
                .input
                .tap(&self.bindings, mindustry::input::Binding::Research)
                && self.logic.state.is_campaign()
            {
                self.ui.research_dialog.show(
                    &mindustry::ui::dialogs::research_dialog::CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                    Some(self.logic.state.get_planet()),
                );
            }
            if self
                .input
                .tap(&self.bindings, mindustry::input::Binding::SchematicMenu)
            {
                self.ui.schematics.show();
            }
            if self
                .input
                .tap(&self.bindings, mindustry::input::Binding::ToggleBlockStatus)
            {
                let shown = self.ui.settings.settings.get_bool("blockstatus");
                self.ui.settings.settings.put(
                    "blockstatus",
                    mindustry::arc::settings::SettingValue::Bool(!shown),
                );
            }
            if self
                .input
                .tap(&self.bindings, mindustry::input::Binding::TogglePowerLines)
            {
                let opacity = self.ui.settings.settings.get_int("lasersopacity");
                if opacity == 0 {
                    let preferred = self
                        .ui
                        .settings
                        .settings
                        .get_int_or("preferredlaseropacity", 100);
                    self.ui.settings.settings.put(
                        "lasersopacity",
                        mindustry::arc::settings::SettingValue::Int(preferred),
                    );
                } else {
                    self.ui.settings.settings.put(
                        "preferredlaseropacity",
                        mindustry::arc::settings::SettingValue::Int(opacity),
                    );
                    self.ui.settings.settings.put(
                        "lasersopacity",
                        mindustry::arc::settings::SettingValue::Int(0),
                    );
                }
            }
        }
        // A shortcut can open a dialog in this same update. Keep the later
        // movement/placement phases behind the newly opened modal, while
        // preserving the pre-existing modal state when PlayerList closes.
        scene_has_dialog |= self.ui.has_dialog();
        // ChatFragment's Java update listens to the configurable chat binding
        // every frame, including when the text field is hidden.  The default
        // Enter event is already routed through Ui::input; custom bindings
        // and hidden-chat Enter are handled here.
        let chat_binding = self.bindings.get(mindustry::input::Binding::Chat);
        let default_enter = matches!(
            chat_binding,
            mindustry::input::BindingValue::Key(Key::Enter)
        );
        if self.net.active()
            && !self.ui.menu.visible
            && !scene_has_dialog
            && (!self.native_text_focus() || self.ui.chat.shown)
            && (!self.ui.config.has_keyboard_focus() || self.ui.chat.shown)
            && self
                .input
                .tap(&self.bindings, mindustry::input::Binding::Chat)
            && (!default_enter || !self.ui.chat.shown)
        {
            if let Some(command) = self.ui.chat.toggle() {
                self.dispatch_ui_actions(vec![UiAction::ChatCommand(command)], event_loop);
            }
        }
        self.camera.x = position.x;
        self.camera.y = position.y;
        self.update_native_minimap_input()?;
        let command_view = self.camera.view(size.width, size.height);
        self.desktop_input.update_command_selection(
            &self.input,
            &self.bindings,
            scene_has_field,
            scene_has_dialog,
            &self.logic.world,
            &self.logic.units,
            &self.logic.state,
            &self.ui.settings.settings,
            self.logic.players.player(self.local_player_id).team,
            command_view,
            &mut position,
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis() as i64,
        );
        self.camera.x = position.x;
        self.camera.y = position.y;
        let zoom = self.desktop_input.camera_zoom_amount(
            &self.input,
            &self.bindings,
            self.ui.has_dialog(),
            if self.ui.inventory.has_mouse(self.input.pointer) {
                false
            } else if self.ui.config.has_config_mouse(self.input.pointer) {
                self.ui.config.has_scroll_focus(self.input.pointer)
            } else {
                self.ui.placement.has_scroll_focus(self.input.pointer)
            },
            self.ui.chat.shown,
            self.logic
                .players
                .player(self.local_player_id)
                .is_builder(&self.logic.world, &self.logic.units),
            self.desktop_input
                .handler
                .block
                .as_ref()
                .is_some_and(|block| self.logic.world.resolve_block(block).rotate),
        );
        if zoom != 0.0 {
            self.camera.zoom(zoom);
        }
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        let events = self.with_input_simulation(
            |desktop, input, bindings, config, _, unlock_events, logic, services| {
                let mut frame = mindustry::core::runtime_context::UnitFrameContext {
                    state: &mut logic.state,
                    paths: &mut logic.pathfinder,
                    fog: &mut logic.fog,
                    players: &mut logic.players,
                    effects: &mut logic.effects,
                    spawner: &mut logic.spawner,
                    unit_physics: &mut logic.physics,
                    services,
                };
                desktop.update(
                    input,
                    bindings,
                    mindustry::arc::math::Vec2::new(cursor[0], cursor[1]),
                    mouse_captured,
                    scene_has_field,
                    scene_has_dialog,
                    locked,
                    delta * 60.0,
                    &player,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &visibility,
                    advanced,
                    mindustry::content::Planets::SUN,
                    config,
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
                    if !self.desktop_input.resume_construction(
                        &reference,
                        self.logic.players.player(self.local_player_id),
                        &mut self.logic.world,
                        &mut self.logic.units,
                        &environment,
                    ) {
                        self.with_simulation(|logic, services| {
                            let mut frame = mindustry::core::runtime_context::UnitFrameContext {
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
                    self.ui.inventory.show_for(
                        &self.logic.world,
                        &self.logic.units,
                        id,
                        accessible,
                    );
                }
                mindustry::input::DesktopInputEvent::HideInventory => self.ui.inventory.hide(),
                mindustry::input::DesktopInputEvent::LineConfirmed => {
                    self.fire_native_ui_event(&mut mindustry::game::event_type::LineConfirmEvent)?;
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
        Ok(())
    }
    fn sample_logic_control(&mut self) {
        let control = &mut self.logic.world.processors.client_control;
        control.mobile = self.ui.menu.platform.mobile;
        control.music_playing = self.audio.as_ref().is_some_and(|audio| self.sound.is_playing(audio));
        control.current_music = self.audio.as_ref().and_then(|audio| {
            audio.logic_music_name(&self.logic.state.data, self.sound.current()?)
        });
    }
    fn update_audio(&mut self, delta: f32) {
        self.keep_editor_audio_silent();
        let Some(audio) = &mut self.audio else {
            return;
        };
        let width = self
            .native
            .as_ref()
            .map(|native| native.window.inner_size().width)
            .unwrap_or(self.config.width);
        audio.set_camera(
            self.camera.x,
            self.camera.y,
            width as f32 / self.camera.scale,
        );
        audio.set_sfx_volume(self.ui.settings.settings.get_int("sfxvol"));
        let wave = self.logic.state.wave;
        if self.audio_reset_pending.replace(false) {
            let now_millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64;
            audio.reset_ambient();
            self.sound.reset(audio, now_millis);
        }
        let wave_events = self.audio_wave_events.replace(0);
        for _ in 0..wave_events {
            self.sound
                .on_wave_event(audio, self.logic.state.tick as f32);
        }
        let rule_ambient = self.logic.state.rules.ambient_music.as_mut().map(|list| {
            list.iter_mut()
                .filter_map(|music| music.get(|name| SoundControl::find_music(Some(name), audio)))
                .collect::<Vec<_>>()
        });
        let rule_dark = self.logic.state.rules.dark_music.as_mut().map(|list| {
            list.iter_mut()
                .filter_map(|music| music.get(|name| SoundControl::find_music(Some(name), audio)))
                .collect::<Vec<_>>()
        });
        let boss_spawned = self.logic.state.rules.spawns.iter_mut().any(|group| {
            group.effect == Some(mindustry::content::StatusEffects::BOSS)
                && group.get_spawned(wave - 2) > 0
        });
        let state = &self.logic.state;
        let planet = &self.planets.all[state.get_planet() as usize];
        let ambient = rule_ambient.or_else(|| {
            planet.ambient_music.as_ref().map(|list| {
                list.iter()
                    .filter_map(|name| SoundControl::find_music(Some(name), audio))
                    .collect::<Vec<_>>()
            })
        });
        let dark = rule_dark.or_else(|| {
            planet.dark_music.as_ref().map(|list| {
                list.iter()
                    .filter_map(|name| SoundControl::find_music(Some(name), audio))
                    .collect::<Vec<_>>()
            })
        });
        let core_health = self
            .logic
            .players
            .player(self.local_player_id)
            .core(state, &self.logic.world, &self.logic.units)
            .map(|build| build.healthf());
        let frame = MusicFrame {
            delta: delta * 60.0,
            tick: state.tick as f32,
            now_millis: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            is_game: state.is_game(),
            is_menu: state.is_menu(),
            is_paused: state.is_paused(),
            dialog_shown: self.ui.has_dialog(),
            editor: state.is_editor(),
            editor_shown: state.is_editor(),
            planet_shown: self.ui.planet_dialog.shown,
            menu_music: Some(audio.music_id("menu")),
            editor_music: Some(audio.music_id("editor")),
            planet_launch_music: if self.ui.planet_dialog.shown {
                SoundControl::find_music(
                    Some(
                        &self.planets.all[self.ui.planet_dialog.state.planet as usize].launch_music,
                    ),
                    audio,
                )
                .or_else(|| Some(audio.music_id("launch")))
            } else {
                Some(audio.music_id("launch"))
            },
            disable_music: state.rules.disable_music,
            always_play_music: state.rules.always_play_music
                || self.ui.settings.settings.get_bool("alwaysmusic")
                || planet.always_play_music,
            has_boss: state.boss().is_some(),
            core_health_fraction: core_health,
            wave: state.wave,
            enemies: state.enemies,
            music_volume_percent: self.ui.settings.settings.get_int("musicvol"),
            rule_music_volume: state.rules.music_volume,
            ambient_volume_percent: self.ui.settings.settings.get_int("ambientvol"),
            ambient_music: ambient.as_deref(),
            dark_music: dark.as_deref(),
            boss_music: dark.as_deref(),
        };
        self.sound.update_wave_events(audio, &frame, boss_spawned);
        self.sound.update(audio, &frame);
        for (name, interrupt) in std::mem::take(&mut self.logic.world.processors.music_requests) {
            let music = SoundControl::find_music(Some(&name), audio);
            self.sound.play_music(audio, music, interrupt, &frame);
        }
        audio.sync_world_ambient(
            &self.logic.world,
            &state.env_attrs,
            &self.logic.units,
            state,
            state.is_game(),
            state.is_playing(),
            state.is_paused(),
            &mut self.sound,
        );
        audio.update(delta);
    }
    fn redraw(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let mut captures = Vec::new();
        let mut traces = Vec::new();
        for event in self.inspection.take(self.frames) {
            match event {
                inspection::InspectionEvent::Move(x, y) => {
                    self.pointer_motion(winit::dpi::PhysicalPosition::new(x, y), event_loop)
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
                    let observation = self
                        .native
                        .as_ref()
                        .unwrap()
                        .renderer
                        .inspect_atlas(&name, capture.as_deref().map(Path::new))?;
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
        self.next_frame = if self.fps_cap > 240 {
            now
        } else {
            now + std::time::Duration::from_secs_f64(1.0 / self.fps_cap as f64)
        };
        self.update_native_ui();
        self.sync_native_text_focus();
        if self.native_text_focus() {
            self.ui_input(
                UiInput::TextField(
                    mindustry::arc::scene::ui::text_field::TextFieldInput::Tick {
                        now_millis: native_text::text_clock_millis(),
                    },
                ),
                event_loop,
            );
        }
        self.native_launch
            .act_overlay(delta, self.logic.state.is_menu());
        self.performance_overlay.sync_enabled(
            self.ui
                .settings
                .settings
                .get_bool_or(performance_overlay::SETTING, false),
        );
        self.sync_native_ui_state();
        self.logic.players.player_mut(self.local_player_id).typing = self.ui.chat.shown;
        if self.ui_actions.exit_requested {
            event_loop.exit();
            return Ok(());
        }
        self.update_input(delta, event_loop)?;
        self.sync_native_player_list();
        self.sync_native_modal_pause()?;
        self.update_campaign_building_actions();
        self.update_simulation_with_capture_save(delta)?;
        self.pump_script_events()?;
        self.refresh_fog_discovered_buildings();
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
        self.ui.sync_game(&self.logic.state);
        self.ui.sync_world_size(&self.logic.world);
        self.visual_effects.consume(
            &mut self.logic,
            &mut self.audio,
            &mut self.sound,
            self.camera.x,
            self.camera.y,
            delta * 60.0,
        );
        self.update_audio(delta);
        self.ui.update(delta);
        self.ui.effects.update(self.logic.time.delta);
        self.ui.update_canvas(&self.logic, delta * 60.0);
        self.ui.update_logic_dialog(&self.logic, delta * 60.0);
        self.native_minimap.update_indicators(delta * 60.0);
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
        let mut builder_plan_textures = Vec::new();
        if self.logic.state.is_menu() {
            self.logic.world.processors.cutscene.active = false;
            self.logic.world.processors.cutscene.zoom = -1.0;
        }
        let cutscene = self.logic.world.processors.cutscene;
        self.desktop_input.handler.logic_cutscene = cutscene.active;
        self.desktop_input.handler.logic_cam_pan =
            mindustry::arc::math::Vec2::new(cutscene.pan[0], cutscene.pan[1]);
        self.desktop_input.handler.logic_cam_speed = cutscene.speed;
        self.desktop_input.handler.logic_cutscene_zoom =
            if cutscene.active { cutscene.zoom } else { -1.0 };
        self.desktop_input.handler.logic_hide_hud = cutscene.hide_hud;
        self.ui.hud.logic_hide_hud = cutscene.hide_hud;
        if cutscene.active {
            let scale = self.native.as_ref().unwrap().window.scale_factor() as f32 * self.ui_scale;
            self.camera.target_scale =
                ((1.5 + (6.0 - 1.5) * cutscene.zoom) * scale).clamp(1.5 * scale, 6.0 * scale);
        }
        if self.logic.state.is_game() {
            self.camera.update(delta * 60.0);
        }
        self.update_native_launch(self.logic.time.delta)?;
        let weather_alpha = self.native_launch.renderer.weather_alpha;
        let native_pre = self.native.as_mut().unwrap();
        native_pre
            .renderer
            .sync_planet_meshes(&mut self.planet_renderer)?;
        let size = native_pre.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
        let pixelator = if !self.logic.state.is_menu()
            && self.ui.settings.settings.get_bool("pixelate")
        {
            let ui_scale = native_pre.window.scale_factor() as f32 * self.ui_scale;
            let settings = &self.ui.settings.settings;
            let bounds = if self.desktop_input.handler.logic_cutscene {
                [1.5 * ui_scale, (6.0 * ui_scale + 0.5).floor()]
            } else {
                [
                    1.5 / settings.get_float_or("minzoomingamemultiplier", 1.0) * ui_scale,
                    (6.0 * settings.get_float_or("maxzoomingamemultiplier", 1.0) * ui_scale + 0.5)
                        .floor(),
                ]
            };
            let frame = mindustry::graphics::pixelator::Pixelator::draw_pixelate(
                self.camera.display_view(size.width, size.height),
                self.camera.target_scale,
                bounds,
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
        let lighting = mindustry::graphics::light_renderer::Lighting {
            lighting: self.logic.state.is_game() && self.logic.state.rules.lighting,
            ambient_light: self.logic.state.rules.ambient_light,
            draw_light: self.ui.settings.settings.get_bool("drawlight"),
            enable_light: self.logic.state.is_game() && self.logic.state.rules.lighting,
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
            let mut flyer = mindustry::entities::comp::unit_comp::Unit::new(-1, def, 1);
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
                    &native_pre.renderer,
                    &mut self.draw_list,
                    delta * 60.0,
                );
                UnitRenderer::draw_flying(
                    &flyer,
                    def,
                    &native_pre.renderer,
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
                self.blocks.reload(&self.logic.world, &native_pre.renderer);
                self.map_render_dirty = false;
            }
            let view = world_view;
            self.blocks.lod.update(size.width as f32, view.width);
            self.blocks.laser_opacity =
                self.ui.settings.settings.get_int("lasersopacity") as f32 / 100.0;
            self.blocks.bridge_opacity =
                self.ui.settings.settings.get_int("bridgeopacity") as f32 / 100.0;
            let effects_enabled = self.ui.settings.settings.get_bool("effects");
            let environment_min_scale = if self.desktop_input.handler.logic_cutscene {
                1.5
            } else {
                1.5 / self
                    .ui
                    .settings
                    .settings
                    .get_float_or("minzoomingamemultiplier", 1.0)
            } * native_pre.window.scale_factor() as f32
                * self.ui_scale;
            native_pre.renderer.append_environment(
                self.logic.state.rules.env,
                self.logic.state.rules.fog,
                [
                    self.logic.world.unit_width(),
                    self.logic.world.unit_height(),
                ],
                mindustry::type_::weather::render::WeatherView {
                    camera: view,
                    screen_width: size.width as f32,
                    screen_height: size.height as f32,
                    min_scale: environment_min_scale,
                    time: self.logic.world.time,
                },
                &mut self.draw_list,
            );
            native_pre
                .renderer
                .begin_logic_payload_frame(&self.logic.world, &self.logic.units);
            let payload_lod = self.blocks.lod;
            let payload_ui_scale = native_pre.window.scale_factor() as f32 * self.ui_scale;
            self.draw_list.begin_part_effects(
                self.logic.world.time,
                self.logic.time.delta,
                self.logic.state.is_paused(),
            );
            let block_draw = self.blocks.draw_world_fog(
                &mut self.logic.world,
                &mut self.logic.units,
                &mut native_pre.renderer,
                view,
                &mut self.draw_list,
                &self.logic.fog,
                &self.logic.state.rules,
                self.logic.player_team,
                self.logic.state.is_campaign(),
                delta * 60.0,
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
                    )
                },
                &mut |world, units, renderer, random, draw| {
                    let time = world.time;
                    native_payload_draw::draw_holders(
                        world,
                        units,
                        &self.logic.state,
                        time,
                        self.logic.time.delta,
                        renderer,
                        &payload_lod,
                        random,
                        &self.ui.settings.settings,
                        &self.ui.bundle,
                        payload_ui_scale,
                        [size.width, size.height],
                        draw,
                    )
                },
            );
            self.draw_list.end_part_effects();
            block_draw?;
            self.visual_effects.emit_parts(
                &mut self.draw_list,
                &mut self.logic,
                view,
                effects_enabled,
            );
            let mut defense = std::mem::take(&mut self.logic.world.defense);
            defense.draw(
                &mut self.logic.world,
                delta * 60.0,
                self.logic.state.is_paused(),
                true,
                |name| RegionSource::region(&native_pre.renderer, name),
                |team| Team::get(team as i32).color,
                &mut self.draw_list,
            );
            self.logic.world.defense = defense;
            if !self.ui.settings.settings.get_bool("hidedisplays") {
                native_pre.renderer.process_displays(
                    &mut self.logic.world,
                    &mut self.logic.units,
                    &self.blocks.logic_draw_requests,
                    size.width,
                    size.height,
                )?;
            }
            native_pre.renderer.draw_displays(
                &mut self.logic.world,
                &mut self.logic.units,
                &self.blocks.logic_draw_requests,
                &mut self.draw_list,
                !self.ui.settings.settings.get_bool("hidedisplays"),
            );
            // Marker texture references may point at an off-screen Canvas or
            // LogicDisplay.  Resolve and update those owners before world,
            // light and minimap marker streams are built.
            native_pre.renderer.prepare_marker_textures(
                &self.logic.state.rules,
                &self.logic.state.markers,
                &mut self.logic.world,
                &mut self.logic.units,
            )?;
            let command_white = RegionSource::region(&native_pre.renderer, "white");
            let command_block_select = RegionSource::region(&native_pre.renderer, "block-select");
            let command_download = native_pre.renderer.icon_region("download");
            let command_upload = native_pre.renderer.icon_region("upload");
            mindustry::input::command_selection_render::draw_commanded(
                &mut self.draw_list,
                &self.desktop_input.handler,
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
            let draw_ui_scale = native_pre.window.scale_factor() as f32 * self.ui_scale;
            native_draw_group::draw_entities(
                &mut self.logic,
                &mut self.visual_effects,
                &mut native_pre.renderer,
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
                weather_alpha,
            )?;
            builder_plan_textures = native_builder_plan::draw_building_plans(
                &self.logic,
                &self.desktop_input.handler,
                self.local_player_id,
                &mut native_pre.renderer,
                mindustry::graphics::schematic_renderer::PlanRenderOptions {
                    player_team: Some(self.logic.player_team),
                    bridge_opacity: self.blocks.bridge_opacity,
                    laser_opacity: self.blocks.laser_opacity,
                    lod: self.blocks.lod,
                },
                &mut self.draw_list,
            )?;
            if self.ui.settings.settings.get_bool("drawhitboxes") {
                self.debug_collision_renderer.draw(
                    &self.logic.world,
                    &mut self.logic.units,
                    &self.logic.combat,
                    &self.logic.state.rules,
                    self.logic.state.is_editor(),
                    view,
                    &mut self.draw_list,
                );
            }
            native_draw_group::draw_objective_markers(
                &mut self.logic,
                &native_pre.renderer,
                &self.planets.all,
                &self.sector_presets.all,
                &mut self.draw_list,
                self.camera.scale,
            );
            if self.desktop_input.mode != mindustry::input::PlaceMode::Placing
                && !self
                    .logic
                    .players
                    .player(self.local_player_id)
                    .dead(&self.logic.world, &self.logic.units)
                && self
                    .logic
                    .players
                    .player(self.local_player_id)
                    .is_builder(&self.logic.world, &self.logic.units)
            {
                if let Some(reference) = &self.desktop_input.handler.block {
                    let world = &self.logic.world;
                    let block = world.resolve_block(reference);
                    let team = self.logic.players.player(self.local_player_id).team;
                    let (x, y) = (self.desktop_input.cursor_x, self.desktop_input.cursor_y);
                    let production = world.production.blocks.get(&reference.object_id()).map(|config| {
                        let rotation = if !block.rotate && block.lock_rotation {
                            0
                        } else {
                            self.desktop_input.handler.rotation
                        };
                        let visibility = self.logic.build_visibility();
                        let environment = mindustry::world::build::BuildEnvironment {
                            state: &self.logic.state,
                            fog: &self.logic.fog,
                            visibility: &visibility,
                            advanced_launch_pad_unlocked: self.logic.advanced_launch_pad_unlocked(),
                            sun_id: mindustry::content::Planets::SUN,
                        };
                        let valid = self.desktop_input.handler.valid_place(
                            &environment.context(world, &self.logic.units),
                            self.logic.players.player(self.local_player_id),
                            x,
                            y,
                            reference,
                            rotation,
                            false,
                        );
                        (config, rotation, valid)
                    });
                    let access = mindustry::entities::UnitCombatAccess::new(&mut self.logic.units);
                    self.draw_list.z = mindustry::graphics::Layer::PLANS;
                    let logistics = world
                        .logistics
                        .definitions
                        .get(&reference.object_id())
                        .map(|definition| definition.borrow());
                    let direction_bridge = logistics
                        .as_deref()
                        .and_then(|definition| definition.direction_bridge());
                    let item_bridge = logistics
                        .as_deref()
                        .and_then(|definition| definition.item_bridge());
                    let mass_driver = match logistics.as_deref() {
                        Some(
                            mindustry::world::blocks::distribution::runtime::LogisticsBlock::MassDriver(
                                config,
                            ),
                        ) => Some(config),
                        _ => None,
                    };
                    let defense = world
                        .defense
                        .blocks
                        .get(&reference.object_id())
                        .map(|definition| definition.borrow());
                    if let Some((config, rotation, valid)) = production {
                        let fonts = native_pre.renderer.font_metrics();
                        mindustry::world::blocks::production::ProductionPlacement {
                            world,
                            block,
                            x,
                            y,
                            rotation,
                            valid,
                            bundle: &self.ui.bundle,
                            pixelate: pixelator.is_some(),
                            measure: &|text| fonts.glyph_layout_metrics(
                                mindustry::graphics::draw::FontKind::Outline,
                                text,
                                0.25 / draw_ui_scale,
                            ),
                        }
                        .draw_place(
                            &config.borrow(),
                            &native_pre.renderer,
                            &mut self.draw_list,
                            |draw| {
                                mindustry::world::blocks::power::beam_placement::draw_potential_links(
                                    world,
                                    &access,
                                    block,
                                    team,
                                    x,
                                    y,
                                    self.blocks.laser_opacity,
                                    &native_pre.renderer,
                                    &self.blocks.lod,
                                    draw,
                                );
                            },
                        );
                    } else if let Some(
                        mindustry::world::blocks::distribution::runtime::LogisticsBlock::BeamNode(
                            config,
                        ),
                    ) = logistics.as_deref()
                    {
                        mindustry::world::blocks::power::beam_placement::draw_place(
                            world,
                            &access,
                            block,
                            config.range,
                            team,
                            x,
                            y,
                            &mut self.draw_list,
                        );
                    } else if let Some(config) = logistics.as_deref().and_then(
                        mindustry::world::blocks::distribution::runtime::LogisticsBlock::power_node,
                    ) {
                        config.draw_place(
                            world,
                            &access,
                            block,
                            team,
                            x,
                            y,
                            self.blocks.laser_opacity,
                            &native_pre.renderer,
                            &self.blocks.lod,
                            &mut self.draw_list,
                        );
                    } else if let Some(config) = world.defense.base_turret_config(reference) {
                        mindustry::world::blocks::power::beam_placement::draw_potential_links(
                            world,
                            &access,
                            block,
                            team,
                            x,
                            y,
                            self.blocks.laser_opacity,
                            &native_pre.renderer,
                            &self.blocks.lod,
                            &mut self.draw_list,
                        );
                        world.defense.draw_base_turret_place(
                            &config, block, x, y, self.logic.state.rules.fog, &mut self.draw_list,
                        );
                    } else if let Some(
                        mindustry::world::blocks::defense::runtime::DefenseBlock::RepairTurret(
                            config,
                        ),
                    ) = defense.as_deref()
                    {
                        mindustry::world::blocks::power::beam_placement::draw_potential_links(
                            world,
                            &access,
                            block,
                            team,
                            x,
                            y,
                            self.blocks.laser_opacity,
                            &native_pre.renderer,
                            &self.blocks.lod,
                            &mut self.draw_list,
                        );
                        config.draw_place(block, x, y, &mut self.draw_list);
                    } else if block.subclass.is_none()
                        || direction_bridge.is_some()
                        || item_bridge.is_some()
                        || mass_driver.is_some()
                        || logistics
                            .as_deref()
                            .is_some_and(|definition| definition.power_generator().is_some())
                    {
                        mindustry::world::blocks::power::beam_placement::draw_potential_links(
                            world,
                            &access,
                            block,
                            team,
                            x,
                            y,
                            self.blocks.laser_opacity,
                            &native_pre.renderer,
                            &self.blocks.lod,
                            &mut self.draw_list,
                        );
                        if let Some(bridge) = direction_bridge {
                            let rotation = if !block.rotate && block.lock_rotation {
                                0
                            } else {
                                self.desktop_input.handler.rotation
                            };
                            bridge.draw_place(
                                world,
                                block,
                                team,
                                x,
                                y,
                                rotation,
                                true,
                                &mut self.draw_list,
                            );
                        } else if let Some(bridge) = item_bridge {
                            bridge.draw_place(
                                world,
                                &access,
                                block,
                                x,
                                y,
                                &native_pre.renderer,
                                &mut self.draw_list,
                            );
                        } else if let Some(config) = mass_driver {
                            let selected = self.ui.config.is_shown().then(|| {
                                let reference = self.ui.config.selected_reference().unwrap();
                                world.resolve_building_ref(&access, reference, None)
                            });
                            config.draw_place(
                                block,
                                x,
                                y,
                                selected,
                                world.time,
                                &mut self.draw_list,
                            );
                        }
                    }
                }
            }
            drop(native_pre);
            self.append_native_power_configuration();
            let command_cursor =
                self.camera
                    .world_point(self.input.pointer, size.width, size.height);
            self.draw_list.z = mindustry::graphics::Layer::OVERLAY_UI;
            mindustry::input::command_selection_render::draw_unit_selection(
                &mut self.draw_list,
                &self.desktop_input.handler,
                &self.logic.world,
                &self.logic.units,
                self.logic.players.player(self.local_player_id).team,
                &self.logic.state.rules,
                mindustry::arc::math::Vec2::new(command_cursor[0], command_cursor[1]),
                self.logic.world.time,
            );
            self.append_native_item_selection();
            self.append_native_launch();
            // Weather callbacks are deferred in world command order. Resolve
            // them before the camera projection so their generated world-space
            // primitives receive the same projection as every other command.
            let native = self.native.as_mut().unwrap();
            native.renderer.resolve_weather_requests(
                &self.logic.world,
                &self.logic.weather,
                &self.file_tree,
                mindustry::type_::weather::render::WeatherView {
                    camera: world_view,
                    screen_width: size.width as f32,
                    screen_height: size.height as f32,
                    min_scale: (if self.desktop_input.handler.logic_cutscene {
                        1.5
                    } else {
                        1.5 / self
                            .ui
                            .settings
                            .settings
                            .get_float_or("minzoomingamemultiplier", 1.0)
                    }) * native.window.scale_factor() as f32
                        * self.ui_scale,
                    time: self.logic.world.time,
                },
                weather_alpha,
                &mut self.draw_list,
            )?;
            // FloorRenderer's queued underwater callbacks execute once per
            // visible liquid cache layer.  Expand them only after all entity
            // commands have been registered, preserving Java's deferred
            // drawLayer ordering before projection/sort.
            self.blocks.floor.expand_underwater(&mut self.draw_list);
            if pixelator.is_some() {
                self.camera
                    .project_view(&mut self.draw_list, size.width, size.height, world_view);
            } else {
                self.camera
                    .project(&mut self.draw_list, size.width, size.height);
            }
        }
        let native = self.native.as_mut().unwrap();
        if self.logic.state.is_game() {
            native_draw_group::draw_objective_lights(
                &mut self.logic,
                &native.renderer,
                &self.planets.all,
                &self.sector_presets.all,
                &mut self.lights,
                &lighting,
                self.camera.scale,
            );
            native
                .renderer
                .draw_logic_lights(&self.logic.world, &mut self.draw_list);
            let ids: Vec<_> = self.logic.world.buildings.keys().copied().collect();
            for id in ids {
                mindustry::world::blocks::distribution::runtime::LogisticsRuntime::draw_reactor_light(
                    &mut self.logic.world,id,delta*60.0,&native.renderer,&mut self.draw_list,&mut self.lights,&lighting,&self.blocks.lod,
                );
                mindustry::world::blocks::distribution::runtime::LogisticsRuntime::draw_campaign_light(
                    &self.logic.world, &self.logic.world.buildings[&id], &mut self.draw_list,
                );
            }
        }
        for request in &self.draw_list.lights {
            self.lights.enqueue(&lighting, request);
        }
        for building in self.logic.world.buildings.values() {
            self.logic.world.production.draw_light(
                &self.logic.world,
                building,
                &native.renderer,
                &mut self.lights,
                &lighting,
                &self.blocks.lod,
            );
        }
        let light_frame = if lighting.enabled() {
            self.lights.take_frame(&lighting)
        } else {
            self.lights.clear();
            None
        };
        native.renderer.prepare_light(
            light_frame,
            world_view,
            size.width,
            size.height,
            lighting.ambient_light,
        )?;
        // World commands now retain the snapped projection. Pixelator's native
        // blit executes at Layer.end; UI command generation uses the restored
        // actual camera, as UI.draw follows Renderer.draw in the original loop.
        if let Some(frame) = &pixelator {
            self.camera.x = frame.previous_position[0];
            self.camera.y = frame.previous_position[1];
            self.camera.target_scale = frame.previous_scale;
        }
        let planet_presented = self.draw_context_ui(delta * 60.0)?;
        let native = self.native.as_mut().unwrap();
        let fog = if self.logic.state.is_game() && self.logic.state.rules.fog {
            self.fog_renderer.prepare(
                &self.logic.world,
                &self.logic.units,
                &self.logic.fog,
                &self.logic.state.rules,
                self.logic.player_team,
            )
        } else {
            None
        };
        if !planet_presented {
            native.renderer.set_surface_frame(
                [
                    world_view.x,
                    world_view.y,
                    world_view.width,
                    world_view.height,
                ],
                self.logic.time.time,
            );
            native
                .renderer
                .set_surface_animation(self.ui.settings.settings.get_bool("animatedwater"));
            native.renderer.draw_world(
                &mut self.draw_list,
                size.width,
                size.height,
                fog.as_ref().map(|frame| (frame, world_view)),
                pixelator.as_ref().map(|frame| frame.buffer_size),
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
        self.run_native_app_tasks()?;
        let native = self.native.as_ref().unwrap();
        native.surface.swap_buffers(&native.context)?;
        self.input.end_frame();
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
                    .map(|item| (&item.name, items.get(item.id)))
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
                    self.logic
                        .world
                        .resolve_block(&building.block)
                        .name
                        .as_str(),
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
            .map(|unit| (unit.x, unit.y, unit.stack));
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
                    unit.type_id,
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
            self.desktop_input.handler.block,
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
                Some(LogisticsState::ItemSource(state)) => Some((state.output_item, state.counter)),
                _ => None,
            };
            let source_liquid = match state {
                Some(LogisticsState::LiquidSource(state)) => Some(state.source),
                _ => None,
            };
            let conveyor = match state {
                Some(LogisticsState::Conveyor(state)) => Some((
                    &state.ids[..state.len],
                    &state.xs[..state.len],
                    &state.ys[..state.len],
                )),
                _ => None,
            };
            let void_flow = match state {
                Some(LogisticsState::ItemVoid(state)) => Some((
                    state.flow_items.total(),
                    self.logic
                        .world
                        .items
                        .iter()
                        .map(|item| {
                            (
                                item.id,
                                state.flow_items.has_flow_item(item.id),
                                state.flow_items.get_flow_rate(item.id),
                            )
                        })
                        .collect::<Vec<_>>(),
                )),
                _ => None,
            };
            if building.items.is_some()
                || building.liquids.is_some()
                || source_item.is_some()
                || source_liquid.is_some()
                || conveyor.is_some()
                || void_flow.is_some()
            {
                let items = building.items.as_ref().map(|module| {
                    (
                        module.total(),
                        self.logic
                            .world
                            .items
                            .iter()
                            .filter_map(|item| {
                                let amount = module.get(item.id);
                                (amount != 0).then_some((item.id, item.name.as_str(), amount))
                            })
                            .collect::<Vec<_>>(),
                    )
                });
                let liquids = building.liquids.as_ref().map(|module| {
                    (
                        module.current(),
                        module.sum(|_, amount| amount),
                        self.logic
                            .world
                            .liquids
                            .iter()
                            .filter_map(|liquid| {
                                let amount = module.get(liquid.id);
                                (amount != 0.0).then_some((liquid.id, liquid.name.as_str(), amount))
                            })
                            .collect::<Vec<_>>(),
                    )
                });
                let liquid_flow = building.liquids.as_ref().map(|module| {
                    self.logic
                        .world
                        .liquids
                        .iter()
                        .map(|liquid| {
                            (
                                liquid.id,
                                liquid.name.as_str(),
                                module.has_flow_liquid(liquid.id),
                                module.get_flow_rate(liquid.id),
                            )
                        })
                        .collect::<Vec<_>>()
                });
                eprintln!(
                    "[BuildingTrace] label={label:?} frame={} object={} id={} tile=({}, {}) block={:?} enabled={} items={items:?} liquids={liquids:?} item_source={source_item:?} liquid_source={source_liquid:?} conveyor={conveyor:?} item_void_flow={void_flow:?} liquid_flow={liquid_flow:?}",
                    self.frames,
                    reference.object_id(),
                    building.id,
                    building.tile_x(),
                    building.tile_y(),
                    self.logic.world.resolve_block(&building.block).name,
                    building.enabled,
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
            self.ui.content_info.content_name(&self.logic.world),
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

impl ApplicationHandler for Application {
    // ClientLauncher creates and drives the real loading context before handing
    // this completed application to the ordinary event handler.
    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}
    fn suspended(&mut self, _event_loop: &ActiveEventLoop) {
        self.native.take();
    }
    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        window_id: WindowId,
        event: WindowEvent,
    ) {
        if self.native.as_ref().map(|n| n.window.id()) != Some(window_id) {
            return;
        }
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                if size.width != 0 && size.height != 0 {
                    let native = self.native.as_mut().unwrap();
                    native.surface.resize(
                        &native.context,
                        NonZeroU32::new(size.width).unwrap(),
                        NonZeroU32::new(size.height).unwrap(),
                    );
                    let scale = native.window.scale_factor() as f32 * self.ui_scale;
                    self.ui.resize(size.width as f32, size.height as f32, scale);
                    drop(native);
                    if let Err(error) =
                        self.fire_native_ui_event(&mut mindustry::game::event_type::ResizeEvent)
                    {
                        self.fail(event_loop, error);
                    }
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let size = self.native.as_ref().unwrap().window.inner_size();
                self.ui.resize(
                    size.width as f32,
                    size.height as f32,
                    scale_factor as f32 * self.ui_scale,
                );
                if let Err(error) =
                    self.fire_native_ui_event(&mut mindustry::game::event_type::ResizeEvent)
                {
                    self.fail(event_loop, error);
                }
            }
            WindowEvent::CursorMoved { position, .. } => self.pointer_motion(position, event_loop),
            WindowEvent::CursorLeft { .. } => self.leave_native_tooltips(),
            WindowEvent::Touch(touch) => {
                self.touch_native_tooltips(&touch);
                match self.touch_native_minimap(&touch) {
                    Ok(true) => {}
                    Ok(false) => self.touch_pointer_input(&touch, event_loop),
                    Err(error) => self.fail(event_loop, error),
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.pointer_button(state, button, event_loop)
            }
            WindowEvent::MouseWheel { delta, .. } => self.pointer_scroll(delta, event_loop),
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    self.physical_key(
                        code,
                        event.state,
                        event.repeat,
                        event.text.as_deref(),
                        event_loop,
                    );
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.native_text_modifiers = modifiers.state();
                if self.native_text_focus() {
                    self.ui_input(
                        UiInput::TextField(
                            mindustry::arc::scene::ui::text_field::TextFieldInput::Modifiers(
                                self.text_modifiers(),
                            ),
                        ),
                        event_loop,
                    );
                }
            }
            WindowEvent::Focused(false) => {
                self.leave_native_tooltips();
                self.ui.editor.set_pick_shortcut(false);
                self.touch_pointer = None;
                if self.native_text_focus() {
                    use mindustry::arc::scene::ui::text_field::TextFieldInput;
                    self.ui_input(
                        UiInput::TextField(TextFieldInput::NativeFocusLost),
                        event_loop,
                    );
                }
                self.native_text_modifiers = winit::keyboard::ModifiersState::empty();
                self.input.release_all();
            }
            WindowEvent::Ime(event) => {
                use mindustry::arc::scene::ui::text_field::TextFieldInput;
                match event {
                    winit::event::Ime::Preedit(text, cursor) if self.native_text_focus() => {
                        // Winit supplies UTF-8 byte offsets; Arc fields use Java char offsets.
                        let cursor = cursor.map(|(start, end)| {
                            (
                                text[..start].encode_utf16().count(),
                                text[..end].encode_utf16().count(),
                            )
                        });
                        self.ui_input(
                            UiInput::TextField(TextFieldInput::ImePreedit { text, cursor }),
                            event_loop,
                        );
                    }
                    winit::event::Ime::Commit(text) => {
                        let event = if self.native_text_focus() {
                            UiInput::TextField(TextFieldInput::ImeCommit(text))
                        } else {
                            UiInput::Text(text)
                        };
                        self.ui_input(event, event_loop);
                    }
                    winit::event::Ime::Disabled if self.native_text_focus() => {
                        self.ui_input(UiInput::TextField(TextFieldInput::ImeCancel), event_loop);
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(error) = self.redraw(event_loop) {
                    self.fail(event_loop, error);
                }
            }
            _ => {}
        }
    }
    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // Windows does not dispatch WM_PAINT for an invisible window. Inspection
        // uses the same render path explicitly, without changing visible-window timing.
        if !self.config.visible && self.native.is_some() && Instant::now() >= self.next_frame {
            if let Err(error) = self.redraw(event_loop) {
                self.fail(event_loop, error);
                return;
            }
        }
        if let Some(native) = &self.native {
            if Instant::now() >= self.next_frame {
                native.window.request_redraw();
            }
            event_loop.set_control_flow(if self.fps_cap > 240 {
                ControlFlow::Poll
            } else {
                ControlFlow::WaitUntil(self.next_frame)
            });
        }
    }
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        if self.error.is_none() {
            if let Err(error) = mindustry::entities::application_tasks::finish_launch(
                &mut self.ui.settings.settings,
                &self.launch_id_file,
                &Version::custom(),
            ) {
                self.error = Some(error.to_string());
            }
        }
        if let Err(error) = self.ui.settings.settings.force_save() {
            self.error = Some(error.to_string());
        }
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
        KeyCode::KeyK => Key::K,
        KeyCode::KeyL => Key::L,
        KeyCode::KeyJ => Key::J,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyO => Key::O,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyT => Key::T,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyW => Key::W,
        KeyCode::KeyX => Key::X,
        KeyCode::KeyZ => Key::Z,
        KeyCode::KeyU => Key::U,
        KeyCode::KeyY => Key::Y,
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
        KeyCode::F1 => Key::F1,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F8 => Key::F8,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::ShiftLeft => Key::ShiftLeft,
        KeyCode::ShiftRight => Key::ShiftRight,
        KeyCode::ControlLeft => Key::ControlLeft,
        KeyCode::ControlRight => Key::ControlRight,
        KeyCode::AltLeft => Key::AltLeft,
        KeyCode::AltRight => Key::AltRight,
        KeyCode::Escape => Key::Escape,
        KeyCode::Space => Key::Space,
        KeyCode::Tab => Key::Tab,
        KeyCode::Enter => Key::Enter,
        _ => return None,
    })
}
fn open_url(uri: &str) -> Result<(), Box<dyn Error>> {
    #[cfg(target_os = "windows")]
    {
        std::process::Command::new("explorer.exe")
            .arg(uri)
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(uri).spawn()?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(uri).spawn()?;
    }
    Ok(())
}

fn map_files(directory: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut files = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            files.extend(map_files(&path)?);
        } else if path.extension().and_then(|s| s.to_str()) == Some("msav") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn system_locale() -> String {
    #[cfg(target_os = "windows")]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn GetUserDefaultLocaleName(name: *mut u16, length: i32) -> i32;
        }
        let mut name = [0u16; 85];
        let length = unsafe { GetUserDefaultLocaleName(name.as_mut_ptr(), name.len() as i32) };
        String::from_utf16(&name[..(length - 1) as usize])
            .unwrap()
            .replace('-', "_")
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::env::var("LANG")
            .unwrap_or_else(|_| "en".into())
            .split('.')
            .next()
            .unwrap()
            .replace('-', "_")
    }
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
            world.get_darkness_sector(x, y, rules, &planet.sectors[key.id as usize], planet)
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

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|arg| arg == "--help") {
        println!(
            "Mindustry Rust native desktop\n\n--assets <directory>  Official staged assets (default: assets beside executable; development fallback: target/assets)\n--locale <code>       Bundle locale\n-width <pixels> -height <pixels> -maximized <true|false>\n-gl <major.minor> -coreGl -compatibilityGl -antialias\n--hidden --frames <count> --capture <png>  Render inspection\n--capture-loading <directory>  Observe real loading frames (PNG + task JSON)"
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
