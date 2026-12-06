// Source: core/src/mindustry/core/Renderer.java (objective / map markers)
// Source: core/src/mindustry/graphics/MinimapRenderer.java (marker channel)
use crate::renderer::{Renderer, marker_gpu::NativeMarkerGraphics};
use mindustry::{
    content::{Planets, SectorPresets},
    core::{Logic, World},
    entities::UnitWorld,
    game::{GameState, MarkerChannel},
    graphics::{DrawList, objective_marker_renderer::MarkerDrawContext},
    type_::Weather,
    ui::Bundle,
};
use std::{cell::RefCell, error::Error};

pub(crate) fn draw_channel(
    logic: &mut Logic, renderer: &mut Renderer, planets: &Planets, presets: &SectorPresets,
    bundle: &Bundle, channel: MarkerChannel, context: MarkerDrawContext<'_>, draw: &mut DrawList,
) -> Result<(), Box<dyn Error>> {
    draw_channel_parts(&mut logic.world, &mut logic.units, &mut logic.state,
        &logic.weather.definitions, renderer, planets, presets, bundle, channel, context, draw)
}

pub(crate) fn draw_channel_parts(
    world: &mut World, units: &mut UnitWorld, state: &mut GameState, weathers: &[Weather],
    renderer: &mut Renderer, planets: &Planets, presets: &SectorPresets, bundle: &Bundle,
    channel: MarkerChannel, context: MarkerDrawContext<'_>, draw: &mut DrawList,
) -> Result<(), Box<dyn Error>> {
    let owner=RefCell::new(renderer);
    let mut graphics=NativeMarkerGraphics { renderer:&owner };
    let mut fetch=|text:&str| {
        let renderer = owner.borrow();
        mindustry::logic::message_runtime::LogicText {
            bundle, icons: renderer.content_icons(), system_language: context.system_language, mobile: context.mobile,
        }.marker(&state.map_locales, context.settings, text)
    };
    let mut icon=|value:&mindustry::ctype::ContentValue,world:&World,units:&UnitWorld| {
        mindustry::logic::marker_control::marker_content_icon(value,world,units,weathers,&planets.all,&presets.all)
    };
    let scale=4.0/context.label.camera_scale;
    let membership = state.rules.objectives.membership();
    let mut objective_index = 0;
    while objective_index < membership.len() {
        let index = objective_index;
        objective_index += 1;
        if !state.rules.objectives.qualified(index) { continue; }
        let reference=membership.get_ref(index as i32).unwrap();
        let mut objective=reference.borrow_mut();
        for marker in &mut objective.markers {
            let enabled=match channel {
                MarkerChannel::World=>marker.common.world!=-1,
                MarkerChannel::Minimap=>marker.common.minimap!=-1,
                MarkerChannel::Light=>marker.common.light!=-1,
            };
            if enabled {
                let factor=if !matches!(channel,MarkerChannel::Minimap) && marker.common.autoscale { scale } else { 1.0 };
                if matches!(channel,MarkerChannel::Light) {
                    marker.draw_marker_light(factor,context,&mut graphics,world,units,draw,&mut fetch,&mut icon)?;
                } else {
                    marker.draw_marker(factor,context,&mut graphics,world,units,draw,&mut fetch,&mut icon)?;
                }
            }
        }
    }
    let mut index=0;
    loop {
        let ids=match channel {
            MarkerChannel::World=>&state.markers.world_markers,
            MarkerChannel::Minimap=>&state.markers.map_markers,
            MarkerChannel::Light=>&state.markers.light_markers,
        };
        if index==ids.len() { break; }
        let id=ids[index];
        let marker=state.markers.get_mut(id).unwrap();
        let factor=if !matches!(channel,MarkerChannel::Minimap) && marker.common.autoscale { scale } else { 1.0 };
        if matches!(channel,MarkerChannel::Light) {
            marker.draw_marker_light(factor,context,&mut graphics,world,units,draw,&mut fetch,&mut icon)?;
        } else {
            marker.draw_marker(factor,context,&mut graphics,world,units,draw,&mut fetch,&mut icon)?;
        }
        index+=1;
    }
    draw.reset();
    Ok(())
}

