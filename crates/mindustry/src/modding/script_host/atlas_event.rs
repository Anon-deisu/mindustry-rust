// Source: core/src/mindustry/game/EventType.java (AtlasPackEvent)
// Source: core/src/mindustry/graphics/MultiPacker.java
// Source: Arc/arc-core/src/arc/graphics/{Pixmap,g2d/PixmapRegion}.java
use super::{
    GameEvent, GameHost, HostError, HostHandle, HostReference, HostValue, number_arg, renderer,
    string_arg,
};
use crate::{
    arc::graphics::Color,
    graphics::{multi_packer::AtlasPacker, unit_icons::{RgbaImage, blend}},
    modding::scripts::{ScriptError, Scripts},
};
use std::{cell::RefCell, rc::Rc};

impl<'a> GameHost<'a> {
    pub fn dispatch_atlas_pack(
        mut self,
        scripts: &mut Scripts,
        packer: &'a mut dyn AtlasPacker,
    ) -> Result<(), ScriptError> {
        self.multi_packer = Some(packer);
        let value = Self::handle("mindustry.graphics.MultiPacker", "atlas:packer");
        scripts.dispatch_host_event(
            &mut self,
            GameEvent::host("AtlasPackEvent", [("multiPacker", value)]),
        )
    }

    fn packer(&mut self) -> Result<&mut (dyn AtlasPacker + 'a), HostError> {
        self.multi_packer.as_deref_mut().ok_or_else(|| {
            HostError::new("Calling getPixmap outside of createIcons is not supported!")
        })
    }

    pub(super) fn packer_call(
        &mut self,
        method: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Null, Number, Undefined};
        Ok(match method {
            "registerOutlined" | "isOutlined" => {
                Bool(self.packer()?.outlined(string_arg(args, 0)?, method == "registerOutlined"))
            }
            "has" if args.len() == 1 => Bool(self.packer()?.has(None, string_arg(args, 0)?)),
            "has" => {
                let page = number_arg(args, 0)? as usize;
                Bool(self.packer()?.has(Some(page), string_arg(args, 1)?))
            }
            "printStats" => {
                self.packer()?.print_stats();
                Undefined
            }
            "getPacked" | "get" => {
                let name = string_arg(args, 0)?;
                let Some(region) = self.packer()?.get(name, method == "getPacked") else {
                    return Ok(Null);
                };
                let [kind, page] = region.page;
                let image = HostHandle::new("arc.graphics.Pixmap", format!("atlas:page:{kind}:{page}"))
                    .retaining(HostReference::Pixmap(Pixmap::Page(region.page)));
                let [x, y, w, h] = region.bounds.map(|v| Number(v.into()));
                HostValue::Array(vec![image, x, y, w, h])
            }
            "add" => {
                let page = number_arg(args, 0)? as usize;
                let name = string_arg(args, 1)?.to_owned();
                let image = pixmap_arg(args, 2)?.crop(self, &args[3..])?;
                let splits = patch(&args[7])?;
                let pads = patch(&args[8])?;
                self.packer()?.add(page, name, image, splits, pads).map_err(HostError::new)?;
                Undefined
            }
            _ => return Err(HostError::new(format!("Unknown MultiPacker method '{method}'"))),
        })
    }
}

fn patch(value: &HostValue) -> Result<Option<[i32; 4]>, HostError> {
    match value {
        HostValue::Null => Ok(None),
        HostValue::Array(a) => Ok(Some([
            number_arg(a, 0)? as i32,
            number_arg(a, 1)? as i32,
            number_arg(a, 2)? as i32,
            number_arg(a, 3)? as i32,
        ])),
        _ => Err(HostError::new("Expected nine-patch int[]")),
    }
}

/// A packed Pixmap is a page handle scoped to the borrowed event. A copy or
/// crop owns independent pixels and remains usable after MultiPacker.dispose.
#[derive(Clone, Debug)]
pub(super) enum Pixmap {
    Page([usize; 2]),
    Owned(Rc<RefCell<RgbaImage>>),
}

fn pixmap_arg(args: &[HostValue], index: usize) -> Result<&Pixmap, HostError> {
    if let Some(HostValue::Object(object)) = args.get(index)
        && let Some(HostReference::Pixmap(image)) = &object.reference
    {
        return Ok(image);
    }
    Err(HostError::new("Expected Pixmap"))
}

