// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/graphics/g3d/PlanetRenderer.java
// Source: core/src/mindustry/mod/Scripts.java
// Source: Arc/arc-core/src/arc/graphics/g2d/TextureRegion.java
//! World backgrounds are submitted at Layer.background, before terrain.

use super::{Renderer, Texture};
use crate::{Application, planet_gpu::Target};
use crate::gl_profiler as glow;
use mindustry::{
    arc::{events::EventListener, math::Mathf},
    core::{
        FileTree,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    game::{
        Rules,
        event_type::{Trigger, WorldLoadEvent},
    },
    graphics::{
        DrawList, Layer, Primitive, Viewport,
        g3d::{PlanetRenderer, PlanetScene},
    },
    modding::script_host::GameHost,
    type_::Planet,
};
use std::{cell::Cell, collections::HashMap, error::Error, rc::Rc};

const PLANET_BUFFER: &str = "framebuffer://planet-background";
type BackgroundDraw = Box<dyn FnMut(Viewport, &mut DrawList)>;

struct BackgroundFrame {
    layer: DrawList,
    planet: Option<(PlanetScene, glow::Framebuffer)>,
}

fn scroll(amount: f32, span: f32, pixels: f32) -> (f32, f32) {
    if amount == 0.0 {
        return (0.0, span);
    }
    // TextureRegion.scroll keeps the old pixel span and uses signed remainder.
    let start = amount % 1.0;
    (start, start + span * pixels / pixels)
}

#[derive(Default)]
pub(super) struct WorldBackground {
    planet: Option<Target>,
    world_loaded: Rc<Cell<bool>>,
    callbacks: HashMap<String, BackgroundDraw>,
}

impl Renderer {
    pub fn register_background_events(&mut self, events: &SimulationEventBus) {
        let pending = Rc::clone(&self.background.world_loaded);
        events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(
            move |_, _, _| {
                pending.set(true);
                Ok(())
            },
        ));
    }

    pub fn add_custom_background(
        &mut self,
        name: String,
        render: impl FnMut(Viewport, &mut DrawList) + 'static,
    ) {
        self.background.callbacks.insert(name, Box::new(render));
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub(super) fn restore_background(&mut self, old: &mut Self) {
        // Preserve registered callbacks and the existing world-load listener,
        // but recapture the planet into a new FBO on the next draw.
        self.background = std::mem::take(&mut old.background);
        self.background.planet = None;
    }

    pub(super) fn dispose_background_buffer(&mut self) {
        if let Some(target) = self.background.planet.take() {
            // The environment batch borrows this texture from the framebuffer.
            self.environment.textures.remove(PLANET_BUFFER);
            target.dispose(&self.gl);
        }
    }

    fn background_texture(
        &mut self,
        name: &str,
        files: &FileTree,
    ) -> Result<Option<Texture>, Box<dyn Error>> {
        if let Some(texture) = self.environment.textures.get(name) {
            return Ok(Some(*texture));
        }
        let path = files.resolve(name);
        if !path.is_file()
            || !path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
        {
            return Ok(None);
        }
        let image = image::open(path)?.into_rgba8();
        let mut texture = unsafe {
            let texture = super::upload(&self.gl, image.width(), image.height(), image.as_raw())?;
            for axis in [glow::TEXTURE_WRAP_S, glow::TEXTURE_WRAP_T] {
                self.gl
                    .tex_parameter_i32(glow::TEXTURE_2D, axis, glow::MIRRORED_REPEAT as i32);
            }
            texture
        };
        texture.fixed_linear = Some(true);
        self.environment.textures.insert(name.to_owned(), texture);
        Ok(Some(texture))
    }

    fn prepare_background(
        &mut self,
        rules: &mut Rules,
        files: &FileTree,
        renderer: &mut PlanetRenderer,
        planets: &[Planet],
        seconds: f32,
        global_time: f32,
        screen: [u32; 2],
        camera: Viewport,
    ) -> Result<Option<BackgroundFrame>, Box<dyn Error>> {
        if self.background.world_loaded.replace(false) {
            self.dispose_background_buffer();
        }
        let mut layer = DrawList::new();
        let mut planet = None;
        layer.z = Layer::BACKGROUND;
        let center = [camera.x, camera.y];
        if let Some(name) = rules.background_texture.as_deref().filter(|_| {
            rules
                .planet_background
                .as_ref()
                .is_none_or(|planet| !planet.draw_skybox)
        }) {
            let (sx, sy) = if Mathf::zero(rules.background_speed) {
                (0.0, 0.0)
            } else {
                (
                    camera.x / rules.background_speed,
                    camera.y / rules.background_speed,
                )
            };
            let w = rules.background_scl;
            let h = w / (camera.width / camera.height);
            let size = [camera.width, camera.height];
            let scroll_x = sx + rules.background_offset_x;
            let scroll_y = -sy + rules.background_offset_y;
            if name == "sprites/clouds.png" {
                // Renderer.load registered this asset with repeat, not mirroredRepeat.
                let region = self.regions.get(name).unwrap();
                let (u, u2) = scroll(scroll_x, w, region.width);
                let (v, v2) = scroll(scroll_y, h, region.height);
                layer.sprite_slice(
                    name,
                    [
                        u * region.width,
                        v * region.height,
                        (u2 - u) * region.width,
                        (v2 - v) * region.height,
                    ],
                    center,
                    size,
                    0.0,
                );
            } else {
                let Some(texture) = self.background_texture(name, files)? else {
                    // Renderer.drawBackground returns before the planet and callback.
                    return Ok(None);
                };
                let (u, u2) = scroll(scroll_x, w, texture.width as f32);
                let (v, v2) = scroll(scroll_y, h, texture.height as f32);
                layer.push(Primitive::TextureSprite {
                    texture_path: name.to_owned(),
                    center,
                    size,
                    uv: [u, v, u2, v2],
                    rotation: 0.0,
                });
            }
        }
        if let Some(params) = &mut rules.planet_background {
            let side = screen[0].max(screen[1]);
            let size = [side; 2];
            if self.background.planet.is_none() {
                self.background.planet = Some(Target::new(&self.gl, false)?);
            }
            let target = self.background.planet.as_mut().unwrap();
            if target.size != size {
                params.view_w = side as i32;
                params.view_h = side as i32;
                params.always_draw_atmosphere = true;
                params.draw_ui = false;
                let scene = renderer.scene(params, planets, seconds, global_time, screen, true);
                target.bind(&self.gl, size)?;
                unsafe {
                    self.gl.disable(glow::SCISSOR_TEST);
                    self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
                    self.gl.clear(glow::COLOR_BUFFER_BIT);
                }
                planet = Some((scene, target.framebuffer));
                self.environment.textures.insert(
                    PLANET_BUFFER.to_owned(),
                    Texture {
                        id: target.texture,
                        width: side,
                        height: side,
                        fixed_linear: Some(true),
                        disposed: false,
                    },
                );
            }
            let draw_size = camera.width.max(camera.height);
            layer.push(Primitive::TextureSprite {
                texture_path: PLANET_BUFFER.to_owned(),
                center,
                size: [draw_size, -draw_size],
                uv: [0.0, 0.0, 1.0, 1.0],
                rotation: 0.0,
            });
        }
        Ok(Some(BackgroundFrame { layer, planet }))
    }
}

enum RenderCall<'a> {
    Background(&'a str),
    Trigger(Trigger),
    SettingsCategory(mindustry::ui::dialogs::settings_menu_dialog::SettingsIconDraw),
}

impl Application {
    pub(crate) fn install_console_cubemap_loader(&self, hub: &mindustry::modding::script_host::HostEventHub) {
        let renderer = &self.native.as_ref().unwrap().renderer;
        crate::planet_gpu::install_cubemap_loader(hub, &renderer.gl, self.file_tree.clone());
    }

    fn script_render(
        &mut self,
        call: RenderCall<'_>,
        camera: Viewport,
        layer: &mut DrawList,
    ) -> Result<(), Box<dyn Error>> {
        let Some(scripts) = self.scripts.as_mut() else {
            return Ok(());
        };
        let native = self.native.as_ref().unwrap();
        let size = native.window.inner_size();
        let mut host = GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.planets.all,
            &mut self.ui.settings.settings,
            &self.ui.bundle,
            Some(&mut self.net),
            Some(self.local_player_id),
            false,
            scripts.event_hub(),
            &mut self.script_event_cursor,
        ).with_net_server(&mut self.net_server);
        let mouse = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        host.mouse_world = Some((mouse[0], mouse[1]));
        host.set_render_frame(camera, [size.width, size.height], &native.renderer, layer);
        match call {
            RenderCall::Trigger(trigger) => scripts.render_trigger(&mut host, trigger)?,
            RenderCall::Background(name) => scripts.draw_background(&mut host, name)?,
            RenderCall::SettingsCategory(icon) => scripts.draw_setting_icon(&mut host, icon)?,
        }
        Ok(())
    }

    pub(crate) fn draw_settings_icons(&mut self, screen: Viewport) -> Result<(), Box<dyn Error>> {
        // Keep Drawables between the background and label, inside the menu clip.
        let mut inserted = 0;
        for icon in self.ui.settings.take_icon_draws() {
            let mut image = DrawList::new();
            image.z = icon.z;
            self.script_render(RenderCall::SettingsCategory(icon), screen, &mut image)?;
            inserted += self.draw_list.insert_submission(icon.command + inserted, image);
        }
        Ok(())
    }

    pub(crate) fn fire_render_trigger(
        &mut self,
        trigger: Trigger,
        view: Viewport,
    ) -> Result<(), Box<dyn Error>> {
        self.fire_native_trigger(trigger)?;
        let mut layer = DrawList::new();
        layer.z = match trigger {
            Trigger::Draw => Layer::FLOOR,
            Trigger::DrawOver => Layer::OVERLAY_UI,
            Trigger::PostDraw => Layer::MAX,
            _ => self.draw_list.z,
        };
        self.script_render(RenderCall::Trigger(trigger), view, &mut layer)?;
        // preDraw is followed by graphics.clear(); postDraw runs after the
        // world buffer is flushed and before the UI starts its screen batch.
        if trigger == Trigger::PreDraw {
            return Ok(());
        }
        if trigger == Trigger::PostDraw {
            let size = self.native.as_ref().unwrap().window.inner_size();
            self.camera
                .project_view(&mut layer, size.width, size.height, view);
        }
        self.draw_list
            .insert_submission(self.draw_list.commands.len(), layer);
        Ok(())
    }

    fn universe_event(
        &mut self,
        trigger: Trigger,
        scene: &PlanetScene,
    ) -> Result<(), Box<dyn Error>> {
        self.fire_native_trigger(trigger)?;
        let [w, h] = scene.camera.viewport;
        let view = Viewport {
            x: w as f32 / 2.0,
            y: h as f32 / 2.0,
            width: w as f32,
            height: h as f32,
        };
        let mut layer = DrawList::new();
        self.script_render(RenderCall::Trigger(trigger), view, &mut layer)?;
        if !layer.commands.is_empty() {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .draw_planet_overlay(&mut layer, w, h)?;
        }
        Ok(())
    }

    pub(crate) fn render_universe(
        &mut self,
        scene: &PlanetScene,
        target: Option<glow::Framebuffer>,
    ) -> Result<(), Box<dyn Error>> {
        self.universe_event(Trigger::UniverseDrawBegin, scene)?;
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        if let Some(map) = self.scripts.as_ref().and_then(|s| s.event_hub().take_skybox_change()) {
            renderer.planets.skybox.set_cubemap(map);
        }
        renderer.sync_planet_meshes(&mut self.planet_renderer)?;
        renderer.planets.begin_universe(&renderer.gl, scene)?;
        self.universe_event(Trigger::UniverseDraw, scene)?;
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        renderer
            .planets
            .finish_universe(&renderer.gl, scene, target)?;
        unsafe {
            renderer.gl.use_program(Some(renderer.program));
            renderer.gl.bind_vertex_array(Some(renderer.vao));
        }
        self.universe_event(Trigger::UniverseDrawEnd, scene)
    }

    pub(crate) fn append_world_background(
        &mut self,
        screen: [u32; 2],
        camera: Viewport,
    ) -> Result<(), Box<dyn Error>> {
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        let Some(mut frame) = renderer.prepare_background(
            &mut self.logic.state.rules,
            &self.file_tree,
            &mut self.planet_renderer,
            &self.planets.all,
            self.universe.secondsf(self.logic.network_client),
            self.logic.time.global_time,
            screen,
            camera,
        )?
        else {
            return Ok(());
        };
        if let Some((scene, target)) = frame.planet {
            self.render_universe(&scene, Some(target))?;
            let gl = &self.native.as_ref().unwrap().renderer.gl;
            unsafe {
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                gl.viewport(0, 0, screen[0] as i32, screen[1] as i32);
            }
        }
        if let Some(name) = self.logic.state.rules.custom_background_callback.clone() {
            let callbacks = &mut self.native.as_mut().unwrap().renderer.background.callbacks;
            if let Some(draw) = callbacks.get_mut(&name) {
                draw(camera, &mut frame.layer);
            } else {
                self.script_render(RenderCall::Background(&name), camera, &mut frame.layer)?;
            }
        }
        self.draw_list
            .insert_submission(self.draw_list.commands.len(), frame.layer);
        Ok(())
    }
}
