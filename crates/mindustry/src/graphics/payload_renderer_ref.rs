// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
// Source: core/src/mindustry/type/UnitType.java (draw/drawPayload)
use super::{PayloadGraphics, PayloadRenderer, PayloadRenderSettings};
use crate::{
    arc::{graphics::Color, math::{Interp, Rand}},
    core::World,
    entities::{UnitRef, UnitWorld},
    graphics::{DrawList, Drawf, Layer, UnitRenderer, draw::{PayloadDrawState, ZTransform}},
    world::blocks::payloads::{Payload, PayloadRef, UnitPayload, render::PayloadTransform},
};

fn set_reference(world: &mut World, units: &mut UnitWorld, payload: &PayloadRef, transform: PayloadTransform) {
    let (unit, building) = match &*payload.borrow() {
        Payload::Unit(payload) => (Some(payload.unit.clone()), None),
        Payload::Build(payload) => (None, Some(payload.build.clone())),
    };
    if let Some(reference) = unit {
        let unit = units.resolve_ref_mut(world, &reference, None);
        unit.x = transform.x;
        unit.y = transform.y;
        unit.rotation = transform.rotation;
    } else {
        let building = world.resolve_building_ref_mut(units, &building.unwrap(), None);
        building.x = transform.x;
        building.y = transform.y;
    }
}

/// Executes the selected original wrapper while its owners can be mutably
/// borrowed. Nested draws keep the same wrapper, not a reconstructed payload.
pub fn draw_reference(
    world: &mut World,
    units: &mut UnitWorld,
    payload: &PayloadRef,
    transform: PayloadTransform,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    set_reference(world, units, payload, transform);
    let (unit, building) = match &*payload.borrow() {
        Payload::Unit(payload) => (Some((payload.unit.clone(), payload.overlay.clone())), None),
        Payload::Build(payload) => (None, Some(payload.build.clone())),
    };
    if let Some((reference, overlay)) = unit {
        let elevation = units.resolve_ref(world, &reference, None).elevation;
        units.resolve_ref_mut(world, &reference, None).elevation = 0.0;
        draw.scale = [1.0, 1.0];
        let result = draw_unit_reference(world, units, &reference, settings, backend, random, draw);
        units.resolve_ref_mut(world, &reference, None).elevation = elevation;
        result?;
        let mut overlay = overlay.borrow_mut();
        if overlay.time > 0.0 {
            let unit = units.resolve_ref(world, &reference, None);
            let previous_z = draw.z;
            draw.z = Layer::GROUND_UNIT + 1.0;
            let region = backend.region(overlay.region.as_deref().unwrap_or("warning"));
            draw.color = Color::SCARLET;
            draw.color.a = 0.8 * Interp::EXP5_OUT.apply(overlay.time);
            draw.sprite(region.name, unit.x, unit.y, 8.0, 8.0, 0.0);
            draw.reset();
            overlay.time = (overlay.time - settings.delta / UnitPayload::OVERLAY_DURATION).max(0.0);
            draw.z = previous_z;
        }
        Ok(())
    } else {
        let reference = building.unwrap();
        let nested = world.with_building_owned_state_mut(units, &reference, |owned, world, _| {
            owned.payloads.is_some() && !world.payloads.definitions.get(&owned.build.block.object_id()).is_some_and(|handle| {
                matches!(&*handle.borrow(), crate::world::blocks::payloads::PayloadDefinition::Conveyor(_)
                    | crate::world::blocks::payloads::PayloadDefinition::Router(_))
            })
        });
        if !nested {
            return world.with_building_owned_state_mut(units, &reference, |owned, world, units| {
                let rules = settings.game.rules.borrow();
                let mut renderer = PayloadRenderer::new(
                    settings.context(world, units, &rules), units, settings.game, backend, random,
                    settings.laser_opacity, settings.bridge_opacity,
                );
                renderer.draw_build_payload(owned, draw);
                renderer.finish()
            });
        }
        // BuildPayload's wrapper prefix runs once. The actual Building and its
        // complete state are back in their canonical slots at every child call.
        let previous_z = draw.z;
        world.with_building_owned_state_mut(units, &reference, |owned, world, _| {
            draw.z = previous_z - 0.001;
            Drawf::square_shadow(draw, owned.build.x, owned.build.y,
                world.resolve_block(&owned.build.block).size as f32 * crate::world::TILE_SIZE * 1.85, 1.0);
            draw.z = previous_z;
            draw.set_z_transform(Some(ZTransform::BuildPayload { base_z: previous_z }));
            owned.build.bind_tile_ref(world.empty_tile_ref());
        });
        for cached in [true, false] {
            let building = world.resolve_building_ref(units, &reference, None);
            let block = world.resolve_block(&building.block);
            if if cached { block.draw_cached } else { block.draw_dynamic } {
                draw.z = if cached { block.building_cache_layer.layer() } else { previous_z };
                let mut phase = 0;
                loop {
                    let resume = world.with_building_owned_state_mut(units, &reference, |owned, world, units| {
                        let rules = settings.game.rules.borrow();
                        let mut renderer = PayloadRenderer::new(
                            settings.context(world, units, &rules), units, settings.game, backend, random,
                            settings.laser_opacity, settings.bridge_opacity,
                        ).at_phase(phase);
                        renderer.draw_building_body(owned, draw);
                        let resume = renderer.resume_phase();
                        renderer.finish().map(|()| resume)
                    })?;
                    flush_payload_requests(world, units, settings, backend, random, draw)?;
                    match resume { Some(next) => phase = next, None => break }
                }
            }
        }
        draw.set_z_transform(None);
        draw.z = previous_z;
        Ok(())
    }
}

