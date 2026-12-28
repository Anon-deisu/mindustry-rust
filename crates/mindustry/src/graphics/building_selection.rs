// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
use crate::{
    TeamId,
    arc::math::{Mathf, Vec2},
    core::World,
    entities::UnitWorld,
    game::{Rules, Team, Teams, team::DERELICT},
    graphics::{DrawList, draw::RegionSource},
    world::{
        Block, Building, BuildingRef, TILE_SIZE,
        blocks::{
            distribution::{
                runtime::{LogisticsBlock, LogisticsState},
                state_refs,
            },
            units::cargo_runtime::{CargoDefinition, CargoState},
        },
    },
};

/// OverlayRenderer's polygonCoreProtection boundary preview. Core ordering is
/// retained alongside Voronoi sites because each edge belongs to two teams.
pub fn draw_protected_core_edges(
    world: &World,
    units: &UnitWorld,
    rules: &Rules,
    teams: &Teams,
    player_team: TeamId,
    time: f32,
    fade: f32,
    draw: &mut DrawList,
) {
    if !rules.polygon_core_protection || fade <= 0.005 {
        return;
    }

    let mut positions = Vec::new();
    let mut owners = Vec::new();
    for &team in &teams.active {
        if !rules.teams.get(team).protect_cores {
            continue;
        }
        for reference in teams.cores(team) {
            let core = world.resolve_building_ref(units, reference, None);
            positions.push(Vec2::new(core.x, core.y));
            owners.push(team);
        }
    }
    if positions.is_empty() {
        return;
    }

    let edges = super::voronoi::Voronoi::generate(
        &positions,
        0.0,
        world.unit_width(),
        0.0,
        world.unit_height(),
    );
    draw.stroke = fade * 2.0;
    for (pass, offset) in [-2.0, 0.0].into_iter().enumerate() {
        for edge in &edges {
            let team1 = owners[edge.site1 as usize];
            let team2 = owners[edge.site2 as usize];
            let Some(displayed) = displayed_core_team(team1, team2, player_team) else {
                continue;
            };
            draw.color = if pass == 0 {
                crate::arc::graphics::Color::DARK_GRAY
            } else {
                let mut color = Team::all()[displayed as usize].color;
                color.lerp(crate::graphics::Pal::ACCENT, Mathf::absin(time, 10.0, 0.2));
                color
            };
            draw.line([edge.x1, edge.y1 + offset], [edge.x2, edge.y2 + offset]);
        }
    }
    draw.color = crate::arc::graphics::Color::WHITE;
}

fn displayed_core_team(team1: TeamId, team2: TeamId, viewer: TeamId) -> Option<TeamId> {
    if team1 == team2 {
        None
    } else if team1 == viewer {
        Some(team2)
    } else if team2 == viewer {
        Some(team1)
    } else if team2 == DERELICT {
        Some(team1)
    } else if team1 < team2 && team1 != DERELICT {
        Some(team1)
    } else {
        Some(team2)
    }
}

impl Building {
    /// BuildingComp.drawItemSelection positions the full icon at the block's upper left.
    pub(crate) fn draw_item_selection(
        &self,
        block: &Block,
        selection: Option<&crate::ctype::UnlockableContent>,
        draw: &mut DrawList,
    ) {
        if let Some(selection) = selection {
            let icon = selection.full_icon.as_ref().unwrap();
            let half = block.size as f32 * TILE_SIZE / 2.0;
            let (x, y) = (self.x - half, self.y + half);
            let height = 24.0 / 4.0;
            let width = height * icon.width / icon.height;
            draw.mix = crate::arc::graphics::Color::DARK_GRAY;
            draw.sprite(&icon.name, x, y - 1.0, width, height, 0.0);
            draw.reset();
            draw.sprite(&icon.name, x, y, width, height, 0.0);
        }
    }
}

