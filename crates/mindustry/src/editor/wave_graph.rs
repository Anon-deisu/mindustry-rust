// Source: core/src/mindustry/editor/WaveGraph.java
use crate::{
    arc::{graphics::Color, math::Mathf, scene::ui::scroll_pane::ScrollPane, structs::object_set::ObjectSet},
    ctype::ContentRef,
    entities::UnitWorld,
    game::SpawnGroups,
    input::Key,
    graphics::{
        DrawList, Pal,
        draw::{FontKind, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        dialogs::map_editor_dialog::EditorPinch,
        element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::ContentIcons,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaveGraphMode {
    #[default]
    Counts,
    Totals,
    Health,
}
impl WaveGraphMode {
    pub const ALL: [Self; 3] = [Self::Counts, Self::Totals, Self::Health];
    pub const fn label(self) -> &'static str {
        match self {
            Self::Counts => "wavemode.counts",
            Self::Totals => "wavemode.totals",
            Self::Health => "wavemode.health",
        }
    }
}

/// Bounds of the three original table cells, after the parent scene has laid them out.
/// `plot` is the rect element bounds after its 4/10 padding; no parent-dialog sizing
/// is guessed here. All coordinates use the native scene's bottom-left space.
#[derive(Clone, Copy, Debug)]
pub struct WaveGraphLayout {
    pub bounds: Bounds,
    pub plot: Bounds,
    pub legend: Bounds,
    pub modes: Bounds,
    pub scale: f32,
}
impl Default for WaveGraphLayout {
    fn default() -> Self {
        Self {
            bounds: Bounds::default(),
            plot: Bounds::default(),
            legend: Bounds::default(),
            modes: Bounds::default(),
            scale: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Button {
    Hide,
    Unit(usize),
    Mode(usize),
}

#[derive(Clone, Copy)]
struct GraphDrag {
    button: Key,
    origin: [f32; 2],
    panning: bool,
}

/// WaveInfoDialog owns the placement and calls rebuild after editing groups.
pub struct WaveGraph {
    pub groups: SpawnGroups,
    pub pinch: EditorPinch,
    pub mode: WaveGraphMode,
    values: Vec<Vec<i32>>,
    used: Vec<ContentRef>,
    used_set: ObjectSet<ContentRef>,
    used_copy: ObjectSet<ContentRef>,
    legend_units: Vec<ContentRef>,
    hidden: ObjectSet<ContentRef>,
    max: i32,
    max_total: i32,
    max_health: f32,
    pan: f32,
    zoom: f32,
    from: i32,
    to: i32,
    last_from: i32,
    last_to: i32,
    last_zoom: f32,
    pointer: [f32; 2],
    pressed: Option<Button>,
    drag: Option<GraphDrag>,
    legend_scroll: ScrollPane,
    layout: WaveGraphLayout,
}

impl Default for WaveGraph {
    fn default() -> Self {
        Self {
            groups: SpawnGroups::new(),
            pinch: EditorPinch::default(),
            mode: WaveGraphMode::Counts,
            values: Vec::new(),
            used: Vec::new(),
            used_set: ObjectSet::new(),
            used_copy: ObjectSet::new(),
            legend_units: Vec::new(),
            hidden: ObjectSet::new(),
            max: 1,
            max_total: 1,
            max_health: 1.0,
            pan: 0.0,
            zoom: 1.0,
            from: 0,
            to: 20,
            last_from: -1,
            last_to: -1,
            last_zoom: -1.0,
            pointer: [0.0; 2],
            pressed: None,
            drag: None,
            legend_scroll: ScrollPane {
                disable: [false, true],
                overscroll: [false; 2],
                ..ScrollPane::default()
            },
            layout: WaveGraphLayout::default(),
        }
    }
}

impl WaveGraph {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn set_layout(&mut self, layout: WaveGraphLayout) {
        self.layout = layout;
        self.layout_legend();
    }
    pub fn zoom(&self) -> f32 {
        self.zoom
    }
    pub fn range(&self) -> (i32, i32) {
        (self.from, self.to)
    }
    pub fn values(&self) -> &[Vec<i32>] {
        &self.values
    }
    pub fn visible_units(&self) -> &[ContentRef] {
        &self.used
    }
    pub fn wants_scroll_focus(&self) -> bool {
        self.layout
            .bounds
            .contains(self.pointer[0], self.pointer[1])
    }
    pub fn scroll(&mut self, amount: f32) {
        self.zoom -= amount * 2.0 / 10.0 * self.zoom;
        self.clamp_zoom();
    }
    pub fn pan(&mut self, delta_x: f32) {
        self.pan -= delta_x / self.zoom;
    }
    fn pan_from(&mut self, origin: [f32; 2], delta_x: f32) {
        if self.legend_scroll.scroll[0] && self.legend_pane().contains(origin[0], origin[1]) {
            self.legend_scroll.pan(delta_x, 0.0);
        } else {
            self.pan(delta_x);
        }
    }
    pub fn pinch_drag(&mut self, initial_distance: f32, distance: f32, primary: [f32; 2]) -> bool {
        let Some(drag) = &mut self.drag else { return false; };
        drag.panning = true;
        self.pointer = primary;
        self.pressed = None;
        self.pinch_zoom(initial_distance, distance);
        true
    }
    pub fn pinch_zoom(&mut self, initial_distance: f32, distance: f32) {
        if self.last_zoom < 0.0 {
            self.last_zoom = self.zoom;
        }
        self.zoom = distance / initial_distance * self.last_zoom;
        self.clamp_zoom();
    }
    pub fn touch_up(&mut self) {
        self.last_zoom = self.zoom;
    }
    fn clamp_zoom(&mut self) {
        self.zoom = self
            .zoom
            .clamp(0.5 / self.layout.scale, 40.0 / self.layout.scale);
    }

    pub fn rebuild(&mut self, units: &UnitWorld) {
        self.values = vec![vec![0; units.unit_types.len()]; (self.to - self.from + 1) as usize];
        self.used.clear();
        self.used_set.clear();
        self.max = 1;
        self.max_total = 1;
        self.max_health = 1.0;
        for wave in self.from..=self.to {
            let row = &mut self.values[(wave - self.from) as usize];
            let mut health_sum = 0.0f32;
            let mut sum = 0i32;
            for reference in self.groups.iter() {
                let mut spawn = reference.borrow_mut();
                let spawned = spawn.get_spawned(wave);
                let reference = spawn.unit_type_ref().unwrap();
                let unit = units.resolve_unit_type(&reference);
                let value = &mut row[reference.id() as usize];
                *value = value.wrapping_add(spawned);
                if spawned > 0 {
                    if self.used_set.add(reference.clone()) {
                        self.used.push(reference);
                    }
                }
                self.max = self.max.max(*value);
                health_sum += spawned as f32 * unit.health;
                sum = sum.wrapping_add(spawned);
            }
            self.max_total = self.max_total.max(sum);
            self.max_health = self.max_health.max(health_sum);
        }
        self.used.sort_by_key(ContentRef::id);
        // Java ObjectSet(OrderedSet) copies backing slots, not sorted orderedItems.
        self.used_copy = self.used_set.clone();
        self.legend_units = self.used.clone();
        // WaveGraph.rebuild replaces the colors table's buttons and scroll pane.
        if matches!(self.pressed, Some(Button::Hide | Button::Unit(_))) {
            self.cancel_touch_focus();
        }
        self.layout_legend();
        self.set_legend_scroll(0.0);
        for unit in &self.hidden {
            self.used_set.remove(unit);
        }
        self.used.retain(|unit| !self.hidden.contains(unit));
    }
    pub fn toggle_all(&mut self) {
        if self.hidden.len() == self.used_copy.len() {
            self.hidden.clear();
        } else {
            self.hidden.add_all_set(&self.used_copy);
        }
        self.refresh_visible();
    }
    pub fn toggle_unit(&mut self, unit: &ContentRef) {
        if !self.hidden.add(unit.clone()) {
            self.hidden.remove(unit);
        }
        self.refresh_visible();
    }
    fn refresh_visible(&mut self) {
        // The button callback inserts from ObjectSet iteration, not the sorted legend.
        self.used_set.clear();
        self.used_set.add_all_set(&self.used_copy);
        for unit in &self.hidden {
            self.used_set.remove(unit);
        }
        self.used = self
            .used_copy
            .iter()
            .filter(|unit| !self.hidden.contains(unit))
            .cloned()
            .collect();
    }
    pub fn color(unit: &ContentRef, unit_count: usize) -> Color {
        Color::from_hsv(unit.id() as f32 / unit_count as f32 * 360.0, 0.7, 1.0, 1.0)
    }
    pub fn next_step(value: f32) -> i32 {
        let mut order = 1i32;
        while (order as f32) < value {
            for multiplier in [2, 5, 10] {
                let step = order.wrapping_mul(multiplier);
                if step as f32 > value {
                    return step;
                }
            }
            order = order.wrapping_mul(10);
        }
        order
    }

    fn hide_bounds(&self) -> Bounds {
        let b = self.layout.legend;
        Bounds::new(
            b.x,
            b.y,
            130.0 * self.layout.scale,
            32.0 * self.layout.scale,
        )
    }
    fn legend_pane(&self) -> Bounds {
        let b = self.layout.legend;
        Bounds::new(
            b.x + 130.0 * self.layout.scale,
            b.y,
            b.width - 130.0 * self.layout.scale,
            b.height,
        )
    }
    fn layout_legend(&mut self) {
        let b = self.legend_pane();
        let s = self.layout.scale;
        self.legend_scroll.layout(
            b.width, b.height, [self.legend_units.len() as f32 * 84.0 * s, 32.0 * s],
        );
    }
    fn unit_bounds(&self, index: usize) -> Bounds {
        let b = self.legend_pane();
        let s = self.layout.scale;
        Bounds::new(
            b.x + index as f32 * 84.0 * s - self.legend_scroll.amount[0],
            b.y,
            84.0 * s,
            32.0 * s,
        )
    }
    fn mode_bounds(&self, index: usize) -> Bounds {
        let b = self.layout.modes;
        let s = self.layout.scale;
        Bounds::new(b.x + index as f32 * 130.0 * s, b.y, 130.0 * s, 35.0 * s)
    }
    fn hit(&self) -> Option<Button> {
        let [x, y] = self.pointer;
        if self.hide_bounds().contains(x, y) {
            return Some(Button::Hide);
        }
        if self.legend_pane().contains(x, y) {
            for i in 0..self.legend_units.len() {
                if self.unit_bounds(i).contains(x, y) {
                    return Some(Button::Unit(i));
                }
            }
        }
        for i in 0..3 {
            if self.mode_bounds(i).contains(x, y) {
                return Some(Button::Mode(i));
            }
        }
        None
    }
    /// ScrollPane forwards its actual visual horizontal offset.
    pub fn set_legend_scroll(&mut self, visual_scroll_x: f32) {
        self.legend_scroll.set_scroll_force(0, visual_scroll_x);
    }
    pub fn cancel_touch_focus(&mut self) {
        self.pinch.cancel();
        self.pressed = None;
        self.drag = None;
    }
    // ElementGestureListener takes touch focus for every mouse button. The legend's
    // ScrollPane handles horizontal drags that began inside its scrolling area.
    pub fn input(&mut self, input: UiInput) -> bool {
        match input {
            UiInput::PointerMoved { x, y } => {
                let dx = x - self.pointer[0];
                self.pointer = [x, y];
                if let Some(mut drag) = self.drag {
                    let half = self.legend_scroll.half_tap_square_size;
                    if drag.panning || (x - drag.origin[0]).abs() >= half || (y - drag.origin[1]).abs() >= half {
                        drag.panning = true;
                        self.drag = Some(drag);
                        self.pressed = None;
                        self.pan_from(drag.origin, dx);
                    }
                }
            }
            UiInput::PointerDown | UiInput::PointerRightDown | UiInput::PointerMiddleDown
                if self.wants_scroll_focus() => {
                let button = match input {
                    UiInput::PointerRightDown => Key::MouseRight,
                    UiInput::PointerMiddleDown => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                self.drag = Some(GraphDrag { button, origin: self.pointer, panning: false });
                self.pressed = if button == Key::MouseLeft { self.hit() } else { None };
            }
            UiInput::PointerUp | UiInput::PointerRightUp | UiInput::PointerMiddleUp => {
                let released = match input {
                    UiInput::PointerRightUp => Key::MouseRight,
                    UiInput::PointerMiddleUp => Key::MouseMiddle,
                    _ => Key::MouseLeft,
                };
                if !self.drag.is_some_and(|drag| drag.button == released) {
                    return false;
                }
                self.drag = None;
                if let Some(button) = self.pressed.take() {
                    if self.hit() == Some(button) {
                        match button {
                            Button::Hide => self.toggle_all(),
                            Button::Unit(i) => self.toggle_unit(&self.legend_units[i].clone()),
                            Button::Mode(i) => self.mode = WaveGraphMode::ALL[i],
                        }
                    }
                }
                self.touch_up();
            }
            UiInput::Scroll { amount } if self.wants_scroll_focus() => self.scroll(amount),
            _ => return false,
        }
        self.wants_scroll_focus()
    }

    pub fn draw(
        &mut self,
        draw: &mut DrawList,
        units: &UnitWorld,
        icons: &ContentIcons,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        parent_alpha: f32,
    ) {
        let s = self.layout.scale;
        draw.color = alpha(WHITE, parent_alpha);
        draw.nine_patch("pane", self.layout.bounds.rect(), s);
        self.draw_plot(draw, units, icons, metrics, parent_alpha);
        self.draw_controls(draw, units, bundle, styles, parent_alpha);
        draw.reset();
    }

    fn draw_plot(
        &mut self,
        draw: &mut DrawList,
        units: &UnitWorld,
        icons: &ContentIcons,
        metrics: &impl TextMetrics,
        parent_alpha: f32,
    ) {
        let Bounds {
            x,
            y,
            width,
            height,
        } = self.layout.plot;
        let s = self.layout.scale;
        draw.stroke = 3.0 * s;
        // Upstream calculates maxY before a visible-range rebuild, including its one-frame lag.
        let max_y = Self::next_step(match self.mode {
            WaveGraphMode::Counts => self.max as f32,
            WaveGraphMode::Totals => self.max_total as f32,
            WaveGraphMode::Health => self.max_health as i32 as f32,
        });
        let fh = metrics.text_field_layout(&[b'1' as u16], FontKind::Outline, 1.0).cap_height;
        let default_space = 40.0 * s;
        let spacing = self.zoom * default_space;
        self.pan = self.pan.max(width / 2.0 / self.zoom - default_space);
        let offset_y = 22.0 * s + fh + 5.0 * s;
        let gx = x - self.pan * self.zoom + width / 2.0;
        let gy = y + offset_y;
        let gh = height - offset_y;
        self.from = ((x - gx) / spacing) as i32 - 1;
        self.to = ((x + width - gx) / spacing) as i32 + 1;
        if self.last_from != self.from || self.last_to != self.to {
            self.rebuild(units);
        }
        self.last_from = self.from;
        self.last_to = self.to;
        // Arc clipBegin rejects a rectangle with nonpositive dimensions.
        if width <= 0.0 || gh <= 0.0 {
            return;
        }
        draw.push_clip([x, gy, width, gh]);
        let mut selected = if crate::arc::math::Rect::new(x, y, width, height)
            .contains(self.pointer[0], self.pointer[1])
        {
            Mathf::round((self.pointer[0] - gx - self.from as f32 * spacing) / spacing)
        } else {
            -1
        };
        if selected + self.from <= -1 {
            selected = -1;
        }
        match self.mode {
            WaveGraphMode::Counts => {
                for unit in &self.used {
                    draw.color = alpha(Self::color(unit, units.unit_types.len()), parent_alpha);
                    let points = self
                        .values
                        .iter()
                        .enumerate()
                        .map(|(i, row)| {
                            [
                                gx + (i as i32 + self.from) as f32 * spacing,
                                gy + row[unit.id() as usize] as f32 * gh / max_y as f32,
                            ]
                        })
                        .collect::<Vec<_>>();
                    Self::draw_line(draw, &points);
                }
            }
            WaveGraphMode::Totals | WaveGraphMode::Health => {
                draw.color = if self.mode == WaveGraphMode::Totals {
                    Pal::ACCENT
                } else {
                    Pal::HEALTH
                };
                let points =
                    self.values
                        .iter()
                        .enumerate()
                        .map(|(i, row)| {
                            let sum = if self.mode == WaveGraphMode::Totals {
                                self.used.iter().fold(0i32, |sum, unit| {
                                    sum.wrapping_add(row[unit.id() as usize])
                                }) as f32
                            } else {
                                self.used
                                    .iter()
                                    .map(|unit| {
                                        units.resolve_unit_type(unit).health
                                            * row[unit.id() as usize] as f32
                                    })
                                    .sum()
                            };
                            [
                                gx + (i as i32 + self.from) as f32 * spacing,
                                gy + sum * gh / max_y as f32,
                            ]
                        })
                        .collect::<Vec<_>>();
                Self::draw_line(draw, &points);
            }
        }
        if selected >= 0 && (selected as usize) < self.values.len() {
            let cx = gx + (selected + self.from) as f32 * spacing - spacing / 2.0;
            draw.color = Color::new(1.0, 0.0, 0.0, 0.2);
            draw.rect(cx, gy, spacing, gh);
            let mut counts = String::new();
            for unit in &self.used {
                let amount = self.values[selected as usize][unit.id() as usize];
                if amount > 0 {
                    counts.push_str(&format!(
                        "{} {}\n",
                        icons.unicode_str(&units.resolve_unit_type(unit).name),
                        amount
                    ));
                }
            }
            draw.color = WHITE;
            draw.text(
                counts,
                [cx + 5.0 * s, gy + gh - 5.0 * s],
                1.5,
                0.0,
                align::TOP | align::LEFT,
                FontKind::Outline,
            );
        }
        draw.pop_clip();
        let total_marks = max_y.clamp(1, 10) as f32;
        let mark_space = ((max_y as f32 / total_marks).ceil() as i32).max(1);
        draw.color = alpha(Color::LIGHT_GRAY, 0.1);
        for mark in (0..max_y).step_by(mark_space as usize) {
            let cy = gy + mark as f32 * gh / max_y as f32;
            draw.line([x, cy], [x + width, cy]);
            // Font color is independent of Draw.color in Arc.
            let color = draw.color;
            draw.color = WHITE;
            draw.text(
                mark.to_string(),
                [x, cy + fh / 2.0],
                1.0,
                0.0,
                align::TOP | align::LEFT,
                FontKind::Outline,
            );
            draw.color = color;
        }
        draw.color = Color::LIGHT_GRAY;
        for i in 0..self.values.len() {
            let cx = gx + spacing * (i as i32 + self.from) as f32;
            let cy = y + fh;
            if cx >= x && cx <= x + width {
                draw.line([cx, cy], [cx, cy + 4.0 * s]);
            }
            if i as i32 == selected {
                draw.text(
                    (i as i32 + self.from + 1).to_string(),
                    [cx, cy - 2.0 * s],
                    1.0,
                    0.0,
                    align::TOP | align::CENTER,
                    FontKind::Outline,
                );
            }
        }
        draw.reset();
    }

    fn draw_line(draw: &mut DrawList, points: &[[f32; 2]]) {
        for segment in points.windows(2) {
            draw.line(segment[0], segment[1]);
            draw.sprite(
                "circle",
                segment[0][0],
                segment[0][1],
                draw.stroke,
                draw.stroke,
                0.0,
            );
        }
        let last = points[points.len() - 1];
        draw.sprite(
            "circle",
            last[0],
            last[1],
            draw.stroke * 2.0,
            draw.stroke * 2.0,
            0.0,
        );
    }

    fn draw_controls(
        &self,
        draw: &mut DrawList,
        units: &UnitWorld,
        bundle: &Bundle,
        styles: &Styles,
        parent_alpha: f32,
    ) {
        let s = self.layout.scale;
        let hide = self.hide_bounds();
        self.button(
            draw,
            styles,
            "flatt",
            Button::Hide,
            hide,
            false,
            parent_alpha,
        );
        draw.color = alpha(WHITE, parent_alpha);
        let label = if self.hidden.len() == self.used_copy.len() {
            "waves.units.show"
        } else {
            "waves.units.hide"
        };
        draw.text(
            bundle.get(label).unwrap(),
            [hide.x + hide.width / 2.0, hide.y + hide.height / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let pane = self.legend_pane();
        draw.push_clip(pane.rect());
        for (i, unit) in self.legend_units.iter().enumerate() {
            let b = self.unit_bounds(i);
            let checked = self.hidden.contains(unit);
            self.button(
                draw,
                styles,
                "fullTogglet",
                Button::Unit(i),
                b,
                checked,
                parent_alpha,
            );
            let mut color = Self::color(unit, units.unit_types.len());
            if checked {
                color.r *= 0.5;
                color.g *= 0.5;
                color.b *= 0.5;
            }
            draw.color = alpha(color, color.a * parent_alpha);
            draw.rect(b.x, b.y, 32.0 * s, 32.0 * s);
            draw.color = alpha(if checked { Color::GRAY } else { WHITE }, parent_alpha);
            let region = units.resolve_unit_type(unit).ui_icon.as_ref().unwrap();
            let factor = (32.0 * s / region.width as f32).min(32.0 * s / region.height as f32);
            draw.sprite(
                &region.name,
                b.x + 48.0 * s,
                b.y + 16.0 * s,
                region.width as f32 * factor,
                region.height as f32 * factor,
                0.0,
            );
        }
        draw.pop_clip();
        for (i, mode) in WaveGraphMode::ALL.iter().enumerate() {
            let b = self.mode_bounds(i);
            self.button(
                draw,
                styles,
                "fullTogglet",
                Button::Mode(i),
                b,
                self.mode == *mode,
                parent_alpha,
            );
            draw.color = alpha(WHITE, parent_alpha);
            draw.text(
                bundle.get(mode.label()).unwrap(),
                [b.x + b.width / 2.0, b.y + b.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
    }
    fn button(
        &self,
        draw: &mut DrawList,
        styles: &Styles,
        style: &str,
        button: Button,
        bounds: Bounds,
        checked: bool,
        parent_alpha: f32,
    ) {
        let state = if self.pressed == Some(button) {
            "down"
        } else if checked {
            "checked"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles.get(style).drawable(state).unwrap().draw(
            draw,
            bounds,
            self.layout.scale,
            parent_alpha,
        );
    }
}
