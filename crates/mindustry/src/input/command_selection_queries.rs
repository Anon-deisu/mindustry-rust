// Source: core/src/mindustry/input/InputHandler.java:2183-2228
// Source: core/src/mindustry/entities/comp/UnitComp.java:232-249,508-514
// Source: core/src/mindustry/entities/comp/SegmentComp.java:104-106
use crate::{
    TeamId,
    arc::math::{
        Mathf,
        geom::{Geometry, Rect},
    },
    core::World,
    entities::{Unit, UnitRef, UnitWorld, units::unit_controller::UnitControllerKind},
    game::{FogControl, GameState, Rules},
    world::{
        Building, BuildingRef,
        blocks::{distribution::runtime::LogisticsBlock, storage::CoreBuild},
    },
};

/// Existing selections use UnitComp.allowCommand, not the SegmentComp override.
pub(super) fn allow_command(unit: &Unit) -> bool {
    matches!(unit.controller, UnitControllerKind::Command)
}

pub fn is_commandable_unit(unit: &Unit) -> bool {
    crate::entities::comp::segment_comp::is_head(unit) && allow_command(unit)
}

/// BuildingComp.isCommandable and the actual CoreBuild override.
pub fn is_commandable_building(world: &World, building: &Building, rules: &Rules) -> bool {
    let is_core = world
        .logistics
        .definitions
        .get(&building.block.object_id())
        .is_some_and(|definition| matches!(&*definition.borrow(), LogisticsBlock::Core(_)));
    if is_core {
        CoreBuild::is_commandable(building.team, rules.default_team, rules.editor)
    } else {
        world.resolve_block(&building.block).commandable
    }
}

pub fn selected_command_unit(
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    x: f32,
    y: f32,
) -> Option<UnitRef> {
    let rectangle = Rect::new(x - 2.0, y - 2.0, 4.0, 4.0);
    minimum_unit(
        units.units_in_rect(world, Some(team), rectangle),
        world,
        units,
        x,
        y,
        is_commandable_unit,
    )
}

pub fn selected_enemy_unit(
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    x: f32,
    y: f32,
    fog: &FogControl,
    state: &GameState,
) -> Option<UnitRef> {
    let rectangle = Rect::new(x - 2.0, y - 2.0, 4.0, 4.0);
    // InputHandler uses the current Teams.present sequence, preserving both its
    // order and each team's tree order when two units have the same score.
    let references = state
        .teams
        .present
        .iter()
        .copied()
        .filter(|&other| other != team)
        .flat_map(|other| units.units_in_rect(world, Some(other), rectangle));
    minimum_unit(references, world, units, x, y, |unit| {
        !unit_in_fog(unit, team, fog, &state.rules, state.is_campaign())
    })
}

pub fn selected_command_units(
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    predicate: impl Fn(&Unit) -> bool,
) -> Vec<UnitRef> {
    let mut rectangle = Rect::new(x - 2.0, y - 2.0, 8.0 + width, 8.0 + height);
    rectangle.normalize();
    let mut result = units.units_in_rect(world, Some(team), rectangle);
    // InputHandler.tmpUnits is Seq(false). Its removeAll iterator swaps in
    // the tail and visits that same slot next; ordered retain changes commands.
    let mut index = 0;
    while index < result.len() {
        let unit = units.resolve_ref(world, &result[index], None);
        if !is_commandable_unit(unit) || !predicate(unit) {
            result.swap_remove(index);
        } else {
            index += 1;
        }
    }
    result
}

pub fn selected_command_buildings(
    world: &World,
    units: &UnitWorld,
    team: TeamId,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
    rules: &Rules,
) -> Vec<BuildingRef> {
    let mut rectangle = Rect::new(x - 2.0, y - 2.0, 8.0 + width, 8.0 + height);
    rectangle.normalize();
    let mut result = world
        .block_indexer
        .intersect_team_buildings(world, team, rectangle);
    result.retain(|reference| {
        let building = world.resolve_building_ref(units, reference, None);
        is_commandable_building(world, building, rules)
    });
    result
}

/// UnitComp.inFogTo: large units sample eight perimeter points. The cached
/// hidden_in_fog flag is not this viewer-specific query.
pub fn unit_in_fog(
    unit: &Unit,
    viewer: TeamId,
    fog: &FogControl,
    rules: &Rules,
    campaign: bool,
) -> bool {
    if unit.team == viewer || !rules.fog {
        return false;
    }
    let visible = |x, y| fog.is_visible(Some(viewer), x, y, rules, campaign);
    if unit.hit_size <= 16.0 {
        !visible(unit.x, unit.y)
    } else {
        let radius = unit.hit_size / 2.0;
        !Geometry::D8.iter().any(|point| {
            visible(
                unit.x + point.x as f32 * radius,
                unit.y + point.y as f32 * radius,
            )
        })
    }
}

/// Arc Seq.min(Boolf, Floatf) uses <=: the last equal score wins. Its finite
/// initial sentinel also matters for NaN/infinite coordinates.
fn minimum_unit(
    references: impl IntoIterator<Item = UnitRef>,
    world: &World,
    units: &UnitWorld,
    x: f32,
    y: f32,
    predicate: impl Fn(&Unit) -> bool,
) -> Option<UnitRef> {
    let mut result = None;
    let mut minimum = f32::MAX;
    for reference in references {
        let unit = units.resolve_ref(world, &reference, None);
        if !predicate(unit) {
            continue;
        }
        let score = Mathf::dst(unit.x, unit.y, x, y) - unit.hit_size / 2.0;
        if score <= minimum {
            result = Some(reference);
            minimum = score;
        }
    }
    result
}
