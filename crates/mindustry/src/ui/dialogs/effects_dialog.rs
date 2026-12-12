// Source: core/src/mindustry/ui/dialogs/EffectsDialog.java
use super::{effect_bounds, network_widgets::DialogFrame};
use crate::{
    arc::{
        graphics::Color,
        math::Mat,
        scene::ui::scroll_pane::{DrawableMetrics, PaneRect, ScrollPane},
    },
    content::Blocks,
    core::World,
    entities::{
        UnitWorld,
        effect::{BlockEffectData, EffectContainer, EffectData, EffectRenderAssets, EffectSystem},
    },
    graphics::{
        draw::{DrawList, FontKind, align},
        light_renderer::{LightRenderer, Lighting},
    },
    logic::logic_fx::{EffectDataType, EffectEntry, EffectEntryRef},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, WHITE},
    },
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    io,
    panic::{AssertUnwindSafe, catch_unwind},
    rc::Rc,
    time::Instant,
};

// Arc GestureDetector.VelocityTracker, vertical axis of the desktop pane.
struct PreviewDrag {
    start: [f32; 2],
    last: Instant,
    samples: [(f32, u128); 10],
    count: usize,
}

impl PreviewDrag {
    fn sample(&mut self, dy: f32, now: Instant) {
        self.samples[self.count % 10] = (dy, now.duration_since(self.last).as_nanos());
        self.last = now;
        self.count += 1;
    }

    fn release(mut self, scroll: &mut ScrollPane) {
        let now = Instant::now();
        if now.duration_since(self.last).as_secs_f32() < 0.15 {
            self.sample(0.0, now);
            let count = self.count.min(10);
            let samples = &self.samples[..count];
            let nanos = samples.iter().map(|s| s.1).sum::<u128>() / count as u128;
            if nanos != 0 {
                let dy = samples.iter().map(|s| s.0).sum::<f32>() / count as f32;
                scroll.fling_gesture(0.0, dy / (nanos as f32 / 1_000_000_000.0));
            }
        }
    }
}

struct EffectCell {
    entry: EffectEntryRef,
    size: f32,
    id: i32,
    time: f32,
    lifetime: f32,
    data: Option<EffectData>,
}

