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
            distribution::runtime::LogisticsRuntime,
            logic::runtime::LogicState,
            payloads::{
                BuildPayload, Payload, PayloadDefinition, PayloadState, UnitPayload,
                render::{PayloadDraw, PayloadTransform},
            },
        },
    },
};

/// The client owns persistent Canvas/LogicDisplay textures and framebuffers.
/// The exact carried state is passed to that owner, never inserted into a
/// substitute World or represented by a content icon.
pub trait PayloadGraphics: RegionSource + TargetDummyDisplay {
    fn draw_logic_payload(
        &mut self,
        world: &World,
        building: &mut Building,
        state: &mut LogicState,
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
        }
    }

    /// PayloadDraw mirrors Java's void draw hook. GPU failure crosses that
    /// hook here and is returned to the caller's ordinary render error path.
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

    pub fn draw_unit(&mut self, unit: &mut Unit, definition: &UnitType, draw: &mut DrawList) {
        let context = self.unit_context;
        let units = self.units;
        let game = self.game;
        let random = Rc::clone(&self.random);
        let backend = Rc::clone(&self.backend);
        let mut regions = BackendRegions(Rc::clone(&backend));
        let laser_opacity = self.laser_opacity;
        let bridge_opacity = self.bridge_opacity;
        let error = &mut self.error;
        UnitRenderer::draw_with_payload(
            unit,
            definition,
            &context,
            &mut regions,
            draw,
            &mut |carrier, _regions, draw| {
                if !carrier.payloads.is_empty() {
                    let mut payload = carrier.payloads.remove(0);
                    let previous_z = draw.z;
                    draw.z = previous_z - 0.02;
                    let transform = PayloadTransform {
                        x: carrier.x,
                        y: carrier.y,
                        rotation: carrier.rotation,
                    };
                    let mut renderer = PayloadRenderer {
                        unit_context: context,
                        units,
                        game,
                        backend: Rc::clone(&backend),
                        random: Rc::clone(&random),
                        laser_opacity,
                        bridge_opacity,
                        error: None,
                    };
                    renderer.draw_payload(&mut payload, transform, draw);
                    let result = renderer.finish();
                    carrier.payloads.insert(0, payload);
                    draw.z = previous_z;
                    if error.is_none() {
                        *error = result.err();
                    }
                }
            },
        );
    }

    fn draw_unit_payload(&mut self, payload: &mut UnitPayload, draw: &mut DrawList) {
        self.draw_unit_payload_fields(&mut payload.unit, &payload.overlay, draw);
    }
    fn draw_unit_payload_fields(
        &mut self,
        unit: &mut Unit,
        overlay: &crate::world::blocks::payloads::unit_payload::PayloadOverlayRef,
        draw: &mut DrawList,
    ) {
        let elevation = unit.elevation;
        unit.elevation = 0.0;
        draw.scale = [1.0, 1.0];
        let definition = self.units.resolve_unit_type(unit.type_ref());
        self.draw_unit(unit, definition, draw);
        unit.elevation = elevation;
        let mut overlay = overlay.borrow_mut();
        if overlay.time > 0.0 {
            let previous_z = draw.z;
            draw.z = Layer::GROUND_UNIT + 1.0;
            let region = self
                .backend
                .borrow()
                .region(overlay.region.as_deref().unwrap_or("warning"));
            draw.color = Color::SCARLET;
            draw.color.a = 0.8 * Interp::EXP5_OUT.apply(overlay.time);
            draw.sprite(region.name, unit.x, unit.y, 8.0, 8.0, 0.0);
            draw.reset();
            overlay.time = (overlay.time - self.unit_context.delta / UnitPayload::OVERLAY_DURATION).max(0.0);
            draw.z = previous_z;
        }
    }

    fn draw_build_payload(&mut self, payload: &mut BuildPayload, draw: &mut DrawList) {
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
        draw.set_z_transform(Some(ZTransform::BuildPayload { base_z: previous_z }));
        payload.build.bind_tile_ref(world.empty_tile_ref());

        let block = world.resolve_block(&payload.build.block);
        let regions = BackendRegions(Rc::clone(&self.backend));
        if world.payloads.definitions.get(&payload.build.block.object_id()).is_some_and(|handle| {
            matches!(&*handle.borrow(), PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_))
        }) {
            // PayloadConveyor.payloadDraw is inherited by PayloadRouter.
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

    fn draw_inherited_payload(&self, payload: &BuildPayload, draw: &mut DrawList, z: f32) {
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

    fn draw_building_body(&mut self, payload: &mut BuildPayload, draw: &mut DrawList) {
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
    fn draw_payload(
        &mut self,
        payload: &mut Payload,
        transform: PayloadTransform,
        draw: &mut DrawList,
    ) {
        payload.set(transform.x, transform.y, transform.rotation);
        match payload {
            Payload::Unit(payload) => self.draw_unit_payload(payload, draw),
            Payload::Build(payload) => self.draw_build_payload(payload, draw),
        }
    }
    fn payload_icon(&mut self, payload: &Payload) -> TextureRegion {
        match payload {
            Payload::Unit(payload) => self.unit_full_icon(payload.unit.type_ref()),
            Payload::Build(payload) => self
                .unit_context
                .world
                .resolve_block(&payload.build.block)
                .full_icon
                .as_ref()
                .expect("Block full icons loaded before rendering")
                .clone(),
        }
    }
    fn draw_payload_shadow(
        &mut self,
        payload: &Payload,
        transform: PayloadTransform,
        alpha: f32,
        draw: &mut DrawList,
    ) {
        match payload {
            Payload::Unit(payload) => UnitRenderer::draw_soft_shadow_at(
                transform.x,
                transform.y,
                transform.rotation,
                self.units.resolve_unit_type(payload.unit.type_ref()),
                &BackendRegions(Rc::clone(&self.backend)),
                draw,
                self.unit_context.linear,
                alpha,
            ),
            Payload::Build(payload) => Drawf::square_shadow(
                draw,
                transform.x,
                transform.y,
                self.unit_context.world.resolve_block(&payload.build.block).size as f32 * TILE_SIZE * 1.85,
                alpha,
            ),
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
