// Source: core/src/mindustry/editor/WaveInfoDialog.java
use super::{WaveGraph, WaveGraphLayout};
use crate::{
    ctype::ContentRef,
    world::TileRef,
    ai::WaveSpawner,
    arc::{
        math::{Mathf, Rand},
        util::strings,
        scene::ui::scroll_pane::{DrawableMetrics, ScrollPane},
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
        scene::ui::tooltip::{Tooltip, TooltipTarget},
    },
    content::{Blocks, ContentRegistry},
    core::World,
    entities::UnitWorld,
    game::{Rules, SpawnGroup, SpawnGroupRef, SpawnGroups, Team, Waves},
    graphics::{Pal, draw::{DrawList, FontKind, TextureRegion, align}},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code, icon_font},
        menu_builder::{MenuAssetSource, PaneGesture},
    },
};
use std::{cmp::Ordering, io, time::Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum WaveInfoCommand {
    Copy(String),
    Paste,
    Info(String),
    Error(String),
    TextField(TextFieldCommand),
}
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WaveSort {
    Begin,
    Health,
    Type,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Search,
    Begin,
    End,
    Spacing,
    Amount,
    Scaling,
    Max,
    Shields,
    ShieldScaling,
}
struct Field {
    kind: FieldKind,
    group: Option<SpawnGroupRef>,
    row: Option<usize>,
    field: TextField,
    bounds: Bounds,
}
#[derive(Clone, PartialEq, Eq)]
enum Hit {
    Close,
    Edit,
    Random,
    Add,
    Sort,
    Filter,
    Expand(SpawnGroupRef),
    Copy(SpawnGroupRef),
    Effect(SpawnGroupRef),
    Unit(SpawnGroupRef),
    Remove(SpawnGroupRef),
    Guardian(SpawnGroupRef),
    Team(SpawnGroupRef),
    Spawn(SpawnGroupRef),
    Choice(usize),
    PopupClose,
}
#[derive(Clone)]
enum UnitChoice {
    Filter,
    Add,
    Change(SpawnGroupRef),
}
struct SpawnChoice {
    tile: TileRef,
    label: String,
    checked: bool,
}
enum Popup {
    Edit,
    Confirm(bool),
    Sort,
    Units(UnitChoice, Vec<ContentRef>),
    Effects(SpawnGroupRef, Vec<crate::type_::StatusEffectRef>),
    Team(SpawnGroupRef),
    Spawn(SpawnGroupRef, Vec<SpawnChoice>, usize, bool),
}

#[derive(Clone, Copy)]
enum PanTarget {
    Groups,
    Choices,
}
enum ScrollFocus {
    Dialog,
    Groups,
    Graph,
}

fn vertical_pane() -> ScrollPane {
    ScrollPane {
        disable: [true, false],
        ..ScrollPane::default()
    }
}

/// One edited group list: the graph reads the same groups instead of a cloned presentation model.
/// Listeners and expandedGroup retain the original receiver through Seq edits.
pub struct WaveInfoDialog {
    pub shown: bool,
    pub graph: WaveGraph,
    clipboard_load_enabled: bool,
    frame: DialogFrame,
    expanded: Option<SpawnGroupRef>,
    search: i32,
    filter_type: Option<ContentRef>,
    sort: WaveSort,
    reverse: bool,
    checked_spawns: bool,
    fields: Vec<Field>,
    visible: Vec<SpawnGroupRef>,
    group_scroll: ScrollPane,
    scroll_focus: ScrollFocus,
    popup: Option<Popup>,
    popup_scroll: ScrollPane,
    pressed: Option<Hit>,
    tips: Vec<(Hit, Tooltip)>,
    middle_group: Option<SpawnGroupRef>,
    drag: Option<(PanTarget, PaneGesture)>,
}
impl Default for WaveInfoDialog {
    fn default() -> Self {
        Self {
            shown: false,
            graph: WaveGraph::new(),
            clipboard_load_enabled: false,
            frame: DialogFrame::default(),
            expanded: None,
            search: -1,
            filter_type: None,
            sort: WaveSort::Begin,
            reverse: false,
            checked_spawns: false,
            fields: Vec::new(),
            visible: Vec::new(),
            group_scroll: vertical_pane(),
            scroll_focus: ScrollFocus::Dialog,
            popup: None,
            popup_scroll: vertical_pane(),
            pressed: None,
            tips: Vec::new(),
            middle_group: None,
            drag: None,
        }
    }
}
impl WaveInfoDialog {
    pub fn set_clipboard_available(&mut self, text: Option<&str>) {
        self.clipboard_load_enabled = text.is_some_and(|s| s.starts_with('['));
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.layout_scroll();
        self.layout();
    }
    pub fn show(
        &mut self,
        rules: &Rules,
        waves: &mut Waves,
        registry: &ContentRegistry,
        units: &UnitWorld,
        pointer: [f32; 2],
        metrics: &impl TextMetrics,
    ) -> Result<(), String> {
        self.shown = true;
        self.frame.pointer = pointer;
        self.pressed = None;
        self.middle_group = None;
        self.drag = None;
        self.checked_spawns = false;
        self.popup = None;
        self.tips.clear();
        self.group_scroll = vertical_pane();
        self.scroll_focus = ScrollFocus::Dialog;
        // Original JsonIO.copy owns an editing copy; hidden transfers that very list to Rules.
        let original = if rules.spawns.is_empty() {
            waves.get(registry)?
        } else {
            rules.spawns.clone()
        };
        let copies = if original.is_null() {
            SpawnGroups::null()
        } else {
            original.iter().map(|g| {
                g.to_json(registry)
                    .and_then(|v| SpawnGroup::from_json_runtime(&v, registry, units))
                    .map(SpawnGroupRef::new)
            }).collect::<Result<SpawnGroups, _>>()?
        };
        let copies = if copies.is_null() { SpawnGroups::new() } else { copies };
        self.graph = WaveGraph::new();
        self.graph.input(UiInput::PointerMoved { x: pointer[0], y: pointer[1] });
        self.fields.clear();
        self.replace_groups(copies);
        self.expanded = None;
        self.rebuild(units, metrics);
        Ok(())
    }
    fn replace_groups(&mut self, groups: SpawnGroups) {
        self.graph.groups = groups;
    }
    fn hide(&mut self, rules: &mut Rules) {
        rules.spawns = self.graph.groups.clone();
        self.shown = false;
        self.popup = None;
        self.drag = None;
        self.group_scroll.cancel();
        self.group_scroll.panning = false;
        self.popup_scroll.cancel();
        self.popup_scroll.panning = false;
        self.tips.clear();
        for f in &mut self.fields {
            f.field.set_focused(false);
        }
    }
    pub fn act(&mut self, delta_seconds: f32) {
        if self.shown {
            self.layout_scroll();
            self.group_scroll.act(delta_seconds);
            if self.popup.is_some() {
                self.popup_scroll.act(delta_seconds);
            }
            self.layout();
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.popup.is_some() {
            return None;
        }
        self.fields
            .iter()
            .find(|f| f.field.focused())
            .map(|f| f.field.instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        for f in &mut self.fields {
            f.field.cancel_native_repeat(id);
        }
    }
    fn field(
        kind: FieldKind,
        group: Option<SpawnGroupRef>,
        row: Option<usize>,
        text: String,
        metrics: &impl TextMetrics,
    ) -> Field {
        let mut field = TextField::default();
        field.filter = Some(if kind == FieldKind::Scaling {
            TextFieldFilter::FloatsOnly
        } else {
            TextFieldFilter::DigitsOnly
        });
        if kind == FieldKind::Search {
            field.max_length = 8;
            field.message_text = Some("@waves.search".into());
        }
        if kind == FieldKind::End {
            field.message_text = Some("∞".into());
        }
        field.set_text(&text, metrics);
        Field {
            kind,
            group,
            row,
            field,
            bounds: Bounds::default(),
        }
    }
    fn rebuild(&mut self, units: &UnitWorld, metrics: &impl TextMetrics) {
        self.tips.retain(|(hit, _)| matches!(hit, Hit::Filter));
        let sort = self.sort;
        self.graph.groups.sort_by(|a, b| {
            let scores = |g: &SpawnGroup| {
                let reference = g.unit_type_ref().unwrap();
                match sort {
                    WaveSort::Begin => (g.begin as f32, reference.id() as f32),
                    WaveSort::Health => (units.resolve_unit_type(&reference).health, g.begin as f32),
                    WaveSort::Type => (reference.id() as f32, g.begin as f32),
                }
            };
            let (a1, a2) = scores(&a.borrow());
            let (b1, b2) = scores(&b.borrow());
            java_float_cmp(a1, b1).then_with(|| java_float_cmp(a2, b2))
        });
        if self.reverse { self.graph.groups.reverse(); }
        self.visible.clear();
        for reference in self.graph.groups.iter() {
            let mut g = reference.borrow_mut();
            if g.effect.as_ref() == Some(units.status_none()) { g.effect = None; }
            if (self.search >= 0 && g.get_spawned(self.search) <= 0)
                || self.filter_type.as_ref().is_some_and(|t| g.unit_type_ref().as_ref() != Some(t))
            {
                continue;
            }
            drop(g);
            self.visible.push(reference);
        }
        let old_search = self
            .fields
            .iter()
            .position(|f| f.kind == FieldKind::Search)
            .map(|i| self.fields.remove(i));
        self.fields.clear();
        self.fields.push(old_search.unwrap_or_else(|| {
            Self::field(
                FieldKind::Search,
                None,
                None,
                if self.search < 0 {
                    String::new()
                } else {
                    (self.search + 1).to_string()
                },
                metrics,
            )
        }));
        for (row, reference) in self.visible.iter().enumerate() {
            if self.expanded.as_ref() != Some(reference) { continue; }
            let g = reference.borrow();
            for (kind, text) in [
                (FieldKind::Begin, g.begin.wrapping_add(1).to_string()),
                (
                    FieldKind::End,
                    if g.end == SpawnGroup::NEVER {
                        String::new()
                    } else {
                        g.end.wrapping_add(1).to_string()
                    },
                ),
                (FieldKind::Spacing, g.spacing.to_string()),
                (FieldKind::Amount, g.unit_amount.to_string()),
                (
                    FieldKind::Scaling,
                    crate::arc::util::strings::fixed(
                        if Mathf::zero(g.unit_scaling) {
                            0.0
                        } else {
                            (1.0 / g.unit_scaling).max(0.0)
                        },
                        2,
                    ),
                ),
                (FieldKind::Max, g.max.to_string()),
                (FieldKind::Shields, (g.shields as i32).to_string()),
                (
                    FieldKind::ShieldScaling,
                    (g.shield_scaling as i32).to_string(),
                ),
            ] {
                self.fields
                    .push(Self::field(kind, Some(reference.clone()), Some(row), text, metrics));
            }
        }
        self.graph.rebuild(units);
        self.layout_scroll();
        self.layout();
    }
    fn panel(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(12.0 * s, 82.0 * s, 390.0 * s, self.frame.height - 148.0 * s)
    }
    fn list_pane(&self) -> Bounds {
        let p = self.panel();
        let s = self.frame.scale;
        Bounds::new(p.x, p.y + 78.0 * s, p.width, p.height - 132.0 * s)
    }
    fn row_height(&self, group: &SpawnGroupRef) -> f32 {
        if self.expanded.as_ref() == Some(group) {
            436.0 * self.frame.scale
        } else {
            62.0 * self.frame.scale
        }
    }
    fn row_bounds(&self, row: usize) -> Bounds {
        let p = self.list_pane();
        let top = p.y + p.height + self.group_scroll.visual_scroll(1)
            - self.visible.iter().take(row).map(|group| self.row_height(group)).sum::<f32>();
        let height = self.row_height(&self.visible[row]);
        Bounds::new(
            p.x + 16.0 * self.frame.scale,
            top - height,
            340.0 * self.frame.scale,
            height - 16.0 * self.frame.scale,
        )
    }
    fn set_scroll_style(&mut self, assets: &impl MenuAssetSource) {
        let s = self.frame.scale;
        let metric = |name: &str| {
            let region = assets.region(name);
            DrawableMetrics {
                min_width: region.width * s,
                min_height: region.height * s,
                ..Default::default()
            }
        };
        for scroll in [&mut self.group_scroll, &mut self.popup_scroll] {
            scroll.style.v_scroll = Some(metric("scroll"));
            scroll.style.v_knob = Some(metric("scroll-knob-vertical-black"));
        }
    }
    fn layout_scroll(&mut self) {
        let list = self.list_pane();
        let total: f32 = self.visible.iter().map(|group| self.row_height(group)).sum();
        self.group_scroll.layout(list.width, list.height, [list.width, total]);
        if matches!(self.popup, None | Some(Popup::Confirm(_) | Popup::Team(_))) {
            return;
        }
        let pane = self.choice_pane();
        let height = self.choice_height() * self.frame.scale;
        self.popup_scroll.layout(pane.width, pane.height, [pane.width, height]);
    }
    fn draw_scrollbar(list: &mut DrawList, styles: &Styles, scroll: &mut ScrollPane, pane: Bounds, s: f32) {
        if scroll.scroll[1] {
            scroll.prepare_draw();
            for (key, rect) in [("vScroll", scroll.v_scroll_bounds), ("vScrollKnob", scroll.v_knob_bounds)] {
                let bounds = Bounds::new(pane.x + rect.x, pane.y + rect.y, rect.width, rect.height);
                styles.get("defaultPane").drawable(key).unwrap().draw(list, bounds, s, scroll.draw_alpha());
            }
        }
    }
    fn layout(&mut self) {
        let s = self.frame.scale;
        let p = self.panel();
        let list = self.list_pane();
        let gb = Bounds::new(
            p.x + p.width + 8.0 * s,
            p.y,
            self.frame.width - p.x - p.width - 20.0 * s,
            p.height,
        );
        self.graph.set_layout(WaveGraphLayout {
            bounds: gb,
            plot: Bounds::new(
                gb.x + 10.0 * s,
                gb.y + 100.0 * s,
                gb.width - 20.0 * s,
                gb.height - 110.0 * s,
            ),
            legend: Bounds::new(
                gb.x + 4.0 * s,
                gb.y + 48.0 * s,
                gb.width - 8.0 * s,
                44.0 * s,
            ),
            modes: Bounds::new(gb.x, gb.y, gb.width, 44.0 * s),
            scale: s,
        });
        let rows: Vec<_> = self
            .visible
            .iter()
            .enumerate()
            .map(|(row, _)| self.row_bounds(row))
            .collect();
        for f in &mut self.fields {
            f.field.scale = s;
            f.bounds = if f.kind == FieldKind::Search {
                Bounds::new(
                    p.x + 32.0 * s,
                    list.y + list.height + 8.0 * s,
                    p.width - 92.0 * s,
                    40.0 * s,
                )
            } else {
                let b = rows[f.row.unwrap()];
                let (col, row, w) = match f.kind {
                    FieldKind::Begin => (0, 0, 100.0),
                    FieldKind::End => (1, 0, 100.0),
                    FieldKind::Spacing => (1, 1, 100.0),
                    FieldKind::Amount => (0, 2, 80.0),
                    FieldKind::Scaling => (1, 2, 80.0),
                    FieldKind::Max => (0, 3, 80.0),
                    FieldKind::Shields => (0, 4, 80.0),
                    FieldKind::ShieldScaling => (1, 4, 80.0),
                    FieldKind::Search => unreachable!(),
                };
                Bounds::new(
                    b.x + (8.0 + col as f32 * 124.0) * s,
                    b.y + b.height - (91.0 + row as f32 * 44.0) * s,
                    w * s,
                    36.0 * s,
                )
            };
        }
    }
    fn controls(&self) -> Vec<(Hit, Bounds, String)> {
        let s = self.frame.scale;
        let p = self.panel();
        let lp = self.list_pane();
        let footer_x = (self.frame.width - 660.0 * s) / 2.0;
        let footer = |x: f32, width: f32| Bounds::new(footer_x + x * s, 8.0 * s, width * s, 64.0 * s);
        let mut v = vec![
            (Hit::Close, footer(0.0, 210.0), "@back".into()),
            (Hit::Edit, footer(210.0, 250.0), "@edit.menu".into()),
            (Hit::Random, footer(460.0, 200.0), "@waves.random".into()),
            (
                Hit::Add,
                Bounds::new(p.x + 4.0 * s, p.y + 4.0 * s, p.width - 80.0 * s, 70.0 * s),
                "@add".into(),
            ),
            (
                Hit::Sort,
                Bounds::new(p.x + p.width - 70.0 * s, p.y + 4.0 * s, 64.0 * s, 70.0 * s),
                "@waves.sort".into(),
            ),
            (
                Hit::Filter,
                Bounds::new(
                    p.x + p.width - 52.0 * s,
                    lp.y + lp.height + 5.0 * s,
                    46.0 * s,
                    46.0 * s,
                ),
                "@waves.filter".into(),
            ),
        ];
        for (row, key) in self.visible.iter().enumerate() {
            let b = self.row_bounds(row);
            let top = b.y + b.height;
            v.push((
                Hit::Expand(key.clone()),
                Bounds::new(b.x, top - 46.0 * s, b.width, 46.0 * s),
                String::new(),
            ));
            for (i, h) in [
                Hit::Copy(key.clone()),
                Hit::Effect(key.clone()),
                Hit::Unit(key.clone()),
                Hit::Remove(key.clone()),
            ]
            .into_iter()
            .enumerate()
            {
                v.push((
                    h,
                    Bounds::new(
                        b.x + b.width - (4 - i) as f32 * 38.0 * s,
                        top - 46.0 * s,
                        38.0 * s,
                        46.0 * s,
                    ),
                    match i {
                        0 => "@editor.copy",
                        1 => "@waves.guardian",
                        2 => "@stat.unittype",
                        _ => "@waves.remove",
                    }
                    .into(),
                ));
            }
            if self.expanded.as_ref() == Some(key) {
                let g = key.borrow();
                v.push((
                    Hit::Guardian(key.clone()),
                    Bounds::new(b.x + 8.0 * s, top - 315.0 * s, 250.0 * s, 34.0 * s),
                    "@waves.guardian".into(),
                ));
                v.push((
                    Hit::Team(key.clone()),
                    Bounds::new(b.x + 120.0 * s, top - 358.0 * s, 38.0 * s, 38.0 * s),
                    String::new(),
                ));
                v.push((
                    Hit::Spawn(key.clone()),
                    Bounds::new(b.x + 120.0 * s, top - 402.0 * s, 160.0 * s, 36.0 * s),
                    if g.spawn == -1 {
                        "@waves.spawn.all".into()
                    } else {
                        format!(
                            "{}, {}",
                            crate::arc::math::geom::Point2::x(g.spawn),
                            crate::arc::math::geom::Point2::y(g.spawn)
                        )
                    },
                ));
            }
        }
        v
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        self.controls()
            .into_iter()
            .rev()
            .find(|(h, b, _)| {
                b.contains(x, y)
                    && (!matches!(
                        h,
                        Hit::Expand(_)
                            | Hit::Copy(_)
                            | Hit::Effect(_)
                            | Hit::Unit(_)
                            | Hit::Remove(_)
                            | Hit::Guardian(_)
                            | Hit::Team(_)
                            | Hit::Spawn(_)
                    ) || self.list_pane().contains(x, y))
            })
            .map(|v| v.0)
    }
    // The middle-button listener belongs to the whole group header, including its icons.
    fn group_header(&self) -> Option<SpawnGroupRef> {
        match self.hit() {
            Some(Hit::Expand(group) | Hit::Copy(group) | Hit::Effect(group)
                | Hit::Unit(group) | Hit::Remove(group)) => Some(group),
            _ => None,
        }
    }
    pub fn tooltip_targets(&mut self, units: &UnitWorld, bundle: &Bundle) -> Vec<TooltipTarget> {
        let mut listeners = std::mem::take(&mut self.tips);
        let mut tips = Vec::new();
        let mut targets = Vec::new();
        let mut add = |hit: Hit, bounds: Bounds, text: &str| {
            let tooltip = if let Some(i) = listeners.iter().position(|(key, _)| key == &hit) {
                listeners.swap_remove(i).1
            } else {
                Tooltip::new(text)
            };
            tips.push((hit, tooltip.clone()));
            targets.push(TooltipTarget { tooltip, bounds });
        };
        match &self.popup {
            Some(Popup::Team(_)) => {
                add(Hit::Choice(0), self.choice_bounds(0), bundle.resolve("@none"));
                for (i, team) in Team::base_teams().iter().enumerate() {
                    add(Hit::Choice(i + 1), self.choice_bounds(i + 1), team.localized(bundle));
                }
            }
            None => {
                let pane = self.list_pane();
                for (hit, mut bounds, label) in self.controls() {
                    if hit == Hit::Filter {
                        add(hit, bounds, bundle.resolve(&label));
                        continue;
                    }
                    let text = match &hit {
                        Hit::Copy(_) | Hit::Unit(_) | Hit::Remove(_) => bundle.resolve(&label),
                        Hit::Effect(group) => group.borrow().effect.as_ref().map_or_else(
                            || bundle.resolve("@none"),
                            |status| units.status_effects.resolve(status).unlockable.localized_name.as_str(),
                        ),
                        _ => continue,
                    };
                    let top = (bounds.y + bounds.height).min(pane.y + pane.height);
                    bounds.y = bounds.y.max(pane.y);
                    bounds.height = top - bounds.y;
                    if bounds.height > 0.0 {
                        add(hit, bounds, text);
                    }
                }
            }
            _ => {}
        }
        self.tips = tips;
        targets
    }
    pub fn team_hand_cursor_at(&self, [x, y]: [f32; 2]) -> bool {
        matches!(self.popup, Some(Popup::Team(_)))
            && (1..=Team::base_teams().len()).any(|i| self.choice_bounds(i).contains(x, y))
    }
    fn popup_choices(&self, units: &UnitWorld, _world: &World) -> Vec<(String, bool)> {
        match self.popup.as_ref().unwrap() {
            Popup::Edit => vec![
                ("@copy.clipboard".into(), !self.graph.groups.is_empty()),
                ("@load.clipboard".into(), self.clipboard_load_enabled),
                ("@clear".into(), true),
                ("@settings.reset".into(), true),
            ],
            Popup::Confirm(_) => vec![("@cancel".into(), true), ("@ok".into(), true)],
            Popup::Sort => vec![
                ("@waves.sort.begin".into(), true),
                ("@waves.sort.health".into(), true),
                ("@waves.sort.type".into(), true),
                ("@waves.sort.reverse".into(), true),
            ],
            Popup::Units(choice, references) => {
                let mut out = Vec::new();
                if matches!(choice, UnitChoice::Filter) {
                    out.push(("@settings.resetKey".into(), true));
                }
                out.extend(
                    references.iter().map(|reference| {
                        (units.resolve_unit_type(reference).localized_name.clone(), true)
                    }),
                );
                out
            }
            Popup::Effects(_, references) => std::iter::once(("@settings.resetKey".into(), true))
                .chain(references.iter().map(|reference| {
                    (units.status_effects.resolve(reference).unlockable.localized_name.clone(), true)
                }))
                .collect(),
            Popup::Team(_) => std::iter::once(("@none".into(), true))
                .chain(Team::base_teams().iter().map(|t| (t.name.clone(), true)))
                .collect(),
            Popup::Spawn(_, list, _, _) => list
                .iter()
                .map(|choice| (choice.label.clone(), true))
                .chain((!list.is_empty()).then_some(("@waves.spawn.all".into(), true)))
                .collect(),
        }
    }
    fn close_popup(&mut self) {
        self.popup_scroll.cancel();
        self.popup_scroll.panning = false;
        self.drag = None;
        self.pressed = None;
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            self.open(Popup::Edit);
        } else {
            self.popup = None;
        }
    }
    fn choice_height(&self) -> f32 {
        match self.popup.as_ref().unwrap() {
            Popup::Edit => 4.0 * 68.0 + 16.0,
            Popup::Sort => 120.0,
            Popup::Units(choice, units) => {
                let count = units.len() + usize::from(matches!(choice, UnitChoice::Filter));
                count.div_ceil(3) as f32 * 60.0 + 16.0
            }
            Popup::Effects(_, effects) => (effects.len() + 1).div_ceil(3) as f32 * 60.0 + 16.0,
            Popup::Spawn(_, entries, total, _) => {
                let rows = (entries.len() + 1).div_ceil(4);
                rows as f32 * 45.0 + 20.0 + if *total >= 20 { 28.0 } else { 0.0 }
            }
            Popup::Team(_) => 48.0,
            Popup::Confirm(_) => unreachable!(),
        }
    }
    fn popup_checked(&self, index: usize, _units: &UnitWorld) -> bool {
        match self.popup.as_ref().unwrap() {
            Popup::Sort => match index {
                0 => self.sort == WaveSort::Begin,
                1 => self.sort == WaveSort::Health,
                2 => self.sort == WaveSort::Type,
                _ => self.reverse,
            },
            Popup::Spawn(_, list, _, all_checked) => {
                if index == list.len() { *all_checked } else { list[index].checked }
            }
            _ => false,
        }
    }
    fn popup_bounds(&self) -> Bounds {
        match self.popup.as_ref().unwrap() {
            Popup::Confirm(_) => self.frame.center(528.0, 240.0),
            Popup::Team(_) => self.frame.center(48.0 * (Team::base_teams().len() + 1) as f32, 48.0),
            Popup::Edit => self.frame.center(304.0, self.choice_height() + 130.0),
            Popup::Sort => self.frame.center(470.0, self.choice_height() + 130.0),
            Popup::Spawn(..) => self.frame.center(460.0, self.choice_height() + 130.0),
            Popup::Units(..) | Popup::Effects(..) => {
                let width = (744.0 * self.frame.scale).min(self.frame.width);
                Bounds::new((self.frame.width - width) / 2.0, 0.0, width, self.frame.height)
            }
        }
    }
    fn popup_close(&self) -> Bounds {
        let b = self.popup_bounds();
        let s = self.frame.scale;
        Bounds::new(b.x + b.width / 2.0 - 105.0 * s, b.y + 6.0 * s, 210.0 * s, 64.0 * s)
    }
    fn choice_pane(&self) -> Bounds {
        let b = self.popup_bounds();
        if matches!(self.popup, Some(Popup::Team(_))) {
            return b;
        }
        let s = self.frame.scale;
        Bounds::new(b.x, b.y + 76.0 * s, b.width, b.height - 130.0 * s)
    }
    fn choice_bounds(&self, index: usize) -> Bounds {
        let b = self.popup_bounds();
        let s = self.frame.scale;
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            return Bounds::new(
                b.x + b.width / 2.0 + (index as f32 * 204.0 - 202.0) * s,
                b.y + 8.0 * s, 200.0 * s, 54.0 * s,
            );
        }
        let pane = self.choice_pane();
        let width = pane.width - self.popup_scroll.scroll_bar_width();
        let top = pane.y + pane.height + self.popup_scroll.visual_scroll(1);
        match self.popup.as_ref().unwrap() {
            Popup::Edit => Bounds::new(
                b.x + 12.0 * s, top - (74.0 + index as f32 * 68.0) * s, width - 24.0 * s, 64.0 * s,
            ),
            Popup::Sort if index == 3 => Bounds::new(
                b.x + width / 2.0 - 114.0 * s, top - 108.0 * s, 228.0 * s, 36.0 * s,
            ),
            Popup::Sort => {
                let w = (width - 20.0 * s) / 3.0;
                Bounds::new(b.x + 10.0 * s + index as f32 * w, top - 68.0 * s, w, 60.0 * s)
            }
            Popup::Team(_) => Bounds::new(
                b.x + (4.0 + 48.0 * index as f32) * s, b.y + 4.0 * s, 40.0 * s, 40.0 * s,
            ),
            Popup::Spawn(_, _, total, _) => {
                let w = (width - 20.0 * s) / 4.0;
                let offset = if *total >= 20 { 38.0 } else { 10.0 };
                Bounds::new(
                    b.x + 10.0 * s + (index % 4) as f32 * w,
                    top - (offset + (index / 4 + 1) as f32 * 45.0) * s, w, 45.0 * s,
                )
            }
            Popup::Units(..) | Popup::Effects(..) => {
                let w = (width - 16.0 * s) / 3.0;
                let center = (pane.height - self.choice_height() * s).max(0.0) / 2.0;
                Bounds::new(
                    b.x + 10.0 * s + (index % 3) as f32 * w,
                    top - center - (66.0 + (index / 3) as f32 * 60.0) * s, w - 4.0 * s, 56.0 * s,
                )
            }
            Popup::Confirm(_) => unreachable!(),
        }
    }
    fn popup_hit(&self, units: &UnitWorld, world: &World) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            return (0..2).find(|&i| self.choice_bounds(i).contains(x, y)).map(Hit::Choice);
        }
        if !matches!(self.popup, Some(Popup::Team(_))) && self.popup_close().contains(x, y) {
            return Some(Hit::PopupClose);
        }
        if !self.choice_pane().contains(x, y) {
            return None;
        }
        self.popup_choices(units, world)
            .iter()
            .enumerate()
            .find(|(i, (_, enabled))| *enabled && self.choice_bounds(*i).contains(x, y))
            .map(|(i, _)| Hit::Choice(i))
    }
    fn open_units(&mut self, choice: UnitChoice, _registry: &ContentRegistry, units: &UnitWorld) {
        let references = units.unit_types.values()
            .filter(|unit| !unit.is_hidden())
            .map(|unit| unit.reference())
            .collect();
        self.open(Popup::Units(choice, references));
    }
    fn open(&mut self, popup: Popup) {
        self.graph.cancel_touch_focus();
        self.group_scroll.cancel();
        self.group_scroll.panning = false;
        self.drag = None;
        self.pressed = None;
        self.middle_group = None;
        self.popup = Some(popup);
        self.popup_scroll = vertical_pane();
        self.layout_scroll();
        for f in &mut self.fields {
            f.field.set_focused(false);
        }
    }
    fn copy_group(
        &mut self,
        group: SpawnGroupRef,
        _registry: &ContentRegistry,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) -> Result<(), String> {
        let index = self.graph.groups.iter()
            .position(|other| group_equals(&other, &group)).unwrap();
        let copy = group.copy();
        self.graph.groups.insert(index + 1, copy.clone());
        self.expanded = Some(copy);
        self.rebuild(units, metrics);
        Ok(())
    }
    pub fn accept_clipboard(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) -> Result<(), String> {
        // Maps.readWaves passes clipboard contents straight to Json.fromJson.
        let value = crate::io::json_reader::parse(text)
            .map_err(|e| e.to_string())?;
        let groups = value
            .as_array()
            .ok_or("wave array expected")?
            .iter()
            .map(|v| SpawnGroup::from_json_runtime(v, registry, units).map(SpawnGroupRef::new))
            .collect::<Result<SpawnGroups, _>>()?;
        self.replace_groups(groups);
        self.rebuild(units, metrics);
        self.popup = None;
        Ok(())
    }
    pub fn input(
        &mut self,
        event: UiInput,
        rules: &mut Rules,
        units: &UnitWorld,
        registry: &ContentRegistry,
        world: &World,
        spawner: &mut WaveSpawner,
        waves: &mut Waves,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<WaveInfoCommand>> {
        let mut out = Vec::new();
        self.layout();
        if let UiInput::PointerMoved { x, y } = event {
            self.frame.pointer = [x, y];
            if self.popup.is_some() {
                self.graph.input(UiInput::PointerMoved { x, y });
            }
            if self.popup_scroll.is_dragging() {
                let pane = self.choice_pane();
                self.popup_scroll.pointer_dragged(x - pane.x, y - pane.y, 0);
            } else if self.group_scroll.is_dragging() {
                let pane = self.list_pane();
                self.group_scroll.pointer_dragged(x - pane.x, y - pane.y, 0);
                self.layout();
            }
            let mut moved_pane = false;
            if let Some((target, gesture)) = &mut self.drag {
                let scroll = match target {
                    PanTarget::Groups => &mut self.group_scroll,
                    PanTarget::Choices => &mut self.popup_scroll,
                };
                if let Some([dx, dy]) = gesture.dragged(
                    [x, y], 0, Instant::now(), scroll.half_tap_square_size,
                ) {
                    scroll.panning = true;
                    moved_pane = true;
                    if scroll.pan(dx, dy) {
                        self.pressed = None;
                    }
                }
            }
            if moved_pane {
                self.layout();
            }
        }
        if matches!(event, UiInput::PointerUp) {
            if let Some((target, mut gesture)) = self.drag.take() {
                let scroll = match target {
                    PanTarget::Groups => &mut self.group_scroll,
                    PanTarget::Choices => &mut self.popup_scroll,
                };
                if gesture.up(self.frame.pointer, 0, Instant::now(), scroll) {
                    self.pressed = None;
                }
            }
            self.group_scroll.pointer_up(0);
            self.popup_scroll.pointer_up(0);
        }
        if self.popup.is_some() {
            let [x, y] = self.frame.pointer;
            match event {
                UiInput::KeyEscape => self.close_popup(),
                UiInput::KeyEnter | UiInput::KeyShiftEnter
                    if matches!(self.popup, Some(Popup::Confirm(_))) =>
                {
                    self.pressed = None;
                    self.choose(1, units, registry, world, waves, metrics, &mut out)?;
                }
                UiInput::Scroll { amount } => {
                    let pane = self.choice_pane();
                    if pane.contains(x, y) {
                        self.popup_scroll.wheel(0.0, amount);
                    }
                }
                UiInput::PointerDown => {
                    let pane = self.choice_pane();
                    if pane.contains(x, y) && self.popup_scroll.pointer_down(x - pane.x, y - pane.y, 0, true) {
                        self.pressed = None;
                        return Ok(out);
                    }
                    self.pressed = self.popup_hit(units, world);
                    if self.popup_scroll.scroll[1] && pane.contains(x, y) {
                        self.popup_scroll.gesture_touch_down();
                        self.drag = Some((PanTarget::Choices, PaneGesture::new(0, [x, y], 0, Instant::now())));
                    }
                }
                UiInput::PointerUp => {
                    let p = self.pressed.take();
                    if p == self.popup_hit(units, world) {
                        if let Some(Hit::Choice(i)) = p {
                            self.choose(i, units, registry, world, waves, metrics, &mut out)?
                        } else if p == Some(Hit::PopupClose) {
                            self.close_popup();
                        }
                    }
                }
                _ => {}
            }
            return Ok(out);
        }
        // Rebuilt fields may have missed the last pointer move while a picker had focus.
        let [x, y] = self.frame.pointer;
        let list_contains_pointer = self
            .list_pane()
            .contains(self.frame.pointer[0], self.frame.pointer[1]);
        let mut changes = Vec::new();
        let mut traverse = None;
        for f in &mut self.fields {
            f.field.set_bounds(f.bounds, metrics);
            if f.kind != FieldKind::Search
                && !list_contains_pointer
                && matches!(event, UiInput::PointerDown)
            {
                f.field.set_focused(false);
                continue;
            }
            if matches!(event, UiInput::PointerDown) {
                f.field.input(&UiInput::PointerMoved { x, y }, metrics);
            }
            let response = f.field.input(&event, metrics);
            for c in response.commands {
                match c {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { backwards } => {
                        traverse = Some((f.field.instance_id(), backwards))
                    }
                    c => out.push(WaveInfoCommand::TextField(c)),
                }
            }
            if response.changed {
                changes.push((f.kind, f.group.clone(), f.field.text().map_err(invalid)?));
            }
        }
        if let Some((id, backwards)) = traverse {
            use crate::arc::scene::ui::text_field::{TextFieldFocusTarget, next_focus};
            let targets: Vec<_> = self
                .fields
                .iter()
                .map(|f| TextFieldFocusTarget {
                    id: f.field.instance_id(),
                    position: [f.bounds.x, f.bounds.y],
                    visible: true,
                    disabled: f.field.disabled,
                    focus_traversal: f.field.focus_traversal,
                })
                .collect();
            let position = targets.iter().find(|t| t.id == id).unwrap().position;
            if let Some(next) = next_focus(id, position, &targets, backwards) {
                for f in &mut self.fields {
                    f.field.set_focused(f.field.instance_id() == next);
                    if f.field.instance_id() == next {
                        f.field.set_selection(0, f.field.text_utf16().len());
                    }
                }
                out.push(WaveInfoCommand::TextField(
                    TextFieldCommand::OnscreenKeyboard(true),
                ));
            } else {
                out.push(WaveInfoCommand::TextField(
                    TextFieldCommand::OnscreenKeyboard(false),
                ));
            }
        }
        for (kind, key, text) in changes {
            if kind == FieldKind::Search {
                self.search = if self.graph.groups.is_empty() {
                    -1
                } else {
                    strings::parse_int(&text, 0).wrapping_sub(1)
                };
                self.rebuild(units, metrics);
            } else {
                let group = key.unwrap();
                let mut g = group.borrow_mut();
                let number = strings::parse_int(&text, i32::MIN);
                match kind {
                    FieldKind::Begin if number >= 0 => g.begin = number - 1,
                    FieldKind::End if text.is_empty() => g.end = SpawnGroup::NEVER,
                    FieldKind::End if number >= 0 => g.end = number - 1,
                    FieldKind::Spacing if number > 0 => g.spacing = number,
                    FieldKind::Amount if number >= 0 => g.unit_amount = number,
                    FieldKind::Scaling => {
                        let rate = strings::parse_float(&text, f32::NEG_INFINITY);
                        if rate < 0.0 {
                            continue;
                        }
                        g.unit_scaling = 1.0 / rate;
                    }
                    FieldKind::Max if number >= 0 => g.max = number,
                    FieldKind::Shields if number >= 0 => g.shields = number as f32,
                    FieldKind::ShieldScaling if number >= 0 => g.shield_scaling = number as f32,
                    _ => continue,
                }
                drop(g);
                self.graph.rebuild(units);
            }
        }
        if !matches!(event, UiInput::Scroll { .. }) {
            self.graph.input(event.clone());
        }
        // Scene keeps the last requestScroll() target while the mouse is over
        // ordinary buttons or text fields that do not request scroll focus.
        if list_contains_pointer {
            self.scroll_focus = ScrollFocus::Groups;
        } else if self.graph.wants_scroll_focus() {
            self.scroll_focus = ScrollFocus::Graph;
        }
        match event {
            UiInput::KeyEscape => self.hide(rules),
            UiInput::Scroll { amount } => match self.scroll_focus {
                ScrollFocus::Groups => {
                    self.group_scroll.wheel(0.0, amount);
                    self.layout();
                }
                ScrollFocus::Graph => self.graph.scroll(amount),
                ScrollFocus::Dialog => {}
            },
            UiInput::PointerDown => {
                self.pressed = self.hit();
                let pane = self.list_pane();
                self.drag = if list_contains_pointer && self.group_scroll.pointer_down(x - pane.x, y - pane.y, 0, true) {
                    self.pressed = None;
                    self.layout();
                    None
                } else if list_contains_pointer && self.group_scroll.scroll[1]
                    && !self.fields.iter().any(|f| f.bounds.contains(x, y))
                {
                    // ScrollPane leaves drags that start in a TextField to text selection.
                    self.group_scroll.gesture_touch_down();
                    Some((PanTarget::Groups, PaneGesture::new(0, [x, y], 0, Instant::now())))
                } else {
                    None
                };
                for f in &mut self.fields {
                    if !f
                        .bounds
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        f.field.set_focused(false);
                    }
                }
            }
            UiInput::PointerMiddleDown => self.middle_group = self.group_header(),
            UiInput::PointerMiddleUp => {
                if let Some(group) = self.middle_group.take() {
                    if self.group_header().as_ref() == Some(&group) {
                        self.copy_group(group, registry, units, metrics).map_err(invalid)?;
                    }
                }
            }
            UiInput::PointerUp => {
                let hit = self.pressed.take();
                if hit == self.hit() {
                    match hit {
                        Some(Hit::Close) => self.hide(rules),
                        Some(Hit::Edit) => self.open(Popup::Edit),
                        Some(Hit::Random) => {
                            self.graph.groups.clear();
                            let mut random = Rand::default();
                            let groups =
                                Waves::generate_for_sector(0.1, &mut random, registry, |reference| {
                                    let u = units.resolve_unit_type(reference);
                                    (u.flying, u.naval)
                                })
                                .map_err(invalid)?;
                            self.replace_groups(groups);
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Add) => {
                            self.open_units(UnitChoice::Add, registry, units);
                            // buildGroups also runs when opening the picker, even on cancel.
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Filter) => self.open_units(UnitChoice::Filter, registry, units),
                        Some(Hit::Sort) => self.open(Popup::Sort),
                        Some(Hit::Expand(k)) => {
                            self.expanded = if self.expanded.as_ref() == Some(&k) {
                                None
                            } else {
                                Some(k)
                            };
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Copy(k)) => self
                            .copy_group(k, registry, units, metrics)
                            .map_err(invalid)?,
                        Some(Hit::Effect(k)) => {
                            let references = units.status_effects.active_refs().iter()
                                .filter(|reference| {
                                    let effect = units.status_effects.resolve(reference);
                                    !effect.is_hidden() && !effect.reactive
                                })
                                .cloned().collect();
                            self.open(Popup::Effects(k, references));
                        },
                        Some(Hit::Unit(k)) => self.open_units(UnitChoice::Change(k), registry, units),
                        Some(Hit::Remove(k)) => {
                            let index = self.graph.groups.iter()
                                .position(|other| group_equals(&other, &k)).unwrap();
                            self.graph.groups.remove(index);
                            if self.expanded.as_ref() == Some(&k) { self.expanded = None; }
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Guardian(k)) => {
                            {
                                let mut group = k.borrow_mut();
                                group.effect = if group.effect.as_ref() == Some(&units.boss_status) {
                                    None
                                } else { Some(units.boss_status.clone()) };
                            }
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Team(k)) => self.open(Popup::Team(k)),
                        Some(Hit::Spawn(k)) => {
                            if !self.checked_spawns {
                                let spawn = world.block_ref(Blocks::SPAWN);
                                spawner.reset(world, &spawn);
                                self.checked_spawns = true;
                            }
                            let selected = k.borrow().spawn;
                            let all = spawner.get_spawns();
                            self.open(Popup::Spawn(
                                k,
                                all.iter().take(20).map(|tile| SpawnChoice {
                                    tile: tile.clone(),
                                    label: format!("{}, {}", tile.x(), tile.y()),
                                    checked: tile.pos() == selected,
                                }).collect(),
                                all.len(),
                                selected == -1,
                            ));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Ok(out)
    }
    fn choose(
        &mut self,
        index: usize,
        units: &UnitWorld,
        registry: &ContentRegistry,
        world: &World,
        waves: &mut Waves,
        metrics: &impl TextMetrics,
        out: &mut Vec<WaveInfoCommand>,
    ) -> io::Result<()> {
        let popup = self.popup.take().unwrap();
        match popup {
            Popup::Edit => match index {
                0 => {
                    let values = self
                        .graph
                        .groups
                        .iter()
                        .map(|g| g.to_json(registry))
                        .collect::<Result<Vec<_>, _>>()
                        .map_err(invalid)?;
                    out.push(WaveInfoCommand::Copy(
                        serde_json::to_string(&values).map_err(invalid)?,
                    ));
                }
                1 => out.push(WaveInfoCommand::Paste),
                2 => self.open(Popup::Confirm(false)),
                3 => self.open(Popup::Confirm(true)),
                _ => unreachable!(),
            },
            Popup::Confirm(reset) => {
                if index == 1 {
                    let groups = if reset {
                        waves
                            .get(registry)
                            .map_err(invalid)?
                            .iter()
                            .map(|g| {
                                g.to_json(registry).and_then(|v| {
                                    SpawnGroup::from_json_runtime(&v, registry, units).map(SpawnGroupRef::new)
                                })
                            })
                            .collect::<Result<SpawnGroups, _>>()
                            .map_err(invalid)?
                    } else {
                        self.graph.groups.clear();
                        self.graph.groups.clone()
                    };
                    self.replace_groups(groups);
                    self.rebuild(units, metrics);
                } else {
                    self.open(Popup::Edit);
                }
            }
            Popup::Sort => {
                if index == 3 {
                    self.reverse = !self.reverse;
                    self.open(Popup::Sort);
                } else {
                    self.sort = [WaveSort::Begin, WaveSort::Health, WaveSort::Type][index];
                }
                self.rebuild(units, metrics);
            }
            Popup::Units(choice, references) => {
                let mut index = index;
                let unit = if matches!(choice, UnitChoice::Filter) && index == 0 {
                    None
                } else {
                    if matches!(choice, UnitChoice::Filter) {
                        index -= 1;
                    }
                    Some(references[index].clone())
                };
                match choice {
                    UnitChoice::Filter => self.filter_type = unit,
                    UnitChoice::Add => {
                        let group = SpawnGroupRef::new(SpawnGroup::new(unit));
                        self.graph.groups.push(group.clone());
                        self.expanded = Some(group);
                    }
                    UnitChoice::Change(k) => {
                        k.borrow().set_unit_type(unit);
                    }
                }
                self.rebuild(units, metrics);
            }
            Popup::Effects(k, references) => {
                k.borrow_mut().effect = if index == 0 {
                    None
                } else {
                    Some(references[index - 1].clone())
                };
                self.rebuild(units, metrics);
            }
            Popup::Team(k) => {
                k.borrow_mut().team = if index == 0 {
                    None
                } else {
                    Some(Team::base_teams()[index - 1].id)
                };
            }
            Popup::Spawn(k, list, _, _) => {
                k.borrow_mut().spawn = if index == list.len() { -1 } else { list[index].tile.pos() };
            }
        }
        Ok(())
    }
    fn over(&self, hit: &Hit, b: Bounds) -> bool {
        self.popup.is_some() == matches!(hit, Hit::Choice(_) | Hit::PopupClose)
            && b.contains(self.frame.pointer[0], self.frame.pointer[1])
    }
    fn draw_button(
        &self, list: &mut DrawList, styles: &Styles, hit: &Hit, b: Bounds,
        style: &str, enabled: bool, checked: bool,
    ) {
        let state = if !enabled {
            "up"
        } else if self.pressed.as_ref() == Some(hit) {
            "down"
        } else if checked {
            "checked"
        } else if self.over(hit, b) {
            "over"
        } else {
            "up"
        };
        styles.get(style).drawable(state).unwrap().draw(list, b, self.frame.scale, 1.0);
        list.color = if enabled { WHITE } else { crate::arc::graphics::Color::GRAY };
    }
    fn draw_action(&self, list: &mut DrawList, styles: &Styles, hit: &Hit, b: Bounds, text: &str, icon: Option<&str>) {
        self.draw_button(list, styles, hit, b, "defaultt", true, false);
        let s = self.frame.scale;
        let y = b.y + b.height / 2.0;
        let mut x = b.x + b.width / 2.0;
        if let Some(name) = icon {
            crate::ui::icon_draw::centered(list, icon_code(name).unwrap(), [b.x + 28.0 * s, y]);
            x += 16.0 * s;
        }
        list.text(text, [x, y], s, 0.0, align::CENTER, FontKind::Default);
    }
    fn draw_icon(&self, list: &mut DrawList, styles: &Styles, hit: &Hit, b: Bounds, name: &str) {
        list.color = self.icon_color(styles, hit, b);
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(name).unwrap(),
            icon_font(name),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
        );
    }
    fn icon_color(&self, styles: &Styles, hit: &Hit, b: Bounds) -> crate::arc::graphics::Color {
        let key = if self.pressed.as_ref() == Some(hit) {
            "imageDownColor"
        } else if self.over(hit, b) {
            "imageOverColor"
        } else {
            "imageUpColor"
        };
        styles.get("emptyi").color(key).unwrap()
    }
    fn draw_region(&self, list: &mut DrawList, icon: &TextureRegion, x: f32, y: f32) {
        let factor = 32.0 * self.frame.scale / icon.width.max(icon.height);
        list.sprite(&icon.name, x, y, icon.width * factor, icon.height * factor, 0.0);
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        units: &UnitWorld,
        world: &World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        icons: &ContentIcons,
        assets: &impl MenuAssetSource,
    ) {
        if !self.shown {
            return;
        }
        self.set_scroll_style(assets);
        self.layout_scroll();
        self.layout();
        let s = self.frame.scale;
        self.frame.background(list, bundle, styles, "@waves.title");
        let controls = self.controls();
        let pane = self.list_pane();
        for (h, b, label) in &controls {
            if matches!(
                h,
                Hit::Expand(_)
                    | Hit::Copy(_)
                    | Hit::Effect(_)
                    | Hit::Unit(_)
                    | Hit::Remove(_)
                    | Hit::Guardian(_)
                    | Hit::Team(_)
                    | Hit::Spawn(_)
            ) {
                continue;
            }
            if h == &Hit::Filter {
                if let Some(unit) = &self.filter_type {
                    let icon = units.resolve_unit_type(unit).ui_icon.as_ref().unwrap();
                    list.color = self.icon_color(styles, h, *b);
                    self.draw_region(list, icon, b.x + b.width / 2.0, b.y + b.height / 2.0);
                } else {
                    self.draw_icon(list, styles, h, *b, "filter");
                }
            } else if h == &Hit::Sort {
                self.draw_button(list, styles, h, *b, "defaultt", true, false);
                crate::ui::icon_draw::centered(list, icon_code("filter").unwrap(),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0]);
            } else {
                let icon = match h {
                    Hit::Close => Some("left"),
                    Hit::Edit => Some("edit"),
                    Hit::Random => Some("refresh"),
                    _ => None,
                };
                self.draw_action(list, styles, h, *b, bundle.resolve(label), icon);
            }
        }
        list.push_clip(pane.rect());
        for (row, key) in self.visible.iter().enumerate() {
            let b = self.row_bounds(row);
            list.color = WHITE;
            list.nine_patch("button", b.rect(), s);
            let header = Bounds::new(b.x, b.y + b.height - 46.0 * s, b.width, 46.0 * s);
            self.draw_button(list, styles, &Hit::Expand(key.clone()), header, "defaultt", true, false);
            let g = key.borrow();
            let reference = g.unit_type_ref().unwrap();
            let u = units.resolve_unit_type(&reference);
            list.color = WHITE;
            let icon = u.ui_icon.as_ref().unwrap();
            self.draw_region(list, icon, b.x + 21.0 * s, b.y + b.height - 22.0 * s);
            list.push_clip(
                Bounds::new(
                    b.x + 40.0 * s,
                    b.y + b.height - 46.0 * s,
                    110.0 * s,
                    46.0 * s,
                )
                .rect(),
            );
            let mut name = u.localized_name.clone();
            if metrics.width(&name, FontKind::Default, s) > 110.0 * s {
                let available = 110.0 * s - metrics.width("...", FontKind::Default, s);
                for (end, _) in u.localized_name.char_indices().rev() {
                    name.truncate(end);
                    if metrics.width(&name, FontKind::Default, s) <= available {
                        break;
                    }
                }
                name.push_str("...");
            }
            list.color = Pal::ACCENT;
            list.text(
                name,
                [b.x + 40.0 * s, b.y + b.height - 22.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
            list.color = crate::arc::graphics::Color::LIGHT_GRAY;
            list.text(
                &g.begin.wrapping_add(1).to_string(),
                [b.x + 154.0 * s, b.y + b.height - 22.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if self.expanded.as_ref() == Some(key) {
                list.color = WHITE;
                // Match the field centers. The team and spawn labels precede their buttons.
                for (text, dx, dy, alignment) in [
                    ("@waves.to", 120.0, 73.0, align::CENTER),
                    ("@waves.every", 8.0, 117.0, align::LEFT),
                    ("@waves.waves", 240.0, 117.0, align::LEFT),
                    ("+", 110.0, 161.0, align::CENTER),
                    ("@waves.perspawn", 220.0, 161.0, align::LEFT),
                    ("@waves.max", 96.0, 205.0, align::LEFT),
                    ("+", 110.0, 249.0, align::CENTER),
                    ("@waves.shields", 220.0, 249.0, align::LEFT),
                    ("@waves.team", 8.0, 339.0, align::LEFT),
                    ("@waves.spawn", 8.0, 384.0, align::LEFT),
                ] {
                    list.text(
                        bundle.resolve(text),
                        [b.x + dx * s, b.y + b.height - dy * s],
                        s * 0.8,
                        0.0,
                        alignment,
                        FontKind::Default,
                    );
                }
            }
        }
        for (h, b, label) in &controls {
            if matches!(
                h,
                Hit::Copy(_)
                    | Hit::Effect(_)
                    | Hit::Unit(_)
                    | Hit::Remove(_)
                    | Hit::Guardian(_)
                    | Hit::Team(_)
                    | Hit::Spawn(_)
            ) {
                match h {
                    Hit::Copy(_) => self.draw_icon(list, styles, h, *b, "copySmall"),
                    Hit::Unit(_) => self.draw_icon(list, styles, h, *b, "unitsSmall"),
                    Hit::Remove(_) => self.draw_icon(list, styles, h, *b, "cancel"),
                    Hit::Effect(k) => {
                        let g = k.borrow();
                        if let Some(status) = &g.effect {
                            let icon = units.status_effects.resolve(status)
                                .ui_icon
                                .as_ref()
                                .unwrap();
                            list.color = self.icon_color(styles, h, *b);
                            self.draw_region(list, icon, b.x + b.width / 2.0, b.y + b.height / 2.0);
                        } else {
                            self.draw_icon(list, styles, h, *b, "logicSmall");
                        }
                    }
                    Hit::Guardian(k) => self.frame.checkbox(
                        list,
                        bundle,
                        styles,
                        *b,
                        label,
                        k.borrow().effect.as_ref() == Some(&units.boss_status),
                        true,
                    ),
                    Hit::Team(k) => {
                        self.draw_button(list, styles, h, *b, "squarei", true, false);
                        list.color = k.borrow().team
                            .map(|t| Team::get(t as i32).color)
                            .unwrap_or(crate::arc::graphics::Color::CLEAR);
                        list.rect(
                            b.x + 7.0 * s,
                            b.y + 7.0 * s,
                            b.width - 14.0 * s,
                            b.height - 14.0 * s,
                        );
                    }
                    _ => self.draw_action(list, styles, h, *b, bundle.resolve(label), None),
                }
            }
        }
        for f in &mut self.fields {
            if f.kind == FieldKind::Search {
                continue;
            }
            f.field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            f.field.set_bounds(f.bounds, metrics);
            f.field.draw(list, metrics, 1.0);
        }
        if self.visible.is_empty() {
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(if self.graph.groups.is_empty() {
                    "@waves.none"
                } else {
                    "@none.found"
                }),
                [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0],
                pane.width - 20.0 * s,
                s,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        Self::draw_scrollbar(list, styles, &mut self.group_scroll, pane, s);
        let search = &mut self.fields[0];
        list.color = WHITE;
        crate::ui::icon_draw::centered(list, icon_code("zoom").unwrap(),
            [search.bounds.x - 20.0 * s, search.bounds.y + search.bounds.height / 2.0]);
        search.field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        search.field.message_text = Some(bundle.resolve("@waves.search").to_owned());
        search.field.set_bounds(search.bounds, metrics);
        search.field.draw(list, metrics, 1.0);
        self.graph
            .draw(list, units, icons, bundle, styles, metrics, 1.0);
        if self.popup.is_some() {
            list.color = rgba(0x000000aa);
            list.rect(0.0, 0.0, self.frame.width, self.frame.height);
            let b = self.popup_bounds();
            list.color = rgba(0x202020ff);
            list.rect(b.x, b.y, b.width, b.height);
            if matches!(self.popup, Some(Popup::Confirm(_))) {
                let cx = b.x + b.width / 2.0;
                list.color = crate::graphics::Pal::ACCENT;
                list.text(bundle.resolve("@confirm"), [cx, b.y + b.height - 28.0 * s],
                    s, 0.0, align::CENTER, FontKind::Default);
                list.color = WHITE;
                list.text_wrapped(bundle.resolve("@settings.clear.confirm"),
                    [cx, b.y + b.height / 2.0 + 10.0 * s], b.width - 28.0 * s,
                    s, align::CENTER, FontKind::Default);
                for (i, (label, _)) in self.popup_choices(units, world).into_iter().enumerate() {
                    let icon = if i == 0 { "cancel" } else { "ok" };
                    self.draw_action(list, styles, &Hit::Choice(i), self.choice_bounds(i),
                        bundle.resolve(&label), Some(icon));
                }
                list.reset();
                return;
            }
            let popup = self.popup.as_ref().unwrap();
            let title = match popup {
                Popup::Edit => "@edit.menu",
                Popup::Sort => "@waves.sort",
                Popup::Units(UnitChoice::Filter, _) => "@waves.filter",
                Popup::Spawn(..) => "@waves.spawn.select",
                _ => "",
            };
            if !matches!(popup, Popup::Team(_)) {
                list.color = Pal::ACCENT;
                list.text(bundle.resolve(title), [b.x + b.width / 2.0, b.y + b.height - 24.0 * s],
                    s, 0.0, align::CENTER, FontKind::Default);
                list.rect(b.x + 4.0 * s, b.y + b.height - 48.0 * s, b.width - 8.0 * s, 3.0 * s);
            }
            let pane = self.choice_pane();
            if matches!(popup, Popup::Edit | Popup::Sort | Popup::Spawn(..)) {
                list.color = WHITE;
                list.nine_patch("button", pane.rect(), s);
            }
            list.push_clip(pane.rect());
            for (i, (label, enabled)) in self.popup_choices(units, world).into_iter().enumerate() {
                let bounds = self.choice_bounds(i);
                let hit = Hit::Choice(i);
                let y = bounds.y + bounds.height / 2.0;
                match popup {
                    Popup::Team(_) => {
                        if i == 0 {
                            self.draw_icon(list, styles, &hit, bounds, "cancel");
                        } else {
                            list.color = Team::base_teams()[i - 1].color;
                            list.rect(bounds.x, bounds.y, bounds.width, bounds.height);
                        }
                    }
                    Popup::Sort if i == 3 => {
                        self.frame.checkbox(list, bundle, styles, bounds, &label, self.reverse, true);
                    }
                    Popup::Sort | Popup::Spawn(..) => {
                        self.draw_button(list, styles, &hit, bounds, "flatTogglet", true, self.popup_checked(i, units));
                        list.text(bundle.resolve(&label), [bounds.x + bounds.width / 2.0, y],
                            s, 0.0, align::CENTER, FontKind::Default);
                    }
                    Popup::Edit => {
                        self.draw_button(list, styles, &hit, bounds, "cleart", enabled, false);
                        let icon = ["copy", "download", "none", "refresh"][i];
                        crate::ui::icon_draw::centered(list, icon_code(icon).unwrap(), [bounds.x + 28.0 * s, y]);
                        list.text(bundle.resolve(&label), [bounds.x + 52.0 * s, y],
                            s, 0.0, align::LEFT, FontKind::Default);
                    }
                    Popup::Units(..) | Popup::Effects(..) => {
                        self.draw_button(list, styles, &hit, bounds, "defaultt", true, false);
                        let x = bounds.x + 28.0 * s;
                        match popup {
                            Popup::Units(UnitChoice::Filter, _) | Popup::Effects(..) if i == 0 => {
                                crate::ui::icon_draw::centered(list, icon_code("none").unwrap(), [x, y]);
                            }
                            Popup::Units(choice, references) => {
                                let offset = usize::from(matches!(choice, UnitChoice::Filter));
                                let icon = units.resolve_unit_type(&references[i - offset]).ui_icon.as_ref().unwrap();
                                self.draw_region(list, icon, x, y);
                            }
                            Popup::Effects(_, references) => {
                                let icon = units.status_effects.resolve(&references[i - 1]).ui_icon.as_ref().unwrap();
                                self.draw_region(list, icon, x, y);
                            }
                            _ => unreachable!(),
                        }
                        list.push_clip(bounds.rect());
                        list.text(bundle.resolve(&label), [bounds.x + 46.0 * s, y],
                            s, 0.0, align::LEFT, FontKind::Default);
                        list.pop_clip();
                    }
                    Popup::Confirm(_) => unreachable!(),
                }
            }
            if let Popup::Spawn(_, entries, total, _) = popup {
                list.color = WHITE;
                if entries.is_empty() {
                    list.text(bundle.resolve("@waves.spawn.none"),
                        [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0],
                        s, 0.0, align::CENTER, FontKind::Default);
                } else if *total >= 20 {
                    list.text(bundle.format("waves.spawn.first", &["20".into()]),
                        [pane.x + pane.width / 2.0, pane.y + pane.height - 20.0 * s + self.popup_scroll.visual_scroll(1)],
                        s, 0.0, align::CENTER, FontKind::Default);
                }
            }
            list.pop_clip();
            Self::draw_scrollbar(list, styles, &mut self.popup_scroll, pane, s);
            if !matches!(popup, Popup::Team(_)) {
                self.draw_action(list, styles, &Hit::PopupClose, self.popup_close(), bundle.resolve("@back"), Some("left"));
            }
        }
        list.reset();
    }
}
fn invalid(error: impl std::fmt::Display) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error.to_string())
}
fn java_float_cmp(a: f32, b: f32) -> Ordering {
    if a < b {
        Ordering::Less
    } else if a > b {
        Ordering::Greater
    } else {
        let bits = |v: f32| {
            if v.is_nan() {
                0x7fc00000i32
            } else {
                v.to_bits() as i32
            }
        };
        bits(a).cmp(&bits(b))
    }
}

fn group_equals(a: &SpawnGroupRef, b: &SpawnGroupRef) -> bool {
    *a.borrow() == *b.borrow()
}
