// Source: desktop/src/mindustry/desktop/DesktopLauncher.java
// Source: core/src/mindustry/ClientLauncher.java
mod audio_backend;
mod camera;
mod construct_gpu;
mod desktop_launcher;
mod effects;
mod fog_gpu;
mod font;
mod inspection;
mod light_gpu;
mod renderer;

use audio_backend::NativeAudio;
use camera::Camera;
use desktop_launcher::DesktopConfig;
use glutin::{
    config::{ConfigTemplateBuilder, GlConfig},
    context::{
        ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext,
        Version as GlVersion,
    },
    display::GetGlDisplay,
    prelude::*,
    surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface},
};
use glutin_winit::DisplayBuilder;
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
use raw_window_handle::HasWindowHandle;
use renderer::Renderer;
use std::{
    error::Error,
    ffi::CString,
    fs,
    num::NonZeroU32,
    path::{Path, PathBuf},
    time::Instant,
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Icon, Window, WindowId},
};

struct NativeWindow {
    renderer: Renderer,
    context: PossiblyCurrentContext,
    surface: Surface<WindowSurface>,
    window: Window,
}
struct Application {
    config: DesktopConfig,
    ui: Ui,
    native: Option<NativeWindow>,
    input: InputState,
    last_frame: Instant,
    frames: u64,
    draw_list: DrawList,
    error: Option<String>,
    pending_actions: Vec<UiAction>,
    logic: Logic,
    content: ContentRegistry,
    waves: Waves,
    blocks: BlockRenderer,
    camera: Camera,
    map_render_dirty: bool,
    audio: Option<NativeAudio>,
    sound: SoundControl,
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
    unlock_events: Vec<mindustry::ctype::ContentKey>,
    inspection: inspection::Inspection,
    visual_effects: effects::VisualEffects,
}

