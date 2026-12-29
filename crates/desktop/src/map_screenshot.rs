// Source: core/src/mindustry/core/Control.java
// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/Vars.java
//! Render a separate, uncropped world frame without advancing the simulation.
use super::Target;
use crate::Application;
use crate::gl_profiler as glow;
use mindustry::{arc::util::Time, graphics::Viewport, input::Binding, world::TILE_SIZE};
use std::{error::Error, fs, io, path::PathBuf, thread};
use crate::PhysicalSize;

pub(crate) type ScreenshotWrite = thread::JoinHandle<io::Result<PathBuf>>;

impl Application {
    pub(crate) fn update_map_screenshots(
        &mut self,
        delta: f32,
        screen: PhysicalSize<u32>,
        scale_bounds: [f32; 2],
        keyboard_focus: bool,
    ) {
        self.finish_map_screenshots(false);
        if self.logic.state.is_game()
            && !self.ui.menu.platform.mobile
            && self.input.tap(&self.bindings, Binding::Screenshot)
            && !keyboard_focus
        {
            let width = self.logic.world.unit_width() as u32;
            let height = self.logic.world.unit_height() as u32;
            let memory = u64::from(width) * u64::from(height) * 4 / 1024 / 1024;
            if memory >= 120 {
                self.ui.show_info("@screenshot.invalid");
                return;
            }
            match self.capture_map_frame(delta, screen, scale_bounds, [width, height]) {
                Ok(mut image) => {
                    let dir = self.ui.settings.settings.get_data_directory().join("screenshots");
                    self.screenshot_writes.push(thread::spawn(move || {
                        for pixel in image.pixels_mut() {
                            pixel[3] = 255;
                        }
                        fs::create_dir_all(&dir)?;
                        let file = dir.join(format!("screenshot-{}.png", Time::millis()));
                        image.save(&file).map_err(io::Error::other)?;
                        Ok(file)
                    }));
                }
                Err(error) => self.ui.show_exception("@screenshot.error", &*error),
            }
        }
    }

    fn capture_map_frame(
        &mut self,
        delta: f32,
        screen: PhysicalSize<u32>,
        scale_bounds: [f32; 2],
        size: [u32; 2],
    ) -> Result<image::RgbaImage, Box<dyn Error>> {
        let gl = self.native.as_ref().unwrap().renderer.gl.clone();
        let mut target = Target::new(&gl, false)?;
        let view = Viewport {
            width: size[0] as f32,
            height: size[1] as f32,
            x: (size[0] as f32 + TILE_SIZE) / 2.0,
            y: (size[1] as f32 + TILE_SIZE) / 2.0,
        };
        let previous = (self.camera.x, self.camera.y, self.camera.pixelated_view);
        let previous_lod = self.blocks.lod;
        let previous_list = std::mem::take(&mut self.draw_list);
        self.blocks.lod.disable = true;
        self.native.as_mut().unwrap().renderer.draw_weather = false;
        self.camera.x = view.x;
        self.camera.y = view.y;
        self.camera.pixelated_view = Some(view);
        let result = (|| {
            target.bind(&gl, size)?;
            self.draw_native_frame(delta, screen, scale_bounds, false, Some(&target))?;
            let renderer = &self.native.as_ref().unwrap().renderer;
            Ok(renderer.read_framebuffer(size[0], size[1]))
        })();
        (self.camera.x, self.camera.y, self.camera.pixelated_view) = previous;
        self.native.as_mut().unwrap().renderer.draw_weather = true;
        self.blocks.lod = previous_lod;
        self.draw_list = previous_list;
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.viewport(0, 0, screen.width as i32, screen.height as i32);
        }
        target.dispose(&gl);
        result
    }

    /// Publish completed writes on the application thread. Keep unfinished
    /// writes alive across frames, and finish them before closing the game.
    pub(crate) fn finish_map_screenshots(&mut self, closing: bool) {
        for writer in std::mem::take(&mut self.screenshot_writes) {
            if !closing && !writer.is_finished() {
                self.screenshot_writes.push(writer);
                continue;
            }
            match writer.join().unwrap() {
                Ok(file) => self.ui.show_info_fade(
                    self.ui.bundle.format("screenshot", &[&file.to_string_lossy()]),
                ),
                Err(error) => self.ui.show_exception("@screenshot.error", &error),
            }
        }
    }
}
