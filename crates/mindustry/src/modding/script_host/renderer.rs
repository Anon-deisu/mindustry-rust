// Source: core/src/mindustry/core/Renderer.java
// Source: core/src/mindustry/graphics/Layer.java
// Source: core/src/mindustry/graphics/CubemapMesh.java
// Source: Arc/arc-core/src/arc/graphics/Cubemap.java
// Source: core/src/mindustry/mod/Scripts.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Draw.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java
// Source: Arc/arc-core/src/arc/graphics/Color.java
// Source: Arc/arc-core/src/arc/mock/MockGraphics.java
//! Draw calls borrow the caller's batch, while the client owns Core.atlas
//! throughout script loading, event dispatch and rendering.
use super::{
    GameHost, HostError, HostEventHub, HostHandle, HostReference, HostValue, number_arg,
    number_value, string_arg, string_value,
};
use crate::{
    arc::{graphics::Color, math::Mathf, mock_graphics::MockGraphics},
    graphics::{
        BlendMode, DrawList, Layer, Primitive, TextureRegion, Viewport,
        cubemap_mesh::Cubemap, draw::RegionSource,
    },
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::HashMap,
    rc::Rc,
};

#[derive(Clone, Debug)]
pub(super) enum DrawObject {
    Color(Rc<Cell<Color>>),
    Region(TextureRegion),
    Cubemap(Rc<dyn Cubemap>),
}

type CubemapLoader = Box<dyn Fn(&str) -> Result<Rc<dyn Cubemap>, String>>;

#[derive(Clone, Default)]
pub(super) struct Graphics {
    backgrounds: Rc<RefCell<HashMap<String, u64>>>,
    atlas: Rc<OnceCell<Rc<dyn RegionSource>>>,
    colors: Rc<RefCell<HashMap<String, Rc<Cell<Color>>>>>,
    last_view: Rc<Cell<Option<(Viewport, [u32; 2])>>>,
    headless: Rc<OnceCell<Rc<MockGraphics>>>,
    cubemap_loader: Rc<RefCell<Option<CubemapLoader>>>,
    pending_cubemap: Rc<RefCell<Option<Rc<dyn Cubemap>>>>,
}

pub(super) struct Frame<'a> {
    draw: &'a mut DrawList,
    atlas: &'a dyn RegionSource,
    camera: Viewport,
}

impl HostEventHub {
    pub fn set_atlas(&self, atlas: Rc<dyn RegionSource>) {
        assert!(self.graphics.atlas.set(atlas).is_ok());
    }

    pub fn atlas(&self) -> Rc<dyn RegionSource> {
        self.graphics.atlas.get().unwrap().clone()
    }

    pub fn bind_mock_graphics(&self, graphics: &Rc<MockGraphics>) {
        self.graphics.headless.set(graphics.clone()).unwrap();
    }

    pub fn set_graphics_view(&self, camera: Viewport, screen: [u32; 2]) {
        self.graphics.last_view.set(Some((camera, screen)));
    }

    pub(crate) fn background_callback(&self, name: &str) -> Option<u64> {
        self.graphics.backgrounds.borrow().get(name).copied()
    }

    pub fn set_cubemap_loader(
        &self,
        loader: impl Fn(&str) -> Result<Rc<dyn Cubemap>, String> + 'static,
    ) {
        self.graphics.cubemap_loader.replace(Some(Box::new(loader)));
    }

    pub fn take_skybox_change(&self) -> Option<Rc<dyn Cubemap>> {
        self.graphics.pending_cubemap.take()
    }
}

pub(super) fn nullable_string(value: HostValue) -> Result<Option<String>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        value => string_value(value).map(Some),
    }
}

pub(super) fn root(name: &str) -> HostValue {
    let class = match name {
        "Layer" => "mindustry.graphics.Layer".to_owned(),
        "Time" => "arc.util.Time".to_owned(),
        "Color" => "arc.graphics.Color".to_owned(),
        "Cubemap" => "arc.graphics.Cubemap".to_owned(),
        _ => format!("arc.graphics.g2d.{name}"),
    };
    HostValue::Object(HostHandle::new(class, format!("graphics:{name}")))
}

