// Source: core/src/mindustry/world/Build.java
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::{Mathf, geom::{Geometry, Rect}}},
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess, UnitRef, UnitWorld, combat_world::CombatEvent},
    game::{GameState, Teams, fog_control::FogControl, team::DERELICT},
    world::{
        Block, BuildingRef, TILE_SIZE,
        blocks::{
            construct_block::{ConstructBlock, ConstructRuntime},
            construction_lifecycle,
            defense::block_unit_world::{resolve_building, resolve_building_mut},
        },
        edges, meta::VisibilityContext,
    },
};

pub struct BuildContext<'a> {
    pub world: &'a World,
    pub units: &'a UnitWorld,
    pub state: &'a GameState,
    pub fog: &'a FogControl,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}
pub struct Build;
pub struct BuildEnvironment<'a> {
    pub state: &'a GameState,
    pub fog: &'a FogControl,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub sun_id: ContentId,
}
impl<'a> BuildEnvironment<'a> {
    pub fn context<'b>(&'b self, world: &'b World, units: &'b UnitWorld) -> BuildContext<'b> {
        BuildContext {
            world,
            units,
            state: self.state,
            fog: self.fog,
            visibility: self.visibility,
            advanced_launch_pad_unlocked: self.advanced_launch_pad_unlocked,
            sun_id: self.sun_id,
        }
    }
}
impl Build {
    /// Block.canReplace dispatch shared by placement validation and queued input plans.
    pub fn can_replace(world: &World, block: &Block, other: &Block) -> bool {
        world
            .logistics
            .can_replace(block, other)
            .or_else(|| world.environment.can_replace(world, block, other))
            .unwrap_or_else(|| block.can_replace(other))
    }

