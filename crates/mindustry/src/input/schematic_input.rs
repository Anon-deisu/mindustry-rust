// Source: reference/Mindustry/core/src/mindustry/input/DesktopInput.java
// Source: reference/Mindustry/core/src/mindustry/input/InputHandler.java
// Source: reference/Mindustry/core/src/mindustry/Vars.java:189
// Source: reference/Mindustry/core/src/mindustry/world/blocks/ConstructBlock.java
use super::{DesktopInput, InputHandler, PlaceMode, placement::Placement};
use crate::{
    TilePosition,
    arc::math::{Vec2, geom::Rect},
    core::World,
    ctype::ContentRef,
    entities::{UnitWorld, comp::Player, units::BuildPlan},
    game::{Schematic, Schematics, team::DERELICT},
    io::type_io::Object,
    world::{
        TILE_SIZE,
        blocks::logic::LogicBlock,
        build::{Build, BuildContext, BuildEnvironment},
    },
};
use std::{collections::HashSet, io, rc::Rc};

impl DesktopInput {
    pub const MAX_SCHEMATIC_SIZE: i32 = InputHandler::MAX_SCHEMATIC_SIZE;

    /// Select build plans; placement is committed through the player's builder queue.
    pub fn use_schematic(
        &mut self,
        schematic: &Schematic,
        cursor_world: Vec2,
        world: &World,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
        check_hidden: bool,
    ) {
        self.handler.select_block(None);
        self.schematic_x = World::to_tile(cursor_world.x);
        self.schematic_y = World::to_tile(cursor_world.y);
        self.handler.select_plans = Schematics::to_plans(
            schematic,
            &world.blocks,
            environment,
            network_client,
            self.schematic_x,
            self.schematic_y,
            check_hidden,
        );
        self.mode = PlaceMode::None;
    }

    pub fn clear_schematic(&mut self) {
        self.handler.select_plans.clear();
        self.last_schematic = None;
    }

    /// ConstructBuild.tapped resumes the actual unfinished building at the
    /// head of the same canonical player queue used by schematic placement.
    pub fn resume_construction(
        &mut self,
        reference: &crate::world::BuildingRef,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
    ) -> bool {
        let building = world.resolve_building_ref(units, reference, None);
        if world.resolve_block(&building.block).subclass.as_deref() != Some("ConstructBlock") {
            return false;
        }
        let state = &world.construction.states[&building.id];
        let block = world.resolve_block(&state.current);
        if block.is_placeable(
            &environment.state.rules,
            Some(environment.visibility),
            environment.advanced_launch_pad_unlocked,
        ) && player.is_builder(world, units)
        {
            if self.handler.build_was_auto_paused && !self.handler.is_building {
                self.handler.is_building = true;
            }
            let plan = BuildPlan::configured(
                building.tile_x(),
                building.tile_y(),
                building.rotation,
                block,
                state.last_config.clone(),
            );
            let reference = player.unit.as_ref().unwrap();
            let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
            units.with_unit_ref_mut(world, reference, |unit, world| {
                unit.add_build(plan, false, &definition, world);
                unit.update_building = self.handler.is_building;
            });
        }
        true
    }

    pub(super) fn move_schematic(&mut self, cursor_world: Vec2) {
        if self.handler.select_plans.is_empty() {
            return;
        }
        let x = World::to_tile(cursor_world.x);
        let y = World::to_tile(cursor_world.y);
        let shift_x = x - self.schematic_x;
        let shift_y = y - self.schematic_y;
        for plan in &self.handler.select_plans {
            let mut plan = plan.borrow_mut();
            plan.x += shift_x;
            plan.y += shift_y;
        }
        self.schematic_x = x;
        self.schematic_y = y;
    }

    pub fn rotate_schematic(&mut self, world: &World, direction: i32) -> io::Result<()> {
        self.handler
            .rotate_plans(world, (self.schematic_x, self.schematic_y), direction)
    }

    pub fn flip_schematic(&mut self, world: &World, x_axis: bool) -> io::Result<()> {
        self.handler
            .flip_plans(world, (self.schematic_x, self.schematic_y), x_axis)
    }

    pub(super) fn capture_schematic(
        &self,
        cursor_world: Vec2,
        player: &Player,
        world: &World,
        environment: &BuildEnvironment<'_>,
    ) -> io::Result<Schematic> {
        Schematics::create(
            world,
            environment,
            Some(player.team),
            self.schem_x,
            self.schem_y,
            World::to_tile(cursor_world.x),
            World::to_tile(cursor_world.y),
            Self::MAX_SCHEMATIC_SIZE,
        )
        .map_err(io::Error::other)
    }

