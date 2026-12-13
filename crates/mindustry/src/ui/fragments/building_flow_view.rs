// Source: core/src/mindustry/entities/comp/BuildingComp.java (display/flowItems)
// Source: core/src/mindustry/world/blocks/sandbox/ItemVoid.java (flowItems)
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java (UnitAssemblerBuild.display)
//! Borrowed header, persistent bars and flow rows for the placement hover panel.
//! Sampling belongs to PlacementFragment's update listener, never to drawing.
use crate::{
    TeamId,
    arc::util::strings,
    core::World,
    entities::UnitWorld,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    type_::Category,
    ui::{
        Bundle, Styles,
        element::{Bounds, TextMetrics, WHITE, rgba},
    },
    world::{
        Building, BuildingRef, modules::ItemModule,
        blocks::{
            distribution::runtime::LogisticsState,
            payloads::{PayloadDefinition, PayloadState},
            units::{UnitAssemblerBuild, UnitDefinition, UnitState},
        },
    },
};
use std::borrow::Cow;

fn display_header<'a>(
    world: &'a World,
    units: &'a UnitWorld,
    reference: &BuildingRef,
    bundle: &Bundle,
) -> (Cow<'a, str>, &'a TextureRegion) {
    let building = world.resolve_building_ref(units, reference, None);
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

// UnitFactoryBuild.display appends the current plan after super.display,
// outside the team-only bars, consumption, flow and last-accessed rows.
struct FactoryOutput<'a> {
    name: &'a str,
    icon: Option<&'a TextureRegion>,
}

fn factory_output<'a>(
    world: &World, units: &'a UnitWorld, building: &crate::world::Building, bundle: &'a Bundle,
) -> Option<FactoryOutput<'a>> {
    let definition = world.payloads.definitions.get(&building.block.object_id())?.borrow();
    let PayloadDefinition::Units(UnitDefinition::Factory(config)) = &*definition else { return None; };
    let PayloadState::Units(UnitState::Factory(state)) =
        crate::ui::dialogs::building_view::payload_state(world, units, &building.reference)
    else { unreachable!() };
    Some(match state.unit_type(config) {
        Some(output) => {
            let unit = units.resolve_unit_type(&output);
            FactoryOutput { name: &unit.localized_name, icon: Some(unit.ui_icon.as_ref().unwrap()) }
        }
        None => FactoryOutput { name: bundle.resolve("@none"), icon: None },
    })
}

impl FactoryOutput<'_> {
    fn height(&self, scale: f32, metrics: &dyn TextMetrics) -> f32 {
        // The 32-unit icon cell has padBottom(-4).
        (28.0 * scale).max(metrics.wrapped_height(self.name, FontKind::Default, scale, 230.0 * scale))
    }

    fn draw(&self, list: &mut DrawList, x: f32, top: f32, scale: f32, metrics: &dyn TextMetrics) {
        let center = top - self.height(scale, metrics) / 2.0;
        if let Some(region) = self.icon {
            icon(list, region, x, center + 14.0 * scale, 32.0 * scale);
        } else {
            list.color = rgba(0xbfbfbfff);
            list.glyph_region_fit(crate::ui::fonts::icon_code("cancel").unwrap(), FontKind::Icon,
                [x, center - 18.0 * scale, 32.0 * scale, 32.0 * scale]);
        }
        list.color = rgba(0xbfbfbfff);
        list.text_wrapped(self.name, [x + 34.0 * scale, center], 230.0 * scale, scale,
            align::LEFT, FontKind::Default);
        list.color = WHITE;
    }
}

/// UnitAssemblerBuild.display adds images once, then supplies the label from
/// unit() on every update, even when the assembler is disabled.
pub(super) struct AssemblerOutput {
    modules: Vec<TextureRegion>,
}

impl AssemblerOutput {
    fn state<'a>(world: &'a World, units: &'a UnitWorld, building: &Building) -> &'a UnitAssemblerBuild {
        let PayloadState::Units(UnitState::Assembler(state)) =
            crate::ui::dialogs::building_view::payload_state(world, units, &building.reference)
        else { unreachable!() };
        state
    }

    pub(super) fn capture(world: &World, units: &UnitWorld, building: &Building) -> Option<Self> {
        let definition = world.payloads.definitions.get(&building.block.object_id())?.borrow();
        let PayloadDefinition::Units(UnitDefinition::Assembler(_)) = &*definition else { return None; };
        let mut modules = Vec::new();
        let mut previous = None;
        for reference in &Self::state(world, units, building).modules {
            let module = world.resolve_building_ref(units, reference, None);
            let id = module.block.object_id();
            if previous == Some(id) { continue; }
            previous = Some(id);
            modules.push(world.resolve_block(&module.block).ui_icon.as_ref().unwrap().clone());
        }
        Some(Self { modules })
    }

