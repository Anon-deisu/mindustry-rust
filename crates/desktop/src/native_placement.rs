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
        DrawList, FontKind, Layer, Viewport,
        block_placement::BlockPlacement,
        draw::align,
        schematic_renderer::{PlanRenderOptions, PlanRenderer},
    },
    input::{Binding, BindingValue, DesktopInput, InputHandler, MobileInput},
    net::net::now_millis,
    ui::{
        Ui, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        icon_draw,
    },
    world::build::BuildEnvironment,
};
use std::error::Error;

// Source: core/src/mindustry/input/DesktopInput.java (showHint, buildUI)
// Source: core/src/mindustry/input/InputHandler.java (showSchematicSave)
#[derive(Default)]
pub(super) struct DesktopControls {
    hint: String,
    hint_alpha: f32,
    hint_bounds: Bounds,
    flip_bounds: Bounds,
    save_bounds: Bounds,
    save_enabled: bool,
    pressed: bool,
}

impl DesktopControls {
    pub(super) fn has_mouse(&self, [x, y]: [f32; 2]) -> bool {
        self.pressed
            || self.hint_bounds.contains(x, y)
            || self.flip_bounds.contains(x, y)
            || self.save_bounds.contains(x, y)
    }

    pub(super) fn consumes_pointer_down(&self, [x, y]: [f32; 2]) -> bool {
        self.save_bounds.contains(x, y)
    }

    pub(super) fn cancel_pointer(&mut self) {
        self.pressed = false;
    }
}

impl super::Application {
    pub(super) fn input_desktop_controls(&mut self, event: &UiInput) -> bool {
        let controls = &mut self.desktop_controls;
        let on_button = controls.consumes_pointer_down(self.input.pointer);
        match event {
            UiInput::PointerDown => {
                controls.pressed = on_button;
                on_button
            }
            UiInput::PointerUp if controls.pressed => {
                controls.pressed = false;
                if on_button && controls.save_enabled
                    && let Some(last) = &self.desktop_input.last_schematic
                {
                    self.ui.menus.schematic_name(last);
                }
                true
            }
            _ => false,
        }
    }