/// UnitType.draw's two existing phases straddle its synchronous payload draw.
/// The ancestor body is back in its canonical owner while the child is drawn;
/// its original temporary elevation and mech offset remain observable there.
pub fn draw_unit_reference(
    world: &mut World,
    units: &mut UnitWorld,
    reference: &UnitRef,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    let phase = units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
        let definition = units.resolve_unit_type(unit.type_ref());
        let rules = settings.game.rules.borrow();
        UnitRenderer::draw_before_payload(unit, definition, &settings.context(world, units, &rules), backend, draw)
    });
    let Some((z, offset)) = phase else { return Ok(()) };
    draw.z = (z - 0.01).min(Layer::BULLET - 1.0);
    let unit = units.resolve_ref(world, reference, None);
    let payload = unit.payloads.first();
    let transform = PayloadTransform { x: unit.x, y: unit.y, rotation: unit.rotation };
    let result = if let Some(payload) = payload {
        let previous_z = draw.z;
        draw.z = previous_z - 0.02;
        let result = draw_reference(world, units, &payload, transform, settings, backend, random, draw);
        draw.z = previous_z;
        result
    } else {
        Ok(())
    };
    units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
        let definition = units.resolve_unit_type(unit.type_ref());
        let rules = settings.game.rules.borrow();
        UnitRenderer::draw_after_payload(unit, definition, &settings.context(world, units, &rules), backend, draw, z, offset);
    });
    result
}

/// Requests are drained before moving to the next original building/entity.
/// Only draw state is copied; payload wrappers and entity bodies retain identity.
pub fn flush_payload_requests(
    world: &mut World,
    units: &mut UnitWorld,
    settings: PayloadRenderSettings<'_>,
    backend: &mut impl PayloadGraphics,
    random: &mut Rand,
    draw: &mut DrawList,
) -> Result<(), String> {
    let mut inserted = 0;
    for request in std::mem::take(&mut draw.payload_references) {
        let mut submission = request.state.draw_list();
        if request.draw_body {
            draw_reference(world, units, &request.payload, request.transform, settings, backend, random, &mut submission)?;
            // A nested LogicDisplay/Canvas queued its commands relative to this
            // list. Complete those commands before inserting it into its parent.
            backend.finish_payload_submission(world, units, &mut submission)?;
        } else {
            set_reference(world, units, &request.payload, request.transform);
        }
        let completed = PayloadDrawState::capture(&submission);
        inserted += draw.insert_submission(request.command_index + inserted, submission);
        completed.apply(draw);
    }
    Ok(())
}
