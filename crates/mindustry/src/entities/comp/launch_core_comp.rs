// Source: core/src/mindustry/entities/comp/LaunchCoreComp.java
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java (LaunchPayloadComp)
// Source: Arc/arc-core/src/arc/graphics/g2d/Fill.java (light)
use super::TimedComp;
use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{
            Angles, Mathf,
            interp::{Interp, Interpolation},
        },
        util::interval::Interval,
    },
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::{all_group::AllEntity, draw_group::DrawEntity, entity_group},
    graphics::{DrawList, Drawf, Layer, Pal, TextureRegion},
    world::Block,
};
use std::{
    cell::RefCell,
    hash::{Hash, Hasher},
    ops::Deref,
    rc::Rc,
};

/// This non-pooled entity is held by Groups.all, Groups.draw and any Posc
/// parents. Its position remains observable after it leaves both groups.
#[derive(Clone, Debug)]
pub struct LaunchCore(Rc<RefCell<LaunchCoreComp>>);

#[derive(Debug)]
pub struct LaunchCoreComp {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    pub block: Option<ContentRef>,
    pub timed: TimedComp,
    smoke_interval: Interval,
    added: bool,
}

impl Deref for LaunchCore {
    type Target = RefCell<LaunchCoreComp>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl PartialEq for LaunchCore {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for LaunchCore {}
impl Hash for LaunchCore {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Rc::as_ptr(&self.0).hash(state);
    }
}

impl LaunchCore {
    pub const CLASS_ID: u8 = 11;

    pub fn create() -> Self {
        Self(Rc::new(RefCell::new(LaunchCoreComp {
            id: entity_group::next_id(),
            x: 0.0,
            y: 0.0,
            block: None,
            timed: TimedComp::default(),
            smoke_interval: Interval::default(),
            added: false,
        })))
    }

    pub fn id(&self) -> EntityId {
        self.borrow().id
    }

    pub const fn serialize(&self) -> bool {
        false
    }

    pub fn is_added(&self) -> bool {
        self.borrow().added
    }

    pub fn add(&self, world: &World) {
        if self.is_added() {
            return;
        }
        world.all_entities.add(AllEntity::LaunchCore(self.clone()));
        world.draw_entities.add(DrawEntity::LaunchCore(self.clone()));
        self.borrow_mut().added = true;
    }

    pub fn remove(&self, world: &World) {
        if !self.is_added() {
            return;
        }
        world
            .all_entities
            .remove(&AllEntity::LaunchCore(self.clone()));
        world
            .draw_entities
            .remove(&DrawEntity::LaunchCore(self.clone()));
        self.borrow_mut().added = false;
    }

    pub fn update(&self, world: &mut World, delta: f32, frame: &mut UnitFrameContext<'_, '_>) {
        let flight = self.borrow().flight();
        if self
            .borrow_mut()
            .smoke_interval
            .get_first(3.0 - flight.fin * 2.0, world.time)
        {
            let x = flight.cx() + world.rng.random(-4.0, 4.0);
            let y = flight.cy() + world.rng.random(-4.0, 4.0);
            frame.emit_plain_effect(
                &world.timers,
                "rocketSmokeLarge",
                x,
                y,
                flight.fin,
                Color::WHITE,
            );
        }
        // TimedComp runs last, so smoke uses pre-update progress.
        if self.borrow_mut().timed.update(delta) {
            self.remove(world);
        }
    }

    pub fn draw(&self, world: &World, draw: &mut DrawList) {
        let core = self.borrow();
        let block = world.resolve_block(core.block.as_ref().unwrap());
        core.flight().draw(LaunchIcon::Core(block), draw);
    }
}

impl LaunchCoreComp {
    pub fn cx(&self) -> f32 {
        self.flight().cx()
    }

    pub fn cy(&self) -> f32 {
        self.flight().cy()
    }

    fn flight(&self) -> LaunchFlight {
        LaunchFlight {
            id: self.id,
            x: self.x,
            y: self.y,
            fin: self.timed.fin(),
        }
    }
}

/// The two timed launch entities use identical flight paths and draw passes.
/// The campaign landing/launch animator is a different, camera-bound effect.
pub(crate) struct LaunchFlight {
    pub id: EntityId,
    pub x: f32,
    pub y: f32,
    pub fin: f32,
}

pub(crate) enum LaunchIcon<'a> {
    Core(&'a Block),
    Pod(&'a TextureRegion),
}

impl LaunchFlight {
    pub fn cx(&self) -> f32 {
        self.x
            + Interp::POW2_IN.apply(self.fin)
                * (12.0 + Mathf::random_seed_range(self.id.wrapping_add(3) as i64, 4.0))
    }

    pub fn cy(&self) -> f32 {
        self.y
            + Interp::POW5_IN.apply(self.fin)
                * (100.0 + Mathf::random_seed_range(self.id.wrapping_add(2) as i64, 30.0))
    }

    pub fn draw(&self, icon: LaunchIcon<'_>, draw: &mut DrawList) {
        let (region, growth, spin, rscl, tilt) = match icon {
            LaunchIcon::Core(block) => (
                block.full_icon.as_ref().unwrap(),
                1.4,
                140.0,
                (block.size - 1) as f32 * 0.85,
                45.0,
            ),
            LaunchIcon::Pod(region) => (region, 1.3, 130.0, 1.0, 0.0),
        };
        let alpha = Interp::POW5_OUT.apply(1.0 - self.fin);
        let mut scale = (1.0 - alpha) * growth + 1.0;
        let (x, y) = (self.cx(), self.cy());
        let rotation = self.fin * (spin + Mathf::random_seed_range(self.id as i64, 50.0));
        let radius = 0.2 + (0.5 - (self.fin - 0.5).abs()) * 2.0;
        draw.z = Layer::EFFECT + 0.001;
        draw.color = Color::WHITE;
        let mut center = Pal::ENGINE;
        center.a = alpha;
        let mut edge = Pal::ENGINE;
        edge.a = 0.0;
        let light_radius = 25.0 * (radius + scale - 1.0) * rscl;
        let point = |i: i32| {
            let angle = i as f32 * 36.0;
            [
                x + Angles::trnsx(angle, light_radius),
                y + Angles::trnsy(angle, light_radius),
            ]
        };
        for i in (0..10).step_by(2) {
            draw.textured_quad(
                "white",
                [[x, y], point(i), point(i + 1), point(i + 2)],
                [center, edge, edge, edge],
            );
        }
        draw.color = center;
        for i in 0..4 {
            Drawf::tri(
                draw,
                x,
                y,
                6.0 * rscl,
                40.0 * (radius + scale - 1.0) * rscl,
                i as f32 * 90.0 + rotation,
            );
        }
        draw.color = Color::WHITE;
        draw.color.a = alpha;
        draw.z = Layer::WEATHER - 1.0;
        scale *= region.scale;
        let (width, height) = (region.width * scale, region.height * scale);
        draw.sprite(&region.name, x, y, width, height, rotation - tilt);
        let offset = Interp::POW3_IN.apply(self.fin) * 250.0;
        draw.z = Layer::FLYING_UNIT + 1.0;
        draw.color = Color::BLACK;
        draw.color.a = 0.22 * alpha;
        draw.sprite(
            &region.name,
            x + Angles::trnsx(225.0, offset),
            y + Angles::trnsy(225.0, offset),
            width,
            height,
            rotation - tilt,
        );
        draw.reset();
    }
}