    pub(super) fn rebuild_selection(
        &self,
        cursor_world: Vec2,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
    ) -> io::Result<()> {
        self.handler.rebuild_area(
            (self.schem_x, self.schem_y),
            (
                World::to_tile(cursor_world.x),
                World::to_tile(cursor_world.y),
            ),
            player,
            world,
            units,
            environment,
            network_client,
        )
    }
}

impl InputHandler {
    pub const MAX_SCHEMATIC_SIZE: i32 = 64;

    /// The desktop cursor or mobile plan center is sampled before mutating any plan.
    pub fn rotate_plans(
        &mut self,
        world: &World,
        origin: (i32, i32),
        direction: i32,
    ) -> io::Result<()> {
        let (ox, oy) = origin;
        for plan in &self.select_plans {
            let mut plan = plan.borrow_mut();
            if plan.breaking {
                continue;
            }
            let block = world.resolve_block(plan.block.as_ref().unwrap());
            let off = if block.size % 2 == 0 { -0.5 } else { 0.0 };
            plan.try_point_config(
                |point| {
                    let (x, y) = (point.x as f32 + off, point.y as f32 + off);
                    let (x, y) = if direction >= 0 { (-y, x) } else { (y, -x) };
                    point.set((x - off).floor() as i32, (y - off).floor() as i32);
                },
                |id, config, transform| transform_config(world, id, config, transform),
            )?;
            let (x, y) = (
                (plan.x - ox) as f32 * TILE_SIZE + block.offset,
                (plan.y - oy) as f32 * TILE_SIZE + block.offset,
            );
            let (x, y) = if direction >= 0 { (-y, x) } else { (y, -x) };
            plan.x = World::to_tile(x - block.offset) + ox;
            plan.y = World::to_tile(y - block.offset) + oy;
            plan.rotation = if !block.rotate && block.lock_rotation {
                0
            } else {
                (plan.rotation + direction).rem_euclid(4)
            };
        }
        Ok(())
    }

    pub fn flip_plans(
        &mut self,
        world: &World,
        origin: (i32, i32),
        x_axis: bool,
    ) -> io::Result<()> {
        let origin = if x_axis { origin.0 } else { origin.1 } as f32 * TILE_SIZE;
        for plan in &self.select_plans {
            let mut plan = plan.borrow_mut();
            if plan.breaking {
                continue;
            }
            let block = world.resolve_block(plan.block.as_ref().unwrap());
            let value = if x_axis { plan.x } else { plan.y } as f32 * TILE_SIZE;
            let position =
                ((-(value - origin + block.offset) + origin - block.offset) / TILE_SIZE) as i32;
            if x_axis {
                plan.x = position;
            } else {
                plan.y = position;
            }
            plan.try_point_config(
                |point| {
                    let point = if x_axis { &mut point.x } else { &mut point.y };
                    if block.size % 2 == 0 {
                        *point -= 1;
                    }
                    *point = -*point;
                },
                |id, config, transform| transform_config(world, id, config, transform),
            )?;
            if (x_axis == (plan.rotation % 2 == 0)) != block.invert_flip {
                plan.rotation = if !block.rotate && block.lock_rotation {
                    0
                } else {
                    (plan.rotation + 2).rem_euclid(4)
                };
            }
        }
        Ok(())
    }

    pub fn rebuild_area(
        &self,
        start: (i32, i32),
        end: (i32, i32),
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
    ) -> io::Result<()> {
        if !player.is_builder(world, units) {
            return Ok(());
        }
        let area = Placement::normalize_area(
            start.0,
            start.1,
            end.0,
            end.1,
            self.rotation,
            false,
            999_999_999,
        );
        let bounds = Rect::new(
            area.x as f32 * TILE_SIZE,
            area.y as f32 * TILE_SIZE,
            (area.x2 - area.x) as f32 * TILE_SIZE,
            (area.y2 - area.y) as f32 * TILE_SIZE,
        );
        let reference = player.unit.as_ref().unwrap();
        let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
        let team = environment.state.teams.get(player.team).unwrap();
        for plan in team.plans.borrow().iter() {
            let plan = plan.borrow();
            let block = world.resolve_block(&plan.block);
            if Build::bounds(block, plan.x as i32, plan.y as i32).overlaps(bounds) {
                let plan = BuildPlan::configured(
                    plan.x as i32,
                    plan.y as i32,
                    plan.rotation as i32,
                    block,
                    plan.config.clone(),
                );
                units.with_unit_ref_mut(world, reference, |unit, world| {
                    unit.add_build(plan, true, &definition, world);
                });
            }
        }
        let mut found = HashSet::new();
        for x in area.x..=area.x2 {
            for y in area.y..=area.y2 {
                let Some(building) = world.build(x, y) else {
                    continue;
                };
                let tile = building.tile;
                if found.insert(tile) {
                    self.try_repair_derelict(
                        tile,
                        player,
                        world,
                        units,
                        environment,
                        network_client,
                    )?;
                }
            }
        }
        Ok(())
    }

