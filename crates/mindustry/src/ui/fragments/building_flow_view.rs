// Source: core/src/mindustry/entities/comp/BuildingComp.java (display/flowItems)
// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java (flowItems)
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java (display)
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java (display)
//! Borrowed header, persistent bars and flow rows for the placement hover panel.
//! Flow sampling belongs to PlacementFragment's update listener, never to drawing.
use crate::{
    arc::util::strings,
    core::World,
    entities::UnitWorld,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    type_::Category,
    ui::{
        Bundle, Styles,
        dialogs::{campaign_build_config, research_dialog::CampaignView},
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::ContentIcons,
    },
    world::{
        Building, BuildingRef,
        blocks::{
            campaign::landing_pad,
            distribution::runtime::{LogisticsBlock, LogisticsState},
        },
        modules::ItemModule,
    },
};
use std::borrow::Cow;

const PAD_LABEL_WIDTH: f32 = 200.0;
const PAD_LABEL_PADDING: f32 = 4.0;

fn display_header<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    building: &Building,
    bundle: &Bundle,
) -> (Cow<'a, str>, &'a TextureRegion) {
    let own_tile = world.resolve_tile(building.tile_ref());
    let displayed = own_tile
        .build
        .as_ref()
        .map(|occupant| world.resolve_building_ref(units, occupant, None));
    if let Some(displayed) = displayed {
        let parts = world.building_ref_parts(units);
        let construction = if let Some(payload) = parts.find_payload(&displayed.reference) {
            payload.construction.as_deref()
        } else {
            world.construction.states.get(&displayed.id)
        };
        if let Some(construction) = construction {
            let current = world.resolve_block(&construction.current);
            return (
                Cow::Owned(bundle.format("block.constructing", &[&current.localized_name])),
                current.full_icon.as_ref().unwrap(),
            );
        }
        let block = world.resolve_block(&displayed.block);
        return (
            Cow::Borrowed(&block.localized_name),
            block.ui_icon.as_ref().unwrap(),
        );
    }
    let block = world.resolve_block(&building.block);
    (
        Cow::Borrowed(&block.localized_name),
        block.ui_icon.as_ref().unwrap(),
    )
}

/// The subclass virtual getter returns the original module. Sharing an ItemModule
/// handle does not copy an inventory, but this read path need not clone even that.
pub fn flow_items<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
) -> Option<&'a ItemModule> {
    let state = world.logistics.states.get_ref(reference).or_else(|| {
        world
            .building_ref_parts(units)
            .find_payload(reference)
            .and_then(|payload| payload.logistics.as_deref())
    });
    if let Some(LogisticsState::ItemVoid(state)) = state {
        Some(&state.flow_items)
    } else {
        world
            .resolve_building_ref(units, reference, None)
            .items
            .as_ref()
    }
}

fn displays_flow(world: &World, block: &crate::ctype::ContentRef) -> bool {
    let block = world.resolve_block(block);
    matches!(block.category, Category::Distribution | Category::Liquid) && block.display_flow
}

fn header_height(name: &str, scale: f32, metrics: &dyn TextMetrics) -> f32 {
    (32.0 * scale).max(metrics.wrapped_height(name, FontKind::Default, scale, 190.0 * scale))
}

/// Sample the live label once per frame for both table measurement and drawing.
pub(super) fn pad_label(
    building: &Building,
    view: &CampaignView<'_>,
    icons: &ContentIcons,
) -> Option<String> {
    let logic = view.logic;
    let world = &logic.world;
    match world.logistics.definition(&building.block).as_deref()? {
        LogisticsBlock::LaunchPad(_) => {
            campaign_build_config::launch_pad_display(building.team, view)
        }
        LogisticsBlock::LandingPad(_) => {
            let pad = landing_pad::state_for_ref(world, &logic.units, &building.reference);
            campaign_build_config::landing_pad_display(
                pad.config,
                landing_pad::LandingPadBuild::is_fake(building, &logic.state),
                building.team,
                view,
                icons,
            )
        }
        _ => None,
    }
}