fn owned(image: RgbaImage) -> HostValue {
    let data = Rc::new(RefCell::new(image));
    HostHandle::new("arc.graphics.Pixmap", format!("atlas:pixmap:{:p}", Rc::as_ptr(&data)))
        .retaining(HostReference::Pixmap(Pixmap::Owned(data)))
}

pub(super) fn new_pixmap(args: &[HostValue]) -> Result<HostValue, HostError> {
    Ok(owned(RgbaImage::new(number_arg(args, 0)? as u32, number_arg(args, 1)? as u32)))
}

fn rgba(value: &HostValue) -> Result<u32, HostError> {
    match value {
        HostValue::Number(bits) => Ok(*bits as i64 as u32),
        value => Ok(renderer::color(value)?.rgba()),
    }
}

impl Pixmap {
    fn with<R>(
        &self,
        host: &mut GameHost<'_>,
        use_image: impl FnOnce(&mut RgbaImage) -> R,
    ) -> Result<R, HostError> {
        Ok(match self {
            Self::Page(page) => use_image(host.packer()?.page(*page)),
            Self::Owned(data) => use_image(&mut data.borrow_mut()),
        })
    }

    fn crop(&self, host: &mut GameHost<'_>, args: &[HostValue]) -> Result<RgbaImage, HostError> {
        let x = number_arg(args, 0)? as i32;
        let y = number_arg(args, 1)? as i32;
        let w = number_arg(args, 2)? as u32;
        let h = number_arg(args, 3)? as u32;
        self.with(host, |image| image.crop(x, y, w, h))
    }

    /// Arc uses a 16.16 step for nearest-neighbor draws. The bilinear path
    /// samples using a rounded source stride, including for cropped regions.
    /// Reading the source before each write preserves overlap on a single page.
    fn draw(&self, host: &mut GameHost<'_>, args: &[HostValue]) -> Result<(), HostError> {
        let src = pixmap_arg(args, 0)?;
        let n = |index| number_arg(args, index).map(|n| n as i32);
        let (sx, sy, sw, sh) = (n(1)?, n(2)?, n(3)?, n(4)?);
        let (dx, dy, dw, dh) = (n(5)?, n(6)?, n(7)?, n(8)?);
        if sw == 0 || sh == 0 || dw == 0 || dh == 0 {
            return Ok(());
        }
        let scaled = sw != dw || sh != dh;
        let filtered = scaled && matches!(args[9], HostValue::Bool(true));
        let blending = matches!(args[10], HostValue::Bool(true));
        let dimensions = |image: &mut RgbaImage| (image.width as i32, image.height as i32);
        let (source_width, source_height) = src.with(host, dimensions)?;
        let (width, height) = self.with(host, dimensions)?;
        let axis = |size: i32, dest: i32, offset: i32| {
            let ratio = (size as f32 - 1.0) / dest as f32;
            let stride = crate::arc::math::Mathf::round(ratio).max(1);
            let fixed = (size << 16).wrapping_div(dest).wrapping_add(1);
            move |i: i32| {
                if filtered {
                    let relative = i as f32 * ratio;
                    let position = relative as i32 + offset;
                    (position, relative + offset as f32 - position as f32, stride)
                } else {
                    let delta = if scaled { i.wrapping_mul(fixed) >> 16 } else { i };
                    (offset + delta, 0.0, 0)
                }
            }
        };
        let column = axis(sw, dw, sx);
        let row = axis(sh, dh, sy);
        for i in 0..dh {
            let (y, fy, ry) = row(i);
            let ty = dy + i;
            if y < 0 || ty < 0 {
                continue;
            }
            if y >= source_height || ty >= height {
                break;
            }
            for j in 0..dw {
                let (x, fx, rx) = column(j);
                let tx = dx + j;
                if x < 0 || tx < 0 {
                    continue;
                }
                if x >= source_width || tx >= width {
                    break;
                }
                let pixel = src.with(host, |image| {
                    let get = |x, y| image.get_raw(x as u32, y as u32);
                    let a = get(x, y);
                    if !filtered {
                        return a;
                    }
                    let b = if x + rx < sw { get(x + rx, y) } else { a };
                    let c = if y + ry < sh { get(x, y + ry) } else { a };
                    let d = if x + rx < sw && y + ry < sh { get(x + rx, y + ry) } else { a };
                    let wa = (1.0 - fx) * (1.0 - fy);
                    let wb = fx * (1.0 - fy);
                    let wc = (1.0 - fx) * fy;
                    let wd = fx * fy;
                    std::array::from_fn(|k| {
                        (a[k] as f32 * wa + b[k] as f32 * wb
                            + c[k] as f32 * wc + d[k] as f32 * wd) as u8
                    })
                })?;
                self.with(host, |image| {
                    let (tx, ty) = (tx as u32, ty as u32);
                    let color = if blending { blend(pixel, image.get_raw(tx, ty)) } else { pixel };
                    image.set_raw(tx, ty, color);
                })?;
            }
        }
        Ok(())
    }

