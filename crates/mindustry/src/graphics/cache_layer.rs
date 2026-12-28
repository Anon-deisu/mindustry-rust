// Source: core/src/mindustry/graphics/CacheLayer.java
use crate::arc::graphics::Color;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceShader {
    Water,
    Mud,
    Tar,
    Slag,
    Arkycite,
    Cryofluid,
    Space,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheLayer {
    pub id: i32,
    pub liquid: bool,
    pub shader: Option<SurfaceShader>,
}

/// GPU operations required by ShaderLayer's begin/end ordering.
pub trait CacheLayerBackend {
    fn begin_effect_buffer(&mut self, clear: Color);
    fn begin_floor_draw(&mut self);
    fn end_effect_buffer(&mut self);
    fn blit_effect_buffer(&mut self, shader: SurfaceShader);
}

impl CacheLayer {
    pub const WATER: i32 = 0;
    pub const MUD: i32 = 1;
    pub const TAR: i32 = 2;
    pub const SLAG: i32 = 3;
    pub const ARKYCITE: i32 = 4;
    pub const CRYOFLUID: i32 = 5;
    pub const SPACE: i32 = 6;
    pub const NORMAL: i32 = 7;
    pub const WALLS: i32 = 8;
    pub const fn is_liquid_id(id: i32) -> bool {
        matches!(
            id,
            Self::WATER | Self::MUD | Self::CRYOFLUID | Self::TAR | Self::SLAG | Self::ARKYCITE
        )
    }
    pub const fn shader_for_id(id: i32) -> Option<SurfaceShader> {
        match id {
            Self::WATER => Some(SurfaceShader::Water),
            Self::MUD => Some(SurfaceShader::Mud),
            Self::CRYOFLUID => Some(SurfaceShader::Cryofluid),
            Self::TAR => Some(SurfaceShader::Tar),
            Self::SLAG => Some(SurfaceShader::Slag),
            Self::ARKYCITE => Some(SurfaceShader::Arkycite),
            Self::SPACE => Some(SurfaceShader::Space),
            _ => None,
        }
    }
    pub const fn liquid_for_id(id: i32) -> bool {
        Self::is_liquid_id(id)
    }
    pub fn new() -> Self {
        Self {
            id: 0,
            liquid: false,
            shader: None,
        }
    }
    pub fn shader(shader: SurfaceShader, liquid: bool) -> Self {
        Self {
            id: 0,
            liquid,
            shader: Some(shader),
        }
    }
    pub fn begin(&self, animate_water: bool, backend: &mut impl CacheLayerBackend) {
        if self.shader.is_some() && animate_water {
            backend.begin_effect_buffer(Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            });
            backend.begin_floor_draw();
        }
    }
    pub fn end(&self, animate_water: bool, backend: &mut impl CacheLayerBackend) {
        if let Some(shader) = self.shader {
            if !animate_water {
                return;
            }
            backend.end_effect_buffer();
            backend.blit_effect_buffer(shader);
            backend.begin_floor_draw();
        }
    }
}
impl Default for CacheLayer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, Default)]
pub struct CacheLayers {
    pub all: Vec<CacheLayer>,
}

impl CacheLayers {
    pub fn init() -> Self {
        use SurfaceShader::*;
        let mut result = Self::default();
        result.add_last([
            CacheLayer::shader(Water, true),
            CacheLayer::shader(Mud, true),
            CacheLayer::shader(Tar, true),
            CacheLayer::shader(Slag, true),
            CacheLayer::shader(Arkycite, true),
            CacheLayer::shader(Cryofluid, true),
            CacheLayer::shader(Space, false),
            CacheLayer::new(),
            CacheLayer::new(),
        ]);
        result
    }
    pub fn add(&mut self, layers: impl IntoIterator<Item = CacheLayer>) {
        for layer in layers {
            self.add_at(CacheLayer::NORMAL, layer);
        }
    }
    pub fn add_last(&mut self, layers: impl IntoIterator<Item = CacheLayer>) {
        self.all.extend(layers);
        self.reindex();
    }
    pub fn add_at(&mut self, index: i32, layer: CacheLayer) {
        let index = index.min(self.all.len() as i32 - 1).max(0);
        self.all.insert(index as usize, layer);
        self.reindex();
    }
    fn reindex(&mut self) {
        for (i, layer) in self.all.iter_mut().enumerate() {
            layer.id = i as i32;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CacheLayer, CacheLayers, SurfaceShader};

    #[test]
    fn default_cache_layer_ids_match_java_registration_order() {
        let layers = CacheLayers::init();
        let expected = [
            (CacheLayer::WATER, Some(SurfaceShader::Water), true),
            (CacheLayer::MUD, Some(SurfaceShader::Mud), true),
            (CacheLayer::TAR, Some(SurfaceShader::Tar), true),
            (CacheLayer::SLAG, Some(SurfaceShader::Slag), true),
            (CacheLayer::ARKYCITE, Some(SurfaceShader::Arkycite), true),
            (CacheLayer::CRYOFLUID, Some(SurfaceShader::Cryofluid), true),
            (CacheLayer::SPACE, Some(SurfaceShader::Space), false),
            (CacheLayer::NORMAL, None, false),
            (CacheLayer::WALLS, None, false),
        ];
        assert_eq!(layers.all.len(), expected.len());
        for (layer, (id, shader, liquid)) in layers.all.iter().zip(expected) {
            assert_eq!(layer.id, id);
            assert_eq!(layer.shader, shader);
            assert_eq!(layer.liquid, liquid);
            assert_eq!(CacheLayer::shader_for_id(id), shader);
            assert_eq!(CacheLayer::is_liquid_id(id), liquid);
        }
    }
}