impl Application {
    fn new(config: DesktopConfig) -> Result<Self, Box<dyn Error>> {
        let bundle = Bundle::parse(&fs::read_to_string(
            config.assets.join("bundles/bundle.properties"),
        )?)?;
        let mut ui = Ui::new(bundle, Version::custom().combined());
        ui.settings.settings.set_app_name("MindustryRust");
        if let Some(directory) = &config.data_directory {
            ui.settings.settings.set_data_directory(directory);
        }
        ui.settings.settings.load()?;
        let system_locale = system_locale();
        let locale = config
            .locale
            .clone()
            .or_else(|| {
                ui.settings
                    .settings
                    .get_string("locale")
                    .filter(|locale| *locale != "default")
                    .map(str::to_owned)
            })
            .unwrap_or_else(|| system_locale.clone());
        let settings = ui.settings.settings;
        let mut bundle = ui.bundle;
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
                bundle.overlay(&fs::read_to_string(path)?)?;
            }
        }
        let mut ui = Ui::new(bundle, Version::custom().combined());
        ui.settings.settings = settings;
        ui.system_locale = system_locale;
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
        ui.language.set_locales(locales);
        ui.settings.loaded();
        ui.load_persistent_ui();
        let ui_scale = ui.settings.settings.get_int("uiscale") as f32 / 100.0;
        let fps_cap = ui.settings.settings.get_int("fpscap");
        ui.set_contributors(&fs::read_to_string(config.assets.join("contributors"))?);
        let mut loader = ContentLoader::new();
        let (world, statuses) = loader.create_base_content()?;
        let mut maps = Vec::new();
        for path in map_files(&config.assets.join("maps"))? {
            maps.push(mindustry::io::map_io::read_map_info(
                &path,
                &world,
                &loader.registry,
            )?);
        }
        ui.set_maps(maps);
        let mut logic = Logic::new(world, statuses);
        let seed = logic.world.rng.next_long();
        let menu_renderer = MenuRenderer::generate(
            &mut logic.world,
            &mut mindustry::arc::math::Rand::new(seed),
            false,
        );
        let audio = if config.audio {
            Some(NativeAudio::new(&config.assets)?)
        } else {
            None
        };
        let mut sound = SoundControl::default();
        if let Some(audio) = &audio {
            sound.reload(|name| audio.music_id(name));
        }
        logic.weather.definitions = loader.weather_defs;
        mindustry::content::Bullets::load(&mut logic.combat);
        let units = mindustry::content::UnitTypes::load(&loader.registry, &mut logic.combat);
        mindustry::content::Blocks::load_turrets(&mut logic.world, &mut logic.combat);
        logic.units.unit_types = units
            .all
            .into_iter()
            .map(|unit| (unit.id, std::sync::Arc::new(unit)))
            .collect();
        let inspection = if let Some(path) = &config.input_script {
            inspection::Inspection::read(path)?
        } else {
            inspection::Inspection::default()
        };
        let local_player_id = logic.players.create();
        logic.players.player_mut(local_player_id).local = true;
        let visual_effects = effects::VisualEffects::new(&mut logic);
        let application = Self {
            config,
            ui,
            native: None,
            input: InputState::default(),
            last_frame: Instant::now(),
            frames: 0,
            draw_list: DrawList::new(),
            error: None,
            pending_actions: Vec::new(),
            logic,
            content: loader.registry,
            waves: Waves::default(),
            blocks: BlockRenderer::new(),
            camera: Camera::default(),
            map_render_dirty: false,
            audio,
            sound,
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
            unlock_events: Vec::new(),
            inspection,
            visual_effects,
        };
        Ok(application)
    }
    fn create_window(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let icon = image::open(self.config.assets.join("icons/icon.png"))?.into_rgba8();
        let icon = Icon::from_rgba(icon.as_raw().clone(), icon.width(), icon.height())?;
        let attributes = Window::default_attributes()
            .with_title("Mindustry")
            .with_inner_size(LogicalSize::new(self.config.width, self.config.height))
            .with_maximized(self.config.maximized)
            .with_visible(self.config.visible)
            .with_window_icon(Some(icon));
        let mut template = ConfigTemplateBuilder::new().with_alpha_size(8);
        if self.config.samples != 0 {
            template = template.with_multisampling(self.config.samples);
        }
        let (window, config) = DisplayBuilder::new()
            .with_window_attributes(Some(attributes))
            .build(event_loop, template, |configs| {
                configs
                    .max_by_key(|config| config.num_samples())
                    .expect("OpenGL configuration")
            })?;
        let window = window.expect("DisplayBuilder was given window attributes");
        let raw = window.window_handle()?.as_raw();
        let display = config.display();
        let attributes = ContextAttributesBuilder::new()
            .with_profile(if self.config.core_profile {
                GlProfile::Core
            } else {
                GlProfile::Compatibility
            })
            .with_context_api(ContextApi::OpenGl(Some(GlVersion::new(
                self.config.gl.0,
                self.config.gl.1,
            ))))
            .build(Some(raw));
        let context = unsafe { display.create_context(&config, &attributes)? };
        let size = window.inner_size();
        let surface_attributes = SurfaceAttributesBuilder::<WindowSurface>::new().build(
            raw,
            NonZeroU32::new(size.width).unwrap(),
            NonZeroU32::new(size.height).unwrap(),
        );
        let surface = unsafe { display.create_window_surface(&config, &surface_attributes)? };
        let context = context.make_current(&surface)?;
        surface.set_swap_interval(
            &context,
            if self.ui.settings.settings.get_bool("vsync") {
                SwapInterval::Wait(NonZeroU32::new(1).unwrap())
            } else {
                SwapInterval::DontWait
            },
        )?;
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                display.get_proc_address(&CString::new(name).unwrap())
            })
        };
        let mut renderer = Renderer::new(gl, &self.config.assets)?;
        renderer.prepare_units(&mut self.logic.units.unit_types)?;
        for item in &mut self.logic.world.items {
            item.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            item.load_icon(&renderer);
        }
        for liquid in &mut self.logic.world.liquids {
            liquid.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            liquid.load_icon(&renderer);
        }
        for block in &mut self.logic.world.blocks {
            block.load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
            block.load_icon(&renderer);
        }
        for unit in self.logic.units.unit_types.values_mut() {
            std::sync::Arc::get_mut(unit)
                .expect("Unit initialization owns its content")
                .load_services(&self.ui.bundle, Some(&self.ui.settings.settings));
        }
        mindustry::world::blocks::production::runtime::ProductionRuntime::load(
            &mut self.logic.world,
            &renderer,
        );
        mindustry::world::blocks::defense::turrets::runtime::TurretRuntime::load_drawers(
            &mut self.logic.world,
            &renderer,
        );
        for missing in renderer.prepare_blocks(&mut self.logic.world)? {
            eprintln!("[Icons] {missing}");
        }
        let (advance, line_height, glyphs) = renderer.logic_font_metrics();
        self.logic
            .world
            .processors
            .set_logic_font(advance, line_height, glyphs);
        renderer.prepare_world(&self.logic.world)?;
        renderer.register_rgba(
            MenuRenderer::SHADOW_REGION,
            self.menu_renderer.width as u32,
            self.menu_renderer.height as u32,
            &self.menu_renderer.shadow_pixels,
        )?;
        self.menu_renderer.cache(&self.logic.world, &renderer);
        self.ui.resize(
            size.width as f32,
            size.height as f32,
            window.scale_factor() as f32 * self.ui_scale,
        );
        self.native = Some(NativeWindow {
            renderer,
            context,
            surface,
            window,
        });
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
        self.last_frame = Instant::now();
        Ok(())
    }
    fn pointer_motion(
        &mut self,
        position: winit::dpi::PhysicalPosition<f64>,
        event_loop: &ActiveEventLoop,
    ) {
        let height = self.native.as_ref().unwrap().window.inner_size().height;
        let previous = self.input.pointer;
        self.input.pointer = [position.x as f32, height as f32 - position.y as f32];
        if self.logic.state.is_game() && self.input.pressed(Key::MouseForward) {
            self.camera.x -= (self.input.pointer[0] - previous[0]) / self.camera.scale;
            self.camera.y -= (self.input.pointer[1] - previous[1]) / self.camera.scale;
        }
        self.ui_input(
            UiInput::PointerMoved {
                x: self.input.pointer[0],
                y: self.input.pointer[1],
            },
            event_loop,
        );
    }
    fn pointer_button(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) {
        if let Some(key) = mouse_key(button) {
            if state == ElementState::Pressed {
                self.input.key_down(key);
            } else {
                self.input.key_up(key);
            }
        }
        if button == MouseButton::Left {
            self.ui_input(
                if state == ElementState::Pressed {
                    UiInput::PointerDown
                } else {
                    UiInput::PointerUp
                },
                event_loop,
            );
        }
    }
    fn physical_key(
        &mut self,
        code: KeyCode,
        state: ElementState,
        repeat: bool,
        text: Option<&str>,
        event_loop: &ActiveEventLoop,
    ) {
        if state == ElementState::Pressed {
            if code == KeyCode::Backspace {
                self.ui_input(UiInput::KeyBackspace, event_loop);
            }
            if !self.input.pressed(Key::ControlLeft) && !self.input.pressed(Key::AltLeft) {
                if let Some(text) = text {
                    let text: String = text.chars().filter(|ch| !ch.is_control()).collect();
                    if !text.is_empty() {
                        self.ui_input(UiInput::Text(text), event_loop);
                    }
                }
            }
        }
        if let Some(key) = key_code(code) {
            if state == ElementState::Pressed {
                self.input.key_down(key);
            } else {
                self.input.key_up(key);
            }
        }
        if state == ElementState::Pressed && !repeat {
            match code {
                KeyCode::Escape => self.ui_input(UiInput::KeyEscape, event_loop),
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
        let mut actions = Vec::new();
        if self.logic.state.is_game() && !self.ui.has_dialog() {
            let (_, can_withdraw) = self.inventory_access();
            if self.ui.inventory.input(
                event.clone(),
                &self.logic.state,
                self.logic.players.player(self.local_player_id),
                &mut self.desktop_input.handler,
                &mut self.logic.world,
                &mut self.logic.units,
                can_withdraw,
            ) {
                return;
            }
            let visibility = visibility(&self.logic);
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
                .core(&self.logic.state, &self.logic.world)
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
                    .is_builder(&self.logic.units),
                advanced_launch_pad_unlocked: advanced_launch_unlocked(&self.logic),
                sun_id: mindustry::content::Planets::SUN,
            };
            actions.extend(self.ui.placement.input(
                event.clone(),
                &self.input,
                &mut self.desktop_input.handler.block,
                &context,
                |id| {
                    self.logic
                        .world
                        .processors
                        .emoji_codes
                        .get(&(1, id))
                        .and_then(|code| char::from_u32(*code as u32))
                },
            ));
        }
        actions.extend(self.ui.input_game(event, &mut self.logic));
        if let Err(error) = self.ui.prepare_map_rules(&self.content, &mut self.waves) {
            self.ui.show_error_message(error);
            return;
        }
        for action in actions {
            if let Some(audio) = &mut self.audio {
                audio.play_ui("uiButton");
            }
            match action {
                UiAction::Quit => event_loop.exit(),
                UiAction::SkipWave => self.logic.skip_wave(),
                UiAction::ShowBlockInfo(id) => self.ui.show_block_info(
                    &self.logic.world,
                    id,
                    !self.logic.state.is_campaign()
                        || self.logic.state.rules.researched.contains(
                            &mindustry::ctype::ContentKey {
                                content_type: mindustry::ctype::ContentType::Block,
                                id,
                            },
                        ),
                    false,
                ),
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
                UiAction::SettingsChanged(change) => {
                    if let Err(error) = self.apply_setting(&change.name) {
                        self.ui.show_error_message(error.to_string());
                    }
                }
                UiAction::SetPaused(paused) => self.logic.set_state(if paused {
                    State::Paused
                } else {
                    State::Playing
                }),
                UiAction::PauseCommand(
                    mindustry::ui::dialogs::paused_dialog::PauseCommand::ResetGame,
                ) => {
                    self.ui.inventory.force_hide();
                    self.logic.reset();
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
                    self.logic.set_state(state);
                }
                action => {
                    eprintln!("UI action pending core integration: {action:?}");
                    self.pending_actions.push(action);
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
        let info = mindustry::io::map_io::read_map_info(path, &self.logic.world, &self.content)?;
        let rules = match self.ui.custom.play.rules() {
            Some(rules) => rules.clone(),
            None => info.apply_rules(mode, &self.content, &mut self.waves)?,
        };
        self.logic.reset();
        // SaveVersion.readRules precedes FilterContext; Control.playMap installs
        // the selected game-mode rules only after the world has finished loading.
        self.logic.state.rules = info.rules(&self.content, &mut self.waves)?;
        let visibility = visibility(&self.logic);
        let advanced = advanced_launch_unlocked(&self.logic);
        let state = &self.logic.state;
        let fog = &self.logic.fog;
        let registry = &self.content;
        let units = &mut self.logic.units;
        let combat = &self.logic.combat;
        let mut filter_map = |map: &mindustry::maps::Map,
                              world: &mut mindustry::core::World|
         -> std::io::Result<()> {
            map.apply_filters(
                world,
                registry,
                state.rules.default_team,
                state.rules.wave_team,
                |filter, world| {
                    let mut visibility = visibility.clone();
                    visibility.core_zone_present = world
                        .tiles
                        .iter()
                        .any(|tile| world.block(tile.floor).name == "core-zone");
                    let environment = mindustry::world::build::BuildEnvironment {
                        state,
                        fog,
                        visibility: &visibility,
                        advanced_launch_pad_unlocked: advanced,
                        sun_id: mindustry::content::Planets::SUN,
                    };
                    let mut runtime = std::mem::take(&mut world.processors);
                    runtime.globals.update_time(
                        state.tick,
                        state.wave,
                        state.wavetime,
                        world.width(),
                        world.height(),
                    );
                    let globals = runtime.globals.clone();
                    let result = {
                        let mut host = mindustry::world::blocks::logic::runtime::WorldLogicHost {
                            world,
                            units,
                            combat,
                            environment: &environment,
                            runtime: &mut runtime,
                            globals: &globals,
                            current: None,
                        };
                        filter
                            .apply(&globals, &mut host, 1.0)
                            .map(|_| ())
                            .map_err(|error| error.to_string())
                    };
                    world.processors = runtime;
                    result
                },
            )
            .map_err(|error| std::io::Error::new(std::io::ErrorKind::InvalidData, error))
        };
        let map = mindustry::io::map_io::load_map_with(
            path,
            &mut self.logic.world,
            &self.content,
            Some(&mut filter_map),
        )?;
        self.logic.state.rules = rules;
        self.logic.state.map = map;
        self.logic.world.default_team = self.logic.state.rules.default_team;
        self.logic.on_world_load();
        self.fog_renderer.world_loaded();
        self.logic.play();
        self.logic.players.add(self.local_player_id);
        self.logic
            .players
            .player_mut(self.local_player_id)
            .reset(&mut self.logic.units, &self.logic.state.rules);
        self.logic
            .players
            .player_mut(self.local_player_id)
            .set_team(self.logic.state.rules.default_team, &mut self.logic.units);
        if let Some(position) = self
            .logic
            .players
            .player(self.local_player_id)
            .closest_core(&self.logic.state, &self.logic.world)
            .map(|core| core.tile)
        {
            mindustry::world::blocks::storage::CoreBlock::request_spawn(
                &mut self.logic.world,
                position,
                &mut self.logic.units,
                self.logic.players.player_mut(self.local_player_id),
                &self.logic.state.rules,
                self.logic.state.is_campaign(),
            );
        }
        self.camera.x = self.logic.world.unit_width() * 0.5;
        self.camera.y = self.logic.world.unit_height() * 0.5;
        if let Some(core) = self.logic.world.buildings.values().find(|build| {
            build.team == self.logic.state.rules.default_team
                && self
                    .logic
                    .world
                    .block(build.block)
                    .flags
                    .contains(&mindustry::world::meta::BlockFlag::Core)
        }) {
            self.camera.x = core.x;
            self.camera.y = core.y;
        }
        self.map_render_dirty = true;
        self.ui
            .placement
            .world_loaded(&mut self.desktop_input.handler.block);
        self.ui.placement.reset();
        self.ui.hud.core_items.reset_used();
        Ok(())
    }
    fn inventory_access(&self) -> (bool, bool) {
        match self
            .ui
            .inventory
            .build
            .and_then(|id| self.logic.world.buildings.get(&id))
        {
            Some(build) => {
                let block = self.logic.world.block(build.block);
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
    fn update_input(&mut self, delta: f32) -> Result<(), Box<dyn Error>> {
        if !self.logic.state.is_game() {
            return Ok(());
        }
        self.desktop_input.double_tap_mine = self.ui.settings.settings.get_bool("doubletapmine");
        let size = self.native.as_ref().unwrap().window.inner_size();
        let (accessible, can_withdraw) = self.inventory_access();
        let camera = &self.camera;
        self.ui.inventory.update(
            delta * 60.0,
            &self.logic.state,
            self.logic.players.player(self.local_player_id),
            &mut self.desktop_input.handler,
            &mut self.logic.world,
            &mut self.logic.units,
            accessible,
            can_withdraw,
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
        let cursor = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        let visibility = visibility(&self.logic);
        let advanced = advanced_launch_unlocked(&self.logic);
        let keyboard_captured = self.ui.has_dialog();
        let mouse_captured = {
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
                .core(&self.logic.state, &self.logic.world)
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
                    .is_builder(&self.logic.units),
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
            keyboard_captured
                || self.ui.placement.has_mouse(
                    self.input.pointer,
                    self.desktop_input.handler.block,
                    &context,
                )
                || self.ui.config.has_config_mouse(self.input.pointer)
                || self.ui.inventory.has_mouse(self.input.pointer)
        };
        let environment = mindustry::world::build::BuildEnvironment {
            state: &self.logic.state,
            fog: &self.logic.fog,
            visibility: &visibility,
            advanced_launch_pad_unlocked: advanced,
            sun_id: mindustry::content::Planets::SUN,
        };
        let events = self.desktop_input.update(
            &self.input,
            &self.bindings,
            mindustry::arc::math::Vec2::new(cursor[0], cursor[1]),
            mouse_captured,
            keyboard_captured,
            delta * 60.0,
            self.logic.players.player_mut(self.local_player_id),
            &mut self.logic.world,
            &mut self.logic.units,
            &environment,
        );
        for event in events {
            match event {
                mindustry::input::DesktopInputEvent::ConfigureBuilding(id) => {
                    let unlock = mindustry::ctype::RuntimeUnlockContext {
                        state: &self.logic.state,
                        network_client: self.logic.network_client,
                        settings: &mut self.ui.settings.settings,
                        unlocked_event: |key| self.unlock_events.push(key),
                    };
                    self.ui.config.show_config(
                        &self.logic.world,
                        id,
                        &unlock,
                        self.logic.state.get_planet(),
                        mindustry::content::Planets::SUN,
                    );
                }
                mindustry::input::DesktopInputEvent::HideConfiguration => {
                    self.ui.config.hide_config()
                }
                mindustry::input::DesktopInputEvent::ShowInventory(id) => {
                    let block = self
                        .logic
                        .world
                        .block(self.logic.world.buildings[&id].block);
                    let accessible = self
                        .logic
                        .world
                        .logistics
                        .is_accessible(block)
                        .unwrap_or_else(|| block.is_accessible());
                    self.ui
                        .inventory
                        .show_for(&self.logic.world, id, accessible);
                }
                mindustry::input::DesktopInputEvent::HideInventory => self.ui.inventory.hide(),
                _ => {}
            }
        }
        Ok(())
    }
    fn update_audio(&mut self, delta: f32) {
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
        let ambient = self.logic.state.rules.ambient_music.as_mut().map(|list| {
            list.iter_mut()
                .filter_map(|music| music.get(|name| SoundControl::find_music(Some(name), audio)))
                .collect::<Vec<_>>()
        });
        let dark = self.logic.state.rules.dark_music.as_mut().map(|list| {
            list.iter_mut()
                .filter_map(|music| music.get(|name| SoundControl::find_music(Some(name), audio)))
                .collect::<Vec<_>>()
        });
        let state = &self.logic.state;
        let core_health = self
            .logic
            .world
            .buildings
            .values()
            .find(|build| {
                build.team == state.rules.default_team
                    && self
                        .logic
                        .world
                        .block(build.block)
                        .flags
                        .contains(&mindustry::world::meta::BlockFlag::Core)
            })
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
            dialog_shown: self.ui.about.shown
                || self.ui.custom.shown()
                || self.ui.settings.shown
                || self.ui.discord.shown,
            editor: state.is_editor(),
            editor_shown: state.is_editor(),
            planet_shown: false,
            menu_music: Some(audio.music_id("menu")),
            editor_music: Some(audio.music_id("editor")),
            planet_launch_music: Some(audio.music_id("launch")),
            disable_music: state.rules.disable_music,
            always_play_music: state.rules.always_play_music,
            has_boss: state.boss().is_some(),
            core_health_fraction: core_health,
            wave: state.wave,
            enemies: state.enemies,
            music_volume_percent: self.ui.settings.settings.get_int("musicvol"),
            rule_music_volume: state.rules.music_volume,
            ambient_volume_percent: self.ui.settings.settings.get_int("ambientvol"),
            ambient_music: ambient.as_deref(),
            dark_music: dark.as_deref(),
            boss_music: None,
        };
        self.sound.update(audio, &frame);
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
                inspection::InspectionEvent::Button(button, state) => {
                    self.pointer_button(state, button, event_loop)
                }
                inspection::InspectionEvent::Key(code, state) => {
                    self.physical_key(code, state, false, None, event_loop)
                }
                inspection::InspectionEvent::Capture(path) => captures.push(path),
                inspection::InspectionEvent::Trace(label) => traces.push(label),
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
        self.update_input(delta)?;
        self.logic.update(delta);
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
        let effect_size = self.native.as_ref().unwrap().window.inner_size();
        self.visual_effects.consume(
            &mut self.logic,
            &mut self.audio,
            &mut self.sound,
            self.camera.view(effect_size.width, effect_size.height),
            delta * 60.0,
            self.ui.settings.settings.get_bool("effects"),
        );
        self.update_audio(delta);
        self.ui.update(delta);
        self.draw_list.commands.clear();
        self.draw_list.lights.clear();
        let native = self.native.as_mut().unwrap();
        let size = native.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return Ok(());
        }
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
            }
            .project(&mut self.draw_list, size.width, size.height);
            self.menu_renderer.draw_darkness(
                size.width as f32,
                size.height as f32,
                &mut self.draw_list,
            );
        } else {
            self.camera.update(delta * 60.0);
            if self.map_render_dirty {
                native.renderer.prepare_world(&self.logic.world)?;
                self.blocks.reload(&self.logic.world, &native.renderer);
                self.map_render_dirty = false;
            }
            let view = self.camera.view(size.width, size.height);
            self.blocks.lod.update(size.width as f32, view.width);
            self.blocks.laser_opacity =
                self.ui.settings.settings.get_int("lasersopacity") as f32 / 100.0;
            self.blocks.bridge_opacity =
                self.ui.settings.settings.get_int("bridgeopacity") as f32 / 100.0;
            self.blocks.draw_world_fog(
                &self.logic.world,
                &native.renderer,
                view,
                &mut self.draw_list,
                &self.logic.fog,
                &self.logic.state.rules,
                self.logic.player_team,
                self.logic.state.is_campaign(),
            );
            let mut defense = std::mem::take(&mut self.logic.world.defense);
            defense.draw(
                &mut self.logic.world,
                delta * 60.0,
                self.logic.state.is_paused(),
                true,
                |name| RegionSource::region(&native.renderer, name),
                |team| Team::get(team as i32).color,
                &mut self.draw_list,
            );
            self.logic.world.defense = defense;
            if !self.ui.settings.settings.get_bool("hidedisplays") {
                native
                    .renderer
                    .process_displays(&mut self.logic.world, size.width, size.height)?;
                native
                    .renderer
                    .draw_displays(&self.logic.world, &mut self.draw_list);
            }
            for puddle in self
                .logic
                .world
                .puddles
                .by_id
                .values()
                .filter(|puddle| puddle.added)
            {
                puddle.draw(&self.logic.world, &mut self.draw_list);
            }
            for fire in self
                .logic
                .world
                .fires
                .by_id
                .values()
                .filter(|fire| fire.added)
            {
                fire.draw(&mut self.draw_list, self.logic.world.time, |name| {
                    let region = RegionSource::region(&native.renderer, name);
                    [region.width, region.height]
                });
            }
            for unit in self.logic.units.units.values_mut() {
                let def = &self.logic.units.unit_types[&unit.type_id];
                UnitRenderer::draw_shadow(
                    unit,
                    def,
                    &self.logic.world,
                    &native.renderer,
                    &mut self.draw_list,
                    delta * 60.0,
                );
                UnitRenderer::draw_flying(
                    unit,
                    def,
                    &native.renderer,
                    &mut self.draw_list,
                    self.logic.world.time,
                    self.ui.settings.settings.get_bool("linear"),
                );
            }
            self.logic.combat.draw(
                &mut self.draw_list,
                |name| native.renderer.has_region(name),
                &self.logic.world.liquids,
            );
            let paused = self.logic.state.is_paused();
            self.visual_effects.draw(
                &mut self.logic,
                &mut self.draw_list,
                &mut self.lights,
                &lighting,
                delta * 60.0,
                paused,
            );
            self.camera
                .project(&mut self.draw_list, size.width, size.height);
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
            &self.camera,
            size.width,
            size.height,
            lighting.ambient_light,
        )?;
        self.ui
            .draw_hud(&mut self.draw_list, &self.logic, &[], None);
        if self.logic.state.is_game() {
            let visibility = visibility(&self.logic);
            let advanced = advanced_launch_unlocked(&self.logic);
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
                .core(&self.logic.state, &self.logic.world)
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
                    .is_builder(&self.logic.units),
                advanced_launch_pad_unlocked: advanced,
                sun_id: mindustry::content::Planets::SUN,
            };
            self.ui.placement.draw(
                &mut self.draw_list,
                self.desktop_input.handler.block,
                &context,
                &self.ui.bundle,
                &self.ui.styles,
            );
            self.ui.config.draw(
                &mut self.draw_list,
                &self.logic.world,
                &unlock,
                self.logic.state.get_planet(),
                mindustry::content::Planets::SUN,
                &self.ui.bundle,
                &self.ui.styles,
            );
            self.ui
                .inventory
                .draw(&mut self.draw_list, &self.logic.world, &self.ui.bundle);
        }
        self.ui.draw(&mut self.draw_list);
        self.ui.draw_rules_content(&mut self.draw_list, &self.logic);
        self.ui.draw_content_dialog(
            &mut self.draw_list,
            &self.logic.world,
            self.logic.state.is_game(),
            native.renderer.font_metrics(),
        );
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
        native.renderer.draw_with_fog(
            &mut self.draw_list,
            size.width,
            size.height,
            fog.as_ref()
                .map(|frame| (frame, self.camera.view(size.width, size.height))),
        )?;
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
        self.logic.run_app_tasks();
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
            .core(&self.logic.state, &self.logic.world)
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
                    state.current,
                    state.previous,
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
                    self.logic.world.block(building.block).name.as_str(),
                    building.team,
                    building.health,
                )
            })
            .collect();
        let plans: Vec<_> = self
            .logic
            .players
            .player(self.local_player_id)
            .unit
            .and_then(|id| self.logic.units.units.get(&id))
            .map(|unit| {
                unit.plans
                    .iter()
                    .map(|plan| {
                        let plan = plan.borrow();
                        (plan.x, plan.y, plan.block, plan.breaking)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let carried = self
            .logic
            .players
            .player(self.local_player_id)
            .unit
            .and_then(|id| self.logic.units.units.get(&id))
            .map(|unit| (unit.x, unit.y, unit.stack));
        let turrets: Vec<_> = self
            .logic
            .world
            .defense
            .turrets
            .states
            .iter()
            .map(|(id, turret)| (*id, turret.total_ammo, turret.target))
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
            self.logic.players.player(self.local_player_id).unit,
            self.desktop_input.handler.block,
            self.logic.state.wave,
            self.logic.state.enemies,
            self.logic.combat.bullets.len()
        );
    }
}

impl ApplicationHandler for Application {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.native.is_none() {
            if let Err(error) = self.create_window(event_loop) {
                self.fail(event_loop, error);
            }
        }
    }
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
                    self.ui.resize(
                        size.width as f32,
                        size.height as f32,
                        native.window.scale_factor() as f32 * self.ui_scale,
                    );
                }
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                let size = self.native.as_ref().unwrap().window.inner_size();
                self.ui.resize(
                    size.width as f32,
                    size.height as f32,
                    scale_factor as f32 * self.ui_scale,
                );
            }
            WindowEvent::CursorMoved { position, .. } => self.pointer_motion(position, event_loop),
            WindowEvent::MouseInput { state, button, .. } => {
                self.pointer_button(state, button, event_loop)
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let amount = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
                };
                self.input.scroll += amount;
                if self.logic.state.is_game() {
                    self.camera.zoom(amount);
                }
                self.ui_input(UiInput::Scroll { amount }, event_loop);
            }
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
            WindowEvent::Focused(false) => self.input.release_all(),
            WindowEvent::Ime(winit::event::Ime::Commit(text)) => {
                self.ui_input(UiInput::Text(text), event_loop)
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
        KeyCode::KeyJ => Key::J,
        KeyCode::KeyM => Key::M,
        KeyCode::KeyN => Key::N,
        KeyCode::KeyP => Key::P,
        KeyCode::KeyQ => Key::Q,
        KeyCode::KeyR => Key::R,
        KeyCode::KeyS => Key::S,
        KeyCode::KeyT => Key::T,
        KeyCode::KeyV => Key::V,
        KeyCode::KeyW => Key::W,
        KeyCode::KeyX => Key::X,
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
        KeyCode::F1 => Key::F1,
        KeyCode::F5 => Key::F5,
        KeyCode::F6 => Key::F6,
        KeyCode::F8 => Key::F8,
        KeyCode::F11 => Key::F11,
        KeyCode::F12 => Key::F12,
        KeyCode::ShiftLeft => Key::ShiftLeft,
        KeyCode::ControlLeft => Key::ControlLeft,
        KeyCode::AltLeft => Key::AltLeft,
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

fn visibility(logic: &Logic) -> mindustry::world::meta::VisibilityContext {
    logic.build_visibility()
}
fn advanced_launch_unlocked(logic: &Logic) -> bool {
    logic.advanced_launch_pad_unlocked()
}

fn main() -> Result<(), Box<dyn Error>> {
    if std::env::args().any(|arg| arg == "--help") {
        println!(
            "Mindustry Rust native desktop\n\n--assets <directory>  Official staged assets (default: target/assets)\n--locale <code>       Bundle locale\n-width <pixels> -height <pixels> -maximized <true|false>\n-gl <major.minor> -coreGl -compatibilityGl -antialias\n--hidden --frames <count> --capture <png>  Render inspection"
        );
        return Ok(());
    }
    let config = DesktopConfig::parse(std::env::args().skip(1))?;
    let mut application = Application::new(config)?;
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    event_loop.run_app(&mut application)?;
    if let Some(error) = application.error {
        return Err(error.into());
    }
    Ok(())
}
