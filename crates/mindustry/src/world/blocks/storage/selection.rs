// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (CoreBuild.drawSelect)
// Source: core/src/mindustry/world/blocks/storage/StorageBlock.java (StorageBuild.drawSelect)
// Source: core/src/mindustry/world/blocks/storage/Unloader.java (UnloaderBuild.drawSelect)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (drawItemSelection)
use crate::{
    arc::{graphics::Color, math::geom::Geometry},
    core::World,
    entities::UnitWorld,
    game::Teams,
    graphics::{DrawList, Pal, draw::TextureRegion},
    world::{Building, TILE_SIZE, blocks::distribution::runtime::LogisticsState},
};

pub fn draw_select(
    world: &World,
    units: &UnitWorld,
    teams: &Teams,
    building: &Building,
    block_select: impl FnOnce() -> TextureRegion,
    draw: &mut DrawList,
) -> bool {
    let core = match world.logistics.states.get_ref(&building.reference) {
        Some(LogisticsState::Core(_)) => building,
        Some(LogisticsState::Storage { linked_core }) => {
            let Some(core) = linked_core else {
                return true;
            };
            world.resolve_building_ref(units, core, None)
        }
        Some(LogisticsState::Unloader(state)) => {
            if let Some(item) = state.sort_item {
                let icon = world.items[item as usize]
                    .unlockable
                    .full_icon
                    .as_ref()
                    .unwrap();
                let half_size = world.resolve_block(&building.block).size as f32 * TILE_SIZE / 2.0;
                let (x, y) = (building.x - half_size, building.y + half_size);
                let height = 24.0 / 4.0;
                let width = height * icon.width / icon.height;
                draw.mix = Color::DARK_GRAY;
                draw.sprite(&icon.name, x, y - 1.0, width, height, 0.0);
                draw.reset();
                draw.sprite(&icon.name, x, y, width, height, 0.0);
            }
            return true;
        }
        _ => return false,
    };

    let cores = teams.cores(core.team);
    let items = core.items.as_ref().unwrap();
    let shares = |other: &Building| other.items.as_ref().is_some_and(|m| m.ptr_eq(items));
    let resolve = |reference| world.resolve_building_ref(units, reference, None);
    if cores.len() <= 1 && !core.proximity.iter().any(|other| shares(resolve(other))) {
        return true;
    }

    let region = block_select();
    draw.stroke = 1.0;
    draw.color = Pal::ACCENT;
    let mut outline = |b: &Building| {
        let size = world.resolve_block(&b.block).size;
        let offset = -(size - 1).max(0) as f32 / 2.0 * TILE_SIZE;
        for (i, point) in Geometry::D8_EDGE.iter().enumerate() {
            draw.sprite(
                &region.name,
                b.x + offset * point.x as f32,
                b.y + offset * point.y as f32,
                region.width * region.scale,
                region.height * region.scale,
                i as f32 * 90.0,
            );
        }
    };
    for reference in cores {
        let core = resolve(reference);
        outline(core);
        for other in &core.proximity {
            let storage = resolve(other);
            if shares(storage) {
                outline(storage);
            }
        }
    }
    draw.reset();
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        content::{Blocks, Items},
        core::ContentLoader,
        game::Rules,
        graphics::Primitive,
        world::blocks::storage::{CoreBuild, UnloaderBuild},
    };

    fn select(world: &World, teams: &mut Teams, building: &Building) -> DrawList {
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            teams.unit_counts(),
            0,
        );
        let mut draw = DrawList::new();
        assert!(draw_select(
            world,
            &units,
            teams,
            building,
            || TextureRegion::new("block-select", 32.0, 32.0),
            &mut draw,
        ));
        draw
    }

    #[test]
    fn linked_vault_selects_only_buildings_sharing_the_core_inventory() {
        let mut world = ContentLoader::new().create_base_content().unwrap().world;
        let mut teams = Teams::default();
        let counts = (world.item_count, world.liquid_count);
        let mut core = Building::new(world.block(Blocks::CORE_SHARD), 1, counts, 0);
        core.set_id(1);
        let mut vault = Building::new(world.block(Blocks::VAULT), 1, counts, 0);
        vault.set_id(2);
        vault.x = 24.0;
        let mut other = Building::new(world.block(Blocks::CONTAINER), 1, counts, 0);
        other.set_id(3);
        core.proximity.push(other.object_ref());
        world.buildings.insert(other.id, other);
        world.logistics.states.insert_for(
            &core.reference,
            1,
            LogisticsState::Core(CoreBuild::new(4000)),
        );
        teams.register_core(core.team, core.object_ref(), &Rules::default());
        assert!(select(&world, &mut teams, &core).commands.is_empty());

        vault.items = core.items.clone();
        core.proximity.push(vault.object_ref());
        world.logistics.states.insert_for(
            &vault.reference,
            2,
            LogisticsState::Storage {
                linked_core: Some(core.object_ref()),
            },
        );
        world.buildings.insert(core.id, core);
        world.buildings.insert(vault.id, vault);
        let draw = select(&world, &mut teams, &world.buildings[&2]);
        assert_eq!(draw.commands.len(), 8);
        for (index, command) in draw.commands.iter().enumerate() {
            assert_eq!(command.color, Pal::ACCENT);
            let Primitive::Sprite {
                center, rotation, ..
            } = command.primitive
            else {
                panic!("core selection uses corner sprites")
            };
            let [dx, dy] = [[-8.0, -8.0], [8.0, -8.0], [8.0, 8.0], [-8.0, 8.0]][index % 4];
            assert_eq!(center, [dx + (index / 4) as f32 * 24.0, dy]);
            assert_eq!(rotation, (index % 4) as f32 * 90.0);
        }
    }

    #[test]
    fn unloader_selection_uses_the_configured_full_icon_and_shadow() {
        let mut world = ContentLoader::new().create_base_content().unwrap().world;
        world.items[Items::COPPER as usize].unlockable.full_icon =
            Some(TextureRegion::new("copper", 48.0, 24.0));
        let build = Building::new(
            world.block(Blocks::UNLOADER),
            1,
            (world.item_count, world.liquid_count),
            0,
        );
        world.logistics.states.insert_for(
            &build.reference,
            build.tile,
            LogisticsState::Unloader(UnloaderBuild {
                sort_item: Some(Items::COPPER),
                ..Default::default()
            }),
        );
        let draw = select(&world, &mut Teams::default(), &build);
        assert_eq!(draw.commands.len(), 2);
        assert_eq!(draw.commands[0].mix, Color::DARK_GRAY);
        assert_eq!(draw.commands[1].mix, Color::CLEAR);
        for (index, command) in draw.commands.iter().enumerate() {
            let Primitive::Sprite {
                region,
                center,
                size,
                ..
            } = &command.primitive
            else {
                panic!("unloader selection uses item sprites")
            };
            assert_eq!(region, "copper");
            assert_eq!(*size, [12.0, 6.0]);
            assert_eq!(*center, [-4.0, 3.0 + index as f32]);
        }
    }
}