fn num(n: f32) -> HostValue {
    HostValue::Number(n as f64)
}

pub(super) fn color_handle(c: Rc<Cell<Color>>) -> HostValue {
    HostHandle::new(
        "arc.graphics.Color",
        format!("graphics:color:{:p}", Rc::as_ptr(&c)),
    )
    .retaining(HostReference::Drawing(DrawObject::Color(c)))
}

pub(super) fn color_value(color: Color) -> HostValue {
    color_handle(Rc::new(Cell::new(color)))
}

pub(super) fn region_handle(region: TextureRegion) -> HostValue {
    HostHandle::new(
        "arc.graphics.g2d.TextureRegion",
        format!("graphics:region:{:?}", region.identity),
    )
    .retaining(HostReference::Drawing(DrawObject::Region(region)))
}

pub(super) fn color(value: &HostValue) -> Result<Color, HostError> {
    if let HostValue::Object(handle) = value {
        if let Some(HostReference::Drawing(DrawObject::Color(c))) = &handle.reference {
            return Ok(c.get());
        }
    }
    Err(HostError::new("Expected Color"))
}

fn rgba(args: &[HostValue]) -> Result<Color, HostError> {
    use HostValue::Number as N;
    Ok(match args {
        [N(bits)] => Color::rgba8888(*bits as i64 as u32),
        [c] => color(c)?,
        [c, N(a)] => Color {
            a: Mathf::clamp(*a as f32),
            ..color(c)?
        },
        [N(r), N(g), N(b)] => Color::rgb(*r as f32, *g as f32, *b as f32),
        [N(r), N(g), N(b), N(a)] => Color::new(*r as f32, *g as f32, *b as f32, *a as f32),
        [a, b, N(t)] => *color(a)?.lerp(color(b)?, *t as f32),
        [a, b, c, N(t)] => {
            let mut out = Color::WHITE;
            *out.lerp_colors(&[color(a)?, color(b)?, color(c)?], *t as f32)
        }
        _ => return Err(HostError::new("Expected Color or RGB(A) components")),
    })
}

fn named_color(name: &str) -> Result<Color, HostError> {
    Ok(match name {
        "clear" => Color::CLEAR,
        "white" => Color::WHITE,
        "black" => Color::BLACK,
        "gray" => Color::GRAY,
        "lightGray" => Color::LIGHT_GRAY,
        "darkGray" => Color::DARK_GRAY,
        "blue" => Color::BLUE,
        "navy" => Color::NAVY,
        "royal" => Color::ROYAL,
        "slate" => Color::SLATE,
        "sky" => Color::SKY,
        "cyan" => Color::CYAN,
        "teal" => Color::TEAL,
        "green" => Color::GREEN,
        "acid" => Color::ACID,
        "lime" => Color::LIME,
        "forest" => Color::FOREST,
        "olive" => Color::OLIVE,
        "yellow" => Color::YELLOW,
        "gold" => Color::GOLD,
        "goldenrod" => Color::GOLDENROD,
        "orange" => Color::ORANGE,
        "brown" => Color::BROWN,
        "tan" => Color::TAN,
        "brick" => Color::BRICK,
        "red" => Color::RED,
        "scarlet" => Color::SCARLET,
        "crimson" => Color::CRIMSON,
        "coral" => Color::CORAL,
        "salmon" => Color::SALMON,
        "pink" => Color::PINK,
        "magenta" => Color::MAGENTA,
        "purple" => Color::PURPLE,
        "violet" => Color::VIOLET,
        "maroon" => Color::MAROON,
        _ => return Err(HostError::new(format!("Unknown Color '{name}'"))),
    })
}

