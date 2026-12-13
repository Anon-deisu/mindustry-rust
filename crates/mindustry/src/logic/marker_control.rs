// Source: core/src/mindustry/logic/LExecutor.java (SetMarkerI / MakeMarkerI)
use crate::{
    core::World,
    entities::UnitWorld,
    game::{MapMarkers, ObjectiveMarker},
    game::objective_markers::TextureReference,
    graphics::objective_marker_renderer::MarkerGraphics,
    logic::{LMarkerControl, VarRef},
};
use std::io;

pub fn set_marker(
    markers: &mut MapMarkers,
    kind: LMarkerControl,
    id: &VarRef,
    p1: &VarRef,
    p2: &VarRef,
    p3: &VarRef,
    text_buffer: &mut Vec<u16>,
    world: &mut World,
    units: &mut UnitWorld,
    graphics: Option<&mut dyn MarkerGraphics>,
    fetch_text: impl FnOnce(&str) -> String,
    content_icon: impl FnOnce(&crate::ctype::ContentValue, &World, &UnitWorld) -> Option<crate::graphics::draw::TextureRegion>,
) -> io::Result<()> {
    let id = id.borrow().numi();
    if kind == LMarkerControl::Remove {
        markers.remove(id);
        return Ok(());
    }
    let Some(marker) = markers.get_mut(id) else { return Ok(()); };
    match kind {
        LMarkerControl::FlushText => {
            let text = String::from_utf16_lossy(text_buffer);
            let fetch = p1.borrow().bool();
            marker.set_text(Some(text), fetch, fetch_text);
            text_buffer.clear();
        }
        LMarkerControl::Texture => {
            if p1.borrow().bool() {
                let texture = TextureReference::String(String::from_utf16_lossy(text_buffer));
                marker.set_texture(texture, None, world, units, graphics)?;
                text_buffer.clear();
            } else {
                let texture = TextureReference::from_logic(p2.borrow().obj().cloned());
                update_marker_texture(marker, texture, world, units, graphics, content_icon)?;
            }
        }
        _ => {
            let params = [p1, p2, p3].map(|param| param.borrow().num_or_nan());
            update_marker(markers, id, kind, params, world, units, graphics)?;
        }
    }
    Ok(())
}

/// LExecutor.updateMarker and SetMarkerI share the numeric controls. The
/// registry owns channel membership and QuadMarker maps UVs into its live region.
pub(crate) fn update_marker(
    markers: &mut MapMarkers,
    id: i32,
    kind: LMarkerControl,
    [p1, p2, p3]: [f64; 3],
    world: &mut World,
    units: &mut UnitWorld,
    graphics: Option<&mut dyn MarkerGraphics>,
) -> io::Result<()> {
    markers.control(id, kind, p1, p2, p3);
    if kind == LMarkerControl::Uvi && !p1.is_nan() {
        markers.get_mut(id).unwrap().set_uv(p1 as i32, p2, p3, world, units, graphics)?;
    }
    Ok(())
}

pub(crate) fn update_marker_texture(
    marker: &mut ObjectiveMarker,
    texture: TextureReference,
    world: &mut World,
    units: &mut UnitWorld,
    graphics: Option<&mut dyn MarkerGraphics>,
    content_icon: impl FnOnce(&crate::ctype::ContentValue, &World, &UnitWorld) -> Option<crate::graphics::draw::TextureRegion>,
) -> io::Result<()> {
    // Only a rendered Texture/Quad resolves the full icon on assignment.
    let icon = if graphics.is_some() && marker.texture_mut().is_some() {
        texture.unlockable_content().and_then(|value| content_icon(value, world, units))
    } else { None };
    marker.set_texture(texture, icon.as_ref(), world, units, graphics)
}

pub fn make_marker(
    markers: &mut MapMarkers,
    kind: &str,
    id: &VarRef,
    x: &VarRef,
    y: &VarRef,
    replace: &VarRef,
) {
    let constructor = ObjectiveMarker::constructor(kind);
    if let Some(constructor) = constructor {
        if markers.size() < 20_000 {
            let id = id.borrow().numi();
            if replace.borrow().bool() || !markers.has(id) {
                let mut marker = ObjectiveMarker::new(constructor());
                let x = x.borrow().num();
                let y = y.borrow().num();
                marker.control(LMarkerControl::Pos, x, y, 0.0);
                markers.add(id, marker);
            }
        }
    }
}

/// Reads the actual UnlockableContent.fullIcon at the original lookup call.
/// TextureRegion is render metadata; no content or world body is copied.
pub fn marker_content_icon(
    value: &crate::ctype::ContentValue,
    world: &World,
    units: &UnitWorld,
    weathers: &[crate::type_::Weather],
    planets: &[crate::type_::Planet],
    presets: &[crate::type_::SectorPreset],
) -> Option<crate::graphics::draw::TextureRegion> {
    use crate::ctype::{ContentType, ContentValue};
    let icon = match value {
        ContentValue::Item(reference) => &world.items.resolve(reference).full_icon,
        ContentValue::Liquid(reference) => &world.liquids.resolve(reference).full_icon,
        ContentValue::Status(reference) => &units.status_effects.resolve(reference).full_icon,
        ContentValue::Block(reference) => &world.resolve_block(reference).full_icon,
        ContentValue::Unit(reference) => &units.resolve_unit_type(reference).full_icon,
        ContentValue::Weather(reference) => &crate::type_::Weather::resolve(weathers, reference).full_icon,
        ContentValue::TeamEntry(reference) => &world.team_entries.resolve(reference).full_icon,
        ContentValue::Other(key) => match key.content_type {
            ContentType::Unit => &units.unit_type(key.id).full_icon,
            ContentType::Weather => &weathers[key.id as usize].full_icon,
            ContentType::Sector => &presets[key.id as usize].full_icon,
            ContentType::Planet => &planets[key.id as usize].full_icon,
            ContentType::Team => {
                let reference = world.team_entries.current(key.id).unwrap();
                return Some(world.team_entries.resolve(&reference).full_icon.as_ref().unwrap().clone());
            }
            _ => return None,
        },
    };
    Some(icon.as_ref().unwrap().clone())
}
