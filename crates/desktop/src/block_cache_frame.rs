// Source: core/src/mindustry/graphics/BlockRenderer.java
// Source: core/src/mindustry/core/Renderer.java
use super::Renderer;
use mindustry::{
    arc::{math::{Mat, Rand}, settings::Settings},
    core::World,
    entities::UnitWorld,
    game::{GameState, fog_control::FogControl},
    graphics::{
        BlockRenderer, DrawList, Lod, Viewport,
        block_draw::{BlockGraphics, BuildingDrawContext},
        block_shadow::BlockMaskKind,
        building_cache::CacheUpload,
        draw::{RegionSource, TextureRegion},
    },
    ui::Bundle,
    world::{BuildingRef, blocks::defense::target_dummy::TargetDummyDisplay},
};
use std::error::Error;

pub(crate) struct NativeBlockDisplay<'a>(pub &'a Bundle);
impl TargetDummyDisplay for NativeBlockDisplay<'_> {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.0.format(key, &values.iter().map(String::as_str).collect::<Vec<_>>())
    }
}

pub(crate) struct NativeBlockGraphics<'a> {
    pub renderer: &'a mut Renderer,
    pub screen_size: [u32; 2],
    pub draw_displays: bool,
}
impl RegionSource for NativeBlockGraphics<'_> {
    fn region(&self, name: &str) -> TextureRegion { RegionSource::region(&*self.renderer, name) }
    fn has_region(&self, name: &str) -> bool { self.renderer.has_region(name) }
    fn is_found(&self, region: &TextureRegion) -> bool { self.renderer.is_found(region) }
}
impl BlockGraphics for NativeBlockGraphics<'_> {
    fn upload_building_caches(&mut self, uploads: &[CacheUpload]) -> Result<(), String> {
        self.renderer.upload_building_caches(uploads).map_err(|error| error.to_string())
    }
    fn draw_logic_building(
        &mut self, world: &mut World, units: &mut UnitWorld,
        reference: &BuildingRef, draw: &mut DrawList,
    ) -> Result<(), String> {
        let saved = super::schematic_gpu::TargetState::capture(self.renderer);
        self.renderer.queue_logic_building_draw(reference, draw, self.draw_displays);
        let result = self.renderer.flush_logic_payloads(world, units, draw, self.screen_size);
        saved.restore(self.renderer);
        result.map_err(|error| error.to_string())
    }
}

/// Borrowed only while the already sorted world stream executes. The two mask
/// callbacks therefore read the original tiles at their actual source Z slot.
pub(crate) struct BlockFrame<'a> {
    pub blocks: &'a mut BlockRenderer,
    pub world: &'a mut World,
    pub units: &'a mut UnitWorld,
    pub combat: &'a mindustry::entities::CombatWorld,
    pub game: &'a mut GameState,
    pub lights: &'a mut mindustry::graphics::light_renderer::LightRenderer,
    pub lighting: mindustry::graphics::light_renderer::Lighting,
    pub marker_context: mindustry::graphics::objective_marker_renderer::MarkerDrawContext<'a>,
    pub planets: &'a mindustry::content::Planets,
    pub presets: &'a mindustry::content::SectorPresets,
    pub fog: &'a FogControl,
    pub player_team: mindustry::TeamId,
    pub view: Viewport,
    pub settings: &'a Settings,
    pub bundle: &'a Bundle,
    pub ui_scale: f32,
    pub screen_size: [u32; 2],
    pub delta: f32,
}
impl BlockFrame<'_> {
    pub(crate) fn prepare_marker_lights(&mut self, renderer: &mut Renderer, weathers: &[mindustry::type_::Weather]) -> Result<(), Box<dyn Error>> {
        let world = &mut *self.world;
        let units = &mut *self.units;
        let state = &mut *self.game;
        let planets = self.planets;
        let presets = self.presets;
        let bundle = self.bundle;
        let context = self.marker_context;
        renderer.prepare_marker_light_frame(self.lights, &self.lighting, self.view,
            self.screen_size[0], self.screen_size[1], |renderer, draw| {
                crate::native_markers::draw_channel_parts(world, units, state, weathers, renderer,
                    planets, presets, bundle, mindustry::game::MarkerChannel::Light, context, draw)
            })
    }
    pub(crate) fn draw_cached_layer(
        &mut self, renderer: &mut Renderer, layer: usize, transform: &Mat, extent: [u32; 2],
    ) -> Result<(), Box<dyn Error>> {
        if layer == 0 {
            let display = NativeBlockDisplay(self.bundle);
            let context = BuildingDrawContext {
                fog: self.fog,
                campaign: self.game.is_campaign(),
                rules: &self.game.rules,
                editor: self.game.is_editor(),
                animate_shields: self.settings.get_bool("animatedwater"),
                delta: self.delta,
                paused: self.game.is_paused(),
                laser_opacity: self.blocks.laser_opacity,
                bridge_opacity: self.blocks.bridge_opacity,
                ui_scale: self.ui_scale,
                display: &display,
            };
            let lod = self.blocks.lod;
            let mut graphics = NativeBlockGraphics {
                renderer: &mut *renderer, screen_size: self.screen_size,
                draw_displays: !self.settings.get_bool("hidedisplays"),
            };
            let game = &*self.game;
            self.blocks.prepare_building_cache(
                self.world, self.units, &mut graphics, self.fog,
                self.game.is_campaign(), self.player_team, &context, true,
                &mut |world, units, graphics, random, draw| {
                    draw_payloads(world, units, graphics, random, draw, game, lod,
                        self.settings, self.bundle, self.ui_scale, self.screen_size, self.delta)
                },
            ).map_err(|error| -> Box<dyn Error> { error.into() })?;
        }
        for batch in self.blocks.cached_batches(layer) {
            renderer.draw_building_cache(batch, transform, extent);
        }
        Ok(())
    }

    pub(crate) fn draw_mask(
        &mut self, renderer: &mut Renderer, kind: BlockMaskKind, view: Viewport, transform: &Mat,
    ) -> Result<(), Box<dyn Error>> {
        let rules = &self.game.rules;
        let planets = self.planets;
        let darkness = |world: &World, x, y| crate::map_darkness(world, rules, planets, x, y);
        let updates = self.blocks.prepare_block_mask(
            kind, self.world, self.units, rules, &darkness,
        );
        for update in updates { renderer.update_block_mask(&update)?; }
        renderer.draw_block_mask(kind, self.blocks.block_mask_quad(view), transform);
        Ok(())
    }
}

pub(crate) fn draw_payloads(
    world: &mut World, units: &mut UnitWorld, graphics: &mut NativeBlockGraphics<'_>,
    random: &mut Rand, draw: &mut DrawList, game: &GameState, lod: Lod,
    settings: &Settings, bundle: &Bundle, ui_scale: f32, screen_size: [u32; 2], delta: f32,
) -> Result<(), String> {
    let time = world.time;
    let saved = super::schematic_gpu::TargetState::capture(graphics.renderer);
    let result = crate::native_payload_draw::draw_holders(
        world, units, game, time, delta, graphics.renderer, &lod, random,
        settings, bundle, ui_scale, screen_size, draw,
    );
    saved.restore(graphics.renderer);
    result
}