    pub(super) fn field(&self, host: &mut GameHost<'_>, name: &str) -> Result<HostValue, HostError> {
        match name {
            "width" => self.with(host, |image| HostValue::Number(image.width.into())),
            "height" => self.with(host, |image| HostValue::Number(image.height.into())),
            _ => Err(HostError::new(format!("Unknown Pixmap field '{name}'"))),
        }
    }

    pub(super) fn call(
        &self,
        host: &mut GameHost<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use HostValue::{Bool, Number, Undefined};
        match name {
            "getWidth" => self.field(host, "width"),
            "getHeight" => self.field(host, "height"),
            "getGLFormat" | "getGLInternalFormat" => Ok(Number(0x1908 as f64)),
            "getGLType" => Ok(Number(0x1401 as f64)),
            "dispose" => self.with(host, |image| {
                image.pixels = Vec::new();
                Undefined
            }),
            "isDisposed" => {
                if matches!(self, Self::Page(_)) && host.multi_packer.is_none() {
                    return Ok(Bool(true));
                }
                self.with(host, |image| Bool(image.pixels.is_empty()))
            }
            "copy" => self.with(host, |image| owned(image.clone())),
            "crop" => self.crop(host, args).map(owned),
            "flipX" => self.with(host, |image| owned(image.flip_x())),
            "flipY" => self.with(host, |image| {
                let mut copy = RgbaImage::new(image.width, image.height);
                for y in 0..image.height {
                    for x in 0..image.width {
                        copy.set_raw(x, image.height - 1 - y, image.get_raw(x, y));
                    }
                }
                owned(copy)
            }),
            "outline" => {
                let color = Color::rgba8888(rgba(&args[0])?);
                let radius = number_arg(args, 1)? as i32;
                self.with(host, |image| owned(image.outline(color, radius)))
            }
            "fill" => {
                let color = rgba(&args[0])?.to_be_bytes();
                self.with(host, |image| {
                    for pixel in image.pixels.chunks_exact_mut(4) {
                        pixel.copy_from_slice(&color);
                    }
                    Undefined
                })
            }
            "draw" => {
                self.draw(host, args)?;
                Ok(Undefined)
            }
            "get" | "getRaw" | "getClamp" | "getA" | "empty" | "in" | "set" | "setRaw" => {
                let x = number_arg(args, 0)? as i32;
                let y = number_arg(args, 1)? as i32;
                self.with(host, |image| {
                    let inside = x >= 0 && y >= 0 && x < image.width as i32 && y < image.height as i32;
                    Ok(match name {
                        "in" => Bool(inside),
                        "get" => Number(i32::from_be_bytes(image.get(x, y)).into()),
                        "getClamp" => Number(i32::from_be_bytes(image.get(
                            x.clamp(0, image.width as i32 - 1), y.clamp(0, image.height as i32 - 1),
                        )).into()),
                        "set" | "setRaw" => {
                            if inside || name == "setRaw" {
                                image.set_raw(x as u32, y as u32, rgba(&args[2])?.to_be_bytes());
                            }
                            Undefined
                        }
                        _ => {
                            let pixel = image.get_raw(x as u32, y as u32);
                            match name {
                                "getA" => Number(pixel[3].into()),
                                "empty" => Bool(pixel[3] == 0),
                                _ => Number(i32::from_be_bytes(pixel).into()),
                            }
                        }
                    })
                })?
            }
            _ => Err(HostError::new(format!("Unknown Pixmap method '{name}'"))),
        }
    }
}
