// Source: core/src/mindustry/entities/comp/BuilderComp.java (drawBuilding/drawPlan)
// Source: core/src/mindustry/input/InputHandler.java (allPlans/planMatches/drawBreaking)
use crate::renderer::Renderer;
use mindustry::{
    EntityId,
    arc::{graphics::Color, math::Mathf},
    core::Logic,
    game::Team,
    graphics::{
        DrawList, Drawf, Layer, Pal,
        draw::RegionSource,
        schematic_renderer::{PlanRenderOptions, PlanRenderer},
    },
    input::InputHandler,
    world::build::{Build, BuildEnvironment},
};
use std::error::Error;

/// The world/payload passes retained the canonical unit and their original
/// insertion positions. Resolve plans against this frame's real input and
/// place the resulting commands back before each builder's beam submission.
pub fn draw_building_plans(
    logic: &Logic,
    input: &InputHandler,
    player_id: EntityId,
    renderer: &mut Renderer,
    options: PlanRenderOptions,
    draw: &mut DrawList,
) -> Result<Vec<String>, Box<dyn Error>> {
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state,
        fog: &logic.fog,
        visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: mindustry::content::Planets::SUN,
    };
    let world = &logic.world;
    let units = &logic.units;
    let player = logic.players.player(player_id);
    let mut textures = Vec::new();
    let mut inserted = 0;
    for request in std::mem::take(&mut draw.builder_plans) {
        let unit = units.resolve_ref(world, &request.unit, None);
        let definition = units.unit_type(unit.type_id);
        if logic.state.is_paused()
            || unit.local
            || !unit.actively_building(
                definition,
                world,
                &logic.state.rules,
                logic.state.is_editor(),
            )
            || Team::get(unit.team as i32)
                .core(&logic.state.teams, world, units)
                .is_none()
        {
            continue;
        }
        let current = unit.plans.front().unwrap();
        {
            let plan = current.borrow();
            let Some(tile) = plan.tile(world) else {
                continue;
            };
            if world.resolve_block(&tile.block).subclass.as_deref() == Some("ConstructBlock")
                || !unit.within(
                    plan.draw_x(world),
                    plan.draw_y(world),
                    if logic.state.rules.infinite_resources {
                        f32::MAX
                    } else {
                        definition.build_range
                    },
                )
            {
                continue;
            }
        }
        current.borrow_mut().anim_scale = 1.0;
        // QueryEachable queries the player's plans, the current placement line,
        // then selected plans. Every entry borrows its original BuildPlanRef.
        let player_plans = if player.dead(world, units) {
            None
        } else {
            Some(&player.unit(world, units).unwrap().plans)
        };
        let all_guards: Vec<_> = player_plans
            .into_iter()
            .flat_map(|plans| plans.iter())
            .chain(input.line_plans.iter())
            .chain(input.select_plans.iter())
            .map(|plan| plan.borrow())
            .collect();
        let all_plans: Vec<_> = all_guards.iter().map(|plan| &**plan).collect();
        let own_guards: Vec<_> = unit.plans.iter().map(|plan| plan.borrow()).collect();
        let own_plans: Vec<_> = own_guards.iter().map(|plan| &**plan).collect();
        let plan = current.borrow();
        let mut commands = request.draw_list();
        commands.z = Layer::PLANS - 1.0;
        let namespace = format!("builder-plan-{}", request.unit.id());
        let mut plans = PlanRenderer::new(world, units, renderer, options, &namespace);
        if plan.breaking {
            let block = world.resolve_block(&plan.tile(world).unwrap().block);
            Drawf::selected(
                &mut commands,
                plan.x,
                plan.y,
                block.size,
                block.offset,
                Pal::REMOVE,
                &renderer.region("block-select"),
            );
        } else {
            let matches = plan
                .build(world)
                .and_then(|building| world.construction.states.get(&building.id))
                .is_some_and(|state| Some(&state.current) == plan.block.as_ref());
            let valid = Build::valid_place(
                &environment.context(world, units),
                plan.block.as_ref().unwrap(),
                unit.team,
                plan.x,
                plan.y,
                plan.rotation,
                true,
                true,
            ) || matches;
            plans.draw_plan(
                &plan,
                &all_plans,
                valid,
                0.5,
                logic.time.global_time,
                &mut commands,
            );
            commands.reset();
            commands.mix = Color::WHITE;
            commands.mix.a = 0.24 + Mathf::absin(logic.time.global_time, 6.0, 0.28);
            commands.color.a = 0.5;
            plans.draw_plan_config_top(&plan, &own_plans, &mut commands);
        }
        let images = std::mem::take(&mut plans.textures);
        drop(plans);
        for texture in images {
            renderer.upload_logic_pixels(&texture.region, &texture.image)?;
            textures.push(texture.region);
        }
        let at = request.command_index + inserted;
        inserted += commands.commands.len();
        draw.commands.splice(at..at, commands.commands);
    }
    Ok(textures)
}
