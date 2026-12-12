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

    // Vars.maxSchematicSize limits the distance between desktop selection endpoints.
    pub(super) const SCHEMATIC_SELECTION_LIMIT: i32 = 64;

    /// DesktopInput.drawTop / InputHandler.drawSelection, before camera projection.
    pub fn draw_schematic_selection(
        &self, world: &World, input: &super::InputState, bindings: &super::KeyBindings,
        cursor: Vec2, camera_scale: f32, draw: &mut crate::graphics::DrawList,
    ) {
        use crate::{content::Blocks, graphics::{Layer, Pal, draw::{FontKind, align}}};

        if self.mode == PlaceMode::Breaking || self.schem_x == -1 || self.schem_y == -1
            || !input.down(bindings, super::Binding::SchematicSelect)
        {
            return;
        }
        let (x, y) = self.handler.tile_position(world, cursor.x, cursor.y, false);
        let area = Placement::normalize_draw_area(
            world.resolve_block(&world.block_ref(Blocks::AIR)),
            self.schem_x, self.schem_y, x, y, false, Self::SCHEMATIC_SELECTION_LIMIT, 1.0,
        );
        let (w, h) = (area.x2 - area.x, area.y2 - area.y);
        let z = draw.z;
        draw.reset();
        draw.z = Layer::OVERLAY_UI;
        // Arc Lines.rect draws its four strips inside the normalized bounds.
        for (y, color) in [(area.y - 1.0, Pal::ACCENT_BACK), (area.y, Pal::ACCENT)] {
            draw.color = color;
            draw.rect(area.x, y, w, 2.0);
            draw.rect(area.x, y + h, w, -2.0);
            draw.rect(area.x2, y, -2.0, h);
            draw.rect(area.x, y, 2.0, h);
        }

        let (width, height) = ((w / TILE_SIZE) as i32, (h / TILE_SIZE) as i32);
        let offset = 5.0 / camera_scale * TILE_SIZE;
        let ints = draw.text_integer_positions;
        draw.z = Layer::END_PIXELED;
        draw.text_integer_positions = false;
        draw.text(format!("{width}x{height} ({})", width * height), [
            cursor.x + if cursor.x > self.schem_x as f32 * TILE_SIZE { offset } else { -offset },
            cursor.y + if cursor.y > self.schem_y as f32 * TILE_SIZE { offset } else { -offset },
        ], 1.0 / camera_scale, 0.0, align::LEFT | align::TOP, FontKind::Outline);
        draw.text_integer_positions = ints;
        draw.z = z;
        draw.reset();
    }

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
        self.schematic_save_pressed = false;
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
            &environment.state.rules.borrow(),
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
            units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                let definition = units.resolve_unit_type(unit.type_ref());
                unit.add_build(plan, false, definition, world);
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
            Self::SCHEMATIC_SELECTION_LIMIT,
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
                units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.add_build(plan, true, definition, world);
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
                    || environment.state.rules.borrow().editor
                    || player.team == DERELICT
                    || building.team != DERELICT
                {
                    continue;
                }
                let block = world.resolve_block(&building.block);
                if !block.unlocked_now_rules(
                    environment.state.is_campaign(),
                    network_client,
                    &environment.state.rules.borrow().researched,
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
                units.with_unit_ref_mut_access(world, reference, |unit, world, units| {
                    let definition = units.resolve_unit_type(unit.type_ref());
                    unit.add_build(plan, true, definition, world);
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

// Source: core/src/mindustry/input/DesktopInput.java (buildUI schematic controls).
struct SchematicControlsLayout {
    panel: crate::ui::element::Bounds,
    button: crate::ui::element::Bounds,
    hint: crate::ui::element::Bounds,
    text: String,
}

impl DesktopInput {
    pub fn schematic_controls_visible(&self, hud_shown: bool) -> bool {
        hud_shown && self.last_schematic.is_some() && !self.handler.select_plans.is_empty()
    }

    fn schematic_controls_layout(
        width: f32, scale: f32, bindings: &super::KeyBindings, bundle: &crate::ui::Bundle,
        metrics: &impl crate::ui::element::TextMetrics,
    ) -> SchematicControlsLayout {
        use crate::{graphics::draw::FontKind, ui::element::Bounds};
        let key_name = |binding| match bindings.get(binding) {
            super::BindingValue::Key(key) => key.display_name().to_owned(),
            super::BindingValue::Axis(min, max) => format!("{} / {}", min.display_name(), max.display_name()),
        };
        let x = key_name(super::Binding::SchematicFlipX);
        let y = key_name(super::Binding::SchematicFlipY);
        let text = bundle.format("schematic.flip", &[&x, &y]);
        let hint_width = metrics.width(&text, FontKind::Outline, scale);
        // TextMetrics.wrapped_height returns GlyphLayout.height - 2 * descent,
        // exactly Label.getPrefHeight. Infinite width preserves explicit line
        // breaks without wrapping this source label.
        let hint_height = metrics.wrapped_height(&text, FontKind::Outline, scale, f32::INFINITY);
        let margin = 6.0 * scale;
        let panel_width = hint_width.max(250.0 * scale) + margin * 2.0;
        let panel = Bounds::new((width - panel_width) / 2.0, 0.0,
            panel_width, hint_height + 50.0 * scale + margin * 2.0);
        SchematicControlsLayout {
            panel,
            button: Bounds::new(panel.x + margin, margin, 250.0 * scale, 50.0 * scale),
            hint: Bounds::new(panel.x + margin, margin + 50.0 * scale, hint_width, hint_height),
            text,
        }
    }

    pub fn schematic_controls_has_mouse(
        &self, pointer: [f32; 2], width: f32, scale: f32, hud_shown: bool,
        bindings: &super::KeyBindings, bundle: &crate::ui::Bundle,
        metrics: &impl crate::ui::element::TextMetrics,
    ) -> bool {
        if !self.schematic_controls_visible(hud_shown) { return false; }
        Self::schematic_controls_layout(width, scale, bindings, bundle, metrics)
            .panel.contains(pointer[0], pointer[1])
    }

    /// Returns scene ownership and whether this completed the save button click.
    pub fn schematic_controls_input(
        &mut self, event: &crate::ui::UiInput, pointer: [f32; 2], width: f32, scale: f32,
        hud_shown: bool, bindings: &super::KeyBindings, bundle: &crate::ui::Bundle,
        metrics: &impl crate::ui::element::TextMetrics,
    ) -> (bool, bool) {
        use crate::ui::UiInput;
        if !self.schematic_controls_visible(hud_shown) {
            self.schematic_save_pressed = false;
            return (false, false);
        }
        let layout = Self::schematic_controls_layout(width, scale, bindings, bundle, metrics);
        let over = layout.button.contains(pointer[0], pointer[1]);
        let enabled = self.last_schematic.as_ref().unwrap().borrow().file.is_none();
        let had_focus = self.schematic_save_pressed;
        let activate = match event {
            UiInput::PointerDown => { self.schematic_save_pressed = over && enabled; false }
            UiInput::PointerUp => {
                self.schematic_save_pressed = false;
                had_focus && over && enabled
            }
            _ => false,
        };
        (had_focus || layout.panel.contains(pointer[0], pointer[1]), activate)
    }

    pub fn draw_schematic_controls(
        &self, list: &mut crate::graphics::draw::DrawList, width: f32, scale: f32,
        pointer: [f32; 2], hud_shown: bool, hints: bool, bindings: &super::KeyBindings,
        bundle: &crate::ui::Bundle, styles: &crate::ui::Styles,
        metrics: &impl crate::ui::element::TextMetrics,
    ) {
        use crate::{arc::graphics::Color, graphics::{Layer, draw::{FontKind, align}}, ui::element::WHITE};
        if !self.schematic_controls_visible(hud_shown) { return; }
        let layout = Self::schematic_controls_layout(width, scale, bindings, bundle, metrics);
        list.reset();
        list.z = Layer::MAX;
        list.color = Color::new(0.0, 0.0, 0.0, 0.6);
        list.rect(layout.panel.x, layout.panel.y, layout.panel.width, layout.panel.height);
        let bounds = layout.button;
        let enabled = self.last_schematic.as_ref().unwrap().borrow().file.is_none();
        let over = bounds.contains(pointer[0], pointer[1]);
        let state = if !enabled { "disabled" } else if self.schematic_save_pressed { "down" }
            else if over { "over" } else { "up" };
        styles.get("defaultt").drawable(state).unwrap().draw(list, bounds, scale, 1.0);
        list.color = if enabled { WHITE } else { Color::GRAY };
        crate::ui::icon_draw::centered_font(list, crate::ui::fonts::icon_code("save").unwrap(),
            crate::ui::fonts::icon_font("save"), [bounds.x + 26.0 * scale, bounds.y + bounds.height / 2.0]);
        list.text(bundle.resolve("@schematic.add"), [bounds.x + bounds.width / 2.0 + 14.0 * scale, bounds.y + bounds.height / 2.0],
            scale, 0.0, align::CENTER, FontKind::Default);
        // Label.visible controls drawing only: its measured row remains in the
        // original Table layout even when the hints setting hides this label.
        if hints {
            list.color = WHITE;
            list.text(&layout.text, [layout.hint.x, layout.hint.y + layout.hint.height / 2.0],
                scale, 0.0, align::LEFT, FontKind::Outline);
        }
    }
}
