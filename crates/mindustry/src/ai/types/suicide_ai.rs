// Source: core/src/mindustry/ai/types/SuicideAI.java
use super::AiContext;
use crate::{
    arc::math::Vec2,
    core::World,
    entities::{
        comp::unit_comp::Unit,
        units::{ai_controller::AIController, weapon_mount::WeaponTargetRef},
    },
    type_::UnitType,
    world::blocks::distribution::runtime::LogisticsBlock,
    world::meta::BlockGroup,
};

#[derive(Clone, Debug)]
pub struct SuicideAI {
    pub base: AIController,
}
impl SuicideAI {
    pub fn new(base: AIController) -> Self {
        Self { base }
    }
    pub fn update_unit(&mut self, unit: &mut Unit, definition: &UnitType, context: &AiContext<'_>) {
        if context.invalid_with_detached(
            self.base.target.as_ref(),
            unit.team,
            unit.x,
            unit.y,
            f32::MAX,
            Some(unit),
        ) {
            self.base.target = None;
        }
        if self.base.retarget(context.time) {
            self.base.target = context.find_target_filtered(
                unit.team,
                unit.x,
                unit.y,
                definition.max_range,
                |target, _| target.check_target(definition.target_air, definition.target_ground),
                |building| {
                    definition.target_ground
                        && !context
                            .world
                            .logistics
                            .definitions
                            .get(&building.block.object_id())
                            .is_some_and(|definition| {
                                matches!(
                                    &*definition.borrow(),
                                    LogisticsBlock::Conveyor(_)
                                        | LogisticsBlock::ArmoredConveyor(_)
                                        | LogisticsBlock::Conduit(_)
                                        | LogisticsBlock::ArmoredConduit(_)
                                )
                            })
                },
            );
        }
        let core = context.closest_enemy_core(unit);
        let mut rotate = false;
        let mut shoot = false;
        let mut move_to_target = false;
        if self.base.target.is_none() {
            self.base.target = core.map(|core| WeaponTargetRef::Building(core.object_ref()));
        }
        if !context.invalid_with_detached(
            self.base.target.as_ref(),
            unit.team,
            unit.x,
            unit.y,
            definition.max_range,
            Some(unit),
        ) && !definition.weapons.is_empty()
        {
            let target =
                context.target_with_detached(self.base.target.as_ref().unwrap(), Some(unit));
            rotate = true;
            shoot = unit.within(
                target.position.x,
                target.position.y,
                context.combat.bullet_types[definition.weapons[0].bullet as usize].range
                    + target.hit_size / 2.0,
            );
            let obstacle = if let WeaponTargetRef::Building(reference) = &target.reference {
                let building = context.world.resolve_building_ref_with_detached(
                    context.units,
                    reference,
                    &[],
                    &[unit],
                    &[],
                );
                let block = context.world.resolve_block(&building.block);
                // The source checks `instanceof CoreBlock`, which is the
                // runtime subclass marker rather than the generic core flag.
                block.subclass.as_deref() != Some("CoreBlock")
                    && matches!(
                        block.group,
                        BlockGroup::Walls | BlockGroup::Liquids | BlockGroup::Transportation
                    )
            } else {
                false
            };
            if !obstacle {
                let mut blocked_by_block = false;
                let blocked = World::raycast(
                    unit.tile_x(),
                    unit.tile_y(),
                    World::to_tile(target.position.x),
                    World::to_tile(target.position.y),
                    |x, y| {
                        // Every source loop branch returns on its first d4c point (east).
                        let tile = context.world.tile(x + 1, y);
                        if tile.is_some_and(|tile| {
                            matches!(&target.reference, WeaponTargetRef::Building(reference)
                                if tile.build.as_ref() == Some(reference))
                        }) {
                            return false;
                        }
                        if tile
                            .and_then(|tile| tile.build.as_ref())
                            .is_some_and(|reference| {
                                context
                                    .world
                                    .resolve_building_ref_with_detached(
                                        context.units,
                                        reference,
                                        &[],
                                        &[unit],
                                        &[],
                                    )
                                    .team
                                    != unit.team
                            })
                        {
                            blocked_by_block = true;
                            true
                        } else {
                            tile.is_none_or(|tile| {
                                context.world.solid(tile.x as i32, tile.y as i32)
                            })
                        }
                    },
                );
                if blocked_by_block {
                    shoot = true;
                }
                if !blocked {
                    move_to_target = true;
                    let mut vector =
                        Vec2::new(target.position.x - unit.x, target.position.y - unit.y);
                    vector.limit(self.base.pref_speed(unit, definition, context));
                    unit.move_pref(vector, definition, context.delta);
                }
            }
        }
        if !move_to_target {
            let do_move = !(core.is_none()
                && context.state.rules.waves
                && unit.team == context.state.rules.default_team
                && context
                    .closest_spawner(unit.x, unit.y)
                    .is_some_and(|spawn| {
                        unit.within(
                            spawn.x,
                            spawn.y,
                            context.state.rules.drop_zone_radius + 120.0,
                        )
                    }));
            if do_move {
                self.base.pathfind(
                    unit,
                    definition,
                    context,
                    crate::ai::pathfinder::FIELD_CORE,
                    true,
                    false,
                );
            }
        }
        unit.control_weapons(rotate, shoot, definition);
        self.base.face_target(unit, definition, context);
    }
}
