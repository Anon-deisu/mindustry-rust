// Source: core/src/mindustry/world/Build.java
use crate::{
    ContentId, EntityId, TeamId,
    ai::block_indexer::BuildingIndexContext,
    arc::math::geom::Rect,
    core::World,
    core::runtime_context::UnitFrameContext,
    ctype::ContentRef,
    entities::{CombatWorld, UnitCombatAccess, UnitWorld},
    game::{GameState, Teams, fog_control::FogControl, team::DERELICT},
    world::{Block, TILE_SIZE, edges, meta::VisibilityContext},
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
                if !unit.is_grounded() || units.resolve_unit_type(unit.type_ref()).allow_leg_step {
                    return false;
                }
                let size = (unit.hit_size * 0.66).min(7.8);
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
        let world = context.world;
        if world.resolve_block(block).kind == crate::world::BlockKind::OreBlock
            || matches!(world.blocks.class(block),
                crate::world::BlockClass::OverlayFloor | crate::world::BlockClass::SpawnBlock
                | crate::world::BlockClass::RemoveOre | crate::world::BlockClass::RemoveWall)
            || world.environment.is_glyph_overlay(block)
        {
            return world.tile(x, y).is_some_and(|tile| {
                world.environment.can_place_on(world, tile, block).unwrap()
            });
        }
        if let Some(result) = context.world.production.can_place_on(
            context.world,
            block,
            x,
            y,
            rotation,
            team,
            &context.state.rules.borrow(),
        ) {
            return result;
        }
        if let Some(result) = context.world.logistics.can_place_on(
            context.world,
            block,
            x,
            y,
            rotation,
            team,
            &context.state.rules.borrow(),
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
        // Block.canPlaceOn itself has no restriction; subclass overrides above
        // use their live runtime definition, rather than copied configuration.
        true
    }
    /// Removal tools also override canReplace during line selection and pathfinding.
    pub(crate) fn ground_can_replace(world: &World, block: &Block, other: &Block) -> bool {
        if let Some(definition) = world.environment.definitions.get(&block.object_id()) {
            use crate::world::blocks::environment::EnvironmentBlock;
            match &*definition.borrow() {
                EnvironmentBlock::RemoveOre(remove) => return remove.can_replace(),
                EnvironmentBlock::RemoveWall(remove) => {
                    return remove.can_replace(other, &world.block_ref(crate::content::Blocks::AIR));
                }
                _ => {}
            }
        }
        block.can_replace(other)
    }
    /// World tiles and pending plans both use the placing block's canReplace override.
    pub fn can_replace(world: &World, block: &Block, other: &Block) -> bool {
        if let Some(wall) = world.static_wall(&block.reference()) {
            return wall.can_replace(world, block, other);
        }
        world.logistics.can_replace(block, other).unwrap_or_else(|| Self::ground_can_replace(world, block, other))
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
        let rules = &state.rules.borrow();
        let block = world.resolve_block(reference);
        if !rules.editor
            && check_visible
            && (!block.environment_buildable(Some(rules.planet), context.sun_id)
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
                let building = check.build_id().and_then(|id| world.buildings.get(&id));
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
                        && floor.liquid_drop.as_ref() != Some(&world.processors.registry.liquid_builtin_reference(crate::content::Liquids::WATER)))
                {
                    return false;
                }
                let (cx, cy) = building.map_or((wx, wy), |b| (b.tile_x(), b.tile_y()));
                let replacing = Self::can_replace(world, block, old)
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
    ) -> Option<EntityId> {
        let world = context.world;
        let rules = context.state.rules.borrow();
        world.block_indexer.find_enemy_tile(
            world,
            &BuildingIndexContext::new(world, context.units),
            team,
            x as f32 * TILE_SIZE + block.size as f32,
            y as f32 * TILE_SIZE + block.size as f32,
            block.place_overlap_range + 4.0,
            rules.core_capture,
            |building| world.resolve_block(&building.block).priority,
            |building| rules.teams.get(building.team).check_placement,
            |building| context.fog.building_is_discovered(
                building, Some(team), world, &rules, context.state.is_campaign(),
            ),
            None,
        )
    }
    pub fn contacts_ground(world: &World, x: i32, y: i32, block: &Block) -> bool {
        edges::get_edges(block.size).iter().any(|point| {
            world
                .tile(x + point.x, y + point.y)
                .is_some_and(|tile| !world.floor(&tile.floor).unwrap().is_liquid)
        })
    }
    pub fn contacts_shallows(world: &World, x: i32, y: i32, block: &Block) -> bool {
        let mut positions = edges::get_edges(block.size);
        if block.size > 1 {
            positions.extend(edges::get_inside_edges(block.size));
        } else {
            positions.push(crate::arc::math::geom::Point2::new(0, 0));
        }
        positions.iter().any(|point| {
            world
                .tile(x + point.x, y + point.y)
                .is_some_and(|tile| !world.floor(&tile.floor).unwrap().is_deep())
        })
    }
    pub fn valid_break(context: &BuildContext<'_>, team: TeamId, x: i32, y: i32) -> bool {
        Self::valid_break_with_rules(context.world, &context.state.rules.borrow(), team, x, y)
    }
    pub fn valid_break_with_rules(
        world: &World,
        rules: &crate::game::Rules,
        team: TeamId,
        x: i32,
        y: i32,
    ) -> bool {
        let Some(tile) = world.tile(x, y) else {
            return false;
        };
        let block = world.resolve_block(&tile.block);
        let allowed = world
            .logistics
            .can_break(world, &tile.block, x, y, rules)
            .unwrap_or(true);
        tile.block != world.block_ref(crate::content::Blocks::AIR)
            && allowed
            && (tile.breakable(block) || rules.allow_environment_deconstruct)
            && Teams::can_interact(
                team,
                tile.build_id()
                    .map_or(DERELICT, |id| world.buildings[&id].team),
            )
    }

    pub fn begin_break(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        actor: Option<super::blocks::construct_block::ConstructActor>,
        team: TeamId,
        x: i32,
        y: i32,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<Option<EntityId>> {
        use super::blocks::construct_block::{ConstructEvent, ConstructRuntime};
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
        let (x, y, previous, position) =
            (tile.x as i32, tile.y as i32, tile.block.clone(), tile.pos());
        let old = tile.build.clone();
        let rotation = tile
            .build_id()
            .map_or(0, |id| world.buildings[&id].rotation);
        let health_fraction = tile
            .build_id()
            .map_or(1.0, |id| world.buildings[&id].healthf());
        let builder = actor.as_ref().map(|a| a.id);
        if world.resolve_block(&previous).instant_deconstruct {
            let tile = world.tile_ref_at(position).unwrap();
            ConstructRuntime::deconstruct_finish_ref(
                world,
                &tile,
                previous,
                actor.as_ref().map(|actor| actor.unit.clone()),
                combat,
                access,
                frame,
                detached.as_deref_mut(),
            )?;
            return Ok(None);
        }
        let previous_build = old.into_iter().collect();
        let id = ConstructRuntime::begin_deconstruct(
            world,
            x,
            y,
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
        let event_tile = world.buildings[&id].tile_ref().clone();
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildBeginEvent::new(event_tile, team, actor.as_ref().map(|actor| actor.unit.clone()), true),
            detached.as_deref_mut(),
            None,
            None,
        )?;
        Ok(Some(id))
    }

    // Source: core/src/mindustry/world/blocks/storage/CoreBlock.java
    fn core_upgrade(world: &World, result: &ContentRef, previous: &ContentRef) -> bool {
        use super::blocks::distribution::runtime::LogisticsBlock;
        let is_core = |block: &ContentRef| matches!(
            world.logistics.definition(block).as_deref(), Some(LogisticsBlock::Core(_))
        );
        is_core(result) && is_core(previous)
    }

    fn core_place_began(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        tile: &super::TileRef,
        result: &ContentRef,
        builder: Option<crate::entities::UnitRef>,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        mut detached: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        use crate::{arc::graphics::Color, entities::effect::BlockEffectData};
        let tile_team = |world: &World| {
            world.resolve_tile(tile).build_id().map_or(DERELICT, |id| world.buildings[&id].team)
        };
        let team = tile_team(world);
        world.set_block_on_tile(
            tile, result.clone(), team, 0, combat, access, frame, detached.as_deref_mut(),
        )?;
        let current = world.resolve_tile(tile);
        let block = world.resolve_block(&current.block);
        let (x, y) = (current.drawx(block), current.drawy(block));
        frame.emit_position_effect(world, &block.place_effect, x, y, block.size as f32, Color::WHITE);
        frame.emit_effect_data(
            &world.timers, "upgradeCore", x, y, 0.0, Color::WHITE,
            Some(std::rc::Rc::new(BlockEffectData { block: current.block.clone() })), None, None,
        );
        frame.emit_position_effect(world, "upgradeCoreBloom", x, y, block.size as f32, Color::WHITE);

        // Core registration has reconnected storage. Set the shared module in place.
        let team = tile_team(world);
        if let Some(items) = world.construction.next_core_items.take() {
            if let Some(core) = frame.state.teams.cores(team).first() {
                world.resolve_building_ref_mut(access.world, core, None)
                    .items.as_mut().unwrap().copy_from(&items);
            }
        }
        frame.fire_combat_event(
            world, access, combat,
            &mut crate::game::event_type::BlockBuildEndEvent::new(
                tile.clone(), team, builder, false, crate::io::type_io::Object::Null,
            ),
            detached, None, None,
        )
    }

    pub fn begin_place(
        world: &mut World,
        access: &mut UnitCombatAccess<'_>,
        actor: Option<super::blocks::construct_block::ConstructActor>,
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
        use super::blocks::construct_block::{ConstructEvent, ConstructRuntime};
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
        let position = original_tile.pos();
        let builder = actor.as_ref().map(|a| a.id);
        if let Some(existing) = world.build(x, y) {
            let id = existing.id;
            if existing.team == team
                && existing.block == result
                && world.resolve_block(&result).quick_rotate
            {
                let previous_rotation = existing.rotation;
                let building = world.buildings.get_mut(&id).unwrap();
                building.rotation = rotation.rem_euclid(4);
                use super::blocks::distribution::runtime::LogisticsBlock;
                if matches!(
                    world.logistics.definition(&result).as_deref(),
                    Some(LogisticsBlock::DuctRouter(_) | LogisticsBlock::StackRouter(_) | LogisticsBlock::DirectionalUnloader(_))
                ) {
                    // As in rotateBlock, update the original receiver and its cached arrow.
                    let reference = world.buildings[&id].object_ref();
                    world.update_building_proximity_ref(&reference, access, frame);
                    world.buildings.get_mut(&id).unwrap().no_sleep();
                } else {
                    world.rebuild_proximity(access, frame);
                }
                world.construction.events.push(ConstructEvent::Rotated {
                    building: id,
                    builder,
                    previous_rotation,
                });
                return Ok(Some(id));
            }
            if existing.team == DERELICT
                && team != DERELICT
                && existing.block == result
                && world.resolve_block(&result).allow_derelict_repair
                && frame.state.rules.borrow().derelict_repair
            {
                let building = world.buildings.get_mut(&id).unwrap();
                building.rotation = rotation;
                building.team = team;
                building.enabled = true;
                if let Some(power) = &mut building.power {
                    power.links.clear();
                }
                world.tile_changes = world.tile_changes.wrapping_add(1);
                world.rebuild_proximity(access, frame);
                world.construction.events.push(ConstructEvent::Repaired {
                    building: id,
                    builder,
                });
                let repaired = world.tile_build_ref(&original_tile).unwrap();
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
                    &mut crate::game::event_type::BlockBuildEndEvent::new(original_tile.clone(), team, actor.as_ref().map(|actor| actor.unit.clone()), false, repaired_config),
                    detached.as_deref_mut(),
                    None,
                    None,
                )?;
                return Ok(Some(id));
            }
        }
        let size = world.resolve_block(&result).size;
        let offset = -(size - 1) / 2;
        for dx in 0..size {
            for dy in 0..size {
                let tile = world.raw_tile(x + offset + dx, y + offset + dy);
                if tile.block != world.block_ref(crate::content::Blocks::AIR)
                    && world.resolve_block(&tile.block).always_replace
                {
                    let event = ConstructEvent::PropRemoved {
                        tile: tile.pos(),
                        block: tile.block.clone(),
                    };
                    world.set_block_with_detached(
                        x + offset + dx,
                        y + offset + dy,
                        world.block_ref(crate::content::Blocks::AIR),
                        team,
                        0,
                        combat,
                        access,
                        frame,
                        detached.as_deref_mut(),
                    )?;
                    world.construction.events.push(event);
                }
            }
        }
        if world.resolve_block(&result).instant_build {
            let event_tile = original_tile.clone();
            frame.fire_combat_event(
                world,
                access,
                combat,
                &mut crate::game::event_type::BlockBuildBeginEvent::new(event_tile.clone(), team, actor.as_ref().map(|actor| actor.unit.clone()), false),
                detached.as_deref_mut(),
                None,
                None,
            )?;
            if Self::core_upgrade(world, &result, &world.resolve_tile(&event_tile).block) {
                Self::core_place_began(
                    world, access, &event_tile, &result, actor.as_ref().map(|a| a.unit.clone()),
                    combat, frame, detached.as_deref_mut(),
                )?;
            }
            return ConstructRuntime::construct_finish_ref(
                world,
                &event_tile,
                result,
                actor.map(|actor| actor.unit),
                rotation,
                team,
                config,
                combat,
                access,
                frame,
                detached.as_deref_mut(),
            );
        }
        let previous = world.resolve_tile(&original_tile).block.clone();
        let core_upgrade = Self::core_upgrade(world, &result, &previous);
        if core_upgrade {
            // CoreBlock.beforePlaceBegan runs before the old core unregisters.
            let id = world.resolve_tile(&original_tile).build_id().unwrap();
            let mut items = world.buildings[&id].items.as_ref().unwrap().copy();
            let rules = frame.state.rules.borrow();
            if !rules.infinite_resources {
                items.remove_stacks(&crate::type_::ItemStackRef::mult(
                    &world.resolve_block(&result).requirements,
                    rules.build_cost_multiplier,
                    &frame.services.registry.item_builtin_reference(crate::content::Items::COPPER),
                ));
            }
            world.construction.next_core_items = Some(items);
        }
        let mut previous_ids = std::collections::BTreeSet::new();
        let mut previous_builds = Vec::new();
        for dx in 0..size {
            for dy in 0..size {
                if let Some(building) = world.build(x + offset + dx, y + offset + dy) {
                    if building.team == team && previous_ids.insert(building.id) {
                        previous_builds.push(building.object_ref());
                    }
                }
            }
        }
        let id = ConstructRuntime::begin_construct(
            world,
            x,
            y,
            result.clone(),
            team,
            rotation,
            previous,
            previous_builds,
            combat,
            access,
            frame,
            detached.as_deref_mut(),
        )?;
        let event_tile = world.buildings[&id].tile_ref().clone();
        frame.fire_combat_event(
            world,
            access,
            combat,
            &mut crate::game::event_type::BlockBuildBeginEvent::new(event_tile.clone(), team, actor.as_ref().map(|actor| actor.unit.clone()), false),
            detached.as_deref_mut(),
            None,
            None,
        )?;
        if core_upgrade {
            Self::core_place_began(
                world, access, &original_tile, &result, actor.map(|a| a.unit),
                combat, frame, detached.as_deref_mut(),
            )?;
            return Ok(world.tile_build_ref(&original_tile).map(|reference| reference.id()));
        }
        Ok(Some(id))
    }
}
