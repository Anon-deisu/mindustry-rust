// Source: core/src/mindustry/game/MapObjectives.java (lookupRegion / prepareTexture)
use super::{Renderer, RuntimeRegionView, Region, Texture, schematic_gpu::TargetState};
use glow::HasContext;
use mindustry::{
    core::World,
    entities::UnitWorld,
    game::objective_markers::TextureReference,
    graphics::{draw::{FontKind, RegionSource, TextureRegion}, objective_marker_renderer::{MarkerAtlas, MarkerGraphics, MarkerRegion}},
    world::{BuildingRef, blocks::logic::runtime::LogicDefinition},
};
use std::{cell::RefCell, collections::HashMap, io, path::{Path, PathBuf}};

fn named_region(
    _gl: &glow::Context, regions: &HashMap<String, Region>, textures: &HashMap<PathBuf, Texture>,
    error: &(String, Region), scales: &HashMap<String, f32>, name: &str,
) -> MarkerRegion {
    let found = regions.get_key_value(name).filter(|(_, region)| region.identity != error.1.identity);
    let (region, texture, uv) = if let Some((name, metadata)) = found {
        let mut region=TextureRegion::with_identity(name,metadata.width,metadata.height,metadata.identity);
        if let Some(scale)=scales.get(name) { region.scale *= *scale; }
        (region,&textures[&metadata.image],metadata.uv)
    } else if let Some(texture)=textures.get(Path::new(name)) {
        (TextureRegion::new(name,texture.width as f32,texture.height as f32),texture,[0.0,0.0,1.0,1.0])
    } else {
        (TextureRegion::with_identity(&error.0,error.1.width,error.1.height,error.1.identity),&textures[&error.1.image],error.1.uv)
    };
    MarkerRegion { region, texture:texture.allocation.clone(), uv }
}

impl MarkerAtlas for Renderer {
    fn lookup_named_region(&self,name:&str)->io::Result<MarkerRegion> {
        Ok(named_region(&self.gl,&self.regions,&self.textures,self.error_region.as_ref().unwrap(),&self.mod_region_scales,name))
    }
}
impl MarkerAtlas for RuntimeRegionView<'_> {
    fn lookup_named_region(&self,name:&str)->io::Result<MarkerRegion> {
        Ok(named_region(self.gl,self.regions,self.textures,self.error_region.as_ref().unwrap(),self.scales,name))
    }
}

/// Every capability borrows the same renderer for one original call. Neither a
/// region nor a minimap proxy keeps a RefCell guard while this callback runs.
pub struct NativeMarkerGraphics<'scope, 'renderer> {
    pub renderer: &'scope RefCell<&'renderer mut Renderer>,
}
impl mindustry::graphics::schematic_renderer::SchematicPreviewHost for NativeMarkerGraphics<'_, '_> {
    fn save_preview(
        &mut self,
        schematic: &mindustry::game::SchematicHandle,
        world: &World,
        path: &Path,
    ) -> io::Result<()> {
        // Reuse Schematics.getBuffer and the real framebuffer PNG readback.
        // No renderer guard is retained before or after this original call.
        self.renderer.borrow_mut().save_schematic_preview(schematic, world, path)
            .map_err(|cause| io::Error::other(cause.to_string()))
    }
}
impl MarkerGraphics for NativeMarkerGraphics<'_, '_> {
    fn schematic_previews(&mut self) -> &mut dyn mindustry::graphics::schematic_renderer::SchematicPreviewHost {
        self
    }
    fn lookup_region(&mut self, texture: &TextureReference, content_icon: Option<&TextureRegion>, world: &mut World, units: &mut UnitWorld) -> io::Result<MarkerRegion> {
        self.renderer.borrow_mut().lookup_marker_region(texture, content_icon, world, units)
    }
    fn prepare_texture(&mut self, texture: &TextureReference, world: &mut World, units: &mut UnitWorld) -> io::Result<bool> {
        self.renderer.borrow_mut().prepare_marker_texture(texture, world, units)
    }
    fn measure(&self, font: FontKind, text: &str, scale: f32) -> [f32; 2] {
        self.renderer.borrow().font_metrics().glyph_layout_metrics(font, text, scale)
    }
}