/// The preview renders the canonical definition directly, not a live EffectState.
/// Selection returns the same registry entry to the statement that opened it.
pub struct EffectsDialog {
    pub shown: bool,
    pub localized: bool,
    pub paused: bool,
    pub animate_shields: bool,
    frame: DialogFrame,
    entries: Vec<EffectEntryRef>,
    cells: Vec<EffectCell>,
    selecting: bool,
    rebuild_pending: bool,
    columns: usize,
    scroll: ScrollPane,
    drag: Option<PreviewDrag>,
    delta: f32,
}
impl Default for EffectsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            localized: true,
            paused: false,
            animate_shields: true,
            frame: DialogFrame::default(),
            entries: Vec::new(),
            cells: Vec::new(),
            selecting: false,
            rebuild_pending: true,
            columns: 1,
            scroll: ScrollPane::default(),
            drag: None,
            delta: 0.0,
        }
    }
}
impl EffectsDialog {
    pub fn all_entries(effects: &EffectSystem) -> Vec<EffectEntryRef> {
        // Fx static fields are registered in original field order and preserve IDs.
        effects
            .definitions
            .values()
            .filter(|effect| effect.id < crate::content::Fx::BUILTIN_COUNT)
            .map(|effect| {
                Rc::new(RefCell::new(
                    EffectEntry::new(effect.id).name(effect.name.clone()),
                ))
            })
            .collect()
    }
    pub fn show(
        &mut self,
        entries: Vec<EffectEntryRef>,
        selecting: bool,
        effects: &mut EffectSystem,
        world: &World,
        units: &UnitWorld,
        combat: &crate::entities::CombatWorld,
        assets: &dyn EffectRenderAssets,
        geometry: &dyn effect_bounds::EffectPreviewGeometry,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) -> io::Result<()> {
        self.entries = entries;
        self.selecting = selecting;
        self.shown = true;
        self.rebuild(effects, world, units, combat, assets, geometry, lights, lighting);
        Ok(())
    }
    pub fn hide(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
        self.drag = None;
        self.scroll.cancel();
        self.scroll.panning = false;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.rebuild_pending = true;
    }
    fn data(kind: Option<EffectDataType>, world: &World) -> Option<EffectData> {
        match kind {
            Some(EffectDataType::Block) => Some(Rc::new(BlockEffectData {
                block: world.block_ref(Blocks::ROUTER),
            })),
            _ => None,
        }
    }
    fn calculate_size(
        entry: &EffectEntryRef,
        effects: &mut EffectSystem,
        world: &World,
        units: &UnitWorld,
        combat: &crate::entities::CombatWorld,
        assets: &dyn EffectRenderAssets,
        geometry: &dyn effect_bounds::EffectPreviewGeometry,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        delta: f32,
        paused: bool,
        animate_shields: bool,
    ) -> f32 {
        let stored = entry.borrow().bounds;
        if stored >= 0.0 {
            return stored;
        }
        let id = entry.borrow().effect;
        let data = Self::data(entry.borrow().data, world);
        // Java explicitly catches invalid effect-preview data in calculateSize.
        // The renderer API is infallible; this is its corresponding local boundary.
        let measured = catch_unwind(AssertUnwindSafe(|| -> io::Result<f32> {
            effects.init(id);
            let lifetime = effects.definitions[&id].lifetime;
            let mut max = 0.0_f32;

            for _ in 0..4 {
                for step in 0..=60 {
                    let mut draw = DrawList::default();
                    let effect = &effects.definitions[&id];
                    let clip_updates = RefCell::new(BTreeMap::new());
                    let mut e = EffectContainer {
                        world,
                        units,
                        combat,
                        assets,
                        id: 1,
                        x: 0.0,
                        y: 0.0,
                        time: step as f32 / 60.0 * lifetime,
                        lifetime,
                        rotation: 1.0,
                        color: WHITE,
                        data: data.clone(),
                        definition_data: effect.definition_data.clone(),
                        definition: effect,
                        definitions: &effects.definitions,
                        clip_updates: &clip_updates,
                        delta,
                        paused,
                        animate_shields,
                    };
                    effect.render(&mut e, &mut draw, lights, lighting);
                    effects.apply_clip_updates(clip_updates.into_inner());
                    max = max.max(effect_bounds::max_extent(&draw, geometry)?);
                }
            }
            Ok(max * 2.0)
        }));
        match measured {
            Ok(Ok(size)) => {
                entry.borrow_mut().bounds = size;
                size
            }
            Ok(Err(_)) | Err(_) => -1.0,
        }
    }
    fn rebuild(
        &mut self,
        effects: &mut EffectSystem,
        world: &World,
        units: &UnitWorld,
        combat: &crate::entities::CombatWorld,
        assets: &dyn EffectRenderAssets,
        geometry: &dyn effect_bounds::EffectPreviewGeometry,
        lights: &mut LightRenderer,
        lighting: &Lighting,
    ) {
        self.columns = (self.frame.width / (292.0 * self.frame.scale)).max(1.0) as usize;
        self.cells.clear();
        for entry in &self.entries {
            if Self::calculate_size(
                entry,
                effects,
                world,
                units,
                combat,
                assets,
                geometry,
                lights,
                lighting,
                self.delta,
                self.paused,
                self.animate_shields,
            ) <= 0.0
            {
                continue;
            }
            let e = entry.borrow();
            self.cells.push(EffectCell {
                entry: entry.clone(),
                size: -1.0,
                id: 1,
                time: 0.0,
                lifetime: effects.definitions[&e.effect].lifetime,
                data: Self::data(e.data, world),
            });
        }
        // setup() creates a fresh vertical pane on show and on resize.
        self.rebuild_pending = false;
        self.frame.pressed = None;
        self.drag = None;
        self.scroll = ScrollPane::default();
        self.scroll.disable[0] = true;
        let scale = self.frame.scale;
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * scale,
                min_height: region.height * scale,
                ..Default::default()
            }
        };
        self.scroll.style.v_scroll = Some(metric("scroll"));
        self.scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        let pane = self.pane();
        let pref = [self.content_width(), self.content_height()];
        self.scroll.layout(pane.width, pane.height, pref);
    }
    fn pane(&self) -> Bounds {
        // BaseDialog.makeButtonOverlay stacks the buttons over the content.
        let pad = 6.0 * self.frame.scale;
        Bounds::new(
            pad, pad,
            self.frame.width - 2.0 * pad,
            self.frame.height - 64.0 * self.frame.scale - pad,
        )
    }
    fn pane_bounds(&self, rect: PaneRect) -> Bounds {
        let pane = self.pane();
        Bounds::new(pane.x + rect.x, pane.y + rect.y, rect.width, rect.height)
    }
    fn content_width(&self) -> f32 {
        self.columns.min(self.cells.len()) as f32 * 280.0 * self.frame.scale
    }
    fn content_height(&self) -> f32 {
        self.cells.len().div_ceil(self.columns) as f32 * 280.0 * self.frame.scale
    }
    fn bounds(&self, index: usize) -> Bounds {
        let size = 280.0 * self.frame.scale;
        let pane = self.pane();
        let [dx, dy] = self.scroll.widget_position();
        let left = pane.x + dx + (self.scroll.widget_size[0] - self.content_width()) / 2.0;
        let top = pane.y + dy + (self.scroll.widget_size[1] + self.content_height()) / 2.0;
        Bounds::new(
            left + (index % self.columns) as f32 * size,
            top - (index / self.columns + 1) as f32 * size,
            size,
            size,
        )
    }
    fn hit(&self) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.frame.footer(0, 1).contains(x, y) {
            return Some(self.cells.len());
        }
        if self.pane_bounds(self.scroll.widget_area).contains(x, y) {
            return (0..self.cells.len()).find(|&i| self.bounds(i).contains(x, y));
        }
        None
    }
    pub fn hand_cursor(&self) -> bool {
        self.shown && self.selecting && self.hit().is_some_and(|i| i < self.cells.len())
    }
    pub fn input(&mut self, event: UiInput) -> Option<EffectEntryRef> {
        let pane = self.pane();
        let [px, py] = self.frame.pointer;
        match event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.scroll.pointer_dragged(x - pane.x, y - pane.y, 0) {
                    return None;
                }
                if let Some(drag) = &mut self.drag {
                    drag.sample(y - py, Instant::now());
                    let half = self.scroll.half_tap_square_size;
                    if self.scroll.panning || (x - drag.start[0]).abs() >= half
                        || (y - drag.start[1]).abs() >= half
                    {
                        self.scroll.panning = true;
                        if self.scroll.pan(x - px, y - py) {
                            self.frame.pressed = None;
                        }
                    }
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.hit();
                if self.frame.pressed != Some(self.cells.len()) && pane.contains(px, py) {
                    if self.scroll.pointer_down(px - pane.x, py - pane.y, 0, true) {
                        self.frame.pressed = None;
                    } else if self.scroll.scroll[1] {
                        self.scroll.gesture_touch_down();
                        self.drag = Some(PreviewDrag {
                            start: [px, py], last: Instant::now(), samples: [(0.0, 0); 10], count: 0,
                        });
                    }
                }
            }
            UiInput::PointerUp => {
                self.scroll.pointer_up(0);
                if let Some(drag) = self.drag.take() {
                    if self.scroll.panning {
                        self.scroll.panning = false;
                        drag.release(&mut self.scroll);
                    }
                }
                let pressed = self.frame.pressed.take();
                if pressed == self.hit() {
                    if let Some(i) = pressed {
                        if i == self.cells.len() {
                            self.hide();
                        } else if self.selecting {
                            let selected = self.cells[i].entry.clone();
                            self.hide();
                            return Some(selected);
                        }
                    }
                }
            }
            UiInput::Scroll { amount } => {
                self.scroll.wheel(0.0, amount);
            }
            UiInput::KeyEscape => self.hide(),
            _ => {}
        }
        None
    }
    pub fn update(&mut self, delta: f32, delta_seconds: f32, pointer: [f32; 2]) {
        self.delta = delta;
        if !self.shown {
            return;
        }
        // Scene.act refreshes hover even when the dialog opens under a stationary mouse.
        self.frame.pointer = pointer;
        self.scroll.act(delta_seconds);
        for cell in &mut self.cells {
            cell.time += delta;
            if cell.time >= cell.lifetime {
                cell.id = cell.id.wrapping_add(1);
            }
            cell.time %= cell.lifetime;
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        effects: &mut EffectSystem,
        world: &World,
        units: &UnitWorld,
        combat: &crate::entities::CombatWorld,
        assets: &dyn EffectRenderAssets,
        geometry: &dyn effect_bounds::EffectPreviewGeometry,
        lights: &mut LightRenderer,
        lighting: &Lighting,
        styles: &Styles,
        bundle: &Bundle,
        global_time: f32,
    ) {
        if self.rebuild_pending {
            self.rebuild(effects, world, units, combat, assets, geometry, lights, lighting);
        }
        self.frame.background(list, bundle, styles, "Effects");
        self.scroll.prepare_draw();
        let pane = self.pane_bounds(self.scroll.widget_area);
        let hovered = self.hit();
        list.push_clip(pane.rect());
        let color = Color::from_hsv((global_time * 2.0) % 360.0, 1.0, 1.0, 1.0);

        for index in 0..self.cells.len() {
            let b = self.bounds(index);
            if b.y + b.height <= pane.y || b.y >= pane.y + pane.height {
                continue;
            }
            let cell = &mut self.cells[index];
            if cell.size < 0.0 {
                cell.size = Self::calculate_size(
                    &cell.entry,
                    effects,
                    world,
                    units,
                    combat,
                    assets,
                    geometry,
                    lights,
                    lighting,
                    self.delta,
                    self.paused,
                    self.animate_shields,
                ) + 1.0;
            }
            {
                list.push_clip(b.rect());
                let shade = if hovered == Some(index) && self.selecting { 0.4 } else { 0.5 };
                list.color = Color::new(shade, shade, shade, 1.0);
                list.sprite(
                    "alpha-bg",
                    b.x + b.width / 2.0,
                    b.y + b.height / 2.0,
                    b.width,
                    b.height,
                    0.0,
                );
                list.reset();
                let mut matrix = Mat::new();
                matrix
                    .translate(b.x + b.width / 2.0, b.y + b.height / 2.0)
                    .scale(b.width / cell.size, b.width / cell.size);
                let z = list.z;
                list.push_transform(matrix);
                let effect = &effects.definitions[&cell.entry.borrow().effect];
                let clip_updates = RefCell::new(BTreeMap::new());
                let mut e = EffectContainer {
                    world,
                    units,
                    combat,
                    assets,
                    id: cell.id,
                    x: 0.0,
                    y: 0.0,
                    time: cell.time,
                    lifetime: cell.lifetime,
                    rotation: 1.0,
                    color,
                    data: cell.data.clone(),
                    definition_data: effect.definition_data.clone(),
                    definition: effect,
                    definitions: &effects.definitions,
                    clip_updates: &clip_updates,
                    delta: self.delta,
                    paused: self.paused,
                    animate_shields: self.animate_shields,
                };
                let first = list.commands.len();
                cell.lifetime = effect.render(&mut e, list, lights, lighting);
                effects.apply_clip_updates(clip_updates.into_inner());
                // Arc scene Batch is unsorted: effect Draw.z cannot reorder this actor.
                for command in &mut list.commands[first..] {
                    command.z = z;
                }
                list.z = z;
                list.pop_transform();
                list.pop_clip();
            }
            list.color = Color::BLACK;
            list.stroke = 3.0 * self.frame.scale;
            list.rect(b.x, b.y, b.width, list.stroke);
            list.rect(b.x, b.y + b.height, b.width, -list.stroke);
            list.rect(b.x + b.width, b.y, -list.stroke, b.height);
            list.rect(b.x, b.y, list.stroke, b.height);
            list.reset();
            let entry = cell.entry.borrow();
            let key = format!("name.token.{}", entry.name);
            let name = if self.localized {
                bundle.get(&key).unwrap_or(&entry.name)
            } else {
                &entry.name
            };
            list.color = WHITE;
            list.text(
                name,
                [b.x, b.y],
                self.frame.scale,
                0.0,
                align::BOTTOM | align::LEFT,
                FontKind::Outline,
            );
        }
        list.pop_clip();
        if self.scroll.scroll[1] {
            let style = styles.get("defaultPane");
            for (key, rect) in [
                ("vScroll", self.scroll.v_scroll_bounds),
                ("vScrollKnob", self.scroll.v_knob_bounds),
            ] {
                style.drawable(key).unwrap().draw(
                    list, self.pane_bounds(rect), self.frame.scale, self.scroll.draw_alpha(),
                );
            }
        }
        self.frame.button(
            list,
            bundle,
            styles,
            self.cells.len(),
            self.frame.footer(0, 1),
            "@back",
            true,
        );
    }
}
