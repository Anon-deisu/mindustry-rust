// Source: core/src/mindustry/graphics/FloorRenderer.java (drawFloor, drawLayer)
// Source: core/src/mindustry/entities/comp/BulletComp.java (draw)
use super::{Renderer, SpriteRun, append_quad, block_cache_frame::BlockFrame};
use glow::HasContext;
use mindustry::{
    arc::{graphics::Color, math::Mat},
    graphics::{
        DrawList, Layer, Viewport,
        draw::{BlendMode, Primitive, UnderwaterDraw},
    },
};
use std::error::Error;

impl Renderer {
    /// Renderer.draw's separate wall-cache callback follows the floor recache,
    /// at Layer.block - 0.09. It does not consume or replay underwater bodies.
    pub(super) fn draw_floor_walls(
        &mut self, blocks: &mut BlockFrame<'_>, view: Viewport,
        transform: &Mat, extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        if !blocks.blocks.floor.is_loaded() { return Ok(()); }
        let mut draw = DrawList::new();
        blocks.blocks.floor.draw_layer(
            mindustry::graphics::cache_layer::CacheLayer::WALLS, view, &mut draw,
        );
        self.floor_alpha_blending = true;
        self.begin_floor_batch(extent);
        self.draw_floor_commands(&draw, transform)?;
        self.floor_alpha_blending = false;
        self.set_draw_state(Color::CLEAR, BlendMode::Normal, transform);
        Ok(())
    }

    /// The original Layer.floor callback runs after Groups.draw has enqueued
    /// underwater bodies, not while the outer command stream is being built.
    pub(super) fn draw_floor_frame(
        &mut self, blocks: &mut BlockFrame<'_>, underwater: &mut Vec<UnderwaterDraw>,
        view: Viewport, process_changes: bool, ignore_walls: bool,
        transform: &Mat, extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        if !blocks.blocks.floor.is_loaded() { return Ok(()); }
        let layers = blocks.blocks.floor.prepare_layers(
            blocks.world, self, view, process_changes, ignore_walls,
        );
        let animate_water = blocks.settings.get_bool("animatedwater");
        let mut draw = DrawList::new();
        draw.z = Layer::FLOOR;
        self.floor_alpha_blending = true;
        for layer in layers {
            // Renderer.effectBuffer retains full graphics dimensions even
            // inside Pixelator. Reconstruct that same camera projection for
            // the nested target rather than changing the camera's world view.
            let mut layer_transform = *transform;
            let saved = if animate_water && layer.shader.is_some() {
                let saved = super::schematic_gpu::TargetState::capture(self);
                self.floor_surface.begin(&self.gl, blocks.screen_size)?;
                layer_transform.mul_left(&Mat::from_values([
                    blocks.screen_size[0] as f32 / extent[0] as f32, 0.0, 0.0,
                    0.0, blocks.screen_size[1] as f32 / extent[1] as f32, 0.0,
                    0.0, 0.0, 1.0,
                ]));
                self.begin_floor_batch(blocks.screen_size);
                Some(saved)
            } else {
                self.begin_floor_batch(extent);
                None
            };
            blocks.blocks.floor.draw_layer(layer.id, view, &mut draw);
            self.draw_floor_commands(&draw, &layer_transform)?;
            draw.commands.clear();

            if layer.liquid && !underwater.is_empty() {
                draw.blend = BlendMode::Underwater;
                // Retain each original allocation; type, position, endpoint,
                // trail and draw state are read anew for every liquid layer.
                for body in underwater.iter() {
                    match body {
                        UnderwaterDraw::Bullet(reference) => blocks.combat.draw_body_ref(
                            reference, &mut draw, self, &blocks.blocks.lod,
                            blocks.world, blocks.units,
                        ),
                    }
                }
                self.draw_floor_commands(&draw, &layer_transform)?;
                draw.commands.clear();
                for light in draw.lights.drain(..) {
                    blocks.lights.enqueue(&blocks.lighting, &light);
                }
                draw.blend = BlendMode::Normal;
                // FloorRenderer explicitly applies normal blending after the
                // batch flush, then rebinds its floor shader/texture.
                self.set_draw_state(draw.mix, BlendMode::Normal, &layer_transform);
            }
            if let Some(saved) = saved {
                saved.restore(self);
                self.floor_surface.blit(&self.gl, layer.shader.unwrap(), view,
                    blocks.screen_size, blocks.world.time);
                self.begin_floor_batch(extent);
            }
        }
        // A frame with no visible liquid still consumes the queue here. Never
        // clear after one layer: a shoreline body must be replayed in each mask.
        underwater.clear();
        self.floor_alpha_blending = false;
        self.set_draw_state(Color::CLEAR, BlendMode::Normal, transform);
        Ok(())
    }

    fn begin_floor_batch(&self, extent: [u32; 2]) {
        unsafe {
            self.gl.use_program(Some(self.program));
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.uniform_2_f32(Some(&self.viewport), extent[0] as f32, extent[1] as f32);
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.enable(glow::BLEND);
        }
    }

    /// FloorRenderer calls runnables while the outer sorted batch is flushing;
    /// nested body commands execute in submission order, regardless of z().
    /// The existing sprite-run implementation is shared without reordering the
    /// already-validated outer RenderStep stream or its request boundaries.
    fn draw_floor_commands(&mut self, list: &DrawList, outer: &Mat) -> Result<(), Box<dyn Error>> {
        let mut sprite_run = None;
        let mut sprite_vertices = Vec::new();
        for command in &list.commands {
            if let Primitive::Sprite { region, center, size, origin, rotation } = &command.primitive {
                let (points, uv, texture) = self.sprite_geometry(region, *center, *size, *origin, *rotation)?;
                let mut transform = command.transform;
                transform.mul_left(outer);
                let run = SpriteRun { texture, mix: command.mix, blend: command.blend, transform };
                if sprite_run.as_ref().is_some_and(|active: &SpriteRun| !active.matches(&run)) {
                    self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                }
                sprite_run = Some(run);
                append_quad(&mut sprite_vertices, points, uv, command.color);
            } else {
                self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
                self.command_with_transform(command, Some(outer))?;
            }
        }
        self.flush_sprite_run(&mut sprite_run, &mut sprite_vertices);
        Ok(())
    }
}