#[derive(Clone, Copy)]
enum BuildingTexture { Display, Canvas, Other }
fn building_texture(world: &World, units: &UnitWorld, reference: &BuildingRef) -> BuildingTexture {
    let building = world.resolve_building_ref(units, reference, None);
    if !building.added { return BuildingTexture::Other; }
    match world.processors.definitions.get(&building.block.object_id()).map(|definition| definition.borrow()) {
        Some(definition) => match &*definition {
            LogicDefinition::Display(_) | LogicDefinition::TileableDisplay(_) => BuildingTexture::Display,
            LogicDefinition::Canvas(_) => BuildingTexture::Canvas,
            _ => BuildingTexture::Other,
        },
        None => BuildingTexture::Other,
    }
}

impl Renderer {
    /// LightRenderer's first Runnable is the live objective-marker pass. It
    /// executes after the real light FBO begins, not during world submission.
    pub(crate) fn prepare_marker_light_frame(
        &mut self,
        lights: &mut mindustry::graphics::light_renderer::LightRenderer,
        lighting: &mindustry::graphics::light_renderer::Lighting,
        view: mindustry::graphics::Viewport,
        width: u32,
        height: u32,
        markers: impl FnOnce(&mut Self, &mut mindustry::graphics::DrawList) -> Result<(), Box<dyn std::error::Error>>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        self.light_ambient = None;
        if !lighting.enabled() || !lighting.enable_light {
            lights.clear();
            return Ok(());
        }
        let saved = TargetState::capture(self);
        let result = (|| {
            let [w, h] = self.light.begin(&self.gl, width, height)?;
            let mut list = mindustry::graphics::DrawList::new();
            markers(self, &mut list)?;
            for request in list.lights.drain(..) { lights.enqueue(lighting, &request); }
            let remaining = lights.take_frame(lighting).unwrap();
            list.commands.extend(remaining.commands);
            let scale = w as f32 / view.width;
            crate::camera::Camera {
                x: view.x, y: view.y, scale, target_scale: scale, pixelated_view: None,
            }.project_view(&mut list, w, h, view);
            unsafe {
                self.gl.use_program(Some(self.program));
                self.gl.bind_vertex_array(Some(self.vao));
                self.gl.uniform_2_f32(Some(&self.viewport), w as f32, h as f32);
                self.gl.uniform_matrix_3_f32_slice(Some(&self.transform_uniform), false, &mindustry::arc::math::Mat::new().val);
            }
            for command in &list.commands { self.command(command)?; }
            self.light_ambient = Some(lighting.ambient_light);
            Ok(())
        })();
        self.light.finish(&self.gl, width, height, self.screen_target);
        saved.restore(self);
        result
    }

    fn marker_region(&self, region: &TextureRegion) -> io::Result<MarkerRegion> {
        let original = region.native.as_ref().expect("Native content regions retain their loaded texture allocation");
        Ok(MarkerRegion { region: region.clone(), texture: original.texture.clone(), uv: original.uv })
    }

    pub(crate) fn lookup_marker_region(
        &mut self, value: &TextureReference, content_icon: Option<&TextureRegion>,
        world: &mut World, units: &mut UnitWorld,
    ) -> io::Result<MarkerRegion> {
        let target = TargetState::capture(self);
        let result = (|| {
            let region = match value {
                TextureReference::String(name) => return self.lookup_named_region(name),
                TextureReference::Content(_) => match content_icon {
                    Some(icon) => icon.clone(),
                    None => RegionSource::region(self, "error"),
                },
                TextureReference::Building(reference) => {
                    let name = match building_texture(world, units, reference) {
                        BuildingTexture::Display => self.ensure_marker_display(world, units, reference)
                            .map_err(|error| io::Error::other(error.to_string()))?,
                        BuildingTexture::Canvas => self.marker_canvas(world, units, reference, true)
                            .map_err(|error| io::Error::other(error.to_string()))?.unwrap(),
                        BuildingTexture::Other => "error".into(),
                    };
                    RegionSource::region(self, &name)
                }
                TextureReference::None | TextureReference::SelfHolder | TextureReference::Other(_) => RegionSource::region(self, "error"),
            };
            self.marker_region(&region)
        })();
        target.restore(self);
        result
    }

    pub(crate) fn prepare_marker_texture(&mut self, value: &TextureReference, world:&mut World, units:&mut UnitWorld) -> io::Result<bool> {
        let TextureReference::Building(reference) = value else { return Ok(true); };
        let target=TargetState::capture(self);
        let result=match building_texture(world,units,reference) {
            BuildingTexture::Display => self.prepare_marker_display(world,units,reference),
            BuildingTexture::Canvas => self.marker_canvas(world,units,reference,false).map(|texture| texture.is_some()),
            BuildingTexture::Other => Ok(true),
        }.map_err(|error|io::Error::other(error.to_string()));
        target.restore(self);
        result
    }
}
