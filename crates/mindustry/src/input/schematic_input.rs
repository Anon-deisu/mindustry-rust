// Source: reference/Mindustry/core/src/mindustry/input/DesktopInput.java
// Source: reference/Mindustry/core/src/mindustry/input/InputHandler.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/ConstructBlock.java
use super::{DesktopInput, PlaceMode, placement::Placement};
use crate::{
    arc::math::{Vec2, geom::Rect},
    core::World,
    ctype::ContentRef,
    entities::{UnitWorld, comp::Player, units::BuildPlan},
    game::{Schematic, Schematics, team::DERELICT},
    io::type_io::Object,
    world::{
        TILE_SIZE,
        blocks::logic::LogicBlock,
        build::{Build, BuildEnvironment},
    },
};
use std::{collections::HashSet, io, rc::Rc};

impl DesktopInput {
    pub const MAX_SCHEMATIC_SIZE: i32 = 128;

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
        for plan in &self.handler.select_plans {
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
                (plan.x - self.schematic_x) as f32 * TILE_SIZE + block.offset,
                (plan.y - self.schematic_y) as f32 * TILE_SIZE + block.offset,
            );
            let (x, y) = if direction >= 0 { (-y, x) } else { (y, -x) };
            plan.x = World::to_tile(x - block.offset) + self.schematic_x;
            plan.y = World::to_tile(y - block.offset) + self.schematic_y;
            plan.rotation = if !block.rotate && block.lock_rotation {
                0
            } else {
                (plan.rotation + direction).rem_euclid(4)
            };
        }
        Ok(())
    }

    pub fn flip_schematic(&mut self, world: &World, x_axis: bool) -> io::Result<()> {
        let origin = if x_axis {
            self.schematic_x
        } else {
            self.schematic_y
        } as f32
            * TILE_SIZE;
        for plan in &self.handler.select_plans {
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
        if !player.is_builder(world, units) {
            return Ok(());
        }
        let area = Placement::normalize_area(
            self.schem_x,
            self.schem_y,
            World::to_tile(cursor_world.x),
            World::to_tile(cursor_world.y),
            self.handler.rotation,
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
                if !found.insert(building.tile)
                    || environment.state.rules.editor
                    || player.team == DERELICT
                    || building.team != DERELICT
                {
                    continue;
                }
                let block = world.resolve_block(&building.block);
                // ConstructBuild.canRepairDerelict uses unlockedNowHost(),
                // which deliberately ignores the local unlock bit on clients.
                if !block.unlocked_now_host_rules(
                    environment.state.is_campaign(),
                    network_client,
                    &environment.state.rules.researched,
                ) || !Build::valid_place(
                    &environment.context(world, units),
                    &building.block,
                    player.team,
                    building.tile_x(),
                    building.tile_y(),
                    building.rotation,
                    true,
                    true,
                ) {
                    continue;
                }
                let config = world
                    .building_configuration(building.id)
                    .map_err(io::Error::other)?;
                let plan = BuildPlan::configured(
                    building.tile_x(),
                    building.tile_y(),
                    building.rotation,
                    block,
                    if matches!(config, Object::Null) {
                        None
                    } else {
                        Some(Rc::new(config))
                    },
                );
                units.with_unit_ref_mut(world, reference, |unit, world| {
                    unit.add_build(plan, true, &definition, world);
                });
            }
        }
        Ok(())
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
