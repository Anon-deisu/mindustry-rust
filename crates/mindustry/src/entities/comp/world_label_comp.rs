// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/PosComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: annotations/src/main/java/mindustry/annotations/Annotations.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityIO.java
// Source: Arc/arc-core/src/arc/graphics/g2d/FontCache.java
use std::rc::Rc;

use crate::{
    EntityId,
    arc::{graphics::Color, math::Mathf},
    core::World,
    entities::{
        entity_group, entity_pool::EntityHandle, sync_group::SyncEntity,
        world_labels::WorldLabelContext,
    },
    graphics::{DrawList, Drawf, FontKind, Layer, draw::align},
    world::building_ref::BuildingRef,
};

/// A Posc reference retains the selected allocation, including after removal.
/// Network reads obtain the Sync variant from Groups.sync.getByID.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WorldLabelParent {
    Sync(SyncEntity),
    Building(BuildingRef),
    Bullet(EntityHandle),
    Effect(EntityHandle),
    Decal(EntityHandle),
    LaunchCore(super::LaunchCore),
    LaunchPayload(EntityHandle),
}

impl WorldLabelParent {
    pub fn id(&self) -> EntityId {
        match self {
            Self::Sync(entity) => entity.id(),
            Self::Building(entity) => entity.id(),
            Self::LaunchCore(core) => core.id(),
            Self::Bullet(entity)
            | Self::Effect(entity)
            | Self::Decal(entity)
            | Self::LaunchPayload(entity) => entity.id(),
        }
    }
}

impl From<SyncEntity> for WorldLabelParent {
    fn from(entity: SyncEntity) -> Self {
        Self::Sync(entity)
    }
}

pub type WorldLabelExpired =
    Rc<dyn Fn(&mut World, &mut dyn WorldLabelContext) -> std::io::Result<()>>;

/// Generated WorldLabel is not pooled. Its fields are initialized once;
/// EntityProcess generates neither reset() nor queueFree() for this class.
pub struct WorldLabel {
    pub id: EntityId,
    pub identity: EntityHandle,
    pub added: bool,
    pub x: f32,
    pub y: f32,
    pub text: Option<String>,
    pub font_size: f32,
    pub z: f32,
    pub flags: i8,
    pub parent: Option<WorldLabelParent>,
    pub duration: f32,
    pub expired: Option<WorldLabelExpired>,
    pub last_updated: i64,
    pub update_spacing: i64,
    pub x_last: f32,
    pub x_target: f32,
    pub y_last: f32,
    pub y_target: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct WorldLabelDrawContext {
    pub ui_scale: f32,
    pub camera_scale: f32,
    pub pixelate: bool,
}

impl WorldLabel {
    pub const FLAG_BACKGROUND: i8 = 1 << 0;
    pub const FLAG_OUTLINE: i8 = 1 << 1;
    pub const FLAG_ALIGN_LEFT: i8 = 1 << 2;
    pub const FLAG_ALIGN_RIGHT: i8 = 1 << 3;
    pub const FLAG_AUTOSCALE: i8 = 1 << 4;

    pub fn new() -> Self {
        let id = entity_group::next_id();
        Self {
            id,
            identity: EntityHandle::new(id),
            added: false,
            x: 0.0,
            y: 0.0,
            text: Some("sample text".into()),
            font_size: 1.0,
            z: Layer::PLAYER_NAME + 1.0,
            flags: Self::FLAG_BACKGROUND | Self::FLAG_OUTLINE,
            parent: None,
            duration: -1.0,
            expired: None,
            last_updated: 0,
            update_spacing: 0,
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
        }
    }

    pub fn create() -> Self {
        Self::new()
    }

    pub const fn serialize(&self) -> bool {
        false
    }

    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }

    pub fn clip_size(&self) -> f32 {
        if self.parent.is_some() {
            f32::MAX
        } else {
            self.text.as_ref().map_or(0.0, |text| {
                text.encode_utf16().count() as f32 * 10.0 * self.font_size
            })
        }
    }

    pub fn snap_sync(&mut self, now_millis: i64) {
        self.update_spacing = 16;
        self.last_updated = now_millis;
        self.x_last = self.x_target;
        self.x = self.x_target;
        self.y_last = self.y_target;
        self.y = self.y_target;
    }

