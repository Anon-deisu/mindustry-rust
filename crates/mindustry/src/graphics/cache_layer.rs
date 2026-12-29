// Source: core/src/mindustry/graphics/CacheLayer.java
use crate::arc::graphics::Color;
use std::{ops::Index, rc::Rc};

pub enum CacheShaderSource {
    Builtin(SurfaceShader),
    Surface(String),
    Space(String),
    Load {
        fragment: String,
        vertex: String,
    },
    Raw {
        vertex: String,
        fragment: String,
        surface: bool,
    },
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum CacheShaderClass {
    Shader,
    Load,
    Surface,
    Space,
}

impl CacheShaderClass {
    pub fn class_name(self) -> &'static str {
        match self {
            Self::Shader => "arc.graphics.gl.Shader",
            Self::Load => "mindustry.graphics.Shaders.LoadShader",
            Self::Surface => "mindustry.graphics.Shaders.SurfaceShader",
            Self::Space => "mindustry.graphics.Shaders.SpaceShader",
        }
    }

    pub fn is_surface(self) -> bool {
        matches!(self, Self::Surface | Self::Space)
    }
}

/// Shader objects are compiled by the current GL host at construction, not
/// deferred until a map containing the modded floor is first rendered.
pub trait CacheShader {
    fn bind(&self);
    fn apply(&self, camera: [f32; 4], extent: [u32; 2], time: f32);
    fn class(&self) -> CacheShaderClass;
    fn is_compiled(&self) -> bool;
    fn log(&self) -> String;
    fn source(&self, fragment: bool) -> String;
    fn uniform_location(&self, name: &str) -> i32;
    fn set_uniform_f(&self, location: i32, values: &[f32]);
    fn set_uniform_i(&self, location: i32, values: &[i32]);
    fn is_disposed(&self) -> bool;
    fn dispose(&self);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SurfaceShader {
    Water,
    Mud,
    Tar,
    Slag,
    Arkycite,
    Cryofluid,
    Space,
    Caustics,
    Screenspace,
    Custom(usize),
}

impl SurfaceShader {
    pub const BUILTINS: [(Self, &'static str); 9] = [
        (Self::Water, "water"),
        (Self::Mud, "mud"),
        (Self::Tar, "tar"),
        (Self::Slag, "slag"),
        (Self::Arkycite, "arkycite"),
        (Self::Cryofluid, "cryofluid"),
        (Self::Space, "space"),
        (Self::Caustics, "caustics"),
        (Self::Screenspace, "screenspace"),
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheLayer {
    pub id: i32,
    pub liquid: bool,
    pub shader_layer: bool,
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
    pub fn named(name: &str) -> Option<i32> {
        Some(match name {
            "water" => Self::WATER,
            "mud" => Self::MUD,
            "tar" => Self::TAR,
            "slag" => Self::SLAG,
            "arkycite" => Self::ARKYCITE,
            "cryofluid" => Self::CRYOFLUID,
            "space" => Self::SPACE,
            "normal" => Self::NORMAL,
            "walls" => Self::WALLS,
            _ => return None,
        })
    }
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
            shader_layer: false,
            shader: None,
        }
    }
    pub fn shader(shader: SurfaceShader, liquid: bool) -> Self {
        Self {
            id: 0,
            liquid,
            shader_layer: true,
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

/// Java's array contains references. Inserting an element moves the array
/// slots, never the objects already referenced by blocks or mod scripts.
#[derive(Clone, Debug, Default)]
pub struct LayerArray {
    objects: Vec<CacheLayer>,
    order: Vec<i32>,
}

impl LayerArray {
    pub fn len(&self) -> usize {
        self.order.len()
    }
    pub fn is_empty(&self) -> bool {
        self.order.is_empty()
    }
    pub fn keys(&self) -> impl Iterator<Item = i32> + '_ {
        self.order.iter().copied()
    }
    pub fn iter(&self) -> impl Iterator<Item = &CacheLayer> {
        self.keys().map(|key| &self.objects[key as usize])
    }
}

impl Index<usize> for LayerArray {
    type Output = CacheLayer;
    fn index(&self, index: usize) -> &Self::Output {
        &self.objects[self.order[index] as usize]
    }
}

#[derive(Clone, Default)]
pub struct CacheLayers {
    pub all: LayerArray,
    pub revision: u64,
    pub shader_programs: std::collections::HashMap<SurfaceShader, Rc<dyn CacheShader>>,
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
    pub fn layer(&self, key: i32) -> &CacheLayer {
        &self.all.objects[key as usize]
    }
    pub fn layer_mut(&mut self, key: i32) -> &mut CacheLayer {
        &mut self.all.objects[key as usize]
    }
    pub fn declare(&mut self, layer: CacheLayer) -> i32 {
        let key = self.all.objects.len() as i32;
        self.all.objects.push(layer);
        key
    }
    pub fn register_at(&mut self, index: i32, key: i32) {
        let index = index.min(self.all.len() as i32 - 1).max(0);
        self.all.order.insert(index as usize, key);
        self.reindex();
    }
    pub fn register_last(&mut self, keys: impl IntoIterator<Item = i32>) {
        self.all.order.extend(keys);
        self.reindex();
    }
    pub fn add(&mut self, layers: impl IntoIterator<Item = CacheLayer>) {
        for layer in layers {
            self.add_at(CacheLayer::NORMAL, layer);
        }
    }
    pub fn add_last(&mut self, layers: impl IntoIterator<Item = CacheLayer>) {
        for layer in layers {
            let key = self.declare(layer);
            self.all.order.push(key);
        }
        self.reindex();
    }
    pub fn add_at(&mut self, index: i32, layer: CacheLayer) {
        let key = self.declare(layer);
        self.register_at(index, key);
    }
    pub fn invalidate(&mut self) {
        self.revision += 1;
    }
    fn reindex(&mut self) {
        for (i, &key) in self.all.order.iter().enumerate() {
            self.all.objects[key as usize].id = i as i32;
        }
        self.invalidate();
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