    /// The rebuild preview, confirmation and mobile taps use the same host unlock rules.
    pub(super) fn can_repair_derelict(
        &self,
        tile: TilePosition,
        player: &Player,
        context: &BuildContext<'_>,
        network_client: bool,
    ) -> bool {
        let Some(building) = context.world.build_at(tile) else {
            return false;
        };
        if player.dead(context.world, context.units)
            || context.state.rules.editor
            || player.team == DERELICT
            || building.team != DERELICT
        {
            return false;
        }
        let block = context.world.resolve_block(&building.block);
        block.unlocked_now_host_rules(
            context.state.is_campaign(),
            network_client,
            &context.state.rules.researched,
        ) && Build::valid_place(
            context,
            &building.block,
            player.team,
            building.tile_x(),
            building.tile_y(),
            building.rotation,
            true,
            true,
        )
    }

    pub fn try_repair_derelict(
        &self,
        tile: TilePosition,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        network_client: bool,
    ) -> io::Result<bool> {
        if !self.can_repair_derelict(
            tile,
            player,
            &environment.context(world, units),
            network_client,
        ) {
            return Ok(false);
        }
        let building = world.build_at(tile).unwrap();
        let config = world
            .building_configuration(building.id)
            .map_err(io::Error::other)?;
        let plan = BuildPlan::configured(
            building.tile_x(),
            building.tile_y(),
            building.rotation,
            world.resolve_block(&building.block),
            (!matches!(config, Object::Null)).then(|| Rc::new(config)),
        );
        let reference = player.unit.as_ref().unwrap();
        let definition = units.unit_type_ref(player.unit(world, units).unwrap().type_id);
        units.with_unit_ref_mut(world, reference, |unit, world| {
            unit.add_build(plan, true, &definition, world);
        });
        Ok(true)
    }
}

fn transform_config(
    world: &World,
    block: &ContentRef,
    config: &Object,
    transform: &mut dyn FnMut(&mut crate::arc::math::geom::Point2),
) -> io::Result<Object> {
    if world.resolve_block(block).subclass.as_deref() == Some("LogicBlock") {
        LogicBlock::point_config(config, transform).map_err(io::Error::other)
    } else {
        Ok(config.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::math::geom::Point2,
        entities::units::BuildPlanRef,
        world::{Block, BlockClass, BlockStore},
    };

    #[test]
    fn shared_transforms_keep_the_original_even_sized_plan_and_skip_breaks() -> io::Result<()> {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut block = Block::new(1, "link");
        block.size = 2;
        block.offset = TILE_SIZE / 2.0;
        block.rotate = true;
        blocks.declare(block, BlockClass::Block);
        let mut world = World::new(blocks, 0, 0);
        world.resize(10, 10);
        let mut input = DesktopInput::default();
        input.schematic_x = 4;
        input.schematic_y = 5;
        let plan = BuildPlanRef::new(BuildPlan::configured(
            6,
            8,
            0,
            world.block(1),
            Some(Rc::new(Object::Point2(Point2::new(3, -2)))),
        ));
        let breaking = BuildPlanRef::new(BuildPlan::breaking(1, 1, &world));
        input
            .handler
            .select_plans
            .extend([plan.clone(), breaking.clone()]);
        let check = |expected, config| {
            let current = plan.borrow();
            assert_eq!((current.x, current.y, current.rotation), expected);
            assert!(matches!(current.config.as_deref(), Some(Object::Point2(p)) if *p == config));
        };

        input.rotate_schematic(&world, 1)?;
        check((0, 7, 1), Point2::new(3, 3));
        input.handler.flip_plans(&world, (2, 3), true)?;
        check((3, 7, 1), Point2::new(-2, 3));
        input.flip_schematic(&world, false)?;
        check((3, 2, 3), Point2::new(-2, -2));
        input.handler.rotate_plans(&world, (2, 3), -1)?;
        check((1, 1, 2), Point2::new(-2, 3));
        let breaking = breaking.borrow();
        assert_eq!((breaking.x, breaking.y, breaking.rotation), (1, 1, -1));
        Ok(())
    }
}
