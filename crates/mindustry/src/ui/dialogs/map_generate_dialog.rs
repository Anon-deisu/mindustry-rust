// Source: core/src/mindustry/editor/MapGenerateDialog.java
// Source: core/src/mindustry/maps/filters/FilterOption.java
// Source: core/src/mindustry/maps/filters/LogicFilter.java
mod draw;
mod preview;
pub use preview::PreviewUpdate;

use crate::{
    arc::{
        math::Vec2,
        scene::ui::{
            scroll_pane::ScrollPane,
            tooltip::{Tooltip, TooltipTarget},
        },
    },
    content::{Blocks, ContentRegistry},
    core::World,
    ctype::{ContentRef, ContentType},
    graphics::draw::DrawList,
    maps::filters::{Filter, FilterKind, FilterOption},
    ui::{Bundle, Styles, UiInput, element::Bounds, menu_builder::MenuAssetSource},
    world::BlockStore,
};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GenerateCommand {
    Apply,
    Store,
    Copy,
    Paste,
    Reset,
    EditLogic(String),
    CopyBlock(String),
    PasteBlock(usize, usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EditHit {
    Back,
    Copy,
    Paste,
    Clear,
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Action {
    Randomize,
    Up,
    Down,
    Copy,
    Remove,
}

impl Action {
    fn labels(self) -> (&'static str, &'static str) {
        match self {
            Self::Randomize => ("refresh", "@editor.randomize"),
            Self::Up => ("upOpen", "@editor.moveup"),
            Self::Down => ("downOpen", "@editor.movedown"),
            Self::Copy => ("copy", "@editor.copy"),
            Self::Remove => ("cancel", "@waves.remove"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Hit {
    Back,
    Apply,
    Randomize,
    Edit,
    Add,
    Card(usize, Action),
    Option(usize, usize),
    Type(&'static str),
    DefaultOres,
    Block(usize),
}

enum Popup {
    Add,
    Blocks {
        filter: usize,
        option: usize,
        choices: Vec<ContentRef>,
    },
}

struct Card {
    index: usize,
    bounds: Bounds,
    actions: Vec<(Action, Bounds)>,
    options: Vec<(FilterOption, Bounds)>,
}

#[derive(Default)]
struct Pane {
    scroll: ScrollPane,
    widget: Bounds,
}

impl Pane {
    fn prepare(
        &mut self,
        bounds: Bounds,
        content: [f32; 2],
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        scale: f32,
        delta: f32,
    ) {
        self.scroll.act(delta);
        self.scroll
            .set_style(styles.get("defaultPane"), atlas, scale);
        self.widget = self.scroll.layout(bounds, content);
    }
}

fn slider_value(value: f32, min: f32, max: f32, step: f32) -> f32 {
    let rounded = ((value / step) as f64 + 0.5).floor() as i32;
    (rounded as f32 * step).clamp(min, max)
}

pub struct MapGenerateDialog {
    pub shown: bool,
    pub applied: bool,
    pub filters: Vec<Filter>,
    pub clipboard_available: bool,
    edit_shown: bool,
    edit_pressed: Option<EditHit>,
    edit: Pane,
    editing_logic: Option<usize>,
    preview: preview::Preview,
    popup: Option<Popup>,
    selection: Pane,
    slider: Option<(usize, usize, Bounds)>,
    slider_values: HashMap<(usize, usize), f32>,
    dragging_mirror: Option<usize>,
    last_drag: Option<Instant>,
    pressed: Option<Hit>,
    right_pressed: Option<(usize, usize)>,
    pointer: [f32; 2],
    width: f32,
    height: f32,
    scale: f32,
    cards_pane: Pane,
    tooltips: HashMap<Hit, Tooltip>,
}

impl Default for MapGenerateDialog {
    fn default() -> Self {
        Self::new(true)
    }
}

impl MapGenerateDialog {
    pub fn new(applied: bool) -> Self {
        Self {
            shown: false,
            applied,
            filters: Vec::new(),
            clipboard_available: false,
            edit_shown: false,
            edit_pressed: None,
            edit: Pane::default(),
            editing_logic: None,
            preview: preview::Preview::default(),
            popup: None,
            selection: Pane::default(),
            slider: None,
            slider_values: HashMap::new(),
            dragging_mirror: None,
            last_drag: None,
            pressed: None,
            right_pressed: None,
            pointer: [0.0; 2],
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            cards_pane: Pane::default(),
            tooltips: HashMap::new(),
        }
    }

    pub fn show(&mut self, world: &World, mobile: bool) {
        self.shown = true;
        self.edit_shown = false;
        self.edit_pressed = None;
        self.popup = None;
        self.cards_pane = Pane::default();
        self.cards_pane.scroll.set_scrolling_disabled(true, false);
        self.preview.setup(world, mobile);
        // setup() starts the first preview before constructing the options.
        self.update_preview(world);
        self.rebuild_controls();
    }

    pub fn hide(&mut self) {
        self.preview.finish();
        self.shown = false;
        self.slider = None;
        self.dragging_mirror = None;
        self.pressed = None;
        self.right_pressed = None;
        self.tooltips.clear();
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        if self.shown {
            self.rebuild_controls();
        }
    }

    pub fn rebuild(&mut self, world: &World) {
        self.rebuild_controls();
        self.update_preview(world);
    }

    fn rebuild_controls(&mut self) {
        self.tooltips.clear();
        self.slider_values.clear();
        for (index, filter) in self.filters.iter_mut().enumerate() {
            for (slot, option) in filter.options().into_iter().enumerate() {
                if let FilterOption::Slider {
                    name,
                    value,
                    min,
                    max,
                    step,
                } = option
                {
                    // Slider.moved is installed before setValue. The control
                    // stores the stepped float even if its setter writes an int.
                    let value = slider_value(value, min, max, step);
                    self.slider_values.insert((index, slot), value);
                    if value != min {
                        filter.set_option(
                            name,
                            FilterOption::Slider {
                                name,
                                value,
                                min,
                                max,
                                step,
                            },
                        );
                    }
                }
            }
        }
    }

    pub fn prepare(&mut self, styles: &Styles, atlas: &impl MenuAssetSource, delta: f32) {
        let bounds = self.card_pane();
        let height = self.cards().1;
        self.cards_pane.prepare(
            bounds,
            [bounds.width, height],
            styles,
            atlas,
            self.scale,
            delta,
        );
        if self.popup.is_some() {
            let (pane, height, _) = self.popup_layout();
            self.selection
                .prepare(pane, [pane.width, height], styles, atlas, self.scale, delta);
        } else if self.edit_shown {
            let panel = self.edit_panel();
            let bounds = self.edit_pane();
            self.edit.prepare(
                bounds,
                [
                    panel.width + 20.0 * self.scale,
                    panel.height + 20.0 * self.scale,
                ],
                styles,
                atlas,
                self.scale,
                delta,
            );
        }
    }

    pub fn copy_text(
        &self,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> Result<String, String> {
        crate::maps::maps::write_filters(&self.filters, registry, blocks)
    }
    pub fn paste_text(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        world: &World,
    ) -> Result<(), String> {
        self.filters = crate::maps::maps::decode_filters(text, registry)?;
        self.rebuild(world);
        Ok(())
    }

    pub fn editing_logic(&self) -> bool {
        self.editing_logic.is_some()
    }

    pub fn finish_logic(&mut self, code: Option<String>) {
        let index = self.editing_logic.take().unwrap();
        if let Some(code) = code {
            let FilterKind::Logic(filter) = &mut self.filters[index].kind else {
                unreachable!()
            };
            filter.code = Some(code);
        }
    }

    fn set_block(&mut self, index: usize, option: usize, value: ContentRef, world: &World) {
        let FilterOption::Block {
            name, selection, ..
        } = self.filters[index].options()[option]
        else {
            unreachable!()
        };
        self.filters[index].set_option(
            name,
            FilterOption::Block {
                name,
                value,
                selection,
            },
        );
        self.update_preview(world);
    }

    pub fn paste_block(
        &mut self,
        index: usize,
        option: usize,
        name: &str,
        registry: &ContentRegistry,
        world: &World,
    ) {
        let FilterOption::Block { selection, .. } = self.filters[index].options()[option] else {
            unreachable!()
        };
        if let Some(id) = registry.id(ContentType::Block, name) {
            let block = world.blocks.current(id);
            if selection.accepts(block, &world.block_ref(Blocks::AIR)) {
                self.set_block(index, option, block.reference(), world);
            }
        }
    }

    fn preview_area(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(
            8.0 * s,
            80.0 * s,
            self.width / 2.0 - 13.0 * s,
            self.height - 144.0 * s,
        )
    }

    fn preview_bounds(&self) -> Bounds {
        let area = self.preview_area();
        let width = self.preview.width as f32;
        let height = self.preview.height as f32;
        let fit = (area.width / width).min(area.height / height);
        Bounds::new(
            area.x + (area.width - width * fit) / 2.0,
            area.y + (area.height - height * fit) / 2.0,
            width * fit,
            height * fit,
        )
    }

    fn hit_mirror(&self) -> Option<usize> {
        if self.popup.is_some() || !self.over(self.preview_area()) {
            return None;
        }
        let bounds = self.preview_bounds();
        if bounds.width <= 0.0 || bounds.height <= 0.0 {
            return None;
        }
        let mut best = None;
        let mut distance = f32::MAX;
        let mut count = 0;
        for (index, filter) in self.filters.iter().enumerate() {
            let FilterKind::Mirror(mirror) = &filter.kind else {
                continue;
            };
            let px = bounds.x + mirror.axis_x.clamp(0.0, 1.0) * bounds.width;
            let py = bounds.y + mirror.axis_y.clamp(0.0, 1.0) * bounds.height;
            let mut direction = Vec2::ZERO;
            direction.trns_exact(mirror.angle as f32 - 90.0, 1.0);
            let next =
                ((self.pointer[0] - px) * direction.y - (self.pointer[1] - py) * direction.x).abs();
            if next < distance {
                best = Some(index);
                distance = next;
            }
            count += 1;
        }
        let pad = 16.0 * self.scale;
        if distance <= pad
            || (count == 1
                && Bounds::new(
                    bounds.x - pad,
                    bounds.y - pad,
                    bounds.width + pad * 2.0,
                    bounds.height + pad * 2.0,
                )
                .contains(self.pointer[0], self.pointer[1]))
        {
            best
        } else {
            None
        }
    }
    fn drag_mirror(&mut self, index: usize, world: &World, force: bool) {
        let bounds = self.preview_bounds();
        let FilterKind::Mirror(mirror) = &mut self.filters[index].kind else {
            unreachable!()
        };
        mirror.axis_x = ((self.pointer[0] - bounds.x) / bounds.width).clamp(0.0, 1.0);
        mirror.axis_y = ((self.pointer[1] - bounds.y) / bounds.height).clamp(0.0, 1.0);
        let now = Instant::now();
        if force
            || self
                .last_drag
                .is_none_or(|last| now.duration_since(last) >= Duration::from_millis(33))
        {
            self.last_drag = Some(now);
            self.update_preview(world);
        }
    }

    fn over(&self, bounds: Bounds) -> bool {
        bounds.contains(self.pointer[0], self.pointer[1])
    }

    fn types(&self) -> impl Iterator<Item = &'static str> {
        Filter::ALL_TYPES
            .into_iter()
            .filter(|class| !self.applied || !Filter::is_post_type(class))
    }

    fn footer(&self) -> Vec<(Hit, Bounds, &'static str, &'static str)> {
        let s = self.scale;
        let count = if self.applied { 5.0 } else { 4.0 };
        let cell = (184.0 * s).min(self.width / count);
        [
            (Hit::Back, "@back", "left"),
            (Hit::Apply, "@editor.apply", "ok"),
            (Hit::Randomize, "@editor.randomize", "refresh"),
            (Hit::Edit, "@edit", "edit"),
            (Hit::Add, "@add", "add"),
        ]
        .into_iter()
        .filter(|(hit, _, _)| self.applied || *hit != Hit::Apply)
        .enumerate()
        .map(|(index, (hit, text, icon))| {
            let x = self.width / 2.0 - count * cell / 2.0 + index as f32 * cell;
            (
                hit,
                Bounds::new(x + 2.0 * s, 8.0 * s, cell - 4.0 * s, 64.0 * s),
                text,
                icon,
            )
        })
        .collect()
    }

    fn card_pane(&self) -> Bounds {
        let area = self.preview_area();
        Bounds::new(
            area.x + area.width + 10.0 * self.scale,
            area.y,
            area.width,
            area.height,
        )
    }

    fn cards(&self) -> (Vec<Card>, f32) {
        let s = self.scale;
        let pane = self.cards_pane.widget;
        let columns = ((self.width / 2.0 / (290.0 * s)) as usize).max(1);
        let mut cards = Vec::new();
        let mut height = 0.0;
        for (row, filters) in self.filters.chunks(columns).enumerate() {
            let top = pane.y + pane.height - height - 3.0 * s;
            let mut row_height = 0.0_f32;
            let start = cards.len();
            for (column, filter) in filters.iter().enumerate() {
                let index = row * columns + column;
                let left = pane.x + (3.0 + column as f32 * 286.0) * s;
                let mut actions = Vec::new();
                for action in [
                    Action::Remove,
                    Action::Copy,
                    Action::Down,
                    Action::Up,
                    Action::Randomize,
                ] {
                    if (action == Action::Down && index + 1 == self.filters.len())
                        || (action == Action::Up && index == 0)
                    {
                        continue;
                    }
                    let x = left + (238.0 - actions.len() as f32 * 37.0) * s;
                    actions.push((action, Bounds::new(x, top - 42.0 * s, 42.0 * s, 42.0 * s)));
                }
                let mut y = top - 48.0 * s;
                let mut options = Vec::new();
                for option in filter.options() {
                    let (width, size, pad) = match option {
                        FilterOption::Slider { .. } => (262.0, 42.0, 3.0),
                        FilterOption::Toggle { .. } => (268.0, 32.0, 5.0),
                        FilterOption::Block { .. } | FilterOption::Code => (48.0, 48.0, 4.0),
                    };
                    let x = left
                        + (6.0
                            + if matches!(option, FilterOption::Toggle { .. }) {
                                0.0
                            } else {
                                pad
                            })
                            * s;
                    y -= (pad + size) * s;
                    options.push((option, Bounds::new(x, y, width * s, size * s)));
                    y -= pad * s;
                }
                row_height = row_height.max(top - y + 6.0 * s);
                cards.push(Card {
                    index,
                    bounds: Bounds::new(left, top, 280.0 * s, 0.0),
                    actions,
                    options,
                });
            }
            for card in &mut cards[start..] {
                card.bounds.y -= row_height;
                card.bounds.height = row_height;
            }
            height += row_height + 6.0 * s;
        }
        (cards, height)
    }

    fn popup_layout(&self) -> (Bounds, f32, Vec<(Hit, Bounds)>) {
        let s = self.scale;
        let (columns, cell, width, pad, entries) = match self.popup.as_ref().unwrap() {
            Popup::Add => (
                3,
                56.0,
                195.0,
                0.0,
                self.types()
                    .map(Hit::Type)
                    .chain([Hit::DefaultOres])
                    .collect::<Vec<_>>(),
            ),
            Popup::Blocks { choices, .. } => (
                10,
                38.0,
                38.0,
                3.0,
                (0..choices.len()).map(Hit::Block).collect(),
            ),
        };
        let total = entries.len().div_ceil(columns) as f32 * cell * s;
        let height = total.min(self.edit_pane().height);
        let margin = if matches!(self.popup, Some(Popup::Add)) {
            14.0 * s
        } else {
            0.0
        };
        let panel_width = (columns.min(entries.len()) as f32 * width * s
            + margin
            + if total > height { 24.0 * s } else { 0.0 })
        .min(self.width);
        let pane = Bounds::new(
            (self.width - panel_width) / 2.0,
            self.edit_pane().y + (self.edit_pane().height - height) / 2.0,
            panel_width,
            height,
        );
        let controls = entries
            .into_iter()
            .enumerate()
            .map(|(index, hit)| {
                let x = pane.x + ((index % columns) as f32 * width + pad) * s;
                let y = self.selection.widget.y + self.selection.widget.height
                    - ((index / columns + 1) as f32 * cell - pad) * s;
                (
                    hit,
                    Bounds::new(x, y, (width - 2.0 * pad) * s, (cell - 2.0 * pad) * s),
                )
            })
            .collect();
        (pane, total, controls)
    }

    fn popup_bounds(&self) -> Bounds {
        if let Some(Popup::Blocks { choices, .. }) = &self.popup {
            if choices.len() <= 100 {
                let s = self.scale;
                let (pane, _, _) = self.popup_layout();
                let width = (pane.width.max(210.0 * s) + 40.0 * s).min(self.width);
                return Bounds::new(
                    (self.width - width) / 2.0,
                    pane.y - 80.0 * s,
                    width,
                    pane.height + 144.0 * s,
                );
            }
        }
        Bounds::new(0.0, 0.0, self.width, self.height)
    }

    fn popup_back(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(
            (self.width - 210.0 * s) / 2.0,
            self.popup_bounds().y + 8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }

    fn hit(&self) -> Option<Hit> {
        if self.popup.is_some() {
            if self.over(self.popup_back()) {
                return Some(Hit::Back);
            }
            let (_, _, controls) = self.popup_layout();
            if self.over(self.selection.scroll.area) {
                return controls
                    .into_iter()
                    .find(|(_, b)| self.over(*b))
                    .map(|(hit, _)| hit);
            }
            return None;
        }
        if self.over(self.cards_pane.scroll.area) {
            for card in self.cards().0 {
                if !self.over(card.bounds) {
                    continue;
                }
                for (action, bounds) in card.actions {
                    if self.over(bounds) {
                        return Some(Hit::Card(card.index, action));
                    }
                }
                for (option, (_, bounds)) in card.options.into_iter().enumerate() {
                    if self.over(bounds) {
                        return Some(Hit::Option(card.index, option));
                    }
                }
            }
        }
        self.footer()
            .into_iter()
            .find(|(_, b, _, _)| self.over(*b))
            .map(|(hit, _, _, _)| hit)
    }

    fn scroll_mut(&mut self) -> &mut ScrollPane {
        if self.popup.is_some() {
            &mut self.selection.scroll
        } else {
            &mut self.cards_pane.scroll
        }
    }

    fn open_popup(&mut self, popup: Popup) {
        self.popup = Some(popup);
        self.selection = Pane::default();
        self.selection.scroll.set_scrolling_disabled(true, false);
        self.tooltips.clear();
    }

    pub fn tooltip_targets(&mut self, world: &World, bundle: &Bundle) -> Vec<TooltipTarget> {
        if self.edit_shown || self.editing_logic() {
            return Vec::new();
        }
        let mut out = Vec::new();
        let mut add = |hit, mut bounds: Bounds, pane: Bounds, label: &str| {
            let right = (bounds.x + bounds.width).min(pane.x + pane.width);
            bounds.x = bounds.x.max(pane.x);
            bounds.width = right - bounds.x;
            let top = (bounds.y + bounds.height).min(pane.y + pane.height);
            bounds.y = bounds.y.max(pane.y);
            bounds.height = top - bounds.y;
            if bounds.height > 0.0 && bounds.width > 0.0 {
                out.push((hit, bounds, label.to_owned()));
            }
        };
        match &self.popup {
            Some(Popup::Add) => {}
            Some(Popup::Blocks { choices, .. }) => {
                let (_, _, controls) = self.popup_layout();
                let pane = self.selection.scroll.area;
                for (hit, bounds) in controls {
                    let Hit::Block(index) = hit else {
                        unreachable!()
                    };
                    let block = world.resolve_block(&choices[index]);
                    let text = if block.is_air() {
                        bundle.resolve("@none")
                    } else {
                        &block.localized_name
                    };
                    add(hit, bounds, pane, text);
                }
            }
            None => {
                let pane = self.cards_pane.scroll.area;
                for card in self.cards().0 {
                    for (action, bounds) in card.actions {
                        add(
                            Hit::Card(card.index, action),
                            bounds,
                            pane,
                            bundle.resolve(action.labels().1),
                        );
                    }
                }
            }
        }
        out.into_iter()
            .map(|(hit, bounds, text)| TooltipTarget {
                tooltip: self
                    .tooltips
                    .entry(hit)
                    .or_insert_with(|| Tooltip::new(text))
                    .clone(),
                bounds,
            })
            .collect()
    }

    fn edit_pane(&self) -> Bounds {
        Bounds::new(
            0.0,
            80.0 * self.scale,
            self.width,
            self.height - 144.0 * self.scale,
        )
    }

    fn edit_panel(&self) -> Bounds {
        let height = if self.applied { 180.0 } else { 240.0 } * self.scale;
        let pane = self.edit.widget;
        Bounds::new(
            pane.x + (pane.width - 280.0 * self.scale) / 2.0,
            pane.y + (pane.height - height) / 2.0,
            280.0 * self.scale,
            height,
        )
    }

    fn edit_controls(&self) -> Vec<(EditHit, Bounds, &'static str, &'static str)> {
        let s = self.scale;
        let panel = self.edit_panel();
        let mut out = vec![(
            EditHit::Back,
            Bounds::new((self.width - 210.0 * s) / 2.0, 8.0 * s, 210.0 * s, 64.0 * s),
            "@back",
            "left",
        )];
        for (index, (hit, label, icon)) in [
            (EditHit::Copy, "@copy.clipboard", "copy"),
            (EditHit::Paste, "@load.clipboard", "download"),
            (EditHit::Clear, "@clear", "none"),
            (EditHit::Reset, "@settings.reset", "refresh"),
        ]
        .into_iter()
        .enumerate()
        {
            if hit == EditHit::Reset && self.applied {
                continue;
            }
            out.push((
                hit,
                Bounds::new(
                    panel.x,
                    panel.y + panel.height - (index + 1) as f32 * 60.0 * s,
                    280.0 * s,
                    60.0 * s,
                ),
                label,
                icon,
            ));
        }
        out
    }

    fn edit_hit(&self) -> Option<EditHit> {
        self.edit_controls()
            .into_iter()
            .find(|(hit, bounds, _, _)| {
                (*hit != EditHit::Paste || self.clipboard_available)
                    && (*hit == EditHit::Back || self.over(self.edit.scroll.area))
                    && bounds.contains(self.pointer[0], self.pointer[1])
            })
            .map(|(hit, _, _, _)| hit)
    }

    fn input_edit(&mut self, event: UiInput, world: &World) -> Vec<GenerateCommand> {
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if self.edit.scroll.drag(self.pointer) {
                    self.edit_pressed = None;
                }
            }
            UiInput::PointerDown => {
                self.edit_pressed = if self.edit.scroll.press(self.pointer, true) {
                    None
                } else {
                    self.edit_hit()
                };
            }
            UiInput::PointerUp => {
                if self.edit.scroll.release(self.pointer) {
                    self.edit_pressed = None;
                }
                let pressed = self.edit_pressed.take();
                if pressed == self.edit_hit() {
                    match pressed {
                        Some(EditHit::Back) => self.edit_shown = false,
                        Some(EditHit::Copy) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Copy);
                        }
                        Some(EditHit::Paste) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Paste);
                        }
                        Some(EditHit::Clear) => {
                            self.edit_shown = false;
                            self.filters.clear();
                            self.rebuild(world);
                        }
                        Some(EditHit::Reset) => {
                            self.edit_shown = false;
                            commands.push(GenerateCommand::Reset);
                        }
                        None => {}
                    }
                }
            }
            UiInput::KeyEscape => {
                self.edit_shown = false;
                self.edit_pressed = None;
            }
            UiInput::Scroll { amount } => self.edit.scroll.wheel(0.0, amount),
            _ => {}
        }
        commands
    }

    fn drag_slider(&mut self, index: usize, option: usize, bounds: Bounds) {
        let FilterOption::Slider {
            name,
            min,
            max,
            step,
            ..
        } = self.filters[index].options()[option]
        else {
            unreachable!()
        };
        let inset = (4.0 + 29.0 / 2.0) * self.scale;
        let progress = (self.pointer[0] - bounds.x - inset) / (bounds.width - 2.0 * inset);
        let raw = min + (max - min) * progress;
        let value = slider_value(raw, min, max, step);
        self.slider_values.insert((index, option), value);
        self.filters[index].set_option(
            name,
            FilterOption::Slider {
                name,
                value,
                min,
                max,
                step,
            },
        );
    }

    fn block_at(&self) -> Option<(usize, usize)> {
        if let Some(Hit::Option(index, option)) = self.hit() {
            if matches!(
                self.filters[index].options()[option],
                FilterOption::Block { .. }
            ) {
                return Some((index, option));
            }
        }
        None
    }

    fn down(&mut self, world: &World) {
        let hit = self.hit();
        let mut slider = None;
        if let Some(Hit::Option(index, option)) = hit {
            let (value, bounds) = &self.cards().0[index].options[option];
            if matches!(value, FilterOption::Slider { .. }) {
                slider = Some((index, option, *bounds));
            }
        }
        let point = self.pointer;
        if self.scroll_mut().press(point, slider.is_none()) {
            self.pressed = None;
            return;
        }
        self.pressed = hit;
        self.slider = slider;
        if let Some((index, option, bounds)) = slider {
            self.drag_slider(index, option, bounds);
        } else if let Some(index) = self.hit_mirror() {
            self.dragging_mirror = Some(index);
            self.drag_mirror(index, world, true);
        }
    }

    fn back(&mut self, commands: &mut Vec<GenerateCommand>) {
        if self.popup.take().is_some() {
            self.tooltips.clear();
        } else if self.applied {
            self.hide();
        } else {
            commands.push(GenerateCommand::Store);
        }
    }

    fn clicked(
        &mut self,
        hit: Hit,
        world: &mut World,
        registry: &ContentRegistry,
        commands: &mut Vec<GenerateCommand>,
    ) {
        match hit {
            Hit::Back => self.back(commands),
            Hit::Apply => commands.push(GenerateCommand::Apply),
            Hit::Edit => {
                self.edit_shown = true;
                self.edit_pressed = None;
                self.edit = Pane::default();
            }
            Hit::Randomize => {
                for filter in &mut self.filters {
                    filter.randomize(&mut world.rng);
                }
                self.update_preview(world);
            }
            Hit::Add => self.open_popup(Popup::Add),
            Hit::Type(class) => {
                let mut filter = Filter::default_type(class, registry);
                filter.randomize(&mut world.rng);
                self.filters.push(filter);
                self.popup = None;
                self.rebuild(world);
            }
            Hit::DefaultOres => {
                crate::maps::maps::add_default_ores(&mut self.filters, world);
                self.popup = None;
                self.rebuild(world);
            }
            Hit::Card(index, Action::Randomize) => {
                self.filters[index].randomize(&mut world.rng);
                self.update_preview(world);
            }
            Hit::Card(index, action) => {
                match action {
                    Action::Up => self.filters.swap(index, index - 1),
                    Action::Down => self.filters.swap(index, index + 1),
                    Action::Copy => {
                        let mut copy = self.filters[index].clone();
                        copy.randomize(&mut world.rng);
                        self.filters.insert(index + 1, copy);
                    }
                    Action::Remove => {
                        self.filters.remove(index);
                    }
                    Action::Randomize => unreachable!(),
                }
                self.rebuild(world);
            }
            Hit::Option(index, option) => match self.filters[index].options()[option] {
                FilterOption::Block { selection, .. } => {
                    let air = world.block_ref(Blocks::AIR);
                    let choices = world
                        .blocks
                        .iter()
                        .filter(|b| selection.accepts(b, &air))
                        .map(|block| block.reference())
                        .collect();
                    self.open_popup(Popup::Blocks {
                        filter: index,
                        option,
                        choices,
                    });
                }
                FilterOption::Toggle { name, value } => {
                    self.filters[index].set_option(
                        name,
                        FilterOption::Toggle {
                            name,
                            value: !value,
                        },
                    );
                    self.update_preview(world);
                }
                FilterOption::Code => {
                    let FilterKind::Logic(filter) = &self.filters[index].kind else {
                        unreachable!()
                    };
                    self.editing_logic = Some(index);
                    commands.push(GenerateCommand::EditLogic(
                        filter.code.clone().unwrap_or_default(),
                    ));
                }
                FilterOption::Slider { .. } => unreachable!(),
            },
            Hit::Block(index) => {
                let Some(Popup::Blocks {
                    filter,
                    option,
                    choices,
                }) = self.popup.take()
                else {
                    unreachable!()
                };
                self.set_block(filter, option, choices[index].clone(), world);
                self.tooltips.clear();
            }
        }
    }

    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        registry: &ContentRegistry,
    ) -> Vec<GenerateCommand> {
        if self.edit_shown {
            return self.input_edit(event, world);
        }
        let mut commands = Vec::new();
        match event {
            UiInput::PointerMoved { x, y } => {
                if self.scroll_mut().drag([x, y]) {
                    self.pressed = None;
                }
                self.pointer = [x, y];
                if let Some((index, option, bounds)) = self.slider {
                    self.drag_slider(index, option, bounds);
                }
                if let Some(index) = self.dragging_mirror {
                    self.drag_mirror(index, world, false);
                }
            }
            UiInput::Scroll { amount } => {
                if self.popup.is_some() || self.over(self.card_pane()) {
                    self.scroll_mut().wheel(0.0, amount);
                }
            }
            UiInput::KeyEscape => self.back(&mut commands),
            UiInput::PointerDown => self.down(world),
            UiInput::PointerMiddleDown => {
                if let Some((index, option)) = self.block_at() {
                    let FilterOption::Block { value, .. } = &self.filters[index].options()[option]
                    else {
                        unreachable!()
                    };
                    commands.push(GenerateCommand::CopyBlock(
                        world.resolve_block(value).name.clone(),
                    ));
                }
            }
            UiInput::PointerRightDown => self.right_pressed = self.block_at(),
            UiInput::PointerRightUp => {
                if let Some((index, option)) = self.right_pressed.take() {
                    if self.block_at() == Some((index, option)) {
                        commands.push(GenerateCommand::PasteBlock(index, option));
                    }
                }
            }
            UiInput::PointerUp => {
                let point = self.pointer;
                if self.scroll_mut().release(point) {
                    self.pressed = None;
                }
                let pressed = self.pressed.take();
                if let Some((index, option, bounds)) = self.slider.take() {
                    self.drag_slider(index, option, bounds);
                    self.update_preview(world);
                } else if let Some(index) = self.dragging_mirror.take() {
                    self.drag_mirror(index, world, true);
                } else if let Some(hit) = pressed {
                    if self.hit() == Some(hit) {
                        self.clicked(hit, world, registry, &mut commands);
                    }
                }
            }
            _ => {}
        }
        commands
    }
}

pub(super) fn button(
    list: &mut DrawList,
    styles: &Styles,
    bounds: Bounds,
    scale: f32,
    pressed: bool,
    checked: bool,
    over: bool,
) {
    let state = if pressed {
        "down"
    } else if checked {
        "checked"
    } else if over {
        "over"
    } else {
        "up"
    };
    if let Some(drawable) = styles.get("flatTogglet").drawable(state) {
        drawable.draw(list, bounds, scale, 1.0);
    }
}