fn layer(name: &str) -> Result<f32, HostError> {
    Ok(match name {
        "min" => Layer::MIN,
        "background" => Layer::BACKGROUND,
        "floor" => Layer::FLOOR,
        "scorch" => Layer::SCORCH,
        "debris" => Layer::DEBRIS,
        "blockUnder" => Layer::BLOCK_UNDER,
        "block" => Layer::BLOCK,
        "blockCracks" => Layer::BLOCK_CRACKS,
        "blockAfterCracks" => Layer::BLOCK_AFTER_CRACKS,
        "blockAdditive" => Layer::BLOCK_ADDITIVE,
        "blockProp" => Layer::BLOCK_PROP,
        "blockOver" => Layer::BLOCK_OVER,
        "blockBuilding" => Layer::BLOCK_BUILDING,
        "turret" => Layer::TURRET,
        "turretHeat" => Layer::TURRET_HEAT,
        "groundUnit" => Layer::GROUND_UNIT,
        "power" => Layer::POWER,
        "legUnit" => Layer::LEG_UNIT,
        "darkness" => Layer::DARKNESS,
        "plans" => Layer::PLANS,
        "flyingUnitLow" => Layer::FLYING_UNIT_LOW,
        "bullet" => Layer::BULLET,
        "effect" => Layer::EFFECT,
        "flyingUnit" => Layer::FLYING_UNIT,
        "overlayUI" => Layer::OVERLAY_UI,
        "buildBeam" => Layer::BUILD_BEAM,
        "shields" => Layer::SHIELDS,
        "weather" => Layer::WEATHER,
        "light" => Layer::LIGHT,
        "playerName" => Layer::PLAYER_NAME,
        "fogOfWar" => Layer::FOG_OF_WAR,
        "space" => Layer::SPACE,
        "end" => Layer::END,
        "endPixeled" => Layer::END_PIXELED,
        "max" => Layer::MAX,
        _ => return Err(HostError::new(format!("Unknown Layer '{name}'"))),
    })
}

impl<'a> GameHost<'a> {
    pub fn set_render_frame(
        &mut self,
        camera: Viewport,
        screen: [u32; 2],
        atlas: &'a dyn RegionSource,
        draw: &'a mut DrawList,
    ) {
        self.event_hub.set_graphics_view(camera, screen);
        self.render_frame = Some(Frame {
            camera,
            atlas,
            draw,
        });
    }

    pub(super) fn graphics_view(&self) -> Result<(Viewport, [u32; 2]), HostError> {
        self.event_hub
            .graphics
            .last_view
            .get()
            .ok_or_else(|| HostError::new("Camera is not initialized"))
    }