pub fn height(
    world: &World,
    units: &UnitWorld,
    building: &Building,
    pad_label: Option<&str>,
    network_active: bool,
    bars: &super::building_bars::BuildingBars,
    consumption: &super::building_consumption::BuildingConsumption,
    scale: f32,
    bundle: &Bundle,
    metrics: &dyn TextMetrics,
) -> f32 {
    let (name, _) = display_header(world, units, building, bundle);
    let mut height = 10.0 * scale + header_height(&name, scale, metrics);
    if !consumption.displayed_for_team() {
        return height;
    }
    height += bars.height(scale);
    height += consumption.height(scale, bundle, metrics);
    if displays_flow(world, &building.block) {
        if let Some(items) = flow_items(world, units, &building.reference) {
            height += world
                .items
                .iter()
                .filter(|item| items.has_flow_item(item.id))
                .map(|item| {
                    (item.ui_icon.as_ref().unwrap().height * scale)
                        .max(metrics.line_height(FontKind::Default, scale))
                })
                .sum::<f32>();
        }
        if let Some(liquids) = &building.liquids {
            height += world
                .liquids
                .iter()
                .filter(|liquid| liquids.has_flow_liquid(liquid.id))
                .count() as f32
                * (32.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        }
    }
    if network_active {
        if let Some(last) = &building.last_accessed {
            height += metrics.wrapped_height(
                &bundle.format("lastaccessed", &[last]),
                FontKind::Default,
                scale,
                260.0 * scale,
            );
        }
    }
    if let Some(label) = pad_label {
        height += 2.0 * PAD_LABEL_PADDING * scale
            + metrics.wrapped_height(label, FontKind::Default, scale, PAD_LABEL_WIDTH * scale);
    }
    height
}

fn icon(list: &mut DrawList, region: &TextureRegion, x: f32, y: f32, size: f32) {
    let fit = (size / region.width).min(size / region.height);
    list.color = WHITE;
    list.sprite(
        &region.name,
        x + size * 0.5,
        y - size * 0.5,
        region.width * fit,
        region.height * fit,
        0.0,
    );
}

fn rate_label(rate: f32, suffix: &str) -> String {
    if rate < 0.0 {
        "...".to_owned()
    } else {
        format!("{} {suffix}", strings::fixed(rate, 1))
    }
}

pub fn draw(
    list: &mut DrawList,
    world: &World,
    units: &UnitWorld,
    building: &Building,
    pad_label: Option<String>,
    network_active: bool,
    bars: &mut super::building_bars::BuildingBars,
    consumption: &mut super::building_consumption::BuildingConsumption,
    bounds: Bounds,
    scale: f32,
    bundle: &Bundle,
    _styles: &Styles,
    metrics: &dyn TextMetrics,
    delta: f32,
    bar_top_width: f32,
    environment_attributes: &crate::world::blocks::Attributes,
) {
    let (name, header_icon) = display_header(world, units, building, bundle);
    let x = bounds.x + 5.0 * scale;
    let mut y = bounds.y + bounds.height - 5.0 * scale;
    list.color = WHITE;
    list.nine_patch("button-edge-2", bounds.rect(), scale);
    icon(list, header_icon, x, y, 32.0 * scale);
    list.text_wrapped(
        name.as_ref(),
        [x + 37.0 * scale, y],
        190.0 * scale,
        scale,
        align::LEFT | align::TOP,
        FontKind::Default,
    );
    y -= header_height(&name, scale, metrics);
    if !consumption.displayed_for_team() {
        list.color = WHITE;
        return;
    }
    let bar_height = bars.height(scale);
    bars.draw(
        list,
        world,
        units,
        &building.reference,
        Bounds::new(x, y - bar_height, bounds.width - 10.0 * scale, bar_height),
        scale,
        bundle,
        delta,
        bar_top_width,
        environment_attributes,
    );
    y -= bar_height;
    let consumption_height = consumption.height(scale, bundle, metrics);
    consumption.draw(
        list,
        Bounds::new(
            x,
            y - consumption_height,
            bounds.width - 10.0 * scale,
            consumption_height,
        ),
        scale,
        bundle,
        metrics,
    );
    y -= consumption_height;
    if displays_flow(world, &building.block) {
        let suffix = bundle.get("unit.persecond").unwrap();
        let row_height = (32.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        if let Some(items) = flow_items(world, units, &building.reference) {
            for item in &world.items {
                if items.has_flow_item(item.id) {
                    let region = item.ui_icon.as_ref().unwrap();
                    let item_height =
                        (region.height * scale).max(metrics.line_height(FontKind::Default, scale));
                    list.color = WHITE;
                    list.sprite(
                        &region.name,
                        x + region.width * scale * 0.5,
                        y - item_height * 0.5,
                        region.width * scale,
                        region.height * scale,
                        0.0,
                    );
                    list.color = rgba(0xbfbfbfff);
                    list.text(
                        rate_label(items.get_flow_rate(item.id), suffix),
                        [x + (region.width + 3.0) * scale, y - item_height * 0.5],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    y -= item_height;
                }
            }
        }
        if let Some(liquids) = &building.liquids {
            for liquid in &world.liquids {
                if liquids.has_flow_liquid(liquid.id) {
                    icon(list, liquid.ui_icon.as_ref().unwrap(), x, y, 32.0 * scale);
                    list.color = rgba(0xbfbfbfff);
                    list.text(
                        rate_label(liquids.get_flow_rate(liquid.id), suffix),
                        [x + 35.0 * scale, y - row_height * 0.5],
                        scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    y -= row_height;
                }
            }
        }
    }
    if network_active {
        if let Some(last) = &building.last_accessed {
            list.color = WHITE;
            let text = bundle.format("lastaccessed", &[last]);
            let height = metrics.wrapped_height(&text, FontKind::Default, scale, 260.0 * scale);
            list.text_wrapped(
                text,
                [x, y],
                260.0 * scale,
                scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            y -= height;
        }
    }
    list.color = WHITE;
    if let Some(label) = pad_label {
        let padding = PAD_LABEL_PADDING * scale;
        list.text_wrapped(
            label,
            [x + padding, y - padding],
            PAD_LABEL_WIDTH * scale,
            scale,
            align::LEFT | align::TOP,
            FontKind::Default,
        );
    }
}
