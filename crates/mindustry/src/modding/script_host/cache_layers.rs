// Source: core/src/mindustry/graphics/{CacheLayer,Shaders}.java
// Source: Arc/arc-core/src/arc/graphics/gl/Shader.java
use super::{
    GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue, number_arg, string_arg,
};
use crate::graphics::cache_layer::{
    CacheLayer, CacheShader, CacheShaderClass, CacheShaderSource, SurfaceShader,
};
use std::rc::Rc;

pub(super) type Loader = Box<dyn Fn(CacheShaderSource) -> Result<Rc<dyn CacheShader>, String>>;

impl HostEventHub {
    pub fn set_cache_shader_loader(
        &self,
        loader: impl Fn(CacheShaderSource) -> Result<Rc<dyn CacheShader>, String> + 'static,
    ) {
        self.cache_shader_loader.replace(Some(Box::new(loader)));
    }

    fn load_cache_shader(
        &self,
        source: CacheShaderSource,
    ) -> Result<Rc<dyn CacheShader>, HostError> {
        let loader = self.cache_shader_loader.borrow();
        let load = loader
            .as_ref()
            .ok_or_else(|| HostError::new("Shader requires a GL context"))?;
        load(source).map_err(HostError::new)
    }
}

pub(super) fn layer_key(value: &HostValue) -> Result<i32, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::CacheLayer(key)) = &object.reference
    {
        return Ok(*key);
    }
    Err(HostError::new("Expected CacheLayer"))
}

fn shader_key(value: &HostValue) -> Result<Option<SurfaceShader>, HostError> {
    if let HostValue::Object(object) = value
        && let Some(HostReference::CacheShader(key)) = &object.reference
    {
        return Ok(Some(*key));
    }
    if matches!(value, HostValue::Null) {
        return Ok(None);
    }
    Err(HostError::new("Expected Shader"))
}

