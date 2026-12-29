// Source: core/src/mindustry/service/GameService.java
use super::{Achievement, AchievementContext, SStat};
use crate::{
    ContentId,
    arc::{events::EventListener, math::geom::Geometry},
    content::{Blocks, Liquids, Planets, SectorPresets},
    core::{
        World,
        simulation_events::{
            ActiveGameService, SimulationEventBus, SimulationEventContext, SimulationEvents,
        },
    },
    ctype::ContentRef,
    game::event_type::BlockBuildEndEvent,
    type_::Category,
    world::{
        Tile,
        blocks::{distribution::runtime::LogisticsBlock, production::runtime::ProductionState},
        meta::BuildVisibility,
    },
};

/// These are the actual definitions visible at registerEvents time. A content
/// patch changing a block's category later does not change the selected lists.
struct PlanetBlocks {
    transport: Vec<ContentRef>,
    synthetic: Vec<ContentRef>,
    achievement: Achievement,
}

impl PlanetBlocks {
    fn collect(world: &World, planet: ContentId, achievement: Achievement) -> Self {
        let mut transport = Vec::new();
        let mut synthetic = Vec::new();
        for block in world.blocks.iter() {
            if !block.is_on_planet(Some(planet), Planets::SUN)
                || !block.is_vanilla()
                || !matches!(block.build_visibility, BuildVisibility::Shown)
            {
                continue;
            }
            let reference = block.reference();
            if block.category == Category::Distribution {
                transport.push(reference.clone());
            }
            if block.synthetic()
                && !matches!(
                    world.logistics.definition(&reference).as_deref(),
                    Some(LogisticsBlock::Core(_))
                )
            {
                synthetic.push(reference);
            }
        }
        Self {
            transport,
            synthetic,
            achievement,
        }
    }

    fn check_all(
        &self,
        world: &World,
        service: &mut ActiveGameService,
        context: &AchievementContext<'_>,
    ) {
        if self.synthetic.iter().all(|block| {
            service
                .blocks_built
                .contains(&world.resolve_block(block).name)
        }) {
            service.complete(self.achievement, context);
        }
    }
}

fn conveyor(world: &World, tile: &Tile) -> bool {
    matches!(
        world.logistics.definition(&tile.block).as_deref(),
        Some(LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_))
    )
}

fn circle_conveyor(ctx: &SimulationEventContext<'_>, start: &Tile) -> bool {
    let mut visited = [0; 4];
    let mut current = start;
    for i in 0..4 {
        if visited[..i].contains(&current.pos()) {
            return false;
        }
        visited[i] = current.pos();
        let Some(reference) = &current.build else {
            return false;
        };
        let step = Geometry::d4(ctx.building(reference).rotation);
        let Some(next) = ctx
            .world
            .tile(i32::from(current.x) + step.x, i32::from(current.y) + step.y)
        else {
            return false;
        };
        if !conveyor(ctx.world, next) {
            return false;
        }
        current = next;
    }
    std::ptr::eq(current, start)
}

fn water_under(world: &World, tile: &Tile) -> bool {
    let block = world.resolve_block(&tile.block);
    (0..block.size).any(|dx| {
        (0..block.size).any(|dy| {
            world
                .tile(
                    i32::from(tile.x) + block.size_offset + dx,
                    i32::from(tile.y) + block.size_offset + dy,
                )
                .is_some_and(|t| world.floor(&t.floor).unwrap().liquid_drop == Some(Liquids::WATER))
        })
    })
}

