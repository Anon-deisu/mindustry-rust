// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/world/blocks/LaunchAnimator.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: core/src/mindustry/world/blocks/campaign/Accelerator.java
use mindustry::{
    arc::{
        graphics::Color,
        math::{
            Mathf,
            interp::{Interp, Interpolation},
        },
    },
    core::runtime_context::UnitFrameContext,
    entities::UnitCombatAccess,
    graphics::{
        DrawList, Layer,
        draw::{Primitive, RegionSource},
        launch_renderer::{self, CoreRegions, LaunchRenderer},
    },
    world::{
        BuildingRef,
        blocks::{
            campaign::{
                accelerator::{AcceleratorCloud, AcceleratorLaunchFrame},
                accelerator_runtime,
            },
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        building_ref::BuildingRefParts,
    },
};
use std::io;

/// The source Image owns UI actions, independently of renderer landTime. Scene
/// actions keep running while the game is paused and remove themselves in Menu.
pub(super) struct LaunchOverlay {
    action: OverlayAction,
    time: f32,
    delay: f32,
    fade: f32,
    removal_delay: f32,
    alpha: f32,
    launching: bool,
}
enum OverlayAction {
    Delay,
    Fade,
    RemovalDelay,
    Removed,
}
impl LaunchOverlay {
    fn launch(delay: f32, fade: f32, removal_delay: f32) -> Self {
        Self {
            action: OverlayAction::Delay,
            time: 0.,
            delay,
            fade,
            removal_delay,
            alpha: 0.,
            launching: true,
        }
    }
    fn landing() -> Self {
        Self {
            action: OverlayAction::Fade,
            time: 0.,
            delay: 0.,
            fade: 35.0 / 60.0,
            removal_delay: 0.,
            alpha: 1.,
            launching: false,
        }
    }
    /// SequenceAction invokes only its current child each scene act, discarding
    /// excess delta when a child completes, as in Arc's original action classes.
    fn act(&mut self, delta: f32, menu: bool) {
        if menu {
            self.action = OverlayAction::Removed;
            return;
        }
        self.time += delta;
        match self.action {
            OverlayAction::Delay => {
                if self.time >= self.delay {
                    self.time = 0.;
                    self.action = OverlayAction::Fade;
                }
            }
            OverlayAction::Fade => {
                let progress = Mathf::clamp(self.time / self.fade);
                self.alpha = if self.launching {
                    Interp::POW2_IN.apply(progress)
                } else {
                    1.0 - progress
                };
                if self.time >= self.fade {
                    self.time = 0.;
                    self.action = if self.launching {
                        OverlayAction::RemovalDelay
                    } else {
                        OverlayAction::Removed
                    };
                }
            }
            OverlayAction::RemovalDelay => {
                if self.time >= self.removal_delay {
                    self.action = OverlayAction::Removed;
                }
            }
            OverlayAction::Removed => {}
        }
    }
}
#[derive(Default)]
pub(super) struct NativeLaunchState {
    pub renderer: LaunchRenderer,
    overlays: Vec<LaunchOverlay>,
}
impl NativeLaunchState {
    pub(super) fn show_core_landing(&mut self,world:&mut mindustry::core::World,units:&mut mindustry::entities::UnitWorld,frame:&mut UnitFrameContext<'_, '_>,source:&BuildingRef,camera:&mut crate::camera::Camera,ui_scale:f32) {
        let duration=launch_renderer::core_definition(world,units,source).land_duration;
        self.renderer.show(source.clone(),duration,false);
        launch_renderer::core_begin_launch(world,units,frame,source,false);
        let config=launch_renderer::core_definition(world,units,source);
        let sound = config.land_sound.clone();
        let volume = config.land_sound_volume;
        drop(config);
        frame.services.sound_at(&mut world.rng, &sound, camera.x, camera.y, 1.0, volume);
        self.overlays.push(LaunchOverlay::landing());
        world.timers.run(duration,mindustry::entities::simulation_timers::SimulationTask::CoreLanding(mindustry::world::blocks::storage::core_lifecycle::CoreLandingTask{source:source.clone()}));
        let config=launch_renderer::core_definition(world,units,source);
        let building=world.resolve_building_ref(units,source,None);
        let (position,scale)=launch_renderer::core_zoom(&config,building,self.renderer.land_time_in(),ui_scale);
        camera.x=position.x;camera.y=position.y;camera.scale=scale;
    }

    pub(super) fn act_overlay(&mut self, delta_seconds: f32, menu: bool) {
        for overlay in &mut self.overlays {
            overlay.act(delta_seconds, menu);
        }
        self.overlays
            .retain(|overlay| !matches!(overlay.action, OverlayAction::Removed));
    }
    pub(super) fn draw_overlay(&self, draw: &mut DrawList, width: f32, height: f32) {
        let mut overlay_draw = DrawList::default();
        overlay_draw.z = Layer::MAX + 1.0;
        for overlay in &self.overlays {
            overlay_draw.reset();
            overlay_draw.color = Color {
                a: overlay.alpha,
                ..Color::WHITE
            };
            overlay_draw.rect(0.0, 0.0, width, height);
        }
        draw.commands.append(&mut overlay_draw.commands);
    }
}
impl super::Application {
    pub(super) fn show_launch(&mut self, source: BuildingRef) -> io::Result<()> {
        self.ui.config.hide_config();
        self.ui.inventory.hide();
        self.begin_native_launch(source, true)
    }
    pub(super) fn show_landing(&mut self, source: BuildingRef) -> io::Result<()> {
        self.begin_native_launch(source, false)?;
        self.zoom_native_launch();
        Ok(())
    }
    fn begin_native_launch(&mut self, source: BuildingRef, launching: bool) -> io::Result<()> {
        let world = &self.logic.world;
        let block = world
            .resolve_building_ref(&self.logic.units, &source, None)
            .block.clone();
        let duration = {
            let config = world.logistics.definitions[&block.object_id()].borrow();
            match &*config {
                LogisticsBlock::Core(config) => config.land_duration,
                LogisticsBlock::Accelerator(config) => config.launch_duration(),
                _ => unreachable!("LaunchAnimator must be CoreBuild or AcceleratorBuild"),
            }
        };
        self.native_launch
            .renderer
            .show(source.clone(), duration, launching);
        let is_core = matches!(&*self.logic.world.logistics.definitions[&block.object_id()].borrow(), LogisticsBlock::Core(_));
        if is_core {
                self.with_simulation(|logic, services| {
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
                    launch_renderer::core_begin_launch(
                        &mut logic.world,
                        &mut logic.units,
                        &mut frame,
                        &source,
                        launching,
                    );
                    Ok(())
                })?;
                let config =
                    launch_renderer::core_definition(&self.logic.world, &self.logic.units, &source);
                let (name, volume) = if launching {
                    (&config.launch_sound, config.launch_sound_volume)
                } else {
                    (&config.land_sound, config.land_sound_volume)
                };
                let name = name.clone();
                drop(config);
                let (x, y) = (self.camera.x, self.camera.y);
                self.with_simulation(|logic, services| {
                    services.sound_at(&mut logic.world.rng, &name, x, y, 1.0, volume);
                    Ok(())
                })?;
                self.native_launch.overlays.push(if launching {
                    LaunchOverlay::launch((duration - 30.0) / 60.0, 30.0 / 60.0, 6.0 / 60.0)
                } else {
                    LaunchOverlay::landing()
                });
                if !launching {
                    self.logic.world.timers.run(
                        duration,
                        mindustry::entities::simulation_timers::SimulationTask::CoreLanding(
                            mindustry::world::blocks::storage::core_lifecycle::CoreLandingTask {
                                source: source.clone(),
                            },
                        ),
                    );
                }
        } else {
                let overlay = self.with_simulation(|logic, services| {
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
                    Ok(accelerator_runtime::begin_launch(
                        &mut logic.world,
                        &mut UnitCombatAccess::new(&mut logic.units),
                        &source,
                        launching,
                        |world, name, x, y, rotation, color| {
                            frame.emit_plain_effect(&world.timers, name, x, y, rotation, color);
                        },
                    ))
                })?;
                if let Some(overlay) = overlay {
                    self.native_launch.overlays.push(LaunchOverlay::launch(
                        overlay.delay_seconds,
                        overlay.fade_seconds,
                        overlay.removal_delay_seconds,
                    ));
                    self.with_simulation(|logic, services| {
                        let mut frame = UnitFrameContext {
                            event_owners: mindustry::core::simulation_events::EventOwners::default(),
                            weather: &mut logic.weather,
                            detached_turrets: Vec::new(),
                            state: &mut logic.state, paths: &mut logic.pathfinder,
                            fog: &mut logic.fog, players: &mut logic.players,
                            effects: &mut logic.effects, spawner: &mut logic.spawner,
                            unit_physics: &mut logic.physics, services,
                        };
                        accelerator_runtime::finish_begin_launch(
                            &mut logic.world,
                            &mut UnitCombatAccess::new(&mut logic.units),
                            &mut frame,
                            &source,
                        );
                        Ok(())
                    })?;
                }
        }
        Ok(())
    }
    /// Called after ordinary camera interpolation, before world viewport setup.
    pub(super) fn update_native_launch(&mut self, delta_ticks: f32) -> io::Result<()> {
        let source = self.native_launch.renderer.animator.clone();
        if let Some(source) = source
            .as_ref()
            .filter(|_| self.native_launch.renderer.land_time > 0.)
        {
            let fin = self.native_launch.renderer.land_time_in();
            if !self.logic.state.is_paused() {
                let block = self
                    .logic
                    .world
                    .resolve_building_ref(&self.logic.units, source, None)
                    .block.clone();
                let is_core = matches!(
                    &*self.logic.world.logistics.definitions[&block.object_id()].borrow(),
                    LogisticsBlock::Core(_)
                );
                if is_core {
                    self.with_simulation(|logic, services| {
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
                        launch_renderer::core_update_launch(
                            &mut logic.world,
                            &mut logic.units,
                            &mut frame,
                            source,
                            fin,
                            delta_ticks,
                        );
                        Ok(())
                    })?;
                } else {
                    let mut audio = self.audio.take();
                    let result = self.with_simulation(|logic, services| {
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
                        accelerator_runtime::update_launch(
                            &mut logic.world,
                            &mut logic.combat,
                            &mut UnitCombatAccess::new(&mut logic.units),
                            &mut frame,
                            source,
                            fin,
                            delta_ticks,
                            |random, sound, x, y, pitch, volume| {
                                if let Some(audio) = &mut audio {
                                    audio.play_sound_choice_at(random, sound, x, y, pitch, volume);
                                }
                            },
                        )
                    });
                    self.audio = audio;
                    result?;
                }
            }
            // zoomLaunch still executes while paused and consumes its source RNG.
            self.zoom_native_launch();
        }
        self.native_launch
            .renderer
            .advance(delta_ticks, self.logic.state.is_paused());
        if source.is_some() && self.native_launch.renderer.land_time <= 0. {
            let source = source.unwrap();
            let block = self
                .logic
                .world
                .resolve_building_ref(&self.logic.units, &source, None)
                .block.clone();
            if matches!(
                &*self.logic.world.logistics.definitions[&block.object_id()].borrow(),
                LogisticsBlock::Accelerator(_)
            ) {
                accelerator_runtime::end_launch(
                    &mut self.logic.world,
                    &mut UnitCombatAccess::new(&mut self.logic.units),
                    &source,
                );
            }
            self.native_launch.renderer.animator = None;
        }
        if self.logic.state.is_menu() {
            self.native_launch.renderer.land_time = 0.;
        }
        Ok(())
    }
    fn zoom_native_launch(&mut self) {
        let Some(source) = self.native_launch.renderer.animator.as_ref() else {
            return;
        };
        let fin = self.native_launch.renderer.land_time_in();
        let world = &mut self.logic.world;
        // Split read-only canonical object owners from the shared random stream.
        let parts = BuildingRefParts {
            buildings: &world.buildings,
            retired_buildings: &world.retired_buildings,
            payloads: &world.payloads.states,
            units: &self.logic.units.units,
            block_units: &self.logic.units.block_units,
            retired_units: &self.logic.units.retired_units,
        };
        let building = parts.resolve(source, &[], &[], &[]);
        let state = world.logistics.states.get_ref(source).unwrap_or_else(|| {
            parts
                .find_payload(source)
                .unwrap()
                .logistics
                .as_deref()
                .unwrap()
        });
        let definition = world.logistics.definitions[&building.block.object_id()].borrow();
        let (position, scale) = match &*definition {
            LogisticsBlock::Core(config) => {
                launch_renderer::core_zoom(config, building, fin, self.ui_scale)
            }
            LogisticsBlock::Accelerator(config) => {
                let LogisticsState::Accelerator(state) = state else {
                    unreachable!()
                };
                state.zoom_launch(
                    config,
                    building,
                    self.native_launch.renderer.land_time,
                    fin,
                    self.ui_scale,
                    &mut world.rng,
                )
            }
            _ => unreachable!(),
        };
        self.camera.x = position.x;
        self.camera.y = position.y;
        self.camera.scale = scale;
    }
    /// Appends the real animator draw at Layer.space and its global-Z subdraws.
    /// Run before Camera.project and only after update_native_launch.
    pub(super) fn append_native_launch(&mut self) {
        let renderer = &self.native_launch.renderer;
        let Some(source) = renderer.animator.as_ref() else {
            return;
        };
        let native = self.native.as_ref().unwrap();
        let size = native.surface.inner_size();
        let camera = self.camera.view(size.width, size.height);
        let frame = AcceleratorLaunchFrame {
            land_time: renderer.land_time,
            land_time_in: renderer.land_time_in(),
            display_scale: self.camera.scale,
            ui_scale: self.ui_scale,
            launching: renderer.launching,
            camera: [camera.x, camera.y, camera.width, camera.height],
            cloud_color: self.logic.state.rules.borrow().cloud_color,
            time: self.logic.time.time,
        };
        let world = &mut self.logic.world;
        let parts = BuildingRefParts {
            buildings: &world.buildings,
            retired_buildings: &world.retired_buildings,
            payloads: &world.payloads.states,
            units: &self.logic.units.units,
            block_units: &self.logic.units.block_units,
            retired_units: &self.logic.units.retired_units,
        };
        let building = parts.resolve(source, &[], &[], &[]);
        let state = world.logistics.states.get_ref(source).unwrap_or_else(|| {
            parts
                .find_payload(source)
                .unwrap()
                .logistics
                .as_deref()
                .unwrap()
        });
        let block = world.blocks.resolve(&building.block);
        self.draw_list.z = Layer::SPACE;
        let clouds = |draw: &mut DrawList, cloud: AcceleratorCloud| {
            draw_cloud(draw, cloud, &native.renderer)
        };
        let definition = world.logistics.definitions[&building.block.object_id()].borrow();
        match &*definition {
            LogisticsBlock::Core(config) => {
                let regions = CoreRegions::load(block, building.team, &native.renderer);
                let LogisticsState::Core(state) = state else {
                    unreachable!()
                };
                if renderer.land_time > 0. {
                    launch_renderer::draw_core_launch(
                        config,
                        state,
                        building,
                        block,
                        &regions,
                        frame,
                        &mut self.draw_list,
                        &mut world.rng,
                        clouds,
                    );
                }
            }
            LogisticsBlock::Accelerator(config) => {
                let LogisticsState::Accelerator(state) = state else {
                    unreachable!()
                };
                let launch_block = world.blocks.resolve(&config.launch_block);
                let core_definition = world.logistics.definitions[&config.launch_block.object_id()].borrow();
                let LogisticsBlock::Core(core) = &*core_definition else {
                    unreachable!()
                };
                let regions = CoreRegions::load(launch_block, building.team, &native.renderer);
                if renderer.land_time > 0. {
                    if let Some(cloud) = state.draw_launch(
                        config,
                        building,
                        launch_block,
                        core,
                        &regions.borrowed(),
                        mindustry::game::Team::get(building.team as i32).color,
                        frame,
                        &mut self.draw_list,
                        &mut world.rng,
                    ) {
                        clouds(&mut self.draw_list, cloud);
                        self.draw_list.reset();
                    }
                }
                self.draw_list.z = Layer::SPACE;
                state.draw_launch_global_z(
                    config,
                    building,
                    frame.land_time_in,
                    &native.renderer,
                    &mut self.draw_list,
                );
            }
            _ => unreachable!(),
        }
        self.draw_list.reset();
    }
    /// The native scene calls this after HUD/dialogs and before LoadFrag, matching
    /// Image.toFront followed by ui.loadfrag.toFront in the source update.
    pub(super) fn draw_native_launch_overlay(
        &mut self,
        delta_seconds: f32,
        width: f32,
        height: f32,
    ) {
        self.native_launch
            .act_overlay(delta_seconds, self.logic.state.is_menu());
        self.native_launch
            .draw_overlay(&mut self.draw_list, width, height);
    }
}
fn draw_cloud(draw: &mut DrawList, cloud: AcceleratorCloud, regions: &impl RegionSource) {
    let region = regions.region(cloud.texture_path);
    // TextureRegion.scroll wraps its first UV, preserving the old extent.
    let u = (cloud.uv[0] + cloud.scroll[0]) % 1.0;
    let v = (cloud.uv[1] + cloud.scroll[1]) % 1.0;
    draw.push(Primitive::SpriteSlice {
        region: cloud.texture_path.into(),
        crop: [
            u * region.width,
            v * region.height,
            (cloud.uv[2] - cloud.uv[0]) * region.width,
            (cloud.uv[3] - cloud.uv[1]) * region.height,
        ],
        center: cloud.center,
        size: cloud.size,
        rotation: 0.,
    });
}