impl GameHost<'_> {
    pub(super) fn cache_layer_handle(&self, key: i32) -> HostValue {
        let class = if self.logic.world.cache_layers.layer(key).shader_layer {
            "mindustry.graphics.CacheLayer.ShaderLayer"
        } else {
            "mindustry.graphics.CacheLayer"
        };
        HostHandle::new(class, format!("cache-layer:object:{key}"))
            .retaining(HostReference::CacheLayer(key))
    }

    fn cache_shader_handle(&self, kind: Option<SurfaceShader>) -> HostValue {
        let Some(kind) = kind else {
            return HostValue::Null;
        };
        if self.headless {
            return HostValue::Null;
        }
        let class = match kind {
            SurfaceShader::Space => CacheShaderClass::Space,
            SurfaceShader::Screenspace => CacheShaderClass::Load,
            SurfaceShader::Custom(_) => {
                self.logic.world.cache_layers.shader_programs[&kind].class()
            }
            _ => CacheShaderClass::Surface,
        }
        .class_name();
        HostHandle::new(class, format!("cache-layer:shader:{kind:?}"))
            .retaining(HostReference::CacheShader(kind))
    }

    pub(super) fn cache_layer_field(
        &self,
        object: &HostHandle,
        name: &str,
    ) -> Result<HostValue, HostError> {
        let layers = &self.logic.world.cache_layers;
        match object.key() {
            "cache-layer:CacheLayer" if name == "all" => {
                return Ok(HostValue::Array(
                    layers
                        .all
                        .keys()
                        .map(|key| self.cache_layer_handle(key))
                        .collect(),
                ));
            }
            "cache-layer:CacheLayer" => {
                if let Some(key) = CacheLayer::named(name) {
                    return Ok(self.cache_layer_handle(key));
                }
            }
            "cache-layer:Shaders" => {
                for (kind, field) in SurfaceShader::BUILTINS {
                    if field == name {
                        return Ok(self.cache_shader_handle(Some(kind)));
                    }
                }
            }
            _ => {}
        }
        if let Some(HostReference::CacheLayer(key)) = &object.reference {
            let layer = layers.layer(*key);
            match name {
                "id" => return Ok(HostValue::Number(layer.id.into())),
                "liquid" => return Ok(HostValue::Bool(layer.liquid)),
                "shader" if layer.shader_layer => return Ok(self.cache_shader_handle(layer.shader)),
                _ => {}
            }
        }
        Err(HostError::new(format!(
            "Unknown {} field '{name}'",
            object.class()
        )))
    }

    pub(super) fn set_cache_layer_field(
        &mut self,
        object: &HostHandle,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        if let Some(HostReference::CacheLayer(key)) = &object.reference {
            let layer = self.logic.world.cache_layers.layer_mut(*key);
            match (name, value) {
                ("id", HostValue::Number(id)) => layer.id = id as i32,
                ("liquid", HostValue::Bool(liquid)) => layer.liquid = liquid,
                ("shader", value) if layer.shader_layer => layer.shader = shader_key(&value)?,
                _ => return Err(HostError::new(format!("Invalid CacheLayer field '{name}'"))),
            }
            return Ok(());
        }
        Err(HostError::new(format!(
            "Cannot set {}.{name}",
            object.class()
        )))
    }

    pub(super) fn call_cache_layer(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        if let Some(HostReference::CacheShader(kind)) = &object.reference {
            return self.call_cache_shader(*kind, name, args);
        }
        if object.key() == "cache-layer:Shaders" {
            let source = match (name, args) {
                ("newLoadShader", [HostValue::String(fragment), HostValue::String(vertex)]) => {
                    CacheShaderSource::Load {
                        fragment: fragment.clone(),
                        vertex: vertex.clone(),
                    }
                }
                ("newSpaceShader", [HostValue::String(name)]) => {
                    CacheShaderSource::Space(name.clone())
                }
                ("newSurfaceShader", [HostValue::String(name)]) => {
                    CacheShaderSource::Surface(name.clone())
                }
                (
                    "newShader" | "newSurfaceShader",
                    [HostValue::String(vertex), HostValue::String(fragment)],
                ) => CacheShaderSource::Raw {
                    vertex: vertex.clone(),
                    fragment: fragment.clone(),
                    surface: name == "newSurfaceShader",
                },
                _ => return Err(HostError::new(format!("Invalid Shaders.{name} arguments"))),
            };
            let shader = self.event_hub.load_cache_shader(source)?;
            let programs = &mut self.logic.world.cache_layers.shader_programs;
            let kind = SurfaceShader::Custom(programs.len());
            programs.insert(kind, shader);
            return Ok(self.cache_shader_handle(Some(kind)));
        }
        let layers = &mut self.logic.world.cache_layers;
        match (name, args) {
            ("new", []) => {
                let key = layers.declare(CacheLayer::new());
                return Ok(self.cache_layer_handle(key));
            }
            ("newShaderLayer", [shader]) | ("newShaderLayer", [shader, HostValue::Bool(_)]) => {
                let key = layers.declare(CacheLayer {
                    shader_layer: true,
                    shader: shader_key(shader)?,
                    liquid: !matches!(args.get(1), Some(HostValue::Bool(false))),
                    ..CacheLayer::new()
                });
                return Ok(self.cache_layer_handle(key));
            }
            ("add", [HostValue::Number(index), value]) => {
                layers.register_at(*index as i32, layer_key(value)?)
            }
            ("add" | "addLast", _) => {
                let args = match args {
                    [HostValue::Array(layers)] => layers.as_slice(),
                    args => args,
                };
                let keys = args.iter().map(layer_key).collect::<Result<Vec<_>, _>>()?;
                if name == "addLast" {
                    layers.register_last(keys);
                } else {
                    for key in keys {
                        // Each vararg is inserted at the literal index 7, not
                        // at normal.id after the previous insertion.
                        layers.register_at(CacheLayer::NORMAL, key);
                    }
                }
            }
            _ => {
                return Err(HostError::new(format!(
                    "Invalid CacheLayer.{name} arguments"
                )));
            }
        }
        Ok(HostValue::Undefined)
    }

    fn call_cache_shader(
        &mut self,
        kind: SurfaceShader,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let programs = &mut self.logic.world.cache_layers.shader_programs;
        let shader = match programs.entry(kind) {
            std::collections::hash_map::Entry::Occupied(entry) => entry.into_mut().clone(),
            std::collections::hash_map::Entry::Vacant(entry) => {
                let shader = self
                    .event_hub
                    .load_cache_shader(CacheShaderSource::Builtin(kind))?;
                entry.insert(shader.clone());
                shader
            }
        };
        match name {
            "isDisposed" => return Ok(HostValue::Bool(shader.is_disposed())),
            "dispose" => shader.dispose(),
            _ if shader.is_disposed() => return Err(HostError::new("Shader has been disposed")),
            "bind" => shader.bind(),
            "isCompiled" => return Ok(HostValue::Bool(shader.is_compiled())),
            "getLog" => return Ok(HostValue::String(shader.log())),
            "getVertexShaderSource" => return Ok(HostValue::String(shader.source(false))),
            "getFragmentShaderSource" => return Ok(HostValue::String(shader.source(true))),
            "apply" if shader.class().is_surface() => {
                let (view, extent) = self.graphics_view()?;
                shader.apply(
                    [view.x, view.y, view.width, view.height],
                    extent,
                    self.logic.time.time,
                );
            }
            "apply" => {} // Shader.apply has an empty implementation in Arc.
            "textureName" if shader.class().is_surface() => {
                let texture = if kind == SurfaceShader::Caustics {
                    "caustics"
                } else {
                    "noise"
                };
                return Ok(HostValue::String(texture.into()));
            }
            "hasUniform" | "getUniformLocation" | "fetchUniformLocation" => {
                let uniform = string_arg(args, 0)?;
                let location = shader.uniform_location(uniform);
                if name == "hasUniform" {
                    return Ok(HostValue::Bool(location >= 0));
                }
                if name == "fetchUniformLocation"
                    && location < 0
                    && matches!(args.get(1), Some(HostValue::Bool(true)))
                {
                    return Err(HostError::new(format!(
                        "no uniform with name '{uniform}' in shader"
                    )));
                }
                return Ok(HostValue::Number(location.into()));
            }
            "setUniformf" | "setUniformi" if (2..=5).contains(&args.len()) => {
                let uniform = match &args[0] {
                    HostValue::String(name) => shader.uniform_location(name),
                    HostValue::Number(location) => *location as i32,
                    _ => return Err(HostError::new("Expected uniform name or location")),
                };
                let numbers = (1..args.len()).map(|i| number_arg(args, i));
                if name == "setUniformf" {
                    let values = numbers
                        .map(|n| n.map(|x| x as f32))
                        .collect::<Result<Vec<_>, _>>()?;
                    shader.set_uniform_f(uniform, &values);
                } else {
                    let values = numbers
                        .map(|n| n.map(|x| x as i32))
                        .collect::<Result<Vec<_>, _>>()?;
                    shader.set_uniform_i(uniform, &values);
                }
            }
            _ => return Err(HostError::new(format!("Invalid Shader.{name} arguments"))),
        }
        Ok(HostValue::Undefined)
    }
}