    fn frame(&mut self) -> Result<&mut Frame<'a>, HostError> {
        self.render_frame
            .as_mut()
            .ok_or_else(|| HostError::new("No active draw batch"))
    }

    fn atlas(&self) -> Result<&dyn RegionSource, HostError> {
        if let Some(packer) = self.multi_packer.as_deref() {
            return Ok(packer.atlas());
        }
        self.render_frame.as_ref().map(|frame| frame.atlas)
            .or_else(|| self.event_hub.graphics.atlas.get().map(Rc::as_ref))
            .ok_or_else(|| HostError::new("No active texture atlas"))
    }

    pub(super) fn graphics_field(
        &mut self,
        object: &HostHandle,
        name: &str,
    ) -> Result<HostValue, HostError> {
        if let Some(HostReference::Drawing(resource)) = &object.reference {
            match resource {
                DrawObject::Cubemap(map) => {
                    return Ok(match name {
                        "width" => HostValue::Number(map.size()[0] as f64),
                        "height" => HostValue::Number(map.size()[1] as f64),
                        "glTarget" => HostValue::Number(0x8513 as f64),
                        _ => return Err(HostError::new(format!("Unknown Cubemap field '{name}'"))),
                    });
                }
                DrawObject::Color(c) => {
                    return Ok(num(match name {
                        "r" => c.get().r,
                        "g" => c.get().g,
                        "b" => c.get().b,
                        "a" => c.get().a,
                        _ => return Err(HostError::new(format!("Unknown Color field '{name}'"))),
                    }));
                }
                DrawObject::Region(region) => {
                    return Ok(match name {
                        "name" => HostValue::String(region.name.clone()),
                        "width" => num(region.width),
                        "height" => num(region.height),
                        _ => {
                            return Err(HostError::new(format!(
                                "Unknown TextureRegion field '{name}'"
                            )));
                        }
                    });
                }
            }
        }
        Ok(match object.key() {
            "graphics:Renderer" if name == "planets" => {
                Self::handle("mindustry.graphics.g3d.PlanetRenderer", "graphics:Planets")
            }
            "graphics:Planets" if name == "skybox" => {
                Self::handle("mindustry.graphics.CubemapMesh", "graphics:Skybox")
            }
            "graphics:Layer" => num(layer(name)?),
            "graphics:Color" => {
                let mut colors = self.event_hub.graphics.colors.borrow_mut();
                let color = colors
                    .entry(name.to_owned())
                    .or_insert(Rc::new(Cell::new(named_color(name)?)));
                color_handle(color.clone())
            }
            "graphics:Time" => num(match name {
                "globalTime" => self.logic.time.global_time,
                "time" => self.logic.time.time,
                "delta" => self.logic.time.delta,
                _ => return Err(HostError::new(format!("Unknown Time field '{name}'"))),
            }),
            "graphics:Camera" => {
                let (view, _) = self.graphics_view()?;
                num(match name {
                    "x" => view.x,
                    "y" => view.y,
                    "width" => view.width,
                    "height" => view.height,
                    _ => return Err(HostError::new(format!("Unknown Camera field '{name}'"))),
                })
            }
            "graphics:Draw" => num(match name {
                "scl" => 0.25,
                "xscl" => self.frame()?.draw.scale[0],
                "yscl" => self.frame()?.draw.scale[1],
                _ => return Err(HostError::new(format!("Unknown Draw field '{name}'"))),
            }),
            _ => {
                return Err(HostError::new(format!(
                    "Unknown {} field '{name}'",
                    object.class()
                )));
            }
        })
    }

    pub(super) fn set_graphics_field(
        &mut self,
        object: &HostHandle,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        let number = number_value(value)? as f32;
        if let Some(HostReference::Drawing(DrawObject::Color(c))) = &object.reference {
            let mut current = c.get();
            match name {
                "r" => current.r = number,
                "g" => current.g = number,
                "b" => current.b = number,
                "a" => current.a = number,
                _ => return Err(HostError::new(format!("Unknown Color field '{name}'"))),
            }
            c.set(current);
            return Ok(());
        }
        match (object.key(), name) {
            ("graphics:Draw", "xscl") => self.frame()?.draw.scale[0] = number,
            ("graphics:Draw", "yscl") => self.frame()?.draw.scale[1] = number,
            _ => {
                return Err(HostError::new(format!(
                    "Unknown {} field '{name}'",
                    object.class()
                )));
            }
        }
        Ok(())
    }

    pub(super) fn graphics_method(
        &mut self,
        object: &HostHandle,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let n = |index| number_arg(args, index).map(|n| n as f32);
        if let Some(HostReference::Drawing(resource)) = &object.reference {
            match resource {
                DrawObject::Cubemap(map) => {
                    let parameter = |index| number_arg(args, index).map(|v| v as u32);
                    match name {
                        "bind" => map.bind(if args.is_empty() { None } else { Some(parameter(0)?) }),
                        "getDepth" => return Ok(HostValue::Number(0.0)),
                        "getTextureObjectHandle" => return Ok(HostValue::Number(map.texture_handle() as f64)),
                        "getMinFilter" | "getMagFilter" => {
                            return Ok(HostValue::Number(map.filter()[usize::from(name == "getMagFilter")] as f64));
                        }
                        "getUWrap" | "getVWrap" => {
                            return Ok(HostValue::Number(map.wrap()[usize::from(name == "getVWrap")] as f64));
                        }
                        "setFilter" => map.set_filter(parameter(0)?, parameter(1)?),
                        "setWrap" => map.set_wrap(parameter(0)?, parameter(1)?),
                        "dispose" => map.dispose(),
                        _ => return Err(HostError::new(format!("Unknown Cubemap method '{name}'"))),
                    }
                    return Ok(HostValue::Undefined);
                }
                DrawObject::Color(c) => {
                    let mut value = c.get();
                    match name {
                        "cpy" => return Ok(color_value(value)),
                        "toString" => return Ok(HostValue::String(value.to_string())),
                        "rgba" => return Ok(HostValue::Number(value.rgba() as i32 as f64)),
                        "toFloatBits" => return Ok(num(value.to_float_bits())),
                        "set" => value = rgba(args)?,
                        "mul" => match args {
                            [HostValue::Number(amount)] => {
                                value.mul(*amount as f32);
                            }
                            _ => {
                                value.mul_color(rgba(args)?);
                            }
                        },
                        "add" => {
                            value.add(rgba(args)?);
                        }
                        "sub" => {
                            value.sub(rgba(args)?);
                        }
                        "lerp" => {
                            let amount = n(1)?;
                            value.lerp(color(&args[0])?, amount);
                        }
                        "mulA" => {
                            value.mul_a(n(0)?);
                        }
                        "inv" => {
                            value.inv();
                        }
                        _ => return Err(HostError::new(format!("Unknown Color method '{name}'"))),
                    }
                    c.set(value);
                    return Ok(HostValue::Object(object.clone()));
                }
                DrawObject::Region(region) => {
                    return match name {
                        "scl" => Ok(num(region.scale)),
                        "found" => Ok(HostValue::Bool(self.atlas()?.is_found(region))),
                        _ => Err(HostError::new(format!(
                            "Unknown TextureRegion method '{name}'"
                        ))),
                    };
                }
            }
        }

        match (object.key(), name) {
            ("graphics:Cubemap", "new") => {
                let loader = self.event_hub.graphics.cubemap_loader.borrow();
                let load = loader.as_ref()
                    .ok_or_else(|| HostError::new("Cubemap requires a graphics context"))?;
                let map = load(string_arg(args, 0)?).map_err(HostError::new)?;
                Ok(HostHandle::new(
                    "arc.graphics.Cubemap",
                    format!("graphics:cubemap:{:p}", Rc::as_ptr(&map)),
                ).retaining(HostReference::Drawing(DrawObject::Cubemap(map))))
            }
            ("graphics:Skybox", "setCubemap") => {
                let [HostValue::Object(HostHandle {
                    reference: Some(HostReference::Drawing(DrawObject::Cubemap(map))),
                    ..
                })] = args else {
                    return Err(HostError::new("Expected Cubemap"));
                };
                self.event_hub.graphics.pending_cubemap.replace(Some(map.clone()));
                Ok(HostValue::Undefined)
            }
            ("graphics:Renderer", "addCustomBackground") => {
                let [HostValue::String(key), HostValue::Callback(id)] = args else {
                    return Err(HostError::new(
                        "addCustomBackground requires a name and a Runnable",
                    ));
                };
                let old = self
                    .event_hub
                    .graphics
                    .backgrounds
                    .borrow_mut()
                    .insert(key.clone(), *id);
                Ok(old.map_or(HostValue::Null, HostValue::Callback))
            }
            ("graphics:Renderer", "getDisplayScale") => {
                let (camera, screen) = self.graphics_view()?;
                Ok(num(screen[0] as f32 / camera.width))
            }
            ("graphics:MockGraphics", _) => {
                let graphics = self.event_hub.graphics.headless.get().unwrap();
                Ok(match (name, args) {
                    ("getFrameId", []) => HostValue::Number(graphics.frame_id() as f64),
                    ("getDeltaTime", []) => num(graphics.delta_time()),
                    ("getFramesPerSecond", []) => HostValue::Number(graphics.frames_per_second().into()),
                    ("incrementFrameId", []) => {
                        graphics.increment_frame_id();
                        HostValue::Undefined
                    }
                    ("updateTime", []) => {
                        graphics.update_time(std::time::Instant::now());
                        HostValue::Undefined
                    }
                    ("getWidth" | "getHeight" | "getBackBufferWidth" | "getBackBufferHeight"
                        | "getPpiX" | "getPpiY" | "getPpcX" | "getPpcY" | "getDensity", []) => num(0.0),
                    ("getAspect", []) => num(f32::NAN),
                    ("getSafeInsets", []) => HostValue::Array(vec![num(0.0); 4]),
                    ("getGL20" | "getGL30" | "getBufferFormat", []) => HostValue::Null,
                    ("isHidden", []) => HostValue::Bool(true),
                    ("isPortrait" | "isGL30Available" | "supportsInstancing"
                        | "isContinuousRendering" | "isFullscreen", [])
                    | ("supportsExtension", [HostValue::String(_)])
                    | ("setFullscreen", [HostValue::Bool(_)]) => HostValue::Bool(false),
                    // Arc's mock backend intentionally ignores window and GL setters.
                    ("setGL20" | "setGL30" | "setTitle" | "setVSync" | "setContinuousRendering"
                        | "setPreferredFPS", [_])
                    | ("setWindowPosition" | "setWindowSize", [_, _])
                    | ("requestRendering", []) => HostValue::Undefined,
                    _ => return Err(HostError::new(format!("No matching MockGraphics.{name} overload"))),
                })
            }
            ("graphics:Graphics", "getWidth" | "getHeight") => Ok(num(self.graphics_view()?.1
                [usize::from(name == "getHeight")]
                as f32)),
            ("graphics:Color", "new") => Ok(color_value(if args.is_empty() {
                Color::CLEAR
            } else {
                rgba(args)?
            })),
            ("graphics:Color", "valueOf") => Color::value_of(string_arg(args, 0)?)
                .map(color_value)
                .map_err(|e| HostError::new(e.to_string())),
            ("graphics:Color", "grays") => Ok(color_value(Color::grays(n(0)?))),
            ("graphics:Color", "rgb") => Ok(color_value(Color::rgb_bytes(
                n(0)? as u8,
                n(1)? as u8,
                n(2)? as u8,
            ))),
            ("graphics:Atlas", "has") => Ok(HostValue::Bool(
                self.atlas()?.has_region(string_arg(args, 0)?),
            )),
            ("graphics:Atlas", "isFound") => {
                let [HostValue::Object(handle)] = args else {
                    return Err(HostError::new("TextureAtlas.isFound expects a TextureRegion"));
                };
                let Some(HostReference::Drawing(DrawObject::Region(region))) = &handle.reference else {
                    return Err(HostError::new("TextureAtlas.isFound expects a TextureRegion"));
                };
                Ok(HostValue::Bool(self.atlas()?.is_found(region)))
            }
            ("graphics:Atlas", "white" | "find") => {
                let atlas = self.atlas()?;
                let key = if name == "white" {
                    "white"
                } else {
                    string_arg(args, 0)?
                };
                let mut region = atlas.region(key);
                if args.len() == 2 && !atlas.is_found(&region) {
                    region = match &args[1] {
                        HostValue::String(name) => atlas.region(name),
                        HostValue::Null | HostValue::Object(_) => return Ok(args[1].clone()),
                        _ => return Err(HostError::new("Expected a region name or TextureRegion")),
                    };
                }
                Ok(region_handle(region))
            }
            ("graphics:Draw" | "graphics:Fill" | "graphics:Lines", _) => {
                self.frame()?.submit(object.key(), name, args)
            }
            _ => Err(HostError::new(format!(
                "Unknown {} method '{name}'",
                object.class()
            ))),
        }
    }
}