    pub fn bounds(block: &Block, x: i32, y: i32) -> Rect {
        let size = block.size as f32 * TILE_SIZE;
        Rect::new(
            x as f32 * TILE_SIZE + block.offset - size / 2.0,
            y as f32 * TILE_SIZE + block.offset - size / 2.0,
            size,
            size,
        )
    }
    pub fn valid_place(
        context: &BuildContext<'_>,
        block: &ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
        check_visible: bool,
        check_core_radius: bool,
    ) -> bool {
        Self::valid_place_with_detached(
            context,
            block,
            team,
            x,
            y,
            rotation,
            check_visible,
            check_core_radius,
            None,
        )
    }
    pub fn valid_place_with_detached(
        context: &BuildContext<'_>,
        block: &ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
        check_visible: bool,
        check_core_radius: bool,
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        Self::valid_place_ignore_units(
            context,
            block,
            team,
            x,
            y,
            rotation,
            check_visible,
            check_core_radius,
        ) && Self::check_no_unit_overlap_with(
            context.world.resolve_block(block),
            x,
            y,
            context.world,
            context.units,
            detached,
        )
    }
    pub fn check_no_unit_overlap(
        block: &Block,
        x: i32,
        y: i32,
        world: &World,
        units: &UnitWorld,
    ) -> bool {
        Self::check_no_unit_overlap_with(block, x, y, world, units, None)
    }
    pub fn check_no_unit_overlap_with(
        block: &Block,
        x: i32,
        y: i32,
        world: &World,
        units: &UnitWorld,
        detached: Option<&crate::entities::Unit>,
    ) -> bool {
        if !block.solid && !block.solidifes {
            return true;
        }
        let bounds = Self::bounds(block, x, y);
        !units
            .units_in_rect_with(world, None, bounds, detached)
            .into_iter()
            .any(|reference| {
                let unit = units.resolve_ref(world, &reference, detached);
                if !unit.is_grounded() || units.unit_type(unit.type_id).allow_leg_step {
                    return false;
                }
                let size = Mathf::min(unit.hit_size * 0.66, 7.8);
                bounds.overlaps(Rect::new(
                    unit.x - size / 2.0,
                    unit.y - size / 2.0,
                    size,
                    size,
                ))
            })
    }
    pub fn can_place_on(
        context: &BuildContext<'_>,
        block: &ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
    ) -> bool {
        if let Some(result) = context.world.production.can_place_on(
            context.world,
            block,
            x,
            y,
            rotation,
            team,
            &context.state.rules,
        ) {
            return result;
        }
        if let Some(result) = context.world.logistics.can_place_on(
            context,
            block,
            x,
            y,
            rotation,
            team,
        ) {
            return result;
        }
        if let Some(definition) = context.world.payloads.definitions.get(&block.object_id()) {
            if let crate::world::blocks::payloads::PayloadDefinition::Units(definition) =
                &*definition.borrow()
            {
                if let Some(result) = definition.can_place_on(
                    context.world,
                    context.world.resolve_block(block),
                    team,
                    x,
                    y,
                    rotation,
                ) {
                    return result;
                }
            }
        }
        if let Some(definition) = context.world.cargo.definitions.get(&block.object_id()) {
            if let crate::world::blocks::units::CargoDefinition::Loader(config) =
                &*definition.borrow()
            {
                return config.can_place_on(context.units, context.state, team);
            }
        }
        if let Some(tile) = context.world.tile(x, y) {
            if let Some(result) = context
                .world
                .environment
                .can_place_on(context.world, tile, block)
            {
                return result;
            }
        }
        // Block.canPlaceOn itself has no restriction; subclass overrides above
        // use their live runtime definition, rather than copied configuration.
        true
    }
    pub fn valid_place_ignore_units(
        context: &BuildContext<'_>,
        reference: &ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
        check_visible: bool,
        check_core_radius: bool,
    ) -> bool {
        let world = context.world;
        let state = context.state;
        let rules = &state.rules;
        let block = world.resolve_block(reference);
        if !rules.editor
            && check_visible
            && (!block.environment_buildable(Some(state.get_planet()), context.sun_id)
                || (!block.is_placeable(
                    rules,
                    Some(context.visibility),
                    context.advanced_launch_pad_unlocked,
                ) && !(rules.waves
                    && team == rules.wave_team
                    && block.is_visible(
                        rules,
                        Some(context.visibility),
                        context.advanced_launch_pad_unlocked,
                    ))))
        {
            return false;
        }
        let center = (
            x as f32 * TILE_SIZE + block.offset,
            y as f32 * TILE_SIZE + block.offset,
        );
        if !rules.editor && check_core_radius && (check_visible || team != DERELICT) {
            if rules.polygon_core_protection {
                let mut nearest = None;
                let mut distance = f32::MAX;
                for data in state
                    .teams
                    .active
                    .iter()
                    .filter_map(|team| state.teams.get(*team))
                {
                    if !rules.teams.get(data.team).protect_cores {
                        continue;
                    }
                    for reference in &data.cores {
                        let core = world.resolve_building_ref(context.units, reference, None);
                        let dst = (core.x - center.0).powi(2) + (core.y - center.1).powi(2);
                        if dst < distance {
                            distance = dst;
                            nearest = Some(core.team);
                        }
                    }
                }
                if nearest.is_some_and(|owner| owner != team) {
                    return false;
                }
            } else if state.teams.any_enemy_cores_within_build_radius(
                team,
                center.0,
                center.1,
                rules,
                world,
                context.units,
            ) {
                return false;
            }
        }
        let Some(tile) = world.tile(x, y) else {
            return false;
        };
        if !Self::can_place_on(context, reference, team, x, y, rotation) {
            return false;
        }
        if block.is_floor() {
            return if block.is_overlay() {
                &tile.overlay != reference
            } else {
                &tile.floor != reference
            };
        }
        if !block.ignore_build_darkness && world.get_darkness(x, y, rules) >= 3.0 {
            return false;
        }
        if !block.requires_water
            && !Self::contacts_shallows(world, x, y, block)
            && !block.placeable_liquid
        {
            return false;
        }
        let placed_count = state
            .teams
            .get(team)
            .map_or(0, |data| data.get_count(reference));
        if block.is_over_placement_limit(team, rules, rules.sector.is_some(), placed_count) {
            return false;
        }
        let offset = -(block.size - 1) / 2;
        let mut bounds = Self::bounds(block, x, y);
        bounds.grow(0.01);
        for dx in 0..block.size {
            for dy in 0..block.size {
                let (wx, wy) = (x + offset + dx, y + offset + dy);
                let Some(check) = world.tile(wx, wy) else {
                    return false;
                };
                let floor = world.floor(&check.floor).unwrap();
                let old = world.resolve_block(&check.block);
                let building = check
                    .build
                    .as_ref()
                    .map(|build| world.resolve_building_ref(context.units, build, None));
                let old_team = building.map_or(DERELICT, |b| b.team);
                if (block.size == 2 && world.get_darkness(wx, wy, rules) >= 3.0)
                    || (rules.static_fog
                        && rules.fog
                        && !context.fog.is_discovered(
                            Some(team),
                            wx,
                            wy,
                            rules,
                            rules.sector.is_some(),
                        ))
                    || (floor.is_deep()
                        && !block.floating
                        && !block.requires_water
                        && !block.placeable_liquid)
                    || (!rules.derelict_repair && old_team == DERELICT && building.is_some())
                    || (reference == &check.block
                        && building.is_some_and(|b| b.rotation == rotation)
                        && block.rotate
                        && !(team != DERELICT && old_team == DERELICT))
                    || !Teams::can_interact(team, old_team)
                    || (!world.resolve_block(&check.floor).placeable_on
                        && !block.ignore_build_darkness)
                    || (!check_visible && check_core_radius && !old.always_replace)
                    || (block.requires_water
                        && floor.liquid_drop != Some(crate::content::Liquids::WATER))
                {
                    return false;
                }
                let (cx, cy) = building.map_or((check.x as i32, check.y as i32), |b| {
                    (b.tile_ref().x(), b.tile_ref().y())
                });
                let replacing =
                    Self::can_replace(world, block, old)
                        // Building.canBeReplaced uses its creation block, which a
                        // Tile.updateBlockReference patch deliberately leaves alone.
                        || building.is_some_and(|build| {
                            build.block != check.block
                                && Self::can_replace(world, block, world.resolve_block(&build.block))
                        })
                        || (reference == &check.block && team != DERELICT && old_team == DERELICT)
                        || building.is_some_and(|building| {
                            world.construction.states.get(&building.id).is_some_and(
                                |construction| {
                                    &construction.current == reference && cx == x && cy == y
                                },
                            )
                        });
                if !replacing || !bounds.contains_rect(Self::bounds(old, cx, cy)) {
                    return false;
                }
            }
        }
        !(rules.place_range_check
            && check_core_radius
            && !rules.editor
            && Self::enemy_overlap(context, block, team, x, y).is_some())
    }
    pub fn enemy_overlap(
        context: &BuildContext<'_>,
        block: &Block,
        team: TeamId,
        x: i32,
        y: i32,
    ) -> Option<BuildingRef> {
        let world = context.world;
        let rules = &context.state.rules;
        world.block_indexer.find_enemy_tile(
            world,
            team,
            x as f32 * TILE_SIZE + block.size as f32,
            y as f32 * TILE_SIZE + block.size as f32,
            block.place_overlap_range + 4.0,
            rules.core_capture,
            |other| world.resolve_block(&other.block).priority,
            |other| rules.teams.get(other.team).check_placement,
            |other| {
                context.fog.building_is_discovered(
                    other,
                    Some(team),
                    world,
                    rules,
                    context.state.is_campaign(),
                )
            },
            None,
        )
    }
    pub fn contacts_ground(world: &World, x: i32, y: i32, block: &Block) -> bool {
        let ground = |point: &crate::arc::math::geom::Point2| {
            world
                .tile(x + point.x, y + point.y)
                .is_some_and(|tile| !world.floor(&tile.floor).unwrap().is_liquid)
        };
        if block.is_multiblock() {
            edges::get_edges(block.size).iter().any(ground)
        } else {
            Geometry::D4.iter().any(ground)
        }
    }
    pub fn contacts_shallows(world: &World, x: i32, y: i32, block: &Block) -> bool {
        let shallow = |point: &crate::arc::math::geom::Point2| {
            world
                .tile(x + point.x, y + point.y)
                .is_some_and(|tile| !world.floor(&tile.floor).unwrap().is_deep())
        };
        if block.is_multiblock() {
            edges::get_inside_edges(block.size).iter().any(shallow)
                || edges::get_edges(block.size).iter().any(shallow)
        } else {
            Geometry::D4C.iter().any(shallow)
        }
    }
    pub fn valid_break(context: &BuildContext<'_>, team: TeamId, x: i32, y: i32) -> bool {
        Self::valid_break_with_state(context.world, context.state, team, x, y)
    }
    pub fn valid_break_with_state(
        world: &World,
        state: &GameState,
        team: TeamId,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(tile) = world.tile(x, y) else {
            return false;
        };
        let rules = &state.rules;
        let block = world.resolve_block(&tile.block);
        let owner = tile.build_id().map_or(DERELICT, |id| world.buildings[&id].team);
        let allowed = world
            .logistics
            .can_break(&tile.block, owner, state)
            .or_else(|| world.processors.can_break(block, rules))
            .unwrap_or(true);
        tile.block != world.block_ref(crate::content::Blocks::AIR)
            && allowed
            && (tile.breakable(block) || rules.allow_environment_deconstruct)
            && Teams::can_interact(team, owner)
    }

