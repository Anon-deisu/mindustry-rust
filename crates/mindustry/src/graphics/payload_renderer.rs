// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
// Source: core/src/mindustry/type/UnitType.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
use super::{
    BlockRenderer, DrawList, Drawf, Layer, UnitRenderer,
    draw::{RegionSource, TextureRegion, ZTransform},
    unit_renderer::UnitDrawContext,
};
use std::{cell::RefCell, rc::Rc};
#[path = "payload_renderer_transfer.rs"]
mod transfer;
pub use transfer::{PayloadRenderSettings, draw_holder, draw_transfer};
#[path = "payload_renderer_ref.rs"]
mod reference;
pub use reference::{draw_reference, draw_unit_reference, flush_payload_requests};

struct BackendRegions<'r, B>(Rc<RefCell<&'r mut B>>);
impl<B: RegionSource> RegionSource for BackendRegions<'_, B> {
    fn region(&self, name: &str) -> TextureRegion {
        self.0.borrow().region(name)
    }
    fn has_region(&self, name: &str) -> bool {
        self.0.borrow().has_region(name)
    }
    fn is_found(&self, region: &TextureRegion) -> bool {
        self.0.borrow().is_found(region)
    }
}
impl<B: TargetDummyDisplay> TargetDummyDisplay for BackendRegions<'_, B> {
    fn format(&self, key: &str, values: &[String]) -> String {
        self.0.borrow().format(key, values)
    }
}
use crate::{
    arc::{
        graphics::Color,
        math::{Interp, Rand},
    },
    core::World,
    ctype::ContentRef,
    entities::{comp::unit_comp::Unit, unit_world::UnitWorld},
    game::GameState,
    type_::UnitType,
    world::{
        Building, TILE_SIZE,
        blocks::{
            defense::{runtime::DefenseRuntime, target_dummy::TargetDummyDisplay},
            distribution::runtime::{LogisticsRuntime, LogisticsState},
            logic::runtime::LogicState,
            payloads::{
                BuildingOwnedState, Payload, PayloadRef, PayloadState, UnitPayload,
                render::{PayloadDraw, PayloadTransform},
            },
        },
    },
};

/// The client owns persistent Canvas/LogicDisplay textures and framebuffers.
/// The exact carried state is passed to that owner, never inserted into a
/// substitute World or represented by a content icon.
pub trait PayloadGraphics: RegionSource + TargetDummyDisplay {
    fn overlay_icon(&self, name: &str) -> TextureRegion;
    fn draw_logic_payload(
        &mut self,
        world: &World,
        building: &mut Building,
        state: &mut LogicState,
        draw: &mut DrawList,
    ) -> Result<(), String>;
    /// Resolve GPU work in the list that owns its recorded command indices,
    /// after the original payload body is back in its canonical owner.
    fn finish_payload_submission(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        draw: &mut DrawList,
    ) -> Result<(), String>;
}

/// One frame's adapter over the canonical unit/building payload and the same
/// RNG used by the surrounding block draw traversal.
pub struct PayloadRenderer<'w, 'r, B: PayloadGraphics> {
    unit_context: UnitDrawContext<'w>,
    units: &'w UnitWorld,
    game: &'w GameState,
    backend: Rc<RefCell<&'r mut B>>,
    random: Rc<RefCell<&'r mut Rand>>,
    laser_opacity: f32,
    bridge_opacity: f32,
    error: Option<String>,
    phase: usize,
    resume: Option<usize>,
    yielded: bool,
}
impl<'w, 'r, B: PayloadGraphics> PayloadRenderer<'w, 'r, B> {
    pub fn new(
        unit_context: UnitDrawContext<'w>,
        units: &'w UnitWorld,
        game: &'w GameState,
        backend: &'r mut B,
        random: &'r mut Rand,
        laser_opacity: f32,
        bridge_opacity: f32,
    ) -> Self {
        Self {
            unit_context,
            units,
            game,
            backend: Rc::new(RefCell::new(backend)),
            random: Rc::new(RefCell::new(random)),
            laser_opacity,
            bridge_opacity,
            error: None,
            phase: 0,
            resume: None,
            yielded: false,
        }
    }

