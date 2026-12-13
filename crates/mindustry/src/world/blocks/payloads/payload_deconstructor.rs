// Source: core/src/mindustry/world/blocks/payloads/PayloadDeconstructor.java
use super::{Payload, PayloadRef, PayloadBlock, PayloadBlockState, PayloadContent};
use crate::{
    arc::{
        graphics::Color,
        math::{Interp, Mathf},
    },
    core::World,
    ctype::ModOrigin,
    entities::comp::unit_comp::Unit,
    graphics::{
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    type_::{UnitType, unit_requirements::UnitRequirementSource},
    world::{Block, Building, TILE_SIZE, draw::sprite},
};
use std::io::{self, Read, Write};

#[derive(Clone, Debug)]
pub struct PayloadDeconstructor {
    pub payload: PayloadBlock,
    pub max_payload_size: f32,
    pub deconstruct_speed: f32,
    pub dump_rate: i32,
    pub item_buffer: i32,
}

impl PayloadDeconstructor {
    pub fn new(block: &mut Block) -> Self {
        let mut payload = PayloadBlock::new(block);
        block.outputs_payload = false;
        block.accepts_payload = true;
        block.update = true;
        block.rotate = false;
        block.solid = true;
        block.size = 5;
        block.clip_size = 120.0;
        block.has_items = true;
        block.has_power = true;
        block.item_capacity = 100;
        payload.payload_speed = 1.0;
        Self {
            payload,
            max_payload_size: 4.0,
            deconstruct_speed: 2.5,
            dump_rate: 4,
            item_buffer: 0,
        }
    }

    pub fn icons(&self, base: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
        vec![
            regions.region(&base.name),
            self.region(base, "-top", regions),
        ]
    }

    fn region(&self, base: &Block, suffix: &str, regions: &impl RegionSource) -> TextureRegion {
        let mod_name = match &base.minfo.origin {
            Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
            _ => None,
        };
        self.payload.factory_region(base, suffix, mod_name, regions)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PayloadDeconstructEvent {
    pub x: f32,
    pub y: f32,
    pub size: f32,
}

#[derive(Default)]
pub struct PayloadDeconstructorState {
    pub base: PayloadBlockState,
    pub deconstructing: Option<PayloadRef>,
    pub accum: Option<Vec<f32>>,
    pub progress: f32,
    pub time: f32,
    pub speed_scale: f32,
    pub overlay_time: f32,
}

impl PayloadDeconstructorState {
    pub const OVERLAY_DURATION: f32 = 40.0;

    pub fn progress_bar(&self, bundle: &crate::ui::Bundle) -> crate::ui::bar::Bar {
        crate::ui::bar::Bar::new(
            bundle.format(
                "bar.progress",
                &[&crate::arc::util::strings::auto_fixed(
                    self.progress * 100.0,
                    0,
                )],
            ),
            Pal::AMMO,
            self.progress,
        )
    }

    pub fn accept_unit_payload(
        &self,
        block: &PayloadDeconstructor,
        unit: &Unit,
        unit_type: &UnitType,
        source: &dyn UnitRequirementSource,
    ) -> bool {
        self.base.payload.is_none()
            && self.deconstructing.is_none()
            && unit_type.allowed_in_payloads
            && !unit.spawned_by_core
            && !unit_type.get_total_requirements(source).is_empty()
            && unit.hit_size / TILE_SIZE <= block.max_payload_size
    }

    pub fn handle_payload_fields(
        &mut self,
        block: &PayloadDeconstructor,
        building: &Building,
        base: &Block,
        source_position: (f32, f32),
        payload: PayloadRef,
        payload_position: (f32, f32),
        payload_rotation: f32,
        unit_hit_size: Option<f32>,
    ) {
        self.base.handle_payload_fields(
            building, base, &block.payload, source_position, payload,
            payload_position, payload_rotation, unit_hit_size,
        );
    }
    pub fn should_consume(&self, building: &Building) -> bool {
        self.deconstructing.is_some() && building.enabled
    }
    pub fn sense_content(
        &self,
        content: &PayloadContent,
        world: &World,
        units: &crate::entities::UnitWorld,
    ) -> Option<f64> {
        self.deconstructing.as_ref().map(|payload| {
            let reference = match &*payload.borrow() {
                Payload::Build(value) => Ok(value.build.clone()),
                Payload::Unit(value) => Err(value.unit.clone()),
            };
            let target = match reference {
                Ok(reference) => PayloadContent::Block(
                    world.resolve_building_ref(units, &reference, None).block.clone(),
                ),
                Err(reference) => PayloadContent::Unit(
                    units.resolve_ref(world, &reference, None).type_ref().clone(),
                ),
            };
            match (&target, content) {
                (PayloadContent::Block(a), PayloadContent::Block(b)) => if a == b { 1.0 } else { 0.0 },
                (PayloadContent::Unit(a), PayloadContent::Unit(b)) => if a == b { 1.0 } else { 0.0 },
                _ => 0.0,
            }
        })
    }

    /// Overlay decay occurs on draw, not simulation update, matching the source.
    pub fn draw(
        &mut self,
        block: &PayloadDeconstructor,
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        renderer: &mut impl super::render::PayloadDraw,
        delta: f32,
    ) {
        let base = world.resolve_block(&building.block);
        let (x, y) = (building.x, building.y);
        if renderer.phase() < 1 {
            sprite(draw, &regions.region(&base.name), x, y, 0.0);
            for direction in 0..4 {
                if super::render::blends(world, building, base, direction) {
                    sprite(
                        draw,
                        &block.region(base, "-in", regions),
                        x,
                        y,
                        (direction * 90 - 180) as f32,
                    );
                }
            }
            draw.z = Layer::BLOCK_OVER;
            renderer.resume_at(1);
            if super::render::draw_block_payload(building, &mut self.base, draw, renderer) {
                return;
            }
        }
        if let Some(payload) = &mut self.deconstructing {
            let transform = super::render::PayloadTransform {
                x: x + self.base.pay_vector.x,
                y: y + self.base.pay_vector.y,
                rotation: self.base.pay_rotation,
            };
            if renderer.phase() < 2 {
                renderer.resume_at(2);
                renderer.set_payload(payload, transform, draw);
                if renderer.yielded() { return; }
            }
            draw.z = Layer::BLOCK_OVER;
            renderer.draw_payload_shadow(payload, transform, 1.0 - self.progress, draw);
            let icon = renderer.payload_icon(payload);
            Drawf::construct(
                draw,
                x,
                y,
                &icon,
                Pal::REMOVE,
                if matches!(&*payload.borrow(), Payload::Build(_)) {
                    0.0
                } else {
                    self.base.pay_rotation - 90.0
                },
                1.0 - self.progress,
                1.0 - self.progress,
                self.time,
            );
            draw.color = Pal::REMOVE;
            draw.color.a = 1.0;
            let line_x = x + Mathf::sin_scaled(
                self.time,
                20.0,
                TILE_SIZE / 2.0 * base.size as f32 - 3.0,
            );
            let half = (base.size as f32 * TILE_SIZE - 6.0) / 2.0;
            draw.line([line_x, y - half], [line_x, y + half]);
            draw.reset();
        }
        if self.overlay_time > 0.0 && self.deconstructing.is_none() {
            let z = draw.z;
            draw.z = Layer::FLYING_UNIT_LOW + 2.0;
            draw.color = Color::SCARLET;
            draw.color.a = 0.8 * Interp::EXP5_OUT.apply(self.overlay_time);
            draw.sprite(renderer.overlay_icon("warning").name, x, y, 8.0, 8.0, 0.0);
            draw.reset();
            self.overlay_time = (self.overlay_time - delta / Self::OVERLAY_DURATION).max(0.0);
            draw.z = z;
        }
        sprite(draw, &block.region(base, "-top", regions), x, y, 0.0);
    }

    pub fn write_extra(
        &self,
        output: &mut dyn Write,
        write_payload: &mut dyn FnMut(&mut dyn Write, Option<&PayloadRef>) -> io::Result<()>,
    ) -> io::Result<()> {
        output.write_all(&self.progress.to_be_bytes())?;
        output.write_all(&(self.accum.as_ref().map_or(0, Vec::len) as i16).to_be_bytes())?;
        if let Some(accum) = &self.accum {
            for value in accum {
                output.write_all(&value.to_be_bytes())?;
            }
        }
        write_payload(output, self.deconstructing.as_ref())
    }
    pub fn read_extra(
        &mut self,
        input: &mut dyn Read,
        read_payload: &mut dyn FnMut(&mut dyn Read) -> io::Result<Option<PayloadRef>>,
    ) -> io::Result<()> {
        let mut number = [0; 4];
        input.read_exact(&mut number)?;
        self.progress = f32::from_be_bytes(number);
        let mut length = [0; 2];
        input.read_exact(&mut length)?;
        let length = i16::from_be_bytes(length);
        if length > 0 {
            let mut accum = Vec::with_capacity(length as usize);
            for _ in 0..length {
                input.read_exact(&mut number)?;
                accum.push(f32::from_be_bytes(number));
            }
            self.accum = Some(accum);
        }
        self.deconstructing = read_payload(input)?;
        Ok(())
    }
}
