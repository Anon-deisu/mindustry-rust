// Source: core/src/mindustry/entities/comp/BuildingComp.java (display/flowItems)
// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java (flowItems)
// Source: core/src/mindustry/world/blocks/campaign/LaunchPad.java (display)
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java (display)
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java (display)
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java (display)
// Source: core/src/mindustry/world/blocks/logic/TileableLogicDisplay.java
//! Borrowed header, persistent bars and flow rows for the placement hover panel.
//! Flow sampling belongs to PlacementFragment's update listener, never to drawing.
use crate::{
    arc::util::strings,
    core::{Logic, World},
    ctype::ContentRef,
    entities::UnitWorld,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    type_::Category,
    ui::{
        Bundle, Styles,
        dialogs::{
            building_view::payload_state, campaign_build_config, research_dialog::CampaignView,
        },
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code},
    },
    world::{
        Building, BuildingRef,
        blocks::{
            campaign::landing_pad,
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::runtime::{LogicDefinition, LogicState},
            payloads::{PayloadDefinition, PayloadState},
            units::{UnitDefinition, UnitState},
        },
        modules::ItemModule,
    },
};
use std::borrow::Cow;

const PAD_LABEL_WIDTH: f32 = 200.0;
const PAD_LABEL_PADDING: f32 = 4.0;

/// The assembler's module images are added when display(Table) builds the row.
/// The produced unit and the factory's current plan are live label providers.
#[derive(Default)]
pub(super) enum OutputRow {
    #[default]
    None,
    Factory,
    Assembler(Vec<ContentRef>),
    DisplayTooLarge(i32),
}

impl OutputRow {
    pub(super) fn build(logic: &Logic, building: &Building, team: crate::TeamId) -> Self {
        let world = &logic.world;
        if let Some(handle) = world.processors.definitions.get(&building.block.object_id()) {
            if let LogicDefinition::TileableDisplay(config) = &*handle.borrow() {
                let LogicState::TileableDisplay(display) = crate::ui::dialogs::building_view::logic_state(
                    world, &logic.units, &building.reference,
                ) else {
                    unreachable!()
                };
                if display.display_too_large(config) {
                    return Self::DisplayTooLarge(config.max_display_dimensions);
                }
            }
        }
        let Some(handle) = world.payloads.definitions.get(&building.block.object_id()) else {
            return Self::None;
        };
        match &*handle.borrow() {
            PayloadDefinition::Units(UnitDefinition::Factory(_)) => Self::Factory,
            PayloadDefinition::Units(UnitDefinition::Assembler(_)) if building.team == team => {
                let PayloadState::Units(UnitState::Assembler(state)) =
                    payload_state(world, &logic.units, &building.reference)
                else {
                    unreachable!()
                };
                let mut modules = Vec::new();
                for reference in &state.modules {
                    let module = world.resolve_building_ref(&logic.units, reference, None);
                    if modules.last() != Some(&module.block) {
                        modules.push(module.block.clone());
                    }
                }
                Self::Assembler(modules)
            }
            _ => Self::None,
        }
    }

