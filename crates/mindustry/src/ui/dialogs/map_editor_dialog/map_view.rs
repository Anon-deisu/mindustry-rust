// Source: core/src/mindustry/editor/MapView.java
// Source: Arc/arc-core/src/arc/graphics/g2d/Lines.java (rect/square/poly)
use super::{
    Bounds, DrawList, EditorTool, MapEditor, MapEditorDialog, MenuAssetSource, Vec2, World,
};
use crate::{
    arc::{
        graphics::Color,
        math::{Mathf, geom::Geometry},
    },
    graphics::Pal,
    input::{Binding, Gesture, InputState, Key, KeyBindings, TouchPhase},
    ui::grid_image::GridImage,
};

pub(super) fn brush_polygon(size: f32) -> Vec<Vec2> {
    let fraction = size.fract();
    Geometry::pixel_circle_with(size, |index, x, y| {
        Mathf::dst(x as f32, y as f32, index - fraction, index - fraction) <= size - 0.5
    })
}

fn rect(list: &mut DrawList, bounds: Bounds) {
    let Bounds {
        x,
        y,
        width,
        height,
    } = bounds;
    list.rect(x, y, width, list.stroke);
    list.rect(x, y + height, width, -list.stroke);
    list.rect(x + width, y, -list.stroke, height);
    list.rect(x, y, list.stroke, height);
}

fn square(list: &mut DrawList, x: f32, y: f32, radius: f32) {
    rect(
        list,
        Bounds::new(x - radius, y - radius, radius * 2.0, radius * 2.0),
    );
}

impl MapEditorDialog {
    pub fn touch_map_view(&mut self, id: u64, phase: TouchPhase, point: [f32; 2], time_ns: u64) {
        let accepts = self.selection_active()
            && self.tool == EditorTool::Zoom
            && self.view_bounds().contains(point[0], point[1]);
        for gesture in self.gestures.handle(id, phase, point, time_ns, accepts) {
            if let Gesture::Zoom {
                initial_distance,
                distance,
            } = gesture
            {
                self.zoom += (distance - initial_distance) / 10000.0 / self.scale * self.zoom;
                self.zoom = self.zoom.clamp(0.2, 20.0);
            }
        }
        if phase == TouchPhase::Cancel {
            self.drawing = false;
            self.editor.flush_op();
        }
    }

    pub(super) fn end_temporary_tool(&mut self) {
        if let Some((tool, mode)) = self.last_tool.take() {
            self.drawing = false;
            self.editor.flush_op();
            self.tool = tool;
            self.mode = mode;
            self.pressed = None;
        }
    }

    pub fn act_map_view(
        &mut self,
        input: &InputState,
        bindings: &KeyBindings,
        delta_ticks: f32,
        active: bool,
    ) {
        if input.released(Key::MouseMiddle) && self.tool == EditorTool::Zoom {
            self.end_temporary_tool();
        }
        if !active {
            return;
        }
        if !self.has_keyboard_focus() && !input.pressed(Key::ControlLeft) {
            self.offset[0] -= input.axis(bindings, Binding::MoveX) * 15.0 * delta_ticks / self.zoom;
            self.offset[1] -= input.axis(bindings, Binding::MoveY) * 15.0 * delta_ticks / self.zoom;
        }
        if self
            .view_bounds()
            .contains(self.pointer[0], self.pointer[1])
        {
            self.zoom += input.axis(bindings, Binding::Zoom) / 10.0 * self.zoom;
            self.zoom = self.zoom.clamp(0.2, 20.0);
        }
    }

    fn draw_grid(&self, list: &mut DrawList, world: &World, bounds: Bounds) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = bounds;
        list.color = Color::GRAY;
        GridImage::new(world.width(), world.height()).draw(list, bounds);
        list.stroke = 2.0;
        list.color = Pal::BULLET_YELLOW_BACK;
        for fraction in [0.25, 0.75] {
            let cy = y + height * fraction;
            let cx = x + width * fraction;
            list.line([x, cy], [x + width, cy]);
            list.line([cx, y], [cx, y + height]);
        }
        list.stroke = 3.0;
        list.color = Pal::ACCENT;
        let cx = x + width / 2.0;
        let cy = y + height / 2.0;
        list.line([x, cy], [x + width, cy]);
        list.line([cx, y], [cx, y + height]);
    }

    fn draw_brush(&self, list: &mut DrawList, world: &World, bounds: Bounds) {
        let scaling = bounds.width / world.width() as f32;
        let unproject =
            |(x, y): (i32, i32)| [bounds.x + x as f32 * scaling, bounds.y + y as f32 * scaling];
        let polygon = |list: &mut DrawList, point| {
            let [x, y] = unproject(point);
            let index = MapEditor::BRUSH_SIZES
                .iter()
                .position(|&size| size == self.editor.brush_size)
                .unwrap();
            let vertices = &self.brush_polygons[index];
            for (first, second) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
                list.line(
                    [first.x * scaling + x, first.y * scaling + y],
                    [second.x * scaling + x, second.y * scaling + y],
                );
            }
        };
        list.color = Pal::ACCENT;
        list.stroke = 2.0 * self.scale;
        let block = world.resolve_block(&self.editor.draw_block);
        let line = self.tool == EditorTool::Line;
        if (!block.is_multiblock() || self.tool == EditorTool::Eraser)
            && self.tool != EditorTool::Fill
        {
            if line && self.drawing {
                polygon(list, self.start);
                polygon(list, self.last);
            }
            if (self.tool.edits() || line && !self.drawing) && (!self.mobile || self.drawing) {
                let point = self.project(world);
                if self.tool == EditorTool::Pencil && self.mode == 1 {
                    let [x, y] = unproject(point);
                    square(
                        list,
                        x + scaling / 2.0,
                        y + scaling / 2.0,
                        scaling * (self.editor.brush_size.trunc() + 0.5),
                    );
                } else {
                    polygon(list, point);
                }
            }
        } else if (self.tool.edits() || line) && (!self.mobile || self.drawing) {
            let [x, y] = unproject(self.project(world));
            let offset = if block.size % 2 == 0 {
                scaling / 2.0
            } else {
                0.0
            };
            square(
                list,
                x + scaling / 2.0 + offset,
                y + scaling / 2.0 + offset,
                scaling * block.size as f32 / 2.0,
            );
        }
    }

    pub(super) fn draw_map_view(
        &mut self,
        list: &mut DrawList,
        world: &World,
        assets: &impl MenuAssetSource,
    ) {
        if world.width() == 0 || world.height() == 0 {
            return;
        }
        let view = self.view_bounds();
        let bounds = self.map_bounds(world);
        list.push_clip(view.rect());
        list.color = Pal::REMOVE;
        list.stroke = 2.0;
        rect(
            list,
            Bounds::new(
                bounds.x - 1.0,
                bounds.y - 1.0,
                bounds.width + 2.0,
                bounds.height + 2.0,
            ),
        );
        self.renderer
            .draw(&mut self.editor, world, assets, list, bounds);
        list.reset();
        if self.grid {
            self.draw_grid(list, world, bounds);
        }
        self.draw_brush(list, world, bounds);
        list.stroke = 3.0 * self.scale;
        rect(list, view);
        list.reset();
        list.pop_clip();
    }
}
