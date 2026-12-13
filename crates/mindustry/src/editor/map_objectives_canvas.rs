// Source: core/src/mindustry/editor/MapObjectivesCanvas.java
// Source: core/src/mindustry/editor/MapObjectivesDialog.java (rebuildObjectives/doInput)
use crate::{
    arc::math::{Mathf, geom::Rect},
    game::ObjectiveRef,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, Primitive, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
    },
};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

pub const OBJ_WIDTH: i32 = 5;
pub const OBJ_HEIGHT: i32 = 2;
pub const CANVAS_BOUNDS: i32 = 100;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CanvasCommand {
    Edit(ObjectiveRef),
    Delete(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Connector {
    objective: usize,
    find_parent: bool,
}
impl Connector {
    fn can_connect_to(self, other: Self) -> bool {
        self.find_parent != other.find_parent && self.objective != other.objective
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Body(usize),
    Edit(usize),
    Delete(usize),
    Connector(Connector),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CanvasButton {
    Left,
    Right,
    Middle,
}

struct Moving {
    objective: usize,
    previous: [i32; 2],
    position: [f32; 2],
}

struct ObjectiveTile {
    objective: ObjectiveRef,
    position: [f32; 2],
    layout: Option<TileLayout>,
}

#[derive(Clone, Copy)]
struct TileLayout {
    label: Bounds,
    buttons: [Bounds; 2],
}

/// Actor records retain the same canonical objective references as the editor
/// sequence. Their order and pixel positions are scene state, not another graph:
/// Mover.toFront changes actors but not MapObjectives order, and the same object
/// may have more than one actor when the source sequence contains aliases.
pub struct MapObjectivesCanvas {
    pub objectives: Vec<ObjectiveRef>,
    tiles: Vec<usize>,
    tile_objects: BTreeMap<usize, ObjectiveTile>,
    next_tile: usize,
    size: [f32; 2],
    scale: f32,
    mobile: bool,
    pan: [f32; 2],
    pointer: [f32; 2],
    pointer_covered: bool,
    pressed: Option<CanvasButton>,
    pressed_hit: Option<Hit>,
    visual_pressed: Option<Instant>,
    button_visual: BTreeMap<(usize, u8), Instant>,
    gesture_origin: [f32; 2],
    panned: bool,
    moving: Option<Moving>,
    connecting: Option<Connector>,
    query: Option<ObjectiveRef>,
    query_position: [i32; 2],
}

impl Default for MapObjectivesCanvas {
    fn default() -> Self {
        Self {
            objectives: Vec::new(),
            tiles: Vec::new(),
            tile_objects: BTreeMap::new(),
            next_tile: 0,
            size: [0.0; 2],
            scale: 1.0,
            mobile: false,
            pan: [0.0; 2],
            pointer: [0.0; 2],
            pointer_covered: false,
            pressed: None,
            pressed_hit: None,
            visual_pressed: None,
            button_visual: BTreeMap::new(),
            gesture_origin: [0.0; 2],
            panned: false,
            moving: None,
            connecting: None,
            query: None,
            query_position: [-OBJ_WIDTH, -OBJ_HEIGHT],
        }
    }
}

impl MapObjectivesCanvas {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.size = [width, height];
        if self.scale != scale {
            // Tile actors and the drag preview both use pixel coordinates.
            let ratio = scale / self.scale;
            for tile in self.tile_objects.values_mut() {
                tile.position = tile.position.map(|p| p * ratio);
            }
            if let Some(moving) = &mut self.moving {
                moving.position = moving.position.map(|p| p * ratio);
            }
            self.pan = self.pan.map(|p| p * ratio);
        }
        self.scale = scale;
    }

    pub fn set_mobile(&mut self, mobile: bool) {
        self.mobile = mobile;
    }

    pub(super) fn sync_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }

    pub(super) fn set_pointer_covered(&mut self, covered: bool) {
        self.pointer_covered = covered;
    }

    fn in_tap_square(&self) -> bool {
        (self.pointer[0] - self.gesture_origin[0]).abs() < 20.0
            && (self.pointer[1] - self.gesture_origin[1]).abs() < 20.0
    }

    pub(super) fn cancel_gesture(&mut self) {
        // A hidden dialog no longer receives the physical release. The tile
        // itself still has its committed position until Mover.touchUp.
        self.pressed = None;
        self.pressed_hit = None;
        self.moving = None;
        self.connecting = None;
        self.visual_pressed = None;
        self.button_visual.clear();
    }

    pub fn unit_size(&self) -> f32 {
        48.0 * self.scale
    }

    /// This is the source clearObjectives: clear the actors, query and pan, not
    /// the objective sequence. rebuildObjectives replaces the sequence itself.
    pub fn clear_objectives(&mut self) {
        self.stop_query();
        self.tiles.clear();
        self.pan = [0.0; 2];
        self.release_detached_tiles();
    }

    pub fn rebuild(&mut self, objectives: Vec<ObjectiveRef>) {
        self.clear_objectives();
        self.objectives = objectives;
        let legacy = self.objectives.iter().any(|o| {
            let o = o.borrow();
            o.editor_x == -999 || o.editor_y == -999
        });
        if legacy {
            // Preserve the original integer row count and one-cell Y step.
            // A failed placement does not advance the objective index.
            let width = OBJ_WIDTH + 2;
            let length = self.objectives.len() as i32 * width;
            let mut columns = self.objectives.len() as i32;
            let mut rows = 1;
            if length > CANVAS_BOUNDS {
                rows = length / CANVAS_BOUNDS;
                columns = CANVAS_BOUNDS / width;
            }
            let mut index = 0;
            'rows: for y in 0..rows {
                for x in 0..columns {
                    if self.valid_place(x * width, y, None) {
                        self.create_tile(x * width, y, self.objectives[index].clone());
                        index += 1;
                    }
                    if index >= self.objectives.len() {
                        break 'rows;
                    }
                }
            }
        } else {
            // force=true includes overlaps and positions outside canvas bounds.
            for index in 0..self.objectives.len() {
                let reference = self.objectives[index].clone();
                let [x, y] = {
                    let objective = reference.borrow();
                    [objective.editor_x, objective.editor_y]
                };
                self.create_tile(x, y, reference);
            }
        }
    }

    pub fn take(&mut self) -> Vec<ObjectiveRef> {
        self.clear_objectives();
        std::mem::take(&mut self.objectives)
    }

    pub fn query(&mut self, objective: ObjectiveRef) {
        self.stop_query();
        self.query = Some(objective);
    }

    pub fn stop_query(&mut self) {
        self.query = None;
    }

    pub fn is_querying(&self) -> bool {
        self.query.is_some()
    }

    pub fn place_query(&mut self) -> bool {
        let [x, y] = self.query_position;
        if self.query.is_some() && self.valid_place(x, y, None) {
            let objective = self.query.take().unwrap();
            self.create_tile(x, y, objective.clone());
            self.objectives.push(objective);
            true
        } else {
            false
        }
    }

    pub fn valid_place(&self, x: i32, y: i32, ignore: Option<usize>) -> bool {
        let mut area = Rect::new(x as f32, y as f32, OBJ_WIDTH as f32, OBJ_HEIGHT as f32);
        area.grow(-0.001);
        let bounds = Rect::new(-100.0, -100.0, 200.0, 200.0);
        if !bounds.contains_rect(area) {
            return false;
        }
        !self.tiles.iter().any(|&index| {
            let objective = self.tile_objects[&index].objective.borrow();
            Some(index) != ignore
                && Rect::new(
                    objective.editor_x as f32,
                    objective.editor_y as f32,
                    OBJ_WIDTH as f32,
                    OBJ_HEIGHT as f32,
                )
                .overlaps(area)
        })
    }

    /// The original keyboard copy uses dialog-local coordinates, not tilemap-
    /// local coordinates. In particular it does not subtract the current pan.
    pub fn copy_target(&self) -> Option<usize> {
        let [x, y] = self.keyboard_position();
        let mut area = Rect::new(x as f32, y as f32, 1.0, 1.0);
        area.grow(-0.001);
        self.objectives.iter().position(|reference| {
            let objective = reference.borrow();
            Rect::new(
                (objective.editor_x - 2) as f32,
                (objective.editor_y - 1) as f32,
                OBJ_WIDTH as f32,
                OBJ_HEIGHT as f32,
            )
            .overlaps(area)
        })
    }

    pub fn paste_at_pointer(&mut self, objective: ObjectiveRef) -> bool {
        let [x, y] = self.keyboard_position();
        if !self.valid_place(x, y, None) {
            return false;
        }
        self.create_tile(x, y, objective.clone());
        self.objectives.push(objective);
        true
    }

    pub fn remove_visible_tile(&mut self, index: usize) {
        if let Some(position) = self.tiles.iter().position(|&tile| tile == index) {
            self.tiles.remove(position);
            self.release_detached_tiles();
        }
    }

    /// ObjectiveTile.remove clears the removed object's own parents and removes
    /// only the first matching parent reference from each other objective.
    /// Remaining references keep the original removed body alive.
    pub fn delete(&mut self, index: usize) {
        if !self.tiles.contains(&index) {
            return;
        }
        let removed = self.tile_objects[&index].objective.clone();
        self.remove_visible_tile(index);
        removed.borrow_mut().parents.clear();
        let mut position = 0;
        while position < self.objectives.len() {
            if self.objectives[position] == removed {
                self.objectives.remove(position);
            } else {
                let mut objective = self.objectives[position].borrow_mut();
                if let Some(parent) = objective
                    .parents
                    .iter()
                    .position(|reference| *reference == removed)
                {
                    objective.parents.remove(parent);
                }
                position += 1;
            }
        }
    }

    fn create_tile(&mut self, x: i32, y: i32, objective: ObjectiveRef) {
        {
            let mut body = objective.borrow_mut();
            body.editor_x = x;
            body.editor_y = y;
        }
        let index = self.next_tile;
        self.next_tile += 1;
        self.tile_objects.insert(
            index,
            ObjectiveTile {
                objective,
                position: [x as f32 * self.unit_size(), y as f32 * self.unit_size()],
                layout: None,
            },
        );
        self.tiles.push(index);
    }

    fn release_detached_tiles(&mut self) {
        // clearChildren detaches actors, while Mover/Connector still hold their
        // original actors until the outstanding touch-focus callback completes.
        let moving = self.moving.as_ref().map(|moving| moving.objective);
        let connecting = self.connecting.map(|connecting| connecting.objective);
        self.tile_objects.retain(|index, _| {
            self.tiles.contains(index) || moving == Some(*index) || connecting == Some(*index)
        });
        self.button_visual
            .retain(|(index, _), _| self.tile_objects.contains_key(index));
    }

    fn keyboard_position(&self) -> [i32; 2] {
        let unit = self.unit_size();
        [
            Mathf::round((self.pointer[0] - OBJ_WIDTH as f32 * unit / 2.0) / unit),
            ((self.pointer[1] - unit) / unit).floor() as i32,
        ]
    }

    fn query_at_pointer(&self) -> [i32; 2] {
        let unit = self.unit_size();
        [
            Mathf::round((self.pointer[0] - self.pan[0] - OBJ_WIDTH as f32 * unit / 2.0) / unit),
            ((self.pointer[1] - self.pan[1] - unit) / unit).floor() as i32,
        ]
    }

    fn tile_bounds(&self, index: usize) -> Bounds {
        let unit = self.unit_size();
        let tile = &self.tile_objects[&index];
        let position = if let Some(moving) = &self.moving {
            if moving.objective == index {
                moving.position
            } else {
                tile.position
            }
        } else {
            tile.position
        };
        Bounds::new(
            self.pan[0] + position[0],
            self.pan[1] + position[1],
            OBJ_WIDTH as f32 * unit,
            OBJ_HEIGHT as f32 * unit,
        )
    }

    fn button_bounds(&self, index: usize, delete: bool) -> Bounds {
        let tile = self.tile_bounds(index);
        let button = self.tile_objects[&index].layout.unwrap().buttons[usize::from(delete)];
        Bounds::new(
            tile.x + self.unit_size() + button.x,
            tile.y + button.y,
            button.width,
            button.height,
        )
    }

    fn hit(&self) -> Option<Hit> {
        self.tiles.iter().rev().find_map(|&index| {
            let tile = self.tile_bounds(index);
            if !tile.contains(self.pointer[0], self.pointer[1]) {
                return None;
            }
            let unit = self.unit_size();
            let local_x = self.pointer[0] - tile.x;
            Some(if local_x < unit {
                Hit::Connector(Connector {
                    objective: index,
                    find_parent: true,
                })
            } else if local_x >= tile.width - unit {
                Hit::Connector(Connector {
                    objective: index,
                    find_parent: false,
                })
            } else if self
                .button_bounds(index, false)
                .contains(self.pointer[0], self.pointer[1])
            {
                Hit::Edit(index)
            } else if self
                .button_bounds(index, true)
                .contains(self.pointer[0], self.pointer[1])
            {
                Hit::Delete(index)
            } else {
                Hit::Body(index)
            })
        })
    }

    fn connector_target(&self, connector: Connector) -> Option<Connector> {
        match self.hit() {
            Some(Hit::Connector(target)) if connector.can_connect_to(target) => Some(target),
            _ => None,
        }
    }

    fn connector_position(&self, connector: Connector) -> [f32; 2] {
        let tile = self.tile_bounds(connector.objective);
        [
            tile.x
                + if connector.find_parent {
                    self.unit_size() / 2.0
                } else {
                    tile.width - self.unit_size() / 2.0
                },
            tile.y + tile.height / 2.0,
        ]
    }

    pub fn input(&mut self, input: UiInput) -> Option<CanvasCommand> {
        // The canvas capture listeners accept every mouse button. Only the
        // pencil/trash ClickListeners are restricted to the left button.
        let button = match input {
            UiInput::PointerDown | UiInput::PointerUp => Some(CanvasButton::Left),
            UiInput::PointerRightDown | UiInput::PointerRightUp => Some(CanvasButton::Right),
            UiInput::PointerMiddleDown | UiInput::PointerMiddleUp => Some(CanvasButton::Middle),
            _ => None,
        };
        match input {
            UiInput::PointerRightDown if self.is_querying() => self.stop_query(),
            UiInput::PointerMoved { x, y } => {
                let delta = [x - self.pointer[0], y - self.pointer[1]];
                self.pointer = [x, y];
                if self.pressed.is_some() {
                    if let Some(moving) = &mut self.moving {
                        moving.position[0] += delta[0];
                        moving.position[1] += delta[1];
                    } else if self.connecting.is_none() {
                        if !self.panned {
                            // GestureDetector's original tap square is 20px.
                            self.panned = !self.in_tap_square();
                        }
                        if self.panned {
                            let extent = CANVAS_BOUNDS as f32 * self.unit_size();
                            self.pan[0] = Mathf::clamp_range(
                                self.pan[0] + delta[0],
                                -extent + self.size[0],
                                extent,
                            );
                            self.pan[1] = Mathf::clamp_range(
                                self.pan[1] + delta[1],
                                -extent + self.size[1],
                                extent,
                            );
                        }
                    }
                }
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown => {
                if self.pressed.is_some() {
                    return None;
                }
                self.pressed = button;
                self.visual_pressed = Some(Instant::now() + Duration::from_millis(100));
                self.gesture_origin = self.pointer;
                self.panned = false;
                self.pressed_hit = if self.is_querying() { None } else { self.hit() };
                if button == Some(CanvasButton::Left) {
                    if let Some(key) = self.pressed_hit.and_then(button_key) {
                        self.button_visual
                            .insert(key, Instant::now() + Duration::from_millis(100));
                    }
                }
                match self.pressed_hit {
                    Some(Hit::Connector(connector)) => self.connecting = Some(connector),
                    Some(Hit::Body(index) | Hit::Edit(index) | Hit::Delete(index)) => {
                        let objective = self.tile_objects[&index].objective.borrow();
                        let previous = [objective.editor_x, objective.editor_y];
                        self.moving = Some(Moving {
                            objective: index,
                            previous,
                            position: self.tile_objects[&index].position,
                        });
                        let position = self.tiles.iter().position(|&tile| tile == index).unwrap();
                        self.tiles.remove(position);
                        self.tiles.push(index);
                    }
                    None => {}
                }
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                // Scene.touchUp dispatches only to the matching mouse-button
                // touch focus; releasing another button must not finish this drag.
                if self.pressed != button {
                    return None;
                }
                self.pressed = None;
                if let Some(connector) = self.connecting.take() {
                    if let Some(target) = self.connector_target(connector) {
                        let (child, parent) = if connector.find_parent {
                            (connector.objective, target.objective)
                        } else {
                            (target.objective, connector.objective)
                        };
                        let parent = self.tile_objects[&parent].objective.clone();
                        let mut child = self.tile_objects[&child].objective.borrow_mut();
                        let parents = &mut child.parents;
                        if let Some(position) = parents.iter().position(|p| *p == parent) {
                            parents.remove(position);
                        } else {
                            parents.push(parent);
                        }
                    }
                }
                if let Some(moving) = self.moving.take() {
                    let x = Mathf::round(moving.position[0] / self.unit_size());
                    let y = Mathf::round(moving.position[1] / self.unit_size());
                    let [x, y] = if self.valid_place(x, y, Some(moving.objective)) {
                        [x, y]
                    } else {
                        moving.previous
                    };
                    let unit = self.unit_size();
                    let tile = self.tile_objects.get_mut(&moving.objective).unwrap();
                    let mut objective = tile.objective.borrow_mut();
                    objective.editor_x = x;
                    objective.editor_y = y;
                    tile.position = [x as f32 * unit, y as f32 * unit];
                } else if self.is_querying() && !self.panned && self.in_tap_square() {
                    self.query_position = self.query_at_pointer();
                    if !self.mobile {
                        self.place_query();
                    }
                }
                // Scene dispatches the Mover capture touch-focus before the
                // child ImageButton ClickListener, including snap/rollback.
                let pressed = self.pressed_hit.take();
                let released_hit = pressed.and_then(|_| self.hit());
                self.release_detached_tiles();
                if button == Some(CanvasButton::Left) && pressed == released_hit {
                    return match released_hit {
                        Some(Hit::Edit(index)) => Some(CanvasCommand::Edit(
                            self.tile_objects[&index].objective.clone(),
                        )),
                        Some(Hit::Delete(index)) => Some(CanvasCommand::Delete(index)),
                        _ => None,
                    };
                }
            }
            _ => {}
        }
        None
    }

    /// Runs the original two growing rows against the actual font backend.
    /// Hosts call this before input as well as draw, like Scene's validation.
    pub fn layout(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        let width = 3.0 * self.unit_size();
        let height = OBJ_HEIGHT as f32 * self.unit_size();
        let pad = ((48.0 - 32.0) / 2.0 - 4.0) * self.scale;
        let button_size = 40.0 * self.scale;
        let round = |value| Mathf::round(value) as f32;
        let label_width = round(width - pad * 2.0);
        for tile in self.tile_objects.values_mut() {
            let objective = tile.objective.borrow();
            let key = objective.type_name_key();
            let text = bundle.get(&key).unwrap_or(objective.kind.type_name());
            // TextMetrics already includes Label's -2*font.descent adjustment.
            let label_min =
                metrics.wrapped_height(text, FontKind::Outline, self.scale, label_width);
            let extra = (height - pad * 2.0 - label_min - button_size) / 2.0;
            let label_row = label_min + extra;
            let button_row = button_size + extra;
            let label_height = label_row.max(label_min);
            let buttons_height = round(button_row.max(button_size));
            let button_table_y = round(pad + button_row / 2.0 - buttons_height / 2.0);
            tile.layout = Some(TileLayout {
                label: Bounds::new(
                    round(pad),
                    round(height - pad - label_row / 2.0 - label_height / 2.0),
                    label_width,
                    round(label_height),
                ),
                buttons: std::array::from_fn(|index| {
                    Bounds::new(
                        round(pad) + round(index as f32 * button_size),
                        button_table_y + round((buttons_height - button_size) / 2.0),
                        round(button_size),
                        round(button_size),
                    )
                }),
            });
        }
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        _delta_ticks: f32,
        time: f32,
    ) {
        self.layout(bundle, metrics);
        let now = Instant::now();
        self.button_visual.retain(|_, until| *until > now);
        let unit = self.unit_size();
        let extent = CANVAS_BOUNDS as f32 * unit;
        let min_x = (((self.pan[0] - extent - 1.0) / unit).floor() as i32).max(-CANVAS_BOUNDS);
        let min_y = (((self.pan[1] - extent - 1.0) / unit).floor() as i32).max(-CANVAS_BOUNDS);
        let max_x = (((self.pan[0] + extent + 1.0) / unit).ceil() as i32).min(CANVAS_BOUNDS);
        let max_y = (((self.pan[1] + extent + 1.0) / unit).ceil() as i32).min(CANVAS_BOUNDS);
        let progress = [self.pan[0] % unit, self.pan[1] % unit];
        list.stroke = 3.0;
        list.color = Pal::DARKEST_GRAY;
        for x in min_x..=max_x {
            list.line(
                [progress[0] + x as f32 * unit, min_y as f32 * unit],
                [progress[0] + x as f32 * unit, max_y as f32 * unit],
            );
        }
        for y in min_y..=max_y {
            list.line(
                [min_x as f32 * unit, progress[1] + y as f32 * unit],
                [max_x as f32 * unit, progress[1] + y as f32 * unit],
            );
        }
        if self.is_querying() {
            let [x, y] = if self.mobile {
                self.query_position
            } else {
                self.query_at_pointer()
            };
            list.color = if self.pressed.is_some()
                || self
                    .visual_pressed
                    .is_some_and(|until| until > Instant::now())
            {
                Pal::METAL_GRAY_DARK
            } else if self.valid_place(x, y, None) {
                Pal::ACCENT
            } else {
                Pal::REMOVE
            };
            list.stroke = 4.0;
            outline(
                list,
                Bounds::new(
                    self.pan[0] + x as f32 * unit,
                    self.pan[1] + y as f32 * unit,
                    OBJ_WIDTH as f32 * unit,
                    OBJ_HEIGHT as f32 * unit,
                ),
            );
        }
        if let Some(moving) = &self.moving {
            let x = Mathf::round(moving.position[0] / unit);
            let y = Mathf::round(moving.position[1] / unit);
            list.color = if self.valid_place(x, y, Some(moving.objective)) {
                Pal::ACCENT
            } else {
                Pal::REMOVE
            };
            list.color.a *= 0.5;
            list.rect(
                self.pan[0] + x as f32 * unit,
                self.pan[1] + y as f32 * unit,
                OBJ_WIDTH as f32 * unit,
                OBJ_HEIGHT as f32 * unit,
            );
        }
        list.reset();
        let hit = if self.is_querying() || self.pointer_covered { None } else { self.hit() };
        for &index in &self.tiles {
            self.draw_tile(list, bundle, styles, index, hit);
        }
        list.reset();
        let target = self
            .connecting
            .and_then(|connector| self.connector_target(connector));
        let mut removing = false;
        for &index in &self.tiles {
            for parent in &self.tile_objects[&index].objective.borrow().parents {
                // The original finds the parent's visible actor, not merely its
                // presence in objectives (legacy auto-layout may omit actors).
                let Some(parent) = self
                    .tiles
                    .iter()
                    .copied()
                    .find(|tile| self.tile_objects[tile].objective == *parent)
                else {
                    continue;
                };
                let from = Connector {
                    objective: parent,
                    find_parent: false,
                };
                let to = Connector {
                    objective: index,
                    find_parent: true,
                };
                if let (Some(connecting), Some(target)) = (self.connecting, target) {
                    if (connecting == to && target == from) || (connecting == from && target == to)
                    {
                        removing = true;
                        continue;
                    }
                }
                curve(
                    list,
                    false,
                    self.connector_position(from),
                    self.connector_position(to),
                    time,
                );
            }
        }
        if let Some(connecting) = self.connecting {
            let mouse = target
                .map(|target| self.connector_position(target))
                .unwrap_or(self.pointer);
            let anchor = self.connector_position(connecting);
            let (from, to) = if connecting.find_parent {
                (mouse, anchor)
            } else {
                (anchor, mouse)
            };
            curve(list, removing, from, to, time);
        }
        list.reset();
    }

    fn draw_tile(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        index: usize,
        hit: Option<Hit>,
    ) {
        let tile = self.tile_bounds(index);
        let unit = self.unit_size();
        let body = Bounds::new(tile.x + unit, tile.y, tile.width - 2.0 * unit, tile.height);
        list.color = Pal::GRAY;
        list.rect(body.x, body.y, body.width, body.height);
        let objective = self.tile_objects[&index].objective.borrow();
        let key = objective.type_name_key();
        let label = self.tile_objects[&index].layout.unwrap().label;
        list.color = WHITE;
        list.text_wrapped(
            bundle.get(&key).unwrap_or(objective.kind.type_name()),
            [body.x + label.x, body.y + label.y + label.height / 2.0],
            label.width,
            self.scale,
            align::LEFT,
            FontKind::Outline,
        );
        for (delete, name) in [(false, "pencilSmall"), (true, "trashSmall")] {
            let bounds = self.button_bounds(index, delete);
            let button_hit = if delete {
                Hit::Delete(index)
            } else {
                Hit::Edit(index)
            };
            let visual = self
                .button_visual
                .contains_key(&button_key(button_hit).unwrap());
            let state = if visual
                || (self.pressed == Some(CanvasButton::Left)
                    && self.pressed_hit == Some(button_hit)
                    && hit == Some(button_hit))
            {
                "down"
            } else if hit == Some(button_hit) {
                "over"
            } else {
                "up"
            };
            styles
                .get("defaulti")
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            crate::ui::icon_draw::centered_font(
                list,
                icon_code(name).unwrap(),
                crate::ui::fonts::icon_font(name),
                [
                    bounds.x + bounds.width / 2.0,
                    bounds.y + bounds.height / 2.0,
                ],
            );
        }
        for find_parent in [true, false] {
            let connector = Connector {
                objective: index,
                find_parent,
            };
            let bounds = Bounds::new(
                if find_parent {
                    tile.x
                } else {
                    tile.x + tile.width - unit
                },
                tile.y,
                unit,
                tile.height,
            );
            let over = hit == Some(Hit::Connector(connector))
                && self
                    .connecting
                    .is_none_or(|connecting| connecting.can_connect_to(connector));
            let visual = self
                .button_visual
                .contains_key(&button_key(Hit::Connector(connector)).unwrap());
            let state = if visual || self.connecting == Some(connector) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            let region = match (find_parent, state) {
                (true, "down") => "button-side-left-down",
                (true, "over") => "button-side-left-over",
                (true, _) => "button-side-left",
                (false, "down") => "button-side-right-down",
                (false, "over") => "button-side-right-over",
                (false, _) => "button-side-right",
            };
            list.color = WHITE;
            list.nine_patch(region, bounds.rect(), self.scale);
            let [x, y] = self.connector_position(connector);
            list.stroke = 3.0;
            list.color = Pal::ACCENT;
            if find_parent {
                list.line([x, y + 9.0], [x + 9.0, y]);
                list.line([x + 9.0, y], [x, y - 9.0]);
            } else {
                // Lines.square(x,y,9,45) delegates to poly(4,9,0).
                let half_step = 3.0 / 2.0 / Mathf::cos_deg(45.0);
                let inner = 9.0 - half_step;
                let outer = 9.0 + half_step;
                for side in 0..4 {
                    let a = side as f32 * 90.0;
                    let c1 = Mathf::cos_deg(a);
                    let s1 = Mathf::sin_deg(a);
                    let c2 = Mathf::cos_deg(a + 90.0);
                    let s2 = Mathf::sin_deg(a + 90.0);
                    list.quad([
                        [x + inner * c1, y + inner * s1],
                        [x + inner * c2, y + inner * s2],
                        [x + outer * c2, y + outer * s2],
                        [x + outer * c1, y + outer * s1],
                    ]);
                }
            }
        }
    }
}

fn button_key(hit: Hit) -> Option<(usize, u8)> {
    match hit {
        Hit::Body(_) => None,
        Hit::Edit(index) => Some((index, 0)),
        Hit::Delete(index) => Some((index, 1)),
        Hit::Connector(connector) => Some((
            connector.objective,
            if connector.find_parent { 2 } else { 3 },
        )),
    }
}

fn outline(list: &mut DrawList, bounds: Bounds) {
    let stroke = list.stroke;
    list.rect(bounds.x, bounds.y, bounds.width, stroke);
    list.rect(bounds.x, bounds.y + bounds.height, bounds.width, -stroke);
    list.rect(bounds.x + bounds.width, bounds.y, -stroke, bounds.height);
    list.rect(bounds.x, bounds.y, stroke, bounds.height);
}

fn curve(list: &mut DrawList, remove: bool, from: [f32; 2], to: [f32; 2], time: f32) {
    list.stroke = 4.0;
    list.color = if remove { Pal::REMOVE } else { Pal::ACCENT };
    for [x, y] in [from, to] {
        let radius = 8.0 * 2.0f32.sqrt();
        list.push(Primitive::Quad([
            [x, y + radius],
            [x + radius, y],
            [x, y - radius],
            [x - radius, y],
        ]));
    }
    let distance = (from[0] - to[0]).abs() / 2.0;
    let controls = [
        from,
        [from[0] + distance, from[1]],
        [to[0] - distance, to[1]],
        to,
    ];
    if (from[1] - to[1]).abs() <= 0.1 {
        list.line(from, to);
    } else {
        let segments = (((from[0] - to[0]).hypot(from[1] - to[1]) / 4.0) as usize).max(4);
        list.push(Primitive::Polyline {
            points: curve_points(controls, segments),
            stroke: 4.0,
            closed: false,
        });
    }
    let position = bezier(controls, (time % 240.0) / 240.0);
    // Arc Fill.circle uses the actual antialiased circle atlas region.
    list.sprite("circle", position[0], position[1], 12.0, 12.0, 0.0);
    list.reset();
}

fn curve_points(points: [[f32; 2]; 4], segments: usize) -> Vec<[f32; 2]> {
    let step = 1.0 / segments as f32;
    let step2 = step * step;
    let step3 = step * step * step;
    let pre1 = 3.0 * step;
    let pre2 = 3.0 * step2;
    let pre4 = 6.0 * step2;
    let pre5 = 6.0 * step3;
    let mut position = points[0];
    let tmp1: [f32; 2] =
        std::array::from_fn(|axis| points[0][axis] - points[1][axis] * 2.0 + points[2][axis]);
    let tmp2: [f32; 2] = std::array::from_fn(|axis| {
        (points[1][axis] - points[2][axis]) * 3.0 - points[0][axis] + points[3][axis]
    });
    let mut delta: [f32; 2] = std::array::from_fn(|axis| {
        (points[1][axis] - points[0][axis]) * pre1 + tmp1[axis] * pre2 + tmp2[axis] * step3
    });
    let mut delta2: [f32; 2] = std::array::from_fn(|axis| tmp1[axis] * pre4 + tmp2[axis] * pre5);
    let delta3: [f32; 2] = std::array::from_fn(|axis| tmp2[axis] * pre5);
    let mut output = Vec::with_capacity(segments + 1);
    for _ in 0..segments {
        output.push(position);
        for axis in 0..2 {
            position[axis] += delta[axis];
            delta[axis] += delta2[axis];
            delta2[axis] += delta3[axis];
        }
    }
    output.push(points[3]);
    output
}

fn bezier(points: [[f32; 2]; 4], t: f32) -> [f32; 2] {
    let t2 = t * t;
    let t3 = t2 * t;
    let inverse = 1.0 - t;
    let inverse3 = inverse * inverse * inverse;
    std::array::from_fn(|axis| {
        inverse3 * points[0][axis]
            + 3.0 * t * inverse * inverse * points[1][axis]
            + 3.0 * t2 * inverse * points[2][axis]
            + t3 * points[3][axis]
    })
}