/// Dispatch drawSelect through the original selected Building and its live state.
pub fn draw_item_select(
    world: &World,
    units: &UnitWorld,
    bullets: &[crate::entities::bullet::BulletDefinition],
    regions: &impl RegionSource,
    reference: &BuildingRef,
    draw: &mut DrawList,
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    let block = world.resolve_block(&building.block);
    let object_id = building.block.object_id();
    if world.production.draw_select(world, units, building, draw) {
        return true;
    }
    if let Some(config) = world.defense.base_turret_config(&building.block) {
        let color = crate::game::Team::get(building.team as i32).color;
        if let Some(definition) = world.defense.turrets.blocks.get(&object_id) {
            let turret = definition.borrow();
            let state = world
                .defense
                .turrets
                .states
                .get(&building.id)
                .or_else(|| {
                    world
                        .building_ref_parts(units)
                        .find_payload(reference)
                        .and_then(|payload| payload.defense.as_deref())
                        .and_then(|state| state.turret.as_ref())
                })
                .unwrap();
            let range = state.range(&turret, building, bullets);
            crate::graphics::Drawf::dash_circle(draw, building.x, building.y, range, color);
            if turret.draw_min_range {
                let min_range = state.min_range(&turret, building, bullets);
                crate::graphics::Drawf::dash_circle(draw, building.x, building.y, min_range, color);
            }
        } else {
            crate::graphics::Drawf::dash_circle(draw, building.x, building.y, config.range, color);
        }
        return true;
    }
    if let Some(definition) = world.defense.blocks.get(&object_id) {
        let config = definition.borrow();
        if let crate::world::blocks::defense::runtime::DefenseBlock::RepairTurret(config) = &*config
        {
            config.draw_select(building, draw);
            return true;
        }
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_select(building, draw);
            return true;
        }
        if let Some(config) = config.direction_bridge() {
            config.draw_select(world, units, building, draw);
            return true;
        }
        if let Some(bridge) = config.item_bridge() {
            state_refs::state(world, units, reference, None, None)
                .unwrap()
                .item_bridge()
                .unwrap()
                .draw_select(bridge, world, building, regions, draw);
            return true;
        }
        if matches!(
            &*config,
            LogisticsBlock::ItemSource(_)
                | LogisticsBlock::LiquidSource(_)
                | LogisticsBlock::Sorter(_)
                | LogisticsBlock::DuctRouter(_)
                | LogisticsBlock::StackRouter(_)
                | LogisticsBlock::DirectionalUnloader(_)
        ) {
            let state = state_refs::state(world, units, reference, None, None).unwrap();
            let draw_item = |item: Option<crate::ContentId>, draw: &mut DrawList| {
                building.draw_item_selection(
                    block,
                    item.map(|id| &world.items[id as usize].unlockable),
                    draw,
                );
            };
            match state {
                LogisticsState::Sorter(state) => draw_item(state.sort_item, draw),
                LogisticsState::DuctRouter(state) => draw_item(state.sort_item, draw),
                LogisticsState::StackRouter(state) => draw_item(state.router.sort_item, draw),
                LogisticsState::DirectionalUnloader(state) => draw_item(state.unload_item, draw),
                LogisticsState::ItemSource(state) => {
                    state.draw_item_selection(block, building, &world.items, draw);
                }
                LogisticsState::LiquidSource(state) => {
                    state.draw_item_selection(world, building, draw);
                }
                _ => unreachable!("The selected block retains its original subclass state"),
            }
            return true;
        }
    }
    if let Some(definition) = world.cargo.definitions.get(&object_id) {
        let config = definition.borrow();
        if let CargoDefinition::UnloadPoint(config) = &*config {
            let state = world.cargo.state_ref(reference);
            let state = state.borrow();
            let CargoState::UnloadPoint(state) = &*state else {
                unreachable!("Cargo unload point retains its original subclass state");
            };
            state.draw_item_selection(config, block, building, &world.items, draw);
            return true;
        }
    }
    false
}

pub fn draw_power_configure(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    draw: &mut DrawList,
) -> bool {
    let building = world.resolve_building_ref(units, reference, None);
    if let Some(definition) = world.logistics.definitions.get(&building.block.object_id()) {
        let config = definition.borrow();
        if let Some(config) = config.power_node() {
            config.draw_configure(world, building, draw);
            return true;
        }
        if let Some(bridge) = config.item_bridge() {
            state_refs::state(world, units, reference, None, None)
                .unwrap()
                .item_bridge()
                .unwrap()
                .draw_configure(bridge, world, building, draw);
            return true;
        }
        if let LogisticsBlock::MassDriver(config) = &*config {
            let LogisticsState::MassDriver(state) =
                state_refs::state(world, units, reference, None, None).unwrap()
            else {
                unreachable!()
            };
            state.draw_configure(config, world, units, building, world.time, draw);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::displayed_core_team;

    #[test]
    fn core_edge_labels_match_overlay_team_selection() {
        assert_eq!(displayed_core_team(2, 2, 1), None);
        assert_eq!(displayed_core_team(1, 2, 1), Some(2));
        assert_eq!(displayed_core_team(2, 1, 1), Some(2));
        assert_eq!(displayed_core_team(0, 2, 1), Some(2));
        assert_eq!(displayed_core_team(2, 0, 1), Some(2));
        assert_eq!(displayed_core_team(2, 3, 1), Some(2));
        assert_eq!(displayed_core_team(3, 2, 1), Some(2));
    }
}
