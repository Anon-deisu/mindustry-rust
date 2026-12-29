// Source: core/src/mindustry/graphics/OverlayRenderer.java (drawBottom)
// Source: core/src/mindustry/input/InputHandler.java (drawOtherBuildPlans)
// Source: core/src/mindustry/input/DesktopInput.java (drawBottom)
// Source: core/src/mindustry/input/MobileInput.java (drawBottom, drawTop, drawOverSelect)
use crate::renderer::Renderer;
use mindustry::{
    EntityId,
    content::Planets,
    core::Logic,
    entities::{UnitCombatAccess, units::BuildPlan},
    graphics::{
        DrawList, FontKind, Viewport,
        block_placement::BlockPlacement,
        schematic_renderer::{PlanRenderOptions, PlanRenderer},
    },
    input::{DesktopInput, InputHandler, MobileInput},
    net::net::now_millis,
    ui::Ui,
    world::build::BuildEnvironment,
};
use std::error::Error;

pub fn draw_bottom(
    logic: &mut Logic,
    input: &DesktopInput,
    mobile: Option<&mut MobileInput>,
    camera_scale: f32,
    keys: &mindustry::input::InputState,
    bindings: &mindustry::input::KeyBindings,
    keyboard_focused: bool,
    player_id: EntityId,
    ui: &Ui,
    renderer: &mut Renderer,
    view: Viewport,
    options: PlanRenderOptions,
    pixelate: bool,
    ui_scale: f32,
    draw: &mut DrawList,
    textures: &mut Vec<String>,
) -> Result<(), Box<dyn Error>> {
    let visibility = logic.build_visibility();
    let environment = BuildEnvironment {
        state: &logic.state,
        fog: &logic.fog,
        visibility: &visibility,
        advanced_launch_pad_unlocked: logic.advanced_launch_pad_unlocked(),
        sun_id: Planets::SUN,
    };
    let world = &logic.world;
    let access = UnitCombatAccess::new(&mut logic.units);
    let context = environment.context(world, &access);
    let mut plans = PlanRenderer::new(world, renderer, options, "input-preview");
    let measure = |text: &str| {
        renderer
            .font_metrics()
            .glyph_layout_metrics(FontKind::Outline, text, 0.25 / ui_scale)
    };
    if ui
        .settings
        .settings
        .get_bool_or("showotherbuildplans", true)
    {
        let cursor = mobile
            .as_ref()
            .map_or(input.raw_cursor_world, |mobile| mobile.cursor_world);
        InputHandler::draw_other_build_plans(
            &context,
            &mut logic.players,
            player_id,
            view,
            cursor,
            &logic.time,
            now_millis(),
            &mut plans,
            draw,
            pixelate,
            measure,
        );
    }
    let player = logic.players.player(player_id);
    let draw_place = |plan: &BuildPlan, draw: &mut DrawList| {
        let selected = ui
            .config
            .is_shown()
            .then(|| ui.config.selected_reference())
            .flatten()
            .map(|reference| world.resolve_building_ref(&access, reference, None));
        BlockPlacement {
            world,
            block: world.resolve_block(plan.block.as_ref().unwrap()),
            x: plan.x,
            y: plan.y,
            rotation: plan.rotation,
            valid: plan.cached_valid,
            bundle: &ui.bundle,
            pixelate,
            measure: &measure,
        }
        .draw_place(
            &context,
            &access,
            player.team,
            selected,
            options,
            renderer,
            draw,
        );
    };
    if let Some(mobile) = mobile {
        mobile.draw_plans(
            &input.handler,
            &context,
            player,
            view,
            camera_scale,
            &logic.time,
            logic.network_client,
            &mut plans,
            draw,
            draw_place,
        );
    } else {
        input.draw_bottom(
            &context,
            player,
            view,
            logic.time.global_time,
            &mut plans,
            draw,
            draw_place,
        );
        input.draw_top(
            &context,
            player,
            keys,
            bindings,
            mindustry::arc::math::Vec2::new(input.raw_cursor_world.x, input.raw_cursor_world.y),
            camera_scale,
            keyboard_focused,
            logic.network_client,
            logic.time.global_time,
            &mut plans,
            draw,
        );
    }
    for texture in plans.textures {
        renderer.upload_logic_pixels(&texture.region, &texture.image)?;
        textures.push(texture.region);
    }
    Ok(())
}
