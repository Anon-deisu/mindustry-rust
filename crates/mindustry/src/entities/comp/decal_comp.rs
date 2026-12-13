// Source: core/src/mindustry/entities/comp/DecalComp.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use crate::{
    EntityId,
    arc::{graphics::Color, math::Mathf},
    entities::{comp::TimedComp, entity_group, entity_pool::EntityHandle},
    graphics::{DrawList, Layer, TextureRegion},
};

#[derive(Debug)]
pub struct Decal {
    pub id: EntityId,
    pub identity: EntityHandle,
    pub added: bool,
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
    pub color: Color,
    pub region: Option<TextureRegion>,
    pub timed: TimedComp,
}

impl Decal {
    pub fn new() -> Self {
        let id = entity_group::next_id();
        Self {
            id,
            identity: EntityHandle::new(id),
            added: false,
            x: 0.0,
            y: 0.0,
            rotation: 0.0,
            color: Color::WHITE,
            region: None,
            timed: TimedComp::default(),
        }
    }

    pub const fn serialize(&self) -> bool {
        false
    }

    /// Generated reset follows field-name order. The initialized Color reference
    /// is retained, whereas the uninitialized TextureRegion reference is cleared.
    pub fn reset_generated(&mut self) {
        self.added = false;
        self.id = entity_group::next_id();
        self.identity.set_id(self.id);
        self.timed.lifetime = 0.0;
        self.region = None;
        self.rotation = 0.0;
        self.timed.time = 0.0;
        self.x = 0.0;
        self.y = 0.0;
    }

    pub fn draw(&self, draw: &mut DrawList) {
        let region = self.region.as_ref().unwrap();
        draw.z = Layer::SCORCH;
        draw.mix = self.color;
        draw.color.a = 1.0 - Mathf::curve_from(self.timed.fin(), 0.98);
        draw.sprite(
            &region.name,
            self.x,
            self.y,
            region.width * region.scale,
            region.height * region.scale,
            self.rotation,
        );
        draw.reset();
    }

    pub fn clip_size(&self) -> f32 {
        self.region.as_ref().unwrap().width * 2.0
    }
}
