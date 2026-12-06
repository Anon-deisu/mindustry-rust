// Source: core/src/mindustry/entities/comp/LaunchCoreComp.java
// Source: core/src/mindustry/entities/comp/DrawComp.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, interp::{Interp, Interpolation}},
        util::Interval,
    },
    core::World,
    ctype::ContentRef,
    entities::{comp::TimedComp, entity_group, entity_pool::EntityHandle},
    graphics::{DrawList, Drawf, Layer, Pal},
};

/// LaunchCore's generated entity is neither pooled nor serialized. The nullable
/// Block field retains its content allocation rather than a mutable content ID.
#[derive(Debug)]
pub struct LaunchCore {
    pub id: EntityId,
    pub identity: EntityHandle,
    pub added: bool,
    pub x: f32,
    pub y: f32,
    pub interval: Interval,
    pub block: Option<ContentRef>,
    pub timed: TimedComp,
}

impl LaunchCore {
    pub fn create() -> Self {
        let id = entity_group::next_id();
        Self {
            id,
            identity: EntityHandle::new(id),
            added: false,
            x: 0.0,
            y: 0.0,
            interval: Interval::default(),
            block: None,
            timed: TimedComp::default(),
        }
    }

    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }

    pub const fn serialize(&self) -> bool {
        false
    }

    pub const fn clip_size(&self) -> f32 {
        f32::MAX
    }

    pub fn cx(&self) -> f32 {
        self.x + Interp::POW2_IN.apply(self.timed.fin())
            * (12.0 + Mathf::random_seed_range(self.id.wrapping_add(3) as i64, 4.0))
    }

    pub fn cy(&self) -> f32 {
        self.y + Interp::POW5_IN.apply(self.timed.fin())
            * (100.0 + Mathf::random_seed_range(self.id.wrapping_add(2) as i64, 30.0))
    }

    pub fn draw(&self, world: &World, draw: &mut DrawList) {
        let fin = self.timed.fin();
        let alpha = Interp::POW5_OUT.apply(1.0 - fin);
        let mut scale = (1.0 - alpha) * 1.4 + 1.0;
        let (cx, cy) = (self.cx(), self.cy());
        let rotation = fin * (140.0 + Mathf::random_seed_range(self.id as i64, 50.0));

        draw.z = Layer::EFFECT + 0.001;
        draw.color = Pal::ENGINE;
        let radius = 0.2 + Mathf::slope(fin);
        let block = world.resolve_block(self.block.as_ref().unwrap());
        let rscl = (block.size - 1) as f32 * 0.85;
        let light_radius = 25.0 * (radius + scale - 1.0) * rscl;
        let center = Color { a: alpha, ..Pal::ENGINE };
        let edge = Color { a: 0.0, ..Pal::ENGINE };
        // Arc Fill.light: five quads, each covering two of its ten sectors.
        for i in (0..10).step_by(2) {
            let point = |side: i32| {
                let angle = side as f32 * 36.0;
                [cx + Angles::trnsx(angle, light_radius), cy + Angles::trnsy(angle, light_radius)]
            };
            draw.textured_quad(
                "white", [[cx, cy], point(i), point(i + 1), point(i + 2)],
                [center, edge, edge, edge],
            );
        }
        draw.color.a = alpha;
        for i in 0..4 {
            Drawf::tri(
                draw, cx, cy, 6.0 * rscl,
                40.0 * (radius + scale - 1.0) * rscl,
                i as f32 * 90.0 + rotation,
            );
        }

        draw.color = Color::WHITE;
        draw.z = Layer::WEATHER - 1.0;
        let region = block.full_icon.as_ref().unwrap();
        scale *= region.scale;
        let (rw, rh) = (region.width * scale, region.height * scale);
        draw.color.a = alpha;
        draw.sprite(&region.name, cx, cy, rw, rh, rotation - 45.0);

        let offset = Interp::POW3_IN.apply(fin) * 250.0;
        draw.z = Layer::FLYING_UNIT + 1.0;
        draw.color = Color { a: 0.22 * alpha, ..Color::BLACK };
        draw.sprite(
            &region.name,
            cx + Angles::trnsx(225.0, offset), cy + Angles::trnsy(225.0, offset),
            rw, rh, rotation - 45.0,
        );
        draw.reset();
    }
}