impl Frame<'_> {
    fn submit(
        &mut self,
        class: &str,
        method: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let n = |index| number_arg(args, index).map(|n| n as f32);
        let point = |index| Ok::<_, HostError>([n(index)?, n(index + 1)?]);
        let draw = &mut *self.draw;
        match (class, method) {
            ("graphics:Draw", "reset") => draw.reset(),
            ("graphics:Draw", "z") if args.is_empty() => return Ok(num(draw.z)),
            ("graphics:Draw", "z") => draw.z = n(0)?,
            ("graphics:Draw", "scl") => {
                draw.scale = match args.len() {
                    0 => [1.0; 2],
                    1 => [n(0)?; 2],
                    _ => point(0)?,
                }
            }
            ("graphics:Draw", "color") => {
                draw.color = if args.is_empty() {
                    Color::WHITE
                } else {
                    rgba(args)?
                }
            }
            ("graphics:Draw", "colorl") => {
                draw.color = Color::grays(n(0)?);
                if args.len() == 2 {
                    draw.color.a = Mathf::clamp(n(1)?);
                }
            }
            ("graphics:Draw", "tint") => {
                draw.color = Color {
                    a: draw.color.a,
                    ..rgba(args)?
                }
            }
            ("graphics:Draw", "mixcol") => {
                draw.mix = if args.is_empty() {
                    Color::CLEAR
                } else {
                    rgba(args)?
                }
            }
            ("graphics:Draw", "alpha") => draw.color.a = Mathf::clamp(n(0)?),
            ("graphics:Draw", "getColor") => return Ok(color_value(draw.color)),
            ("graphics:Draw", "getMixColor") => return Ok(color_value(draw.mix)),
            ("graphics:Draw", "getColorAlpha") => return Ok(num(draw.color.a)),
            ("graphics:Draw", "blend") => {
                draw.blend = match args {
                    [] => BlendMode::Normal,
                    _ => match string_arg(args, 0)? {
                        "normal" => BlendMode::Normal,
                        "additive" => BlendMode::Additive,
                        "disabled" => BlendMode::Disabled,
                        _ => return Err(HostError::new("Unknown blending mode")),
                    },
                }
            }
            ("graphics:Draw", "rect") if args.is_empty() => {
                let camera = self.camera;
                rect(draw, camera.x, camera.y, camera.width, camera.height, 0.0);
            }
            ("graphics:Draw", "rect") => {
                let region = match &args[0] {
                    HostValue::String(key) => self.atlas.region(key),
                    HostValue::Object(object) => {
                        let Some(HostReference::Drawing(DrawObject::Region(region))) =
                            &object.reference
                        else {
                            return Err(HostError::new("Draw.rect expects a TextureRegion"));
                        };
                        region.clone()
                    }
                    _ => return Err(HostError::new("Draw.rect requires a region or region name")),
                };
                let center = point(1)?;
                let size = if args.len() < 5 {
                    [
                        region.width * region.scale * draw.scale[0],
                        region.height * region.scale * draw.scale[1],
                    ]
                } else {
                    point(3)?
                };
                let origin = if args.len() == 8 {
                    point(5)?
                } else {
                    size.map(|n| n * 0.5)
                };
                let rotation = match args.len() {
                    3 | 5 => 0.0,
                    4 | 6 | 8 => n(args.len() - 1)?,
                    _ => return Err(HostError::new("Unexpected Draw.rect arguments")),
                };
                draw.push(Primitive::Sprite {
                    region: region.name,
                    center,
                    size,
                    origin,
                    rotation,
                });
            }
            ("graphics:Fill", "quad") => draw.quad([point(0)?, point(2)?, point(4)?, point(6)?]),
            ("graphics:Fill", "tri") => draw.triangle([point(0)?, point(2)?, point(4)?]),
            ("graphics:Fill", "circle") => {
                let diameter = n(2)? * 2.0;
                draw.push(Primitive::Sprite {
                    region: "circle".into(),
                    center: point(0)?,
                    size: [diameter; 2],
                    origin: [0.0; 2],
                    rotation: 0.0,
                });
            }
            ("graphics:Fill", "crect") => draw.rect(n(0)?, n(1)?, n(2)?, n(3)?),
            ("graphics:Fill", "rect") => rect(
                draw,
                n(0)?,
                n(1)?,
                n(2)?,
                n(3)?,
                if args.len() == 5 { n(4)? } else { 0.0 },
            ),
            ("graphics:Fill", "square") => rect(
                draw,
                n(0)?,
                n(1)?,
                n(2)? * 2.0,
                n(2)? * 2.0,
                if args.len() == 4 { n(3)? } else { 0.0 },
            ),
            ("graphics:Lines", "stroke") => {
                draw.stroke = n(0)?;
                if args.len() == 2 {
                    draw.color = color(&args[1])?;
                }
            }
            ("graphics:Lines", "getStroke") => return Ok(num(draw.stroke)),
            ("graphics:Lines", "line") => {
                if matches!(args.get(4), Some(HostValue::Bool(false))) {
                    draw.push(Primitive::Polyline {
                        points: vec![point(0)?, point(2)?],
                        stroke: draw.stroke,
                        closed: false,
                    });
                } else {
                    draw.line(point(0)?, point(2)?);
                }
            }
            ("graphics:Lines", "lineAngle") => {
                let [x, y] = point(0)?;
                let [angle, length] = point(2)?;
                draw.line(
                    [x, y],
                    [
                        x + Mathf::cos_deg(angle) * length,
                        y + Mathf::sin_deg(angle) * length,
                    ],
                );
            }
            ("graphics:Lines", "rect") => {
                let sx = if args.len() > 4 { n(4)? } else { 0.0 };
                let sy = if args.len() > 5 { n(5)? } else { sx };
                outline(
                    draw,
                    n(0)? - sx,
                    n(1)? - sy,
                    n(2)? + sx * 2.0,
                    n(3)? + sy * 2.0,
                );
            }
            ("graphics:Lines", "square") if args.len() == 3 => {
                let r = n(2)?;
                outline(draw, n(0)? - r, n(1)? - r, r * 2.0, r * 2.0);
            }
            ("graphics:Fill" | "graphics:Lines", "poly")
            | ("graphics:Lines", "circle" | "square") => {
                let [x, y] = point(0)?;
                let (sides, radius, angle) = match method {
                    "circle" => (11 + (n(2)? * 0.4) as i32, n(2)?, 0.0),
                    "square" => (4, n(2)?, n(3)? - 45.0),
                    _ => (
                        n(2)? as i32,
                        n(3)?,
                        if args.len() == 5 { n(4)? } else { 0.0 },
                    ),
                };
                let points = (0..sides)
                    .map(|i| {
                        let a = angle + i as f32 * (360.0 / sides as f32);
                        [
                            x + Mathf::cos_deg(a) * radius,
                            y + Mathf::sin_deg(a) * radius,
                        ]
                    })
                    .collect();
                if class == "graphics:Fill" {
                    draw.push(Primitive::Polygon(points));
                } else {
                    draw.push(Primitive::Polyline {
                        points,
                        stroke: draw.stroke,
                        closed: true,
                    });
                }
            }
            _ => return Err(HostError::new(format!("Unknown drawing method '{method}'"))),
        }
        Ok(HostValue::Undefined)
    }
}

fn rect(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32, rotation: f32) {
    draw.push(Primitive::Sprite {
        region: "white".into(),
        center: [x, y],
        size: [w, h],
        origin: [w / 2.0, h / 2.0],
        rotation,
    });
}

fn outline(draw: &mut DrawList, x: f32, y: f32, w: f32, h: f32) {
    draw.rect(x, y, w, draw.stroke);
    draw.rect(x, y + h, w, -draw.stroke);
    draw.rect(x + w, y, -draw.stroke, h);
    draw.rect(x, y, draw.stroke, h);
}