    pub fn snap_interpolation(&mut self, now_millis: i64) {
        self.update_spacing = 16;
        self.last_updated = now_millis;
        self.x_last = self.x;
        self.x_target = self.x;
        self.y_last = self.y;
        self.y_target = self.y;
    }

    pub fn interpolate(&mut self, now_millis: i64) {
        if self.last_updated != 0 && self.update_spacing != 0 {
            let elapsed = now_millis.wrapping_sub(self.last_updated) as f32;
            let alpha = Mathf::min(elapsed / self.update_spacing as f32, 2.0);
            self.x = Mathf::lerp(self.x_last, self.x_target, alpha);
            self.y = Mathf::lerp(self.y_last, self.y_target, alpha);
        } else if self.last_updated != 0 {
            self.x = self.x_target;
            self.y = self.y_target;
        }
    }

    pub fn draw(
        &self,
        draw: &mut DrawList,
        context: WorldLabelDrawContext,
        measure: &mut impl FnMut(FontKind, &str, f32) -> [f32; 2],
        parent_position: &mut impl FnMut(&WorldLabelParent) -> [f32; 2],
    ) {
        let mut x = self.x;
        let mut y = self.y;
        if let Some(parent) = &self.parent {
            let position = parent_position(parent);
            x += position[0];
            y += position[1];
        }
        let line_align = if self.flags & Self::FLAG_ALIGN_LEFT != 0 {
            align::LEFT
        } else if self.flags & Self::FLAG_ALIGN_RIGHT != 0 {
            align::RIGHT
        } else {
            align::CENTER
        };
        Self::draw_at(
            self.text.as_deref(),
            x,
            y,
            self.z,
            self.flags as i32,
            self.font_size,
            align::CENTER,
            line_align,
            context,
            draw,
            measure,
        );
    }

    /// GlyphLayout measurement uses the same Fonts and scale as the submitted
    /// draw. Character-count estimates are used only by source clipSize().
    pub fn draw_at(
        text: Option<&str>,
        mut x: f32,
        mut y: f32,
        layer: f32,
        flags: i32,
        font_size: f32,
        align: i32,
        line_align: i32,
        context: WorldLabelDrawContext,
        draw: &mut DrawList,
        measure: &mut impl FnMut(FontKind, &str, f32) -> [f32; 2],
    ) {
        let Some(text) = text else { return };
        draw.z = layer;
        let z = Drawf::text_layer(draw, context.pixelate);
        let font = if flags & Self::FLAG_OUTLINE as i32 != 0 {
            FontKind::Outline
        } else {
            FontKind::Default
        };
        let scale = 0.25 * font_size
            / context.ui_scale
            / if flags & Self::FLAG_AUTOSCALE as i32 != 0 {
                0.2 * context.camera_scale + 0.05
            } else {
                1.0
            };
        let [width, height] = measure(font, text, scale);
        let background = flags & Self::FLAG_BACKGROUND as i32 != 0;
        let border = i32::from(background) as f32;
        if align & align::BOTTOM != 0 {
            y += height + border * 1.5;
        } else if align & align::TOP != 0 {
            y -= border * 1.5;
        } else {
            y += height / 2.0;
        }
        if align & align::LEFT != 0 {
            x += width / 2.0 + border;
        } else if align & align::RIGHT != 0 {
            x -= width / 2.0 + border;
        }
        if background {
            draw.color = Color::new(0.0, 0.0, 0.0, 0.3);
            draw.rect(
                x - width / 2.0 - 1.0,
                y - height - 1.5,
                width + 2.0,
                height + 3.0,
            );
            draw.color = Color::WHITE;
        }
        let tx = if line_align & align::LEFT != 0 {
            -width * 0.5
        } else if line_align & align::RIGHT != 0 {
            width * 0.5
        } else {
            0.0
        };
        let integer_positions = draw.text_integer_positions;
        draw.text_integer_positions = false;
        draw.color = Color::WHITE;
        // DrawList scale is normalized to the unscaled UI font size. The
        // source FontData scale applies directly to the Scl-baked glyphs.
        draw.text(
            text,
            [x + tx, y],
            scale * context.ui_scale,
            0.0,
            line_align | align::TOP,
            font,
        );
        draw.reset();
        draw.text_integer_positions = integer_positions;
        draw.z = z;
    }
}