    pub fn begin_break(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        unit: Option<&UnitRef>,
        team: TeamId,
        x: i32,
        y: i32,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let valid = {
            let visibility = crate::core::logic::frame_build_visibility(world, frame);
            let environment =
                crate::core::logic::frame_build_environment(world, frame, &visibility);
            Self::valid_break(&environment.context(world, access.world), team, x, y)
        };
        if !valid {
            return Ok(None);
        }
        let tile = world.tile_building(x, y).unwrap();
        let previous = tile.block.clone();
        let old = tile.build.clone();
        let tile = tile.object_ref();
        let (rotation, health_fraction) = old.as_ref().map_or((0, 1.0), |reference| {
            let build = resolve_building(world, access, reference, detached.as_deref(), None);
            (build.rotation, build.healthf())
        });
        if world.resolve_block(&previous).instant_deconstruct {
            ConstructRuntime::deconstruct_finish_ref(
                world,
                &tile,
                previous,
                unit.cloned(),
                combat,
                access,
                frame,
                detached.as_deref_mut(),
            )?;
            return Ok(None);
        }
        let construction = ConstructBlock::get(world, world.resolve_block(&previous).size);
        if let Some(reference) = &old {
            construction_lifecycle::on_deconstructed(
                world, combat, access, frame, reference, detached.as_deref_mut(),
            )?;
            let receiver = world.tile_build_ref(&tile).unwrap();
            resolve_building_mut(world, access, &receiver, detached.as_deref_mut(), None).dead = true;
        }
        let previous_build = old.into_iter().collect();
        let id = ConstructRuntime::begin_deconstruct(
            world,
            &tile,
            construction,
            previous,
            team,
            rotation,
            previous_build,
            health_fraction,
            combat,
            access,
            frame,
            detached.as_deref_mut(),
        )?;
        let receiver = world.buildings[&id].object_ref();
        construction_lifecycle::update_last_access(
            world, access, frame, &receiver, unit, detached.as_deref_mut(),
        );
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildBeginEvent {
                tile,
                team,
                unit: unit.cloned(),
                breaking: true,
            },
            detached.as_deref_mut(),
            None,
            None,
        )?;
        Ok(Some(id))
    }

    pub fn begin_place(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        unit: Option<&UnitRef>,
        result: ContentRef,
        team: TeamId,
        x: i32,
        y: i32,
        rotation: i32,
        config: Option<std::rc::Rc<crate::io::type_io::Object>>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        let valid = {
            let visibility = crate::core::logic::frame_build_visibility(world, frame);
            let environment =
                crate::core::logic::frame_build_environment(world, frame, &visibility);
            Self::valid_place_with_detached(
                &environment.context(world, access.world),
                &result,
                team,
                x,
                y,
                rotation,
                true,
                true,
                detached.as_deref(),
            )
        };
        if !valid {
            return Ok(None);
        }
        let original_tile = world.raw_tile(x, y).object_ref();
        if let Some(receiver) = world.tile_build_ref(&original_tile) {
            let existing = resolve_building(world, access, &receiver, detached.as_deref(), None);
            let id = existing.id;
            if existing.team == team
                && world.resolve_tile(&original_tile).block == result
                && world.resolve_block(&result).quick_rotate
            {
                construction_lifecycle::update_last_access(
                    world, access, frame, &receiver, unit, detached.as_deref_mut(),
                );
                let building = resolve_building_mut(world, access, &receiver, detached.as_deref_mut(), None);
                let previous_rotation = building.rotation;
                building.rotation = rotation.rem_euclid(4);
                world.update_building_proximity_ref(&receiver, combat, access, frame)?;
                let receiver = world.tile_build_ref(&original_tile).unwrap();
                let building = resolve_building_mut(world, access, &receiver, detached.as_deref_mut(), None);
                building.no_sleep();
                let (bx, by, block) = (building.x, building.y, building.block.clone());
                frame.emit_position_effect(
                    world,
                    "rotateBlock",
                    bx,
                    by,
                    world.resolve_block(&block).size as f32,
                    Color::WHITE,
                );
                frame.fire_combat_event(
                    world,
                    access,
                    combat,
                    &mut crate::game::event_type::BuildRotateEvent {
                        build: receiver,
                        unit: unit.cloned(),
                        previous: previous_rotation,
                    },
                    detached.as_deref_mut(),
                    None,
                    None,
                )?;
                if !frame.services.headless {
                    let receiver = world.tile_build_ref(&original_tile).unwrap();
                    let building = resolve_building(world, access, &receiver, detached.as_deref(), None);
                    combat.events.push(CombatEvent::Sound {
                        name: "blockRotate".into(),
                        x: building.x,
                        y: building.y,
                        pitch: 1.0 + world.rng.range(0.1),
                        volume: 1.0,
                    });
                }
                return Ok(Some(id));
            }
            if existing.team == DERELICT
                && team != DERELICT
                && world.resolve_tile(&original_tile).block == result
                && world.resolve_block(&result).allow_derelict_repair
                && frame.state.rules.derelict_repair
            {
                resolve_building_mut(world, access, &receiver, detached.as_deref_mut(), None)
                    .rotation = rotation.rem_euclid(4);
                construction_lifecycle::repair(
                    world, combat, access, frame, &receiver, team, detached.as_deref_mut(),
                )?;
                let repaired = world.tile_build_ref(&original_tile).unwrap();
                construction_lifecycle::update_last_access(
                    world, access, frame, &repaired, unit, detached.as_deref_mut(),
                );
                super::blocks::construct_visual::repaired(
                    world, &original_tile, &result, team, combat, frame,
                );
                let repaired_config =
                    crate::world::building_configuration::configuration_for_reference_detached(
                        world,
                        access.world,
                        &repaired,
                        &[],
                        detached.as_deref().as_slice(),
                    )?;
                frame.fire_combat_event(
                    world,
                    access,
                    combat,
                    &mut crate::game::event_type::BlockBuildEndEvent {
                        tile: original_tile.clone(),
                        team,
                        unit: unit.cloned(),
                        breaking: false,
                        config: repaired_config,
                    },
                    detached.as_deref_mut(),
                    None,
                    None,
                )?;
                return Ok(Some(id));
            }
        }
        let mut linked = world.resolve_tile(&original_tile).linked_tiles_as(world.resolve_block(&result));
        while let Some(tile) = linked.next(world) {
            if tile.block != world.block_ref(crate::content::Blocks::AIR)
                && world.resolve_block(&tile.block).always_replace
            {
                let prop = world.resolve_block(&tile.block);
                frame.emit_position_effect(
                    world,
                    &prop.break_effect,
                    tile.drawx(prop),
                    tile.drawy(prop),
                    prop.size as f32,
                    prop.map_color,
                );
                let out = tile.object_ref();
                world.set_block_on_tile(
                    &out,
                    world.block_ref(crate::content::Blocks::AIR),
                    DERELICT,
                    0,
                    combat,
                    access,
                    frame,
                    detached.as_deref_mut(),
                )?;
            }
        }
        if world.resolve_block(&result).instant_build {
            let event_tile = original_tile.clone();
            frame.fire_combat_event(
                world,
                access,
                combat,
                &mut crate::game::event_type::BlockBuildBeginEvent {
                    tile: event_tile.clone(),
                    team,
                    unit: unit.cloned(),
                    breaking: false,
                },
                detached.as_deref_mut(),
                None,
                None,
            )?;
            let previous = world.resolve_tile(&event_tile).block.clone();
            construction_lifecycle::place_began(
                world, combat, access, frame, &event_tile, &result, &previous, None, unit,
                detached.as_deref_mut(),
            )?;
            return ConstructRuntime::construct_finish_ref(
                world,
                &event_tile,
                result,
                unit.cloned(),
                rotation as i8 as i32,
                team,
                config,
                combat,
                access,
                frame,
                detached.as_deref_mut(),
            );
        }
        let previous = world.resolve_tile(&original_tile).block.clone();
        let construction = ConstructBlock::get(world, world.resolve_block(&result).size);
        let next_items = construction_lifecycle::before_place_began(
            world, frame.state, &original_tile, &result,
        );
        let mut previous_ids = std::collections::BTreeSet::new();
        let mut previous_builds = Vec::new();
        let mut linked = world.resolve_tile(&original_tile).linked_tiles_as(world.resolve_block(&result));
        while let Some(tile) = linked.next(world) {
            if let Some(reference) = &tile.build {
                let building = resolve_building(world, access, reference, detached.as_deref(), None);
                if building.team == team && previous_ids.insert(building.id) {
                    previous_builds.push(reference.clone());
                }
            }
        }
        let id = ConstructRuntime::begin_construct(
            world,
            &original_tile,
            construction,
            result.clone(),
            team,
            rotation,
            previous.clone(),
            previous_builds,
            combat,
            access,
            frame,
            detached.as_deref_mut(),
        )?;
        let receiver = world.buildings[&id].object_ref();
        construction_lifecycle::update_last_access(
            world, access, frame, &receiver, unit, detached.as_deref_mut(),
        );
        let event_tile = original_tile;
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildBeginEvent {
                tile: event_tile.clone(),
                team,
                unit: unit.cloned(),
                breaking: false,
            },
            detached.as_deref_mut(),
            None,
            None,
        )?;
        construction_lifecycle::place_began(
            world, combat, access, frame, &event_tile, &result, &previous, next_items, unit, detached,
        )?;
        Ok(world.resolve_tile(&event_tile).build_id())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{BlockClass, BlockStore, Building};

    #[test]
    fn enemy_overlap_obeys_discovery_priority_and_hitbox_range() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let near = blocks.declare(Block::new(1, "near"), BlockClass::Block);
        let mut large = Block::new(2, "large");
        large.priority = 2.0;
        large.size = 3;
        large.size_offset = -1;
        let large = blocks.declare(large, BlockClass::Block);
        let mut world = World::new(blocks, 0, 0);
        world.resize(16, 16);
        let mut state = GameState::default();
        state.rules.fog = true;
        state.rules.static_fog = true;
        let mut index = crate::ai::BlockIndexer::default();
        index.bind_team_indices(state.teams.building_indices());
        for (id, x, reference) in [(1, 8, near), (2, 11, large)] {
            let block = world.resolve_block(&reference);
            let mut building = Building::new(block, 2, (0, 0), 0);
            building.set_id(id);
            building.set_tile(world.raw_tile(x, 7), block, 0);
            let tile = world.tiles.getn_mut(x, 7);
            tile.block = reference;
            tile.build = Some(building.object_ref());
            world.buildings.insert(id, building);
            index.add_index(&world, world.raw_tile(x, 7), &[]);
        }
        world.block_indexer = index;
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            state.teams.unit_counts(),
            0,
        );
        let mut placing = Block::new(3, "placing");
        placing.place_overlap_range = 18.0;
        let mut fog = FogControl::default();
        fog.world_loaded(16, 16);
        let visibility = crate::core::logic::build_visibility_for(&world, &state, false);
        let overlap = |fog: &FogControl| {
            let environment = BuildEnvironment {
                state: &state,
                fog,
                visibility: &visibility,
                advanced_launch_pad_unlocked: false,
                sun_id: crate::content::Planets::SUN,
            };
            Build::enemy_overlap(&environment.context(&world, &units), &placing, 1, 7, 7)
        };
        assert_eq!(overlap(&fog), None);
        fog.ensure_team(1)
            .static_data
            .set_range(8 + 7 * 16, 9 + 7 * 16);
        assert_eq!(overlap(&fog), Some(world.buildings[&1].object_ref()));
        // Only one corner of the larger, higher-priority block is visible.
        // Its center is outside the range, but its hitbox reaches the cursor.
        fog.ensure_team(1)
            .static_data
            .set_range(10 + 6 * 16, 11 + 6 * 16);
        assert_eq!(overlap(&fog), Some(world.buildings[&2].object_ref()));
    }
}