pub fn register(
    events: &SimulationEventBus,
    world: &World,
    service: &mut ActiveGameService,
    context: &AchievementContext<'_>,
) {
    let serpulo = PlanetBlocks::collect(world, Planets::SERPULO, Achievement::AllBlocksSerpulo);
    let erekir = PlanetBlocks::collect(world, Planets::EREKIR, Achievement::AllBlocksErekir);
    erekir.check_all(world, service, context);
    serpulo.check_all(world, service, context);

    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
        |_, ctx, event| {
            if ctx.state.is_campaign()
                && ctx.state.get_sector() == ctx.presets[SectorPresets::GROUND_ZERO as usize].sector
                && ctx.world.resolve_tile(&event.tile).block
                    == ctx.world.block_ref(Blocks::CORE_NUCLEUS)
            {
                ctx.service
                    .as_deref_mut()
                    .unwrap()
                    .complete(Achievement::NucleusGroundZero, &ctx.achievement);
            }
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
        move |_, ctx, event| {
            let Some(sector) = ctx.state.get_sector() else {
                return Ok(());
            };
            let Some(unit) = &event.unit else {
                return Ok(());
            };
            let tile = ctx.world.resolve_tile(&event.tile);
            let block = ctx.world.resolve_block(&tile.block);
            if event.breaking {
                if ctx.unit(unit).local && block.break_sound == "rockBreak" {
                    ctx.service
                        .as_deref_mut()
                        .unwrap()
                        .stats
                        .increment(SStat::BouldersDeconstructed);
                }
                return Ok(());
            }
            let team = ctx.state.rules.default_team;
            if ctx.unit(unit).team != team {
                return Ok(());
            }
            let planet = if sector.planet == Planets::EREKIR {
                &erekir
            } else {
                &serpulo
            };
            let router = ctx.world.block_ref(Blocks::ROUTER);
            let chain = tile.block == router
                && ctx
                    .building(tile.build.as_ref().unwrap())
                    .proximity
                    .iter()
                    .any(|other| ctx.building(other).block == router);
            let boost = match tile
                .build_id()
                .and_then(|id| ctx.world.production.states.get(&id))
            {
                Some(ProductionState::Crafter { attrsum, .. }) => *attrsum > 0.0,
                Some(
                    ProductionState::SolidPump { boost, .. }
                    | ProductionState::Fracker { boost, .. },
                ) => *boost > 0.0,
                _ => false,
            };
            let service = ctx.service.as_deref_mut().unwrap();
            let context = &ctx.achievement;
            service.stats.increment(SStat::BlocksBuilt);
            if chain {
                service.complete(Achievement::ChainRouters, context);
            }
            if tile.block == ctx.world.block_ref(Blocks::GROUND_FACTORY) {
                service.complete(Achievement::BuildGroundFactory, context);
            }
            if boost {
                service.complete(Achievement::BoostBuildingFloor, context);
            }
            if !service
                .achievements
                .is_achieved(Achievement::AllTransportOneMap, &service.backend)
                && planet
                    .transport
                    .iter()
                    .all(|block| ctx.state.teams.get_mut(team).get_count(block) > 0)
            {
                service.complete(Achievement::AllTransportOneMap, context);
            }
            if tile.block == ctx.world.block_ref(Blocks::MEND_PROJECTOR) {
                service.complete(Achievement::BuildMendProjector, context);
            }
            if tile.block == ctx.world.block_ref(Blocks::OVERDRIVE_PROJECTOR) {
                service.complete(Achievement::BuildOverdriveProjector, context);
            }
            if tile.block == ctx.world.block_ref(Blocks::WATER_EXTRACTOR)
                && water_under(ctx.world, tile)
            {
                service.complete(Achievement::BuildWexWater, context);
            }
            if service.blocks_built.insert(block.name.clone()) {
                planet.check_all(ctx.world, service, context);
                if ["meltdown", "spectre", "foreshadow"]
                    .iter()
                    .all(|name| service.blocks_built.contains(*name))
                {
                    service.complete(Achievement::BuildMeltdownSpectre, context);
                }
                service.save(ctx.settings)?;
            }
            if !service
                .achievements
                .is_achieved(Achievement::CircleConveyor, &service.backend)
                && conveyor(ctx.world, tile)
                && circle_conveyor(ctx, tile)
            {
                ctx.service
                    .as_deref_mut()
                    .unwrap()
                    .complete(Achievement::CircleConveyor, &ctx.achievement);
            }
            Ok(())
        },
    ));
}
