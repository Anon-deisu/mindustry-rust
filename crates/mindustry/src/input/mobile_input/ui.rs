// Source: core/src/mindustry/input/MobileInput.java (buildPlacementUI/buildUI)
use super::MobileInput;
use crate::{
    arc::{graphics::Color, math::Mat, settings::Settings},
    core::World,
    entities::{UnitWorld, comp::Player},
    game::SchematicHandle,
    graphics::{
        Layer,
        draw::{DrawList, FontKind, align},
    },
    input::PlaceMode,
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
    },
    world::{TILE_SIZE, build::BuildEnvironment},
};
use std::io;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MobileUiAction {
    Break,
    Diagonal,
    RotateOrSchematic,
    Confirm,
    Cancel,
    Pause,
    Queue,
    Command,
    Save,
    CancelSchematic,
    FlipX,
    FlipY,
    RotateSchematic,
}

/// Active native scene geometry, in bottom-left UI coordinates.
pub struct MobileUiView {
    pub scale: f32,
    pub placement_origin: [f32; 2],
    /// PlacementFragment inputTable is hidden with the HUD or command table.
    pub placement_visible: bool,
    pub margin_bottom: f32,
    pub console_shown: bool,
    pub logic_hide_hud: bool,
    pub editor_blocks_shown: bool,
    pub editor: bool,
    /// Actual Fonts.getGlyph imageSize, already converted to screen units.
    pub command_icon_size: f32,
    pub queue_icon_size: f32,
}
struct Button {
    action: MobileUiAction,
    bounds: Bounds,
    icon: &'static str,
    label: Option<&'static str>,
    checked: bool,
    disabled: bool,
    style: &'static str,
    rotation: f32,
    flip: bool,
}
impl MobileInput {
    pub fn show_cancel(
        &self,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        console_shown: bool,
    ) -> bool {
        !player.dead(world, units)
            && (player.unit(world, units).unwrap().is_building()
                || self.handler.block.is_some()
                || self.mode == PlaceMode::Breaking
                || !self.handler.select_plans.is_empty())
            && !self.has_schematic()
            && !console_shown
    }
    fn ui_buttons(
        &self,
        view: &MobileUiView,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        settings: &Settings,
    ) -> Vec<Button> {
        use MobileUiAction::*;
        let s = view.scale;
        let dead = player.dead(world, units);
        let arrow = self
            .handler
            .block
            .as_ref()
            .is_some_and(|b| world.resolve_block(b).rotate);
        let mut result = Vec::new();
        let mut add = |action, bounds, icon, label, checked, disabled, style, rotation, flip| {
            result.push(Button {
                action,
                bounds,
                icon,
                label,
                checked,
                disabled,
                style,
                rotation,
                flip,
            })
        };
        if view.placement_visible {
            for (index, action, icon, checked) in [
                (0, Break, "hammer", self.mode == PlaceMode::Breaking),
                (1, Diagonal, "diagonal", settings.get_bool("swapdiagonal")),
                (
                    2,
                    RotateOrSchematic,
                    if arrow { "right" } else { "copy" },
                    !arrow && self.schematic_mode,
                ),
            ] {
                add(
                    action,
                    Bounds::new(
                        view.placement_origin[0] + index as f32 * 48.0 * s,
                        view.placement_origin[1],
                        48.0 * s,
                        48.0 * s,
                    ),
                    icon,
                    None,
                    checked,
                    false,
                    "clearNoneTogglei",
                    if action == RotateOrSchematic && arrow {
                        self.handler.rotation as f32 * 90.0
                    } else {
                        0.0
                    },
                    false,
                );
            }
            if !self.handler.select_plans.is_empty() || self.schematic_mode || self.rebuild_mode {
                add(
                    Confirm,
                    Bounds::new(
                        view.placement_origin[0] + 144.0 * s,
                        view.placement_origin[1],
                        48.0 * s,
                        48.0 * s,
                    ),
                    if self.schematic_mode || self.rebuild_mode {
                        "wrench"
                    } else {
                        "ok"
                    },
                    None,
                    self.rebuild_mode,
                    dead,
                    "clearNoneTogglei",
                    0.0,
                    false,
                );
            }
        }
        let cancel = self.show_cancel(player, world, units, view.console_shown);
        if cancel {
            add(
                Cancel,
                Bounds::new(0.0, view.margin_bottom, 77.5 * s, 50.0 * s),
                "cancel",
                None,
                false,
                false,
                "cleari",
                0.0,
                false,
            );
            add(
                Pause,
                Bounds::new(77.5 * s, view.margin_bottom, 77.5 * s, 50.0 * s),
                if self.handler.is_building {
                    "pause"
                } else {
                    "play"
                },
                None,
                !self.handler.is_building,
                false,
                "clearTogglei",
                0.0,
                false,
            );
        }
        if !self.has_schematic()
            && !view.console_shown
            && !(view.editor && view.editor_blocks_shown)
        {
            let bottom = view.margin_bottom + if cancel { 50.0 * s } else { 0.0 };
            // Invisible Table children still retain their cells.
            if !view.logic_hide_hud {
                add(
                    Command,
                    Bounds::new(0.0, bottom, 155.0 * s, 48.0 * s),
                    "units",
                    Some("@command"),
                    self.handler.command_mode,
                    false,
                    "clearTogglet",
                    0.0,
                    false,
                );
            }
            if self.handler.command_mode {
                add(
                    Queue,
                    Bounds::new(0.0, bottom + 48.0 * s, 155.0 * s, 48.0 * s),
                    "rightOpen",
                    Some("@command.queue"),
                    self.queue_command_mode,
                    false,
                    "clearTogglet",
                    0.0,
                    false,
                );
            }
        }
        if self.has_schematic() && !view.console_shown {
            for (action, x, y, icon, flip) in [
                (Save, 0.0, 100.0, "save", false),
                (CancelSchematic, 50.0, 100.0, "cancel", false),
                (FlipX, 0.0, 50.0, "flipX", false),
                (FlipY, 50.0, 50.0, "flipY", false),
                (RotateSchematic, 0.0, 0.0, "rotate", true),
            ] {
                add(
                    action,
                    Bounds::new(
                        (4.0 + x) * s,
                        view.margin_bottom + (4.0 + y) * s,
                        50.0 * s,
                        50.0 * s,
                    ),
                    icon,
                    None,
                    false,
                    action == Save
                        && self
                            .last_schematic
                            .as_ref()
                            .unwrap()
                            .borrow()
                            .file
                            .is_some(),
                    "clearNonei",
                    0.0,
                    flip,
                );
            }
        }
        result
    }
    /// Returns scene ownership and the action from a completed press/release.
    pub fn mobile_ui_input(
        &mut self,
        event: &UiInput,
        pointer: [f32; 2],
        view: &MobileUiView,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        settings: &Settings,
    ) -> (bool, Option<MobileUiAction>) {
        let buttons = self.ui_buttons(view, player, world, units, settings);
        let hit = buttons
            .iter()
            .find(|b| b.bounds.contains(pointer[0], pointer[1]));
        let before = self.ui_pressed;
        let activated = match event {
            UiInput::PointerDown => {
                self.ui_pressed = hit.filter(|b| !b.disabled).map(|b| b.action);
                None
            }
            UiInput::PointerUp => {
                self.ui_pressed = None;
                hit.filter(|b| !b.disabled && Some(b.action) == before)
                    .map(|b| b.action)
            }
            _ => None,
        };
        (before.is_some() || hit.is_some(), activated)
    }
    pub fn draw_mobile_ui(
        &self,
        list: &mut DrawList,
        pointer: [f32; 2],
        view: &MobileUiView,
        player: &Player,
        world: &World,
        units: &UnitWorld,
        settings: &Settings,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        list.reset();
        list.z = Layer::MAX;
        if self.has_schematic() && !view.console_shown {
            list.color = WHITE;
            list.nine_patch(
                "pane",
                [
                    0.0,
                    view.margin_bottom,
                    108.0 * view.scale,
                    158.0 * view.scale,
                ],
                view.scale,
            );
        }
        if !self.has_schematic()
            && !view.console_shown
            && !(view.editor && view.editor_blocks_shown)
            && view.margin_bottom > 0.0
        {
            list.color = Color::new(0.0, 0.0, 0.0, 0.6);
            list.rect(0.0, 0.0, 155.0 * view.scale, view.margin_bottom);
        }
        for button in self.ui_buttons(view, player, world, units, settings) {
            // Placement controls are children of PlacementFragment's pane;
            // left-side controls retain the independent MobileInput UI layer.
            list.z = match button.action {
                MobileUiAction::Break
                | MobileUiAction::Diagonal
                | MobileUiAction::RotateOrSchematic
                | MobileUiAction::Confirm => Layer::MAX + 1.0,
                _ => Layer::MAX,
            };
            let style = styles.get(button.style);
            let state = if button.disabled && style.drawable("disabled").is_some() {
                "disabled"
            } else if !button.disabled && self.ui_pressed == Some(button.action) {
                "down"
            } else if button.checked {
                "checked"
            } else if button.bounds.contains(pointer[0], pointer[1]) {
                "over"
            } else {
                "up"
            };
            if let Some(drawable) = style.drawable(state) {
                drawable.draw(list, button.bounds, view.scale, 1.0);
            }
            // clearNoneTogglei has no disabled image tint in the original style.
            list.color = if button.disabled && button.style == "clearNonei" {
                Color::GRAY
            } else {
                WHITE
            };
            let center = [
                button.bounds.x + button.bounds.width / 2.0,
                button.bounds.y + button.bounds.height / 2.0,
            ];
            let icon = crate::ui::fonts::icon_code(button.icon).unwrap();
            if let Some(label) = button.label {
                let icon_width = if button.action == MobileUiAction::Command {
                    view.command_icon_size
                } else {
                    view.queue_icon_size
                };
                let left = button.bounds.x + 12.0 * view.scale;
                let text_left = left + icon_width;
                let text_width = button.bounds.width - 24.0 * view.scale - icon_width;
                crate::ui::icon_draw::centered(list, icon, [left + icon_width / 2.0, center[1]]);
                list.text_wrapped(
                    bundle.resolve(label),
                    [text_left + text_width / 2.0, center[1]],
                    text_width,
                    view.scale,
                    align::CENTER,
                    FontKind::Default,
                );
            } else {
                let mut transform = Mat::new();
                transform.translate(center[0], center[1]);
                transform.rotate(button.rotation);
                if button.flip {
                    transform.scale(-1.0, 1.0);
                }
                list.push_transform(transform);
                crate::ui::icon_draw::centered(list, icon, [0.0, 0.0]);
                list.pop_transform();
            }
        }
        list.reset();
    }
    /// A Save return opens the existing schematic-save UI on the retained handle.
    pub fn apply_mobile_ui_action(
        &mut self,
        action: MobileUiAction,
        player: &Player,
        world: &mut World,
        units: &mut UnitWorld,
        environment: &BuildEnvironment<'_>,
        settings: &mut Settings,
    ) -> io::Result<Option<SchematicHandle>> {
        use MobileUiAction::*;
        match action {
            Break => {
                self.mode = if self.mode == PlaceMode::Breaking {
                    if self.handler.block.is_none() {
                        PlaceMode::None
                    } else {
                        PlaceMode::Placing
                    }
                } else {
                    PlaceMode::Breaking
                };
                self.last_block = self.handler.block.clone();
            }
            Diagonal => settings.toggle("swapdiagonal"),
            RotateOrSchematic => {
                if self
                    .handler
                    .block
                    .as_ref()
                    .is_some_and(|b| world.resolve_block(b).rotate)
                {
                    self.handler.rotation = (self.handler.rotation + 1).rem_euclid(4);
                } else {
                    self.schematic_mode = !self.schematic_mode;
                    if self.schematic_mode {
                        self.handler.block = None;
                        self.mode = PlaceMode::None;
                    } else {
                        self.rebuild_mode = false;
                    }
                }
            }
            Confirm => {
                if self.schematic_mode {
                    self.rebuild_mode = !self.rebuild_mode;
                } else if !player.dead(world, units) {
                    for reference in self.handler.select_plans.clone() {
                        let plan = reference.borrow();
                        if plan.tile(world).is_none() {
                            continue;
                        }
                        if plan.breaking {
                            self.handler.break_block(
                                plan.x,
                                plan.y,
                                player,
                                world,
                                units,
                                environment,
                            );
                        } else {
                            let block = plan.block.as_ref().unwrap();
                            let size = world.resolve_block(block).size;
                            if self.handler.valid_place(
                                &environment.context(world, units),
                                player,
                                plan.x,
                                plan.y,
                                block,
                                plan.rotation,
                                true,
                            ) {
                                let other = self
                                    .handler
                                    .plan_at(player, units, world, plan.x, plan.y, size)
                                    .cloned();
                                let replace = other.as_ref().is_some_and(|p| {
                                    let p = p.borrow();
                                    !p.breaking
                                        && p.x == plan.x
                                        && p.y == plan.y
                                        && world.resolve_block(p.block.as_ref().unwrap()).size
                                            == size
                                });
                                if other.is_none() || replace {
                                    let copy = plan.copy();
                                    let unit_ref = player.unit.as_ref().unwrap();
                                    units.with_unit_ref_mut_access(
                                        world,
                                        unit_ref,
                                        |unit, world, units| {
                                            if let Some(other) = &other {
                                                unit.plans.retain(|p| !p.ptr_eq(other));
                                            }
                                            let definition =
                                                units.resolve_unit_type(unit.type_ref());
                                            unit.add_build(copy, true, definition, world);
                                        },
                                    );
                                }
                            }
                            self.handler.rotation = plan.rotation;
                        }
                    }
                    self.removals.extend(
                        self.handler
                            .select_plans
                            .iter()
                            .filter(|p| !p.borrow().breaking)
                            .cloned(),
                    );
                    self.handler.select_plans.clear();
                    self.selecting = false;
                }
            }
            Cancel => {
                if !player.dead(world, units) {
                    player.unit_mut(world, units).unwrap().clear_building();
                }
                self.handler.select_plans.clear();
                self.mode = PlaceMode::None;
                self.handler.block = None;
            }
            Pause => self.handler.is_building = !self.handler.is_building,
            Queue => self.queue_command_mode = !self.queue_command_mode,
            Command => {
                self.handler.command_mode = !self.handler.command_mode;
                if self.handler.command_mode {
                    self.handler.block = None;
                    self.rebuild_mode = false;
                    self.mode = PlaceMode::None;
                }
            }
            Save => return Ok(self.last_schematic.clone()),
            CancelSchematic => {
                self.handler.select_plans.clear();
                self.last_schematic = None;
            }
            FlipX => self.flip_plans(world, true)?,
            FlipY => self.flip_plans(world, false)?,
            RotateSchematic => self.rotate_plans(world, 1)?,
        }
        Ok(None)
    }
    pub fn rotate_plans(&mut self, world: &World, direction: i32) -> io::Result<()> {
        let origin = self.schematic_origin(world);
        for reference in &self.handler.select_plans {
            let mut plan = reference.borrow_mut();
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
                (plan.x - origin.0) as f32 * TILE_SIZE + block.offset,
                (plan.y - origin.1) as f32 * TILE_SIZE + block.offset,
            );
            let (x, y) = if direction >= 0 { (-y, x) } else { (y, -x) };
            plan.x = World::to_tile(x - block.offset) + origin.0;
            plan.y = World::to_tile(y - block.offset) + origin.1;
            plan.rotation = if !block.rotate && block.lock_rotation {
                0
            } else {
                (plan.rotation + direction).rem_euclid(4)
            };
        }
        Ok(())
    }
    pub fn flip_plans(&mut self, world: &World, x_axis: bool) -> io::Result<()> {
        let origin = self.schematic_origin(world);
        let origin = if x_axis { origin.0 } else { origin.1 } as f32 * TILE_SIZE;
        for reference in &self.handler.select_plans {
            let mut plan = reference.borrow_mut();
            if plan.breaking {
                continue;
            }
            let block = world.resolve_block(plan.block.as_ref().unwrap());
            let value = if x_axis { plan.x } else { plan.y } as f32 * TILE_SIZE;
            let position =
                ((-(value - origin + block.offset) + origin - block.offset) / TILE_SIZE) as i32;
            if x_axis {
                plan.x = position
            } else {
                plan.y = position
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
}
fn transform_config(
    world: &World,
    block: &crate::ctype::ContentRef,
    config: &crate::io::type_io::Object,
    transform: &mut dyn FnMut(&mut crate::arc::math::geom::Point2),
) -> io::Result<crate::io::type_io::Object> {
    if world.resolve_block(block).subclass.as_deref() == Some("LogicBlock") {
        crate::world::blocks::logic::LogicBlock::point_config(config, transform)
            .map_err(io::Error::other)
    } else {
        Ok(config.clone())
    }
}