    /// PayloadDraw mirrors Java's void draw hook. GPU failure crosses that
    /// hook here and is returned to the caller's ordinary render error path.
    pub(super) fn at_phase(mut self, phase: usize) -> Self {
        self.phase = phase;
        self
    }
    pub(super) fn resume_phase(&self) -> Option<usize> {
        self.yielded.then(|| self.resume.unwrap())
    }
    pub fn finish(self) -> Result<(), String> {
        match self.error {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }

    pub fn draw_holder(
        &mut self,
        building: &Building,
        state: &mut PayloadState,
        draw: &mut DrawList,
    ) -> bool {
        let world = self.unit_context.world;
        let delta = self.unit_context.delta;
        let regions = BackendRegions(Rc::clone(&self.backend));
        world.payloads.draw(
            world, building, state, self.units, self.game, &regions, draw, self, delta,
        )
    }

    fn draw_build_payload(&mut self, payload: &mut BuildingOwnedState, draw: &mut DrawList) {
        let world = self.unit_context.world;
        let previous_z = draw.z;
        draw.z = previous_z - 0.001;
        Drawf::square_shadow(
            draw,
            payload.build.x,
            payload.build.y,
            world.resolve_block(&payload.build.block).size as f32 * TILE_SIZE * 1.85,
            1.0,
        );
        draw.z = previous_z;
        // Arc applies zTransform on the next Draw.z(), not on Draw.rect().
        // Full-icon overrides keep the batch depth just selected by the parent.
        let conveyor = payload.payloads.as_deref().is_some_and(PayloadState::uses_payload_icon);
        if !conveyor && !payload.logistics.as_deref().is_some_and(LogisticsState::uses_payload_icon) {
            draw.set_z_transform(Some(ZTransform::BuildPayload { base_z: previous_z }));
        }
        payload.build.bind_tile_ref(world.empty_tile_ref());

        let block = world.resolve_block(&payload.build.block);
        let regions = BackendRegions(Rc::clone(&self.backend));
        if conveyor {
            let icon = block
                .full_icon
                .as_ref()
                .expect("Block icons loaded before payload rendering");
            crate::world::draw::sprite(draw, icon, payload.build.x, payload.build.y, 0.0);
        } else if let Some(state) = payload.cargo.as_ref() {
            crate::world::blocks::units::cargo_render::draw(
                world, &payload.build, state, self.units, &regions, draw,
            );
        } else if let Some(state) = payload.logistics.as_mut() {
            let handled = LogisticsRuntime::draw_payload(
                world,
                self.units,
                &mut payload.build,
                state,
                &regions,
                draw,
                &mut self.random.borrow_mut(),
                self.unit_context.lod,
                self.laser_opacity,
                self.bridge_opacity,
                self.unit_context.delta,
                self.game.is_paused(),
            );
            if !handled {
                self.draw_inherited_payload(payload, draw, previous_z);
            }
        } else if let Some(state) = payload.defense.as_mut() {
            let handled = DefenseRuntime::draw_payload(
                world,
                &mut payload.build,
                state,
                &regions,
                draw,
                &mut self.random.borrow_mut(),
                *self.unit_context.lod,
                self.unit_context.delta,
                self.unit_context.animate_shields,
                self.units,
                self.unit_context.rules,
                self.unit_context.editor,
                self.game.is_paused(),
                self.unit_context.ui_scale,
                &regions,
            );
            if !handled {
                self.draw_inherited_payload(payload, draw, previous_z);
            }
        } else {
            if block.draw_cached {
                draw.z = block.building_cache_layer.layer();
                self.draw_building_body(payload, draw);
            }
            if block.draw_dynamic {
                draw.z = previous_z;
                self.draw_building_body(payload, draw);
            }
        }
        draw.set_z_transform(None);
        draw.z = previous_z;
    }

    fn draw_inherited_payload(&self, payload: &BuildingOwnedState, draw: &mut DrawList, z: f32) {
        let block = self.unit_context.world.resolve_block(&payload.build.block);
        let regions = BackendRegions(Rc::clone(&self.backend));
        if block.draw_cached {
            draw.z = block.building_cache_layer.layer();
            BlockRenderer::draw_building_default(&payload.build, block, &regions, draw);
        }
        if block.draw_dynamic {
            draw.z = z;
            BlockRenderer::draw_building_default(&payload.build, block, &regions, draw);
        }
    }

    fn draw_building_body(&mut self, payload: &mut BuildingOwnedState, draw: &mut DrawList) {
        let world = self.unit_context.world;
        let regions = BackendRegions(Rc::clone(&self.backend));
        let handled = if let Some(state) = payload.production.as_ref() {
            world.production.draw_payload(
                world,
                &payload.build,
                state,
                &regions,
                draw,
                &mut self.random.borrow_mut(),
                self.unit_context.lod,
            )
        } else if let Some(state) = payload.payloads.as_mut() {
            let delta = self.unit_context.delta;
            world.payloads.draw(
                world,
                &payload.build,
                state,
                self.units,
                self.game,
                &regions,
                draw,
                self,
                delta,
            )
        } else if let Some(state) = payload.logic.as_mut() {
            let result = self.backend.borrow_mut().draw_logic_payload(
                world,
                &mut payload.build,
                state,
                draw,
            );
            if self.error.is_none() {
                self.error = result.err();
            }
            true
        } else {
            false
        };
        if !handled {
            BlockRenderer::draw_building_default(
                &payload.build,
                world.resolve_block(&payload.build.block),
                &regions,
                draw,
            );
        }
    }
}

impl<B: PayloadGraphics> PayloadDraw for PayloadRenderer<'_, '_, B> {
    fn draw_payload(&mut self, payload: &PayloadRef, transform: PayloadTransform, draw: &mut DrawList) {
        draw.defer_payload(payload, transform, true);
        self.yielded = true;
    }
    fn set_payload(&mut self, payload: &PayloadRef, transform: PayloadTransform, draw: &mut DrawList) {
        draw.defer_payload(payload, transform, false);
        self.yielded = true;
    }
    fn phase(&self) -> usize { self.phase }
    fn yielded(&self) -> bool { self.yielded }
    fn resume_at(&mut self, next_phase: usize) { self.resume = Some(next_phase); }
    fn payload_transform(&self, payload: &PayloadRef) -> PayloadTransform {
        match &*payload.borrow() {
            Payload::Unit(payload) => {
                let unit = self.units.resolve_ref(self.unit_context.world, &payload.unit, None);
                PayloadTransform { x: unit.x, y: unit.y, rotation: unit.rotation }
            }
            Payload::Build(payload) => {
                let building = self.unit_context.world.resolve_building_ref(self.units, &payload.build, None);
                PayloadTransform { x: building.x, y: building.y, rotation: building.rotation as f32 * 90.0 }
            }
        }
    }
    fn overlay_icon(&self, name: &str) -> TextureRegion {
        self.backend.borrow().overlay_icon(name)
    }
    fn payload_icon(&mut self, payload: &PayloadRef) -> TextureRegion {
        match &*payload.borrow() {
            Payload::Unit(payload) => {
                let unit_type = self.units.resolve_ref(self.unit_context.world, &payload.unit, None).type_ref().clone();
                self.unit_full_icon(&unit_type)
            }
            Payload::Build(payload) => {
                let building = self.unit_context.world.resolve_building_ref(self.units, &payload.build, None);
                self.unit_context.world.resolve_block(&building.block).full_icon.as_ref().unwrap().clone()
            }
        }
    }
    fn draw_payload_shadow(&mut self, payload: &PayloadRef, transform: PayloadTransform, alpha: f32, draw: &mut DrawList) {
        match &*payload.borrow() {
            Payload::Unit(payload) => {
                let unit = self.units.resolve_ref(self.unit_context.world, &payload.unit, None);
                UnitRenderer::draw_soft_shadow_at(
                    transform.x, transform.y, transform.rotation,
                    self.units.resolve_unit_type(unit.type_ref()),
                    &BackendRegions(Rc::clone(&self.backend)), draw, self.unit_context.linear, alpha,
                );
            }
            Payload::Build(payload) => {
                let building = self.unit_context.world.resolve_building_ref(self.units, &payload.build, None);
                Drawf::square_shadow(draw, transform.x, transform.y,
                    self.unit_context.world.resolve_block(&building.block).size as f32 * TILE_SIZE * 1.85, alpha);
            }
        }
    }
    fn generated_icons(&mut self, block: &ContentRef) -> Vec<TextureRegion> {
        BlockRenderer::generated_icons(
            self.unit_context.world,
            block,
            &BackendRegions(Rc::clone(&self.backend)),
        )
    }
    fn unit_full_icon(&mut self, unit: &ContentRef) -> TextureRegion {
        self.units
            .resolve_unit_type(unit)
            .full_icon
            .as_ref()
            .expect("Unit full icons loaded before rendering")
            .clone()
    }
    fn animate_shields(&self) -> bool {
        self.unit_context.animate_shields
    }
}
