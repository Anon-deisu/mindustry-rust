// Source: core/src/mindustry/world/blocks/logic/LogicDisplay.java
// Source: Arc/arc-core/src/arc/graphics/g2d/{Lines,SpriteBatch}.java
// Source: Arc/arc-core/src/arc/graphics/Color.java
use crate::arc::math::{Angles, Mat};
use crate::graphics::draw::{DrawList, Primitive};
use crate::{
    arc::graphics::Color,
    ctype::ContentType,
    logic::{LExecutor, LogicAccess},
    world::{
        Block, Building, BuildingRef,
        meta::{BlockGroup, env},
    },
};
use std::collections::VecDeque;
use std::{cell::{Cell, RefCell}, rc::Rc, sync::atomic::{AtomicU64, Ordering}};

static NEXT_DISPLAY_BUFFER: AtomicU64 = AtomicU64::new(0);

pub struct LogicDisplayBufferData {
    pub id: u64,
    pub width: i32,
    pub height: i32,
    disposed: Cell<bool>,
    native: RefCell<Option<LogicDisplayNative>>,
}
struct LogicDisplayNative {
    texture: crate::graphics::draw::TextureAllocation,
    release_framebuffer: Box<dyn Fn()>,
}
impl std::fmt::Debug for LogicDisplayBufferData {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("LogicDisplayBufferData").field("id", &self.id)
            .field("width", &self.width).field("height", &self.height)
            .field("disposed", &self.disposed.get()).finish()
    }
}
/// The original nullable FrameBuffer object shared by a display root, merge
/// references and its native GPU allocation. Clone retains that one object.
#[derive(Clone, Debug)]
pub struct LogicDisplayBuffer(Rc<LogicDisplayBufferData>);
impl LogicDisplayBuffer {
    pub fn new(width: i32, height: i32) -> Self {
        // Arc FrameBuffer.create limits each attachment dimension independently.
        Self(Rc::new(LogicDisplayBufferData {
            id: NEXT_DISPLAY_BUFFER.fetch_add(1, Ordering::Relaxed),
            width: width.max(2), height: height.max(2),
            disposed: Cell::new(false), native: RefCell::new(None),
        }))
    }
    pub fn bind_native(&self, texture: crate::graphics::draw::TextureAllocation, release_framebuffer: impl Fn() + 'static) {
        *self.native.borrow_mut() = Some(LogicDisplayNative {
            texture, release_framebuffer: Box::new(release_framebuffer),
        });
    }
    pub fn dispose(&self) {
        let native = self.native.borrow_mut().take();
        if let Some(native) = native {
            // GLFrameBuffer disposes color attachments before its framebuffer.
            native.texture.dispose();
            (native.release_framebuffer)();
        }
        self.disposed.set(true);
    }
    pub fn is_disposed(&self) -> bool { self.disposed.get() }
}
impl std::ops::Deref for LogicDisplayBuffer {
    type Target = LogicDisplayBufferData;
    fn deref(&self) -> &Self::Target { &self.0 }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DisplayImage {
    Content { kind: ContentType, id: i32 },
    Display(i32),
}
#[derive(Clone, Debug)]
pub enum DisplayRenderOp {
    Clear(Color),
    Draw {
        list: DrawList,
        transform: Option<Mat>,
    },
    Image {
        source: DisplayImage,
        position: [f32; 2],
        size: f32,
        rotation: f32,
        color: Color,
        transform: Option<Mat>,
    },
    Glyph {
        character: u16,
        position: [f32; 2],
        color: Color,
        transform: Option<Mat>,
    },
}

#[derive(Clone, Debug)]
pub struct LogicDisplay {
    pub max_sides: i32,
    pub display_size: i32,
    pub scale_factor: f32,
    pub(crate) draw_scale: f32,
    pub background_color: Color,
}
impl Default for LogicDisplay {
    fn default() -> Self {
        Self {
            max_sides: 25,
            display_size: 64,
            scale_factor: 1.0,
            draw_scale: 1.0,
            background_color: crate::graphics::pal::Pal::DARKER_METAL,
        }
    }
}
impl LogicDisplay {
    pub const SCALE_STEP: f32 = 0.05;
    pub const DISPLAY_DRAW_TYPE: i32 = 30;
    pub(crate) fn init(&self, block: &mut Block) {
        block.clip_size = block.clip_size.max(self.scale_factor * self.draw_scale * self.display_size as f32);
    }
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.can_overdrive = false;
        block.group = BlockGroup::Logic;
        block.draw_disabled = false;
        block.env_enabled = env::ANY;
    }
}
#[derive(Clone, Debug)]
pub struct LogicDisplayBuild {
    pub buffer: Option<LogicDisplayBuffer>,
    pub commands: VecDeque<i64>,
    pub operations: i64,
    pub index: i32,
    pub root: BuildingRef,
    pub color: Color,
    pub stroke: f32,
    pub transform: Option<crate::arc::math::Mat>,
}
impl LogicDisplayBuild {
    pub const VERSION: u8 = 1;
    pub fn new(reference: BuildingRef, index: i32) -> Self {
        Self {
            buffer: None,
            commands: VecDeque::new(),
            operations: 0,
            index,
            root: reference,
            color: Color::new(1.0, 1.0, 1.0, 1.0),
            stroke: 1.0,
            transform: None,
        }
    }
    pub fn drawable(building: &Building, block: &Block, access: LogicAccess) -> bool {
        !building.dead && (access.privileged || building.team == access.team && !block.privileged)
    }
    pub fn ensure_buffer(&mut self, definition: &LogicDisplay) -> &LogicDisplayBuffer {
        self.buffer.get_or_insert_with(|| LogicDisplayBuffer::new(definition.display_size, definition.display_size))
    }
    pub fn remove_buffer(&mut self) {
        if let Some(buffer) = self.buffer.take() { buffer.dispose(); }
    }
    pub fn draw(&mut self, buffer: &[i64]) {
        let added = buffer
            .len()
            .min(LExecutor::MAX_DISPLAY_BUFFER - self.commands.len());
        self.commands.extend(&buffer[..added]);
        self.operations = self.operations.wrapping_add(1);
    }
    pub fn unpack_sign(value: i32) -> i32 {
        (value & 511) * if value & 512 != 0 { -1 } else { 1 }
    }
    /// Dependencies must be processed first, with a processing set preventing
    /// cycles, exactly as the original off-screen display-image prepass.
    pub fn image_dependencies(&self) -> Vec<i32> {
        self.commands
            .iter()
            .filter_map(|command| {
                let (kind, raw) = decode(*command);
                if kind != 10 {
                    return None;
                }
                let packed = raw[5] << 10 | raw[2];
                let id = packed >> 5;
                if packed & 31 == LogicDisplay::DISPLAY_DRAW_TYPE && id != self.index {
                    Some(id)
                } else {
                    None
                }
            })
            .collect()
    }
    /// Drains only new commands. The caller applies these operations to this
    /// display's persistent framebuffer; it must not clear it every frame.
    pub fn process_commands(&mut self, definition: &LogicDisplay) -> Vec<DisplayRenderOp> {
        let mut result = Vec::new();
        while let Some(command) = self.commands.pop_front() {
            let (kind, raw) = decode(command);
            let [x, y, p1, p2, p3, p4] = raw.map(Self::unpack_sign);
            let mut list = DrawList::new();
            list.color = self.color;
            list.stroke = self.stroke;
            match kind {
                0 => result.push(DisplayRenderOp::Clear(Color::new(
                    x as f32 / 255.0,
                    y as f32 / 255.0,
                    p1 as f32 / 255.0,
                    1.0,
                ))),
                1 => {
                    // Color.toFloatBits(int, int, int, int) packs before masking.
                    // DrawList carries floats, so apply SpriteBatch's alpha expansion here.
                    let abgr = (p2 as u32) << 24 | (p1 as u32) << 16 | (y as u32) << 8 | x as u32;
                    let packed = Color::int_to_float_color(abgr).to_bits();
                    self.color = Color::rgba8888(packed.swap_bytes());
                    self.color.a *= 255.0 / 254.0;
                }
                3 => self.stroke = x as f32,
                4 => crate::entities::effect::lines::line(
                    &mut list, x as f32, y as f32, p1 as f32, p2 as f32, true,
                ),
                5 => list.rect(x as f32, y as f32, p1 as f32, p2 as f32),
                6 => {
                    // Lines.rect uses four inward strips, including their corner overlap.
                    let (x, y, w, h) = (x as f32, y as f32, p1 as f32, p2 as f32);
                    list.rect(x, y, w, self.stroke);
                    list.rect(x, y + h, w, -self.stroke);
                    list.rect(x + w, y, -self.stroke, h);
                    list.rect(x, y, self.stroke, h);
                }
                7 => {
                    let sides = p1.min(definition.max_sides);
                    let step = 360.0 / sides as f32;
                    let points = (0..sides)
                        .map(|i| {
                            [
                                x as f32 + Angles::trnsx(step * i as f32 + p3 as f32, p2 as f32),
                                y as f32 + Angles::trnsy(step * i as f32 + p3 as f32, p2 as f32),
                            ]
                        })
                        .collect();
                    list.push(Primitive::Polygon(points));
                }
                8 => crate::graphics::drawf::line_poly(
                    &mut list, x as f32, y as f32, p1.min(definition.max_sides), p2 as f32, p3 as f32,
                ),
                9 => list.triangle([
                    [x as f32, y as f32],
                    [p1 as f32, p2 as f32],
                    [p3 as f32, p4 as f32],
                ]),
                10 => {
                    let packed = raw[5] << 10 | raw[2];
                    let content_type = packed & 31;
                    let id = packed >> 5;
                    let source = if content_type == LogicDisplay::DISPLAY_DRAW_TYPE {
                        if id == self.index {
                            continue;
                        }
                        DisplayImage::Display(id)
                    } else if let Some(kind) = ContentType::from_ordinal(content_type as u8) {
                        DisplayImage::Content { kind, id }
                    } else {
                        continue;
                    };
                    result.push(DisplayRenderOp::Image {
                        source,
                        position: [x as f32, y as f32],
                        size: p2 as f32,
                        rotation: p3 as f32,
                        color: self.color,
                        transform: self.transform,
                    });
                }
                11 => result.push(DisplayRenderOp::Glyph {
                    character: p1 as u16,
                    position: [x as f32, y as f32],
                    color: self.color,
                    transform: self.transform,
                }),
                12 => {
                    self.transform
                        .get_or_insert_with(Mat::new)
                        .translate(x as f32, y as f32);
                }
                13 => {
                    self.transform.get_or_insert_with(Mat::new).scale(
                        x as f32 * LogicDisplay::SCALE_STEP,
                        y as f32 * LogicDisplay::SCALE_STEP,
                    );
                }
                14 => {
                    self.transform
                        .get_or_insert_with(Mat::new)
                        .rotate(p1 as f32);
                }
                15 => {
                    self.transform.get_or_insert_with(Mat::new).idt();
                }
                _ => {}
            }
            if !list.commands.is_empty() {
                result.push(DisplayRenderOp::Draw {
                    list,
                    transform: self.transform,
                });
            }
        }
        result
    }
    pub fn write(&self, output: &mut impl std::io::Write) -> std::io::Result<()> {
        let mut output = crate::io::data::Writes::new(output);
        output.write_bool(self.transform.is_some())?;
        if let Some(matrix) = self.transform {
            for value in matrix.val {
                output.write_f32(value)?;
            }
        }
        Ok(())
    }
    pub fn read(&mut self, input: &mut impl std::io::Read, revision: u8) -> std::io::Result<()> {
        if revision >= 1 {
            let mut input = crate::io::data::Reads::new(input);
            if input.read_bool()? {
                let mut matrix = Mat::new();
                for value in &mut matrix.val {
                    *value = input.read_f32()?;
                }
                self.transform = Some(matrix);
            }
        }
        Ok(())
    }
}
pub fn decode(command: i64) -> (u8, [i32; 6]) {
    let bits = command as u64;
    (
        (bits & 15) as u8,
        std::array::from_fn(|i| ((bits >> (4 + i * 10)) & 1023) as i32),
    )
}