    pub(super) fn draw_desktop_controls(&mut self, delta_ticks: f32) {
        let controls = &mut self.desktop_controls;
        if self.mobile_input.is_some() {
            *controls = DesktopControls::default();
            return;
        }
        let desktop = &self.desktop_input;
        let player = self.logic.players.player(self.local_player_id);
        let world = &self.logic.world;
        let units = &self.logic.units;
        let hints = self.ui.settings.settings.get_bool_or("hints", true);
        let auto_pause = self.ui.settings.settings.get_bool("buildautopause");
        let building = desktop.handler.is_building;
        let shown = self.ui.hud.shown();
        let selected = !desktop.handler.select_plans.is_empty();
        let bundle = &self.ui.bundle;
        let key = |binding| match self.bindings.get(binding) {
            BindingValue::Key(key) => key.display_name(),
            BindingValue::Axis(_, _) => unreachable!("desktop hints use single-key bindings"),
        };
        let show_hint = shown && hints && !selected && !player.dead(world, units) && {
            let unit = player.unit(world, units).unwrap();
            !building && !auto_pause || unit.is_building() || !unit.spawned_by_core
        };
        if show_hint {
            let unit = player.unit(world, units).unwrap();
            let mut lines = Vec::new();
            if !building && !auto_pause && !unit.is_building() {
                lines.push(bundle.format("enablebuilding", &[key(Binding::PauseBuilding)]));
            } else if unit.is_building() {
                lines.push(bundle.format(
                    if building {
                        "pausebuilding"
                    } else {
                        "resumebuilding"
                    },
                    &[key(Binding::PauseBuilding)],
                ));
                lines.push(bundle.format("cancelbuilding", &[key(Binding::ClearBuilding)]));
                lines.push(bundle.format("selectschematic", &[key(Binding::SchematicSelect)]));
            }
            if !unit.spawned_by_core {
                lines.push(bundle.format("respawn", &[key(Binding::Respawn)]));
            }
            controls.hint = lines.join("\n");
        }
        controls.hint_alpha = mindustry::arc::math::Mathf::lerp_delta(
            controls.hint_alpha,
            if show_hint { 1.0 } else { 0.0 },
            0.15,
            delta_ticks,
        );
        let native = self.native.as_ref().unwrap();
        let metrics = native.renderer.font_metrics();
        let scale = native.window.scale_factor() as f32 * self.ui_scale;
        let platform = self.ui.menu.platform;
        let center = (native.window.inner_size().width as f32 + platform.margin_left
            - platform.margin_right)
            / 2.0;
        let bottom = platform.margin_bottom;
        let list = &mut self.draw_list;
        list.z = Layer::MAX + 1.0;
        list.reset();
        let styles = &self.ui.styles;
        if controls.hint_alpha > 0.001 {
            let text = &controls.hint;
            let width = metrics.width(text, FontKind::Outline, scale);
            let height = metrics.wrapped_height(text, FontKind::Outline, scale, width + 1.0);
            let pad = 10.0 * scale;
            let x = center - width / 2.0;
            controls.hint_bounds = Bounds::new(x, bottom + pad, width, height);
            styles.drawables["black6"].draw(
                list,
                Bounds::new(x - pad, bottom, width + pad * 2.0, height + pad * 2.0),
                scale,
                controls.hint_alpha,
            );
            list.color = WHITE;
            list.color.a = controls.hint_alpha;
            list.text(
                text.as_str(),
                [x, bottom + pad + height / 2.0],
                scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
            list.reset();
        } else {
            controls.hint_bounds = Bounds::default();
        }

        let Some(last) = desktop
            .last_schematic
            .as_ref()
            .filter(|_| shown && selected)
        else {
            controls.pressed = false;
            controls.save_bounds = Bounds::default();
            controls.flip_bounds = Bounds::default();
            return;
        };
        let flip = bundle.format(
            "schematic.flip",
            &[key(Binding::SchematicFlipX), key(Binding::SchematicFlipY)],
        );
        let label_width = metrics.width(&flip, FontKind::Outline, scale);
        let label_height = TextMetrics::line_height(metrics, FontKind::Outline, scale);
        let width = (250.0 * scale).max(label_width);
        let pad = 6.0 * scale;
        let x = center - width / 2.0;
        let y = bottom + pad;
        let button = Bounds::new(x, y, 250.0 * scale, 50.0 * scale);
        controls.save_bounds = button;
        controls.save_enabled = last.borrow().file.is_none();
        styles.drawables["black6"].draw(
            list,
            Bounds::new(
                x - pad,
                bottom,
                width + 2.0 * pad,
                label_height + button.height + 2.0 * pad,
            ),
            scale,
            1.0,
        );
        if hints {
            controls.flip_bounds = Bounds::new(x, y + button.height, label_width, label_height);
            list.color = WHITE;
            list.text(
                flip,
                [x, y + button.height + label_height / 2.0],
                scale,
                0.0,
                align::LEFT,
                FontKind::Outline,
            );
        } else {
            controls.flip_bounds = Bounds::default();
        }
        let style = styles.get("defaultt");
        let over = controls.consumes_pointer_down(self.input.pointer);
        let state = if !controls.save_enabled {
            "disabled"
        } else if controls.pressed && over {
            "down"
        } else if over {
            "over"
        } else {
            "up"
        };
        style
            .drawable(state)
            .unwrap()
            .draw(list, button, scale, 1.0);
        let text = bundle.resolve("@schematic.add");
        let icon = icon_code("save").unwrap();
        let text_width = metrics.width(text, FontKind::Default, scale);
        let icon_width = metrics.width(&icon.to_string(), FontKind::Icon, scale);
        let cx = button.x + button.width / 2.0;
        let cy = button.y + button.height / 2.0;
        let gap = 4.0 * scale;
        list.color = style
            .color(if controls.save_enabled {
                "fontColor"
            } else {
                "disabledFontColor"
            })
            .unwrap();
        icon_draw::centered(list, icon, [cx - (text_width + gap) / 2.0, cy]);
        list.text(
            text,
            [cx + (icon_width + gap) / 2.0, cy],
            scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}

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
    let mut plans = PlanRenderer::new(world, &access, renderer, options, "input-preview");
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