    fn factory_unit<'a>(
        world: &World,
        units: &'a UnitWorld,
        building: &Building,
    ) -> Option<&'a crate::type_::UnitType> {
        let definition = world.payloads.definitions[&building.block.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition else {
            unreachable!()
        };
        let PayloadState::Units(UnitState::Factory(state)) =
            payload_state(world, units, &building.reference)
        else {
            unreachable!()
        };
        state.unit_type(factory).map(|id| units.unit_type(id))
    }

    fn height(
        &self,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        scale: f32,
        bundle: &Bundle,
        metrics: &dyn TextMetrics,
        width: f32,
    ) -> f32 {
        match self {
            Self::None => 0.0,
            Self::DisplayTooLarge(limit) => metrics.wrapped_height(
                &bundle.format("bar.displaytoolarge", &[&limit.to_string()]),
                FontKind::Default,
                scale,
                width,
            ),
            Self::Factory => {
                let name = Self::factory_unit(world, units, building).map_or_else(
                    || bundle.get("none").unwrap(),
                    |unit| unit.localized_name.as_str(),
                );
                (28.0 * scale).max(metrics.wrapped_height(
                    name,
                    FontKind::Default,
                    scale,
                    230.0 * scale,
                ))
            }
            Self::Assembler(modules) => {
                let icons_height = if modules.is_empty() {
                    0.0
                } else {
                    32.0 * scale
                };
                metrics
                    .line_height(FontKind::Default, scale)
                    .max(icons_height)
                    + 8.0 * scale
            }
        }
    }

    fn draw(
        &self,
        list: &mut DrawList,
        logic: &Logic,
        building: &Building,
        x: f32,
        y: f32,
        scale: f32,
        bundle: &Bundle,
        icons: &ContentIcons,
        metrics: &dyn TextMetrics,
        width: f32,
    ) {
        let world = &logic.world;
        let units = &logic.units;
        let size = 32.0 * scale;
        match self {
            Self::None => return,
            Self::DisplayTooLarge(limit) => {
                list.color = crate::arc::graphics::Color::SCARLET;
                list.text_wrapped(
                    bundle.format("bar.displaytoolarge", &[&limit.to_string()]),
                    [x, y],
                    width,
                    scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
            }
            Self::Factory => {
                let unit = Self::factory_unit(world, units, building);
                let name = unit.map_or_else(
                    || bundle.get("none").unwrap(),
                    |unit| unit.localized_name.as_str(),
                );
                let label_height =
                    metrics.wrapped_height(name, FontKind::Default, scale, 230.0 * scale);
                let center = y - (28.0 * scale).max(label_height) * 0.5;
                let top = center + 14.0 * scale;
                if let Some(unit) = unit {
                    icon(list, unit.ui_icon.as_ref().unwrap(), x, top, size);
                } else {
                    list.color = rgba(0xbfbfbfff);
                    list.glyph_region_fit(
                        icon_code("cancel").unwrap(),
                        FontKind::Icon,
                        [x, top - size, size, size],
                    );
                }
                list.color = rgba(0xbfbfbfff);
                list.text_wrapped(
                    name,
                    [x + 34.0 * scale, center + label_height / 2.0],
                    230.0 * scale,
                    scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
            }
            Self::Assembler(modules) => {
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = &*definition
                else {
                    unreachable!()
                };
                let PayloadState::Units(UnitState::Assembler(state)) =
                    payload_state(world, units, &building.reference)
                else {
                    unreachable!()
                };
                let unit = units.unit_type(state.plan(config).unit);
                let center = y - self.height(world, units, building, scale, bundle, metrics, width) * 0.5;
                let mut left = x;
                for module in modules {
                    let image = world.resolve_block(module).ui_icon.as_ref().unwrap();
                    icon(list, image, left, center + size * 0.5, size);
                    left += 36.0 * scale;
                }
                list.color = WHITE;
                list.text(
                    format!(
                        "[accent] -> []{} {}",
                        icons.unicode_str(&unit.name),
                        unit.localized_name
                    ),
                    [left, center],
                    scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
        }
        list.color = WHITE;
    }
}

pub(super) fn display_header<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    building: &Building,
    player_team: crate::TeamId,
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
        let mut name = Cow::Borrowed(block.localized_name.as_str());
        if displayed.team == crate::game::team::DERELICT {
            name.to_mut().push('\n');
            name.to_mut().push_str(bundle.get("block.derelict").unwrap());
        } else if displayed.team != player_team {
            let emoji = crate::game::Team::get(displayed.team as i32).emoji();
            if !emoji.is_empty() {
                name.to_mut().push(' ');
                name.to_mut().push_str(&emoji);
            }
        }
        return (name, block.ui_icon.as_ref().unwrap());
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
    name: &str,
    pad_label: Option<&str>,
    network_active: bool,
    bars: &super::building_bars::BuildingBars,
    consumption: &super::building_consumption::BuildingConsumption,
    scale: f32,
    bundle: &Bundle,
    metrics: &dyn TextMetrics,
    content_width: f32,
) -> f32 {
    let mut height = 10.0 * scale + header_height(name, scale, metrics);
    height += bars
        .output
        .height(world, units, building, scale, bundle, metrics, content_width);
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
    logic: &crate::core::Logic,
    building: &Building,
    (name, header_icon): (&str, &TextureRegion),
    pad_label: Option<String>,
    network_active: bool,
    bars: &mut super::building_bars::BuildingBars,
    consumption: &mut super::building_consumption::BuildingConsumption,
    bounds: Bounds,
    scale: f32,
    bundle: &Bundle,
    _styles: &Styles,
    metrics: &dyn TextMetrics,
    bar_top_width: f32,
    icons: &ContentIcons,
) {
    let world = &logic.world;
    let units = &logic.units;
    let x = bounds.x + 5.0 * scale;
    let mut y = bounds.y + bounds.height - 5.0 * scale;
    list.color = WHITE;
    list.nine_patch("button-edge-2", bounds.rect(), scale);
    let text_height = metrics.wrapped_height(name, FontKind::Default, scale, 190.0 * scale);
    let header = (32.0 * scale).max(text_height);
    let center = y - header * 0.5;
    icon(list, header_icon, x, center + 16.0 * scale, 32.0 * scale);
    list.text_wrapped(
        name,
        [x + 37.0 * scale, center + text_height * 0.5],
        190.0 * scale,
        scale,
        align::LEFT | align::TOP,
        FontKind::Default,
    );
    y -= header;
    let content_width = bounds.width - 10.0 * scale;
    if !consumption.displayed_for_team() {
        bars.output
            .draw(list, logic, building, x, y, scale, bundle, icons, metrics, content_width);
        list.color = WHITE;
        return;
    }
    let bar_height = bars.height(scale);
    bars.draw(
        list,
        logic,
        &building.reference,
        Bounds::new(x, y - bar_height, bounds.width - 10.0 * scale, bar_height),
        scale,
        bundle,
        icons,
        bar_top_width,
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
    bars.output
        .draw(list, logic, building, x, y, scale, bundle, icons, metrics, content_width);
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