    fn height(&self, scale: f32, metrics: &dyn TextMetrics) -> f32 {
        let icons = if self.modules.is_empty() { 0.0 } else { 32.0 * scale };
        metrics.line_height(FontKind::Default, scale).max(icons) + 8.0 * scale
    }

    fn draw(
        &self, list: &mut DrawList, world: &World, units: &UnitWorld, building: &Building,
        icons: &crate::ui::fonts::ContentIcons, mut x: f32, top: f32, scale: f32, metrics: &dyn TextMetrics,
    ) {
        let center = top - self.height(scale, metrics) / 2.0;
        for region in &self.modules {
            icon(list, region, x, center + 16.0 * scale, 32.0 * scale);
            x += 36.0 * scale;
        }
        let definition = world.payloads.definitions[&building.block.object_id()].borrow();
        let PayloadDefinition::Units(UnitDefinition::Assembler(config)) = &*definition else { unreachable!() };
        let unit = units.resolve_unit_type(&Self::state(world, units, building).plan(config).unit);
        list.color = WHITE;
        list.text(
            format!("[accent] -> []{} {}", icons.unicode_str(&unit.name), unit.localized_name),
            [x, center], scale, 0.0, align::LEFT, FontKind::Default,
        );
    }
}

fn header_height(name: &str, scale: f32, metrics: &dyn TextMetrics) -> f32 {
    (32.0 * scale).max(metrics.wrapped_height(name, FontKind::Default, scale, 190.0 * scale))
}

pub fn height(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    player_team: TeamId,
    network_active: bool,
    bars: &super::building_bars::BuildingBars,
    consumption: &super::building_consumption::BuildingConsumption,
    scale: f32,
    bundle: &Bundle,
    metrics: &dyn TextMetrics,
) -> f32 {
    let building = world.resolve_building_ref(units, reference, None);
    let (name, _) = display_header(world, units, reference, bundle);
    let mut height = 10.0 * scale + header_height(&name, scale, metrics);
    if let Some(output) = factory_output(world, units, building, bundle) {
        height += output.height(scale, metrics);
    }
    if !consumption.displayed_for_team() {
        return height;
    }
    // Building.display overrides the placement table's bottom margin from
    // +5 to -5 for the team-only rows, leaving the top margin unchanged.
    height -= 10.0 * scale;
    height += bars.height(scale);
    height += consumption.height(scale, bundle, metrics);
    if let Some(output) = &bars.assembler_output {
        height += output.height(scale, metrics);
    }
    if displays_flow(world, &building.block) {
        if let Some(items) = flow_items(world, units, reference) {
            height += world
                .items
                .iter()
                .filter(|item| items.has_flow_item(&item.reference()))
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
                .filter(|liquid| liquids.has_flow_liquid(&liquid.reference()))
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
    game: &crate::game::GameState,
    icons: &crate::ui::fonts::ContentIcons,
    reference: &BuildingRef,
    player_team: TeamId,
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
    let building = world.resolve_building_ref(units, reference, None);
    let (name, header_icon) = display_header(world, units, reference, bundle);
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
    let output = factory_output(world, units, building, bundle);
    if !consumption.displayed_for_team() {
        if let Some(output) = output { output.draw(list, x, y, scale, metrics); }
        list.color = WHITE;
        return;
    }
    let bar_height = bars.height(scale);
    bars.draw(list, world, units, game, icons, reference,
        Bounds::new(x, y - bar_height, bounds.width - 10.0 * scale, bar_height),
        scale, bundle, delta, bar_top_width, environment_attributes);
    y -= bar_height;
    let consumption_height = consumption.height(scale, bundle, metrics);
    consumption.draw(list,
        Bounds::new(x, y - consumption_height, bounds.width - 10.0 * scale, consumption_height),
        scale, bundle, metrics);
    y -= consumption_height;
    if displays_flow(world, &building.block) {
        let suffix = bundle.get("unit.persecond").unwrap();
        let row_height = (32.0 * scale).max(metrics.line_height(FontKind::Default, scale));
        if let Some(items) = flow_items(world, units, reference) {
            for item in &world.items {
                if items.has_flow_item(&item.reference()) {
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
                        rate_label(items.get_flow_rate(&item.reference()), suffix),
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
                if liquids.has_flow_liquid(&liquid.reference()) {
                    icon(list, liquid.ui_icon.as_ref().unwrap(), x, y, 32.0 * scale);
                    list.color = rgba(0xbfbfbfff);
                    list.text(
                        rate_label(liquids.get_flow_rate(&liquid.reference()), suffix),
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
            list.text_wrapped(
                &text,
                [x, y],
                260.0 * scale,
                scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            y -= metrics.wrapped_height(&text, FontKind::Default, scale, 260.0 * scale);
        }
    }
    if let Some(output) = output { output.draw(list, x, y, scale, metrics); }
    if let Some(output) = &bars.assembler_output {
        output.draw(list, world, units, building, icons, x, y, scale, metrics);
    }
    list.color = WHITE;
}
