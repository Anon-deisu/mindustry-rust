// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawSelect)
// Source: core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: core/src/mindustry/world/blocks/power/PowerNode.java
// Source: core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: core/src/mindustry/world/blocks/distribution/MassDriver.java
// Source: core/src/mindustry/world/blocks/distribution/DirectionBridge.java
// Source: core/src/mindustry/world/blocks/campaign/LandingPad.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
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
    if world.payloads.draw_select(world, units, building, regions, draw) {
        return true;
    }
    if world
        .defense
        .draw_select(world, units, building, bullets, regions, draw)
    {
        return true;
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
                .draw_select(bridge, world, units, building, regions, draw);
            return true;
        }
        if matches!(
            &*config,
            LogisticsBlock::ItemSource(_)
                | LogisticsBlock::LiquidSource(_)
                | LogisticsBlock::LandingPad(_)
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
                LogisticsState::LandingPad(state) => draw_item(state.config, draw),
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
    if let Some(config) = world.payloads.mass_driver(&building.block) {
        use crate::world::blocks::payloads::{PayloadExtraState, PayloadState, update};
        let PayloadState::Extra(PayloadExtraState::MassDriver(state)) =
            update::payload_state(world, units, reference, None)
        else {
            unreachable!()
        };
        state.draw_configure(&config, world, units, building, world.time, draw);
        return true;
    }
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
                .draw_configure(bridge, world, units, building, draw);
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
    fn overdrive_selection_tracks_phase_range_and_highlights_only_boostable_allies() {
        use crate::{
            core::{Logic, World},
            graphics::draw::{DrawList, Primitive, RegionSource, TextureRegion},
            world::{
                Block, BlockClass, BlockStore, Building, Definition,
                blocks::{
                    defense::{
                        OverdriveProjector,
                        runtime::{DefenseBlock, DefenseState},
                    },
                    environment::{AirBlock, EnvironmentBlock},
                },
            },
        };

        struct Regions;
        impl RegionSource for Regions {
            fn region(&self, name: &str) -> TextureRegion {
                TextureRegion::new(name, 32.0, 32.0)
            }
            fn has_region(&self, name: &str) -> bool {
                name == "block-select"
            }
            fn is_found(&self, region: &TextureRegion) -> bool {
                self.has_region(&region.name)
            }
        }

        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        let floor = AirBlock::new(&mut air);
        let air = blocks.declare(air, BlockClass::AirBlock);
        let mut base = Block::new(1, "overdrive");
        let mut config = OverdriveProjector::new(&mut base);
        config.range = 8.0;
        config.phase_range_boost = 16.0;
        let projector = blocks.declare(base, BlockClass::OverdriveProjector);
        let target = blocks.declare(Block::new(2, "target"), BlockClass::Block);
        let mut logic = Logic::new(World::new(blocks, 0, 0), vec![], 0);
        let world = &mut logic.world;
        world.environment.definitions.insert(
            air.object_id(),
            Definition::new(air, EnvironmentBlock::Air(floor)),
        );
        world
            .defense
            .register(&projector, DefenseBlock::Overdrive(config));
        world.resize(5, 3);
        for (x, team, reference) in [(1, 1, &projector), (2, 2, &target), (3, 1, &target)] {
            let block = world.resolve_block(reference);
            let mut building = Building::new(block, team, (0, 0), 0);
            building.set_id(x);
            building.set_tile(world.raw_tile(x, 1), block, 0);
            let tile = world.tiles.getn_mut(x, 1);
            tile.block = reference.clone();
            tile.build = Some(building.object_ref());
            world.buildings.insert(x, building);
        }
        let mut index = std::mem::take(&mut world.block_indexer);
        index.world_loaded(world, &logic.combat.bullet_types);
        world.block_indexer = index;
        for (phase_heat, count) in [(0.0, 0), (0.5, 4)] {
            world.defense.states.insert(
                1,
                DefenseState::Overdrive {
                    heat: 0.0,
                    charge: 0.0,
                    phase_heat,
                    smooth_efficiency: 0.0,
                    use_progress: 0.0,
                },
            );
            let mut draw = DrawList::new();
            assert!(super::draw_item_select(
                world,
                &logic.units,
                &[],
                &Regions,
                &world.buildings[&1].reference,
                &mut draw,
            ));
            let sprites = draw
                .commands
                .iter()
                .filter_map(|command| match &command.primitive {
                    Primitive::Sprite { region, center, .. } => Some((region.as_str(), *center)),
                    _ => None,
                })
                .collect::<Vec<_>>();
            assert_eq!(sprites, vec![("block-select", [24.0, 8.0]); count]);
            assert!(matches!(
                draw.commands[count].primitive,
                Primitive::Polyline { .. }
            ));
        }
    }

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
