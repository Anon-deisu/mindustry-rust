// Source: core/src/mindustry/editor/WaveInfoDialog.java
use super::{WaveGraph, WaveGraphLayout};
use crate::{
    ContentId, TilePosition,
    ai::WaveSpawner,
    arc::{
        math::{Mathf, Rand},
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
    },
    content::{Blocks, ContentRegistry, StatusEffects},
    core::World,
    entities::UnitWorld,
    game::{Rules, SpawnGroup, Team, Waves},
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::{ContentIcons, icon_code, icon_font},
        menu_builder::MenuAssetSource,
    },
};
use std::{cmp::Ordering, io};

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
    group: Option<u64>,
    field: TextField,
    bounds: Bounds,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Close,
    Edit,
    Random,
    Add,
    Sort,
    Filter,
    Expand(u64),
    Copy(u64),
    Effect(u64),
    Unit(u64),
    Remove(u64),
    Guardian(u64),
    Team(u64),
    Spawn(u64),
    Choice(usize),
    PopupClose,
}
#[derive(Clone, Copy)]
enum UnitChoice {
    Filter,
    Add,
    Change(u64),
}
enum Popup {
    Edit,
    Confirm(bool),
    Sort,
    Units(UnitChoice),
    Effects(u64),
    Team(u64),
    Spawn(u64, Vec<TilePosition>, usize),
}

/// One edited group list: the graph reads the same groups instead of a cloned presentation model.
/// Stable local keys preserve expandedGroup identity through source sorting and insertion.
pub struct WaveInfoDialog {
    pub shown: bool,
    pub graph: WaveGraph,
    clipboard_load_enabled: bool,
    frame: DialogFrame,
    keys: Vec<u64>,
    next_key: u64,
    expanded: Option<u64>,
    search: i32,
    filter_type: Option<ContentId>,
    sort: WaveSort,
    reverse: bool,
    checked_spawns: bool,
    fields: Vec<Field>,
    visible: Vec<u64>,
    scroll: f32,
    popup: Option<Popup>,
    popup_scroll: f32,
    pressed: Option<Hit>,
    graph_down: Option<[f32; 2]>,
    graph_panning: bool,
}
impl Default for WaveInfoDialog {
    fn default() -> Self {
        Self {
            shown: false,
            graph: WaveGraph::new(),
            clipboard_load_enabled: false,
            frame: DialogFrame::default(),
            keys: Vec::new(),
            next_key: 0,
            expanded: None,
            search: -1,
            filter_type: None,
            sort: WaveSort::Begin,
            reverse: false,
            checked_spawns: false,
            fields: Vec::new(),
            visible: Vec::new(),
            scroll: 0.0,
            popup: None,
            popup_scroll: 0.0,
            pressed: None,
            graph_down: None,
            graph_panning: false,
        }
    }
}
impl WaveInfoDialog {
    pub fn set_clipboard_available(&mut self, text: Option<&str>) {
        self.clipboard_load_enabled = text.is_some_and(|s| s.starts_with('['));
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.layout();
    }
    pub fn show(
        &mut self,
        rules: &Rules,
        waves: &mut Waves,
        registry: &ContentRegistry,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) -> Result<(), String> {
        self.shown = true;
        self.checked_spawns = false;
        self.popup = None;
        self.scroll = 0.0;
        // Original JsonIO.copy owns an editing copy; hidden transfers that very list to Rules.
        let original = if rules.spawns.is_empty() {
            waves.get(registry)?
        } else {
            &rules.spawns
        };
        let copies = original
            .iter()
            .map(|g| {
                g.to_json(registry)
                    .and_then(|v| SpawnGroup::from_json_runtime(&v, registry, units))
            })
            .collect::<Result<Vec<_>, _>>()?;
        self.graph = WaveGraph::new();
        self.fields.clear();
        self.replace_groups(copies);
        self.expanded = None;
        self.rebuild(units, metrics);
        self.layout();
        Ok(())
    }
    fn replace_groups(&mut self, groups: Vec<SpawnGroup>) {
        self.graph.groups = groups;
        self.keys = (0..self.graph.groups.len())
            .map(|_| {
                self.next_key += 1;
                self.next_key
            })
            .collect();
    }
    fn hide(&mut self, rules: &mut Rules) {
        rules.spawns = std::mem::take(&mut self.graph.groups);
        self.keys.clear();
        self.shown = false;
        self.popup = None;
        for f in &mut self.fields {
            f.field.set_focused(false);
        }
    }
    fn index(&self, key: u64) -> usize {
        self.keys.iter().position(|&v| v == key).unwrap()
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
        group: Option<u64>,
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
            field,
            bounds: Bounds::default(),
        }
    }
    fn rebuild(&mut self, units: &UnitWorld, metrics: &impl TextMetrics) {
        let mut rows: Vec<_> = std::mem::take(&mut self.keys)
            .into_iter()
            .zip(std::mem::take(&mut self.graph.groups))
            .collect();
        let sort = self.sort;
        rows.sort_by(|(_, a), (_, b)| {
            let scores = |g: &SpawnGroup| match sort {
                WaveSort::Begin => (g.begin as f32, g.unit_type as f32),
                WaveSort::Health => (units.unit_type(g.unit_type).health, g.begin as f32),
                WaveSort::Type => (g.unit_type as f32, g.begin as f32),
            };
            let (a1, a2) = scores(a);
            let (b1, b2) = scores(b);
            java_float_cmp(a1, b1).then_with(|| java_float_cmp(a2, b2))
        });
        if self.reverse {
            rows.reverse();
        }
        for (k, g) in rows {
            self.keys.push(k);
            self.graph.groups.push(g);
        }
        self.visible.clear();
        for (i, g) in self.graph.groups.iter_mut().enumerate() {
            if g.effect == Some(StatusEffects::NONE) {
                g.effect = None;
            }
            if (self.search >= 0 && g.get_spawned(self.search) <= 0)
                || self.filter_type.is_some_and(|t| t != g.unit_type)
            {
                continue;
            }
            self.visible.push(self.keys[i]);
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
                if self.search < 0 {
                    String::new()
                } else {
                    (self.search + 1).to_string()
                },
                metrics,
            )
        }));
        if let Some(key) = self.expanded.filter(|k| self.visible.contains(k)) {
            let g = &self.graph.groups[self.index(key)];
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
                    .push(Self::field(kind, Some(key), text, metrics));
            }
        }
        self.graph.rebuild(units);
        self.layout();
        self.clamp_scroll();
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
    fn row_height(&self, key: u64) -> f32 {
        if self.expanded == Some(key) {
            436.0 * self.frame.scale
        } else {
            62.0 * self.frame.scale
        }
    }
    fn row_bounds(&self, key: u64) -> Bounds {
        let p = self.list_pane();
        let mut top = p.y + p.height + self.scroll;
        for &k in &self.visible {
            let h = self.row_height(k);
            if k == key {
                return Bounds::new(
                    p.x + 16.0 * self.frame.scale,
                    top - h,
                    340.0 * self.frame.scale,
                    h - 16.0 * self.frame.scale,
                );
            }
            top -= h;
        }
        unreachable!("rendered group belongs to the current visible group list")
    }
    fn clamp_scroll(&mut self) {
        let total: f32 = self.visible.iter().map(|&k| self.row_height(k)).sum();
        self.scroll = self
            .scroll
            .clamp(0.0, (total - self.list_pane().height).max(0.0));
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
            .map(|&k| (k, self.row_bounds(k)))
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
                let b = rows.iter().find(|(k, _)| Some(*k) == f.group).unwrap().1;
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
        let mut v = vec![
            (Hit::Close, self.frame.footer(0, 3), "@back".into()),
            (Hit::Edit, self.frame.footer(1, 3), "@edit.menu".into()),
            (Hit::Random, self.frame.footer(2, 3), "@waves.random".into()),
            (
                Hit::Add,
                Bounds::new(p.x + 4.0 * s, p.y + 4.0 * s, p.width - 78.0 * s, 70.0 * s),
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
        for &key in &self.visible {
            let b = self.row_bounds(key);
            let top = b.y + b.height;
            v.push((
                Hit::Expand(key),
                Bounds::new(b.x, top - 46.0 * s, b.width, 46.0 * s),
                String::new(),
            ));
            for (i, h) in [
                Hit::Copy(key),
                Hit::Effect(key),
                Hit::Unit(key),
                Hit::Remove(key),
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
            if self.expanded == Some(key) {
                let g = &self.graph.groups[self.index(key)];
                v.push((
                    Hit::Guardian(key),
                    Bounds::new(b.x + 8.0 * s, top - 315.0 * s, 250.0 * s, 34.0 * s),
                    "@waves.guardian".into(),
                ));
                v.push((
                    Hit::Team(key),
                    Bounds::new(b.x + 120.0 * s, top - 357.0 * s, 80.0 * s, 36.0 * s),
                    g.team
                        .map(|t| Team::get(t as i32).name.clone())
                        .unwrap_or_else(|| "@none".into()),
                ));
                v.push((
                    Hit::Spawn(key),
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
    fn popup_choices(&self, units: &UnitWorld, _world: &World) -> Vec<(String, bool)> {
        match self.popup.as_ref().unwrap() {
            Popup::Edit => vec![
                ("@copy.clipboard".into(), !self.graph.groups.is_empty()),
                ("@load.clipboard".into(), self.clipboard_load_enabled),
                ("@clear".into(), true),
                ("@settings.reset".into(), true),
            ],
            Popup::Confirm(_) => vec![("@ok".into(), true), ("@cancel".into(), true)],
            Popup::Sort => vec![
                ("@waves.sort.begin".into(), true),
                ("@waves.sort.health".into(), true),
                ("@waves.sort.type".into(), true),
                ("@waves.sort.reverse".into(), true),
            ],
            Popup::Units(choice) => {
                let mut out = Vec::new();
                if matches!(choice, UnitChoice::Filter) {
                    out.push(("@settings.resetKey".into(), true));
                }
                out.extend(
                    units
                        .unit_types
                        .values()
                        .filter(|u| !u.is_hidden())
                        .map(|u| (u.localized_name.clone(), true)),
                );
                out
            }
            Popup::Effects(_) => std::iter::once(("@settings.resetKey".into(), true))
                .chain(
                    units
                        .status_effects
                        .iter()
                        .filter(|e| !e.is_hidden() && !e.reactive)
                        .map(|e| (e.unlockable.localized_name.clone(), true)),
                )
                .collect(),
            Popup::Team(_) => std::iter::once(("@none".into(), true))
                .chain(Team::base_teams().iter().map(|t| (t.name.clone(), true)))
                .collect(),
            Popup::Spawn(_, list, _) => list
                .iter()
                .map(|&p| {
                    (
                        format!(
                            "{}, {}",
                            crate::arc::math::geom::Point2::x(p),
                            crate::arc::math::geom::Point2::y(p)
                        ),
                        true,
                    )
                })
                .chain((!list.is_empty()).then_some(("@waves.spawn.all".into(), true)))
                .collect(),
        }
    }
    fn close_popup(&mut self) {
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            self.open(Popup::Edit);
        } else {
            self.popup = None;
        }
    }
    fn popup_columns(&self) -> usize {
        match self.popup {
            Some(Popup::Units(_) | Popup::Effects(_)) => 3,
            Some(Popup::Spawn(..)) => 4,
            Some(Popup::Team(_)) => 7,
            _ => 1,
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
            Popup::Spawn(key, list, _) => {
                self.graph.groups[self.index(*key)].spawn
                    == if index == list.len() { -1 } else { list[index] }
            }
            Popup::Team(key) => {
                self.graph.groups[self.index(*key)].team
                    == if index == 0 {
                        None
                    } else {
                        Some(Team::base_teams()[index - 1].id)
                    }
            }
            // Original unit/status choice buttons have no checked binding.
            _ => false,
        }
    }
    fn popup_bounds(&self) -> Bounds {
        self.frame.center(720.0, 500.0)
    }
    fn choice_bounds(&self, index: usize) -> Bounds {
        let b = self.popup_bounds();
        let s = self.frame.scale;
        let cols = match self.popup {
            Some(Popup::Units(_) | Popup::Effects(_)) => 3,
            Some(Popup::Spawn(..)) => 4,
            Some(Popup::Team(_)) => 7,
            _ => 1,
        };
        let w = (b.width - 20.0 * s) / cols as f32;
        Bounds::new(
            b.x + 10.0 * s + (index % cols) as f32 * w,
            b.y + b.height - 64.0 * s - (index / cols) as f32 * 52.0 * s + self.popup_scroll,
            w - 4.0 * s,
            46.0 * s,
        )
    }
    fn popup_hit(&self, units: &UnitWorld, world: &World) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        let b = self.popup_bounds();
        let close = Bounds::new(b.x, b.y, b.width, 46.0 * self.frame.scale);
        if close.contains(x, y) {
            return Some(Hit::PopupClose);
        }
        if !Bounds::new(
            b.x,
            b.y + 46.0 * self.frame.scale,
            b.width,
            b.height - 46.0 * self.frame.scale,
        )
        .contains(x, y)
        {
            return None;
        }
        self.popup_choices(units, world)
            .iter()
            .enumerate()
            .find(|(i, (_, enabled))| *enabled && self.choice_bounds(*i).contains(x, y))
            .map(|(i, _)| Hit::Choice(i))
    }
    fn open(&mut self, popup: Popup) {
        self.popup = Some(popup);
        self.popup_scroll = 0.0;
        for f in &mut self.fields {
            f.field.set_focused(false);
        }
    }
    fn copy_group(
        &mut self,
        key: u64,
        _registry: &ContentRegistry,
        units: &UnitWorld,
        metrics: &impl TextMetrics,
    ) -> Result<(), String> {
        let original = self.index(key);
        let g = self.graph.groups[original].clone();
        let i = self
            .graph
            .groups
            .iter()
            .position(|other| group_equals(other, &g))
            .unwrap();
        self.next_key += 1;
        self.keys.insert(i + 1, self.next_key);
        self.graph.groups.insert(i + 1, g);
        self.expanded = Some(self.next_key);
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
        let value = crate::io::json_reader::parse(&text.replace("io.anuke.", ""))
            .map_err(|e| e.to_string())?;
        let groups = value
            .as_array()
            .ok_or("wave array expected")?
            .iter()
            .map(|v| SpawnGroup::from_json_runtime(v, registry, units))
            .collect::<Result<Vec<_>, _>>()?;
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
            let previous = self.frame.pointer;
            self.frame.pointer = [x, y];
            if self.popup.is_none() {
                if let Some(start) = self.graph_down {
                    if self.graph_panning
                        || (x - start[0]).abs() >= 20.0
                        || (y - start[1]).abs() >= 20.0
                    {
                        self.graph_panning = true;
                        self.graph.cancel_touch_focus();
                        self.graph.pan(x - previous[0]);
                    }
                }
            }
        }
        if self.popup.is_some() {
            match event {
                UiInput::KeyEscape => self.close_popup(),
                UiInput::Scroll { amount } => {
                    let count = self.popup_choices(units, world).len();
                    let cols = self.popup_columns();
                    let height = ((count + cols - 1) / cols) as f32 * 52.0 * self.frame.scale
                        + 18.0 * self.frame.scale;
                    let visible = self.popup_bounds().height - 46.0 * self.frame.scale;
                    self.popup_scroll = (self.popup_scroll + amount * 40.0 * self.frame.scale)
                        .clamp(0.0, (height - visible).max(0.0));
                }
                UiInput::PointerDown => self.pressed = self.popup_hit(units, world),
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
                changes.push((f.kind, f.group, f.field.text().map_err(invalid)?));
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
                    text.parse::<i32>().unwrap_or(0).wrapping_sub(1)
                };
                self.rebuild(units, metrics);
            } else {
                let i = self.index(key.unwrap());
                let g = &mut self.graph.groups[i];
                let number = text.parse::<i32>().ok().filter(|&n| n >= 0);
                match kind {
                    FieldKind::Begin => {
                        if let Some(n) = number {
                            g.begin = n.wrapping_sub(1)
                        }
                    }
                    FieldKind::End => {
                        if text.is_empty() {
                            g.end = SpawnGroup::NEVER
                        } else if let Some(n) = number {
                            g.end = n.wrapping_sub(1)
                        }
                    }
                    FieldKind::Spacing => {
                        if let Some(n) = number.filter(|&n| n > 0) {
                            g.spacing = n
                        }
                    }
                    FieldKind::Amount => {
                        if let Some(n) = number {
                            g.unit_amount = n
                        }
                    }
                    FieldKind::Scaling => {
                        if let Ok(n) = text.parse::<f32>() {
                            if n >= 0.0 {
                                g.unit_scaling = 1.0 / n
                            }
                        }
                    }
                    FieldKind::Max => {
                        if let Some(n) = number {
                            g.max = n
                        }
                    }
                    FieldKind::Shields => {
                        if let Some(n) = number {
                            g.shields = n as f32
                        }
                    }
                    FieldKind::ShieldScaling => {
                        if let Some(n) = number {
                            g.shield_scaling = n as f32
                        }
                    }
                    FieldKind::Search => unreachable!(),
                };
                self.graph.rebuild(units);
            }
        }
        self.graph.input(event.clone());
        match event {
            UiInput::KeyEscape => self.hide(rules),
            UiInput::Scroll { amount }
                if self
                    .list_pane()
                    .contains(self.frame.pointer[0], self.frame.pointer[1]) =>
            {
                self.scroll += amount * 40.0 * self.frame.scale;
                self.clamp_scroll();
                self.layout();
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if self.graph.wants_scroll_focus() {
                    self.graph_down = Some(self.frame.pointer);
                    self.graph_panning = false;
                }
                for f in &mut self.fields {
                    if !f
                        .bounds
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        f.field.set_focused(false);
                    }
                }
            }
            UiInput::PointerMiddleDown => {
                if let Some(
                    Hit::Expand(k) | Hit::Copy(k) | Hit::Effect(k) | Hit::Unit(k) | Hit::Remove(k),
                ) = self.hit()
                {
                    self.copy_group(k, registry, units, metrics)
                        .map_err(invalid)?;
                }
            }
            UiInput::PointerUp => {
                self.graph_down = None;
                self.graph_panning = false;
                let hit = self.pressed.take();
                if hit == self.hit() {
                    match hit {
                        Some(Hit::Close) => self.hide(rules),
                        Some(Hit::Edit) => self.open(Popup::Edit),
                        Some(Hit::Random) => {
                            self.graph.groups.clear();
                            let mut random = Rand::default();
                            let groups =
                                Waves::generate_for_sector(0.1, &mut random, registry, |id| {
                                    let u = units.unit_type(id);
                                    (u.flying, u.naval)
                                })
                                .map_err(invalid)?;
                            self.replace_groups(groups);
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Add) => self.open(Popup::Units(UnitChoice::Add)),
                        Some(Hit::Filter) => self.open(Popup::Units(UnitChoice::Filter)),
                        Some(Hit::Sort) => self.open(Popup::Sort),
                        Some(Hit::Expand(k)) => {
                            self.expanded = if self.expanded == Some(k) {
                                None
                            } else {
                                Some(k)
                            };
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Copy(k)) => self
                            .copy_group(k, registry, units, metrics)
                            .map_err(invalid)?,
                        Some(Hit::Effect(k)) => self.open(Popup::Effects(k)),
                        Some(Hit::Unit(k)) => self.open(Popup::Units(UnitChoice::Change(k))),
                        Some(Hit::Remove(k)) => {
                            let original = self.index(k);
                            let i = self
                                .graph
                                .groups
                                .iter()
                                .position(|other| group_equals(other, &self.graph.groups[original]))
                                .unwrap();
                            self.keys.remove(i);
                            self.graph.groups.remove(i);
                            if self.expanded == Some(k) {
                                self.expanded = None;
                            }
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Guardian(k)) => {
                            let i = self.index(k);
                            self.graph.groups[i].effect =
                                if self.graph.groups[i].effect == Some(StatusEffects::BOSS) {
                                    None
                                } else {
                                    Some(StatusEffects::BOSS)
                                };
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Team(k)) => self.open(Popup::Team(k)),
                        Some(Hit::Spawn(k)) => {
                            if !self.checked_spawns {
                                spawner.reset(world, Blocks::SPAWN);
                                self.checked_spawns = true;
                            }
                            let all = spawner.get_spawns();
                            self.open(Popup::Spawn(
                                k,
                                all.iter().take(20).copied().collect(),
                                all.len(),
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
                if index == 0 {
                    let groups = if reset {
                        waves
                            .get(registry)
                            .map_err(invalid)?
                            .iter()
                            .map(|g| {
                                g.to_json(registry).and_then(|v| {
                                    SpawnGroup::from_json_runtime(&v, registry, units)
                                })
                            })
                            .collect::<Result<Vec<_>, _>>()
                            .map_err(invalid)?
                    } else {
                        Vec::new()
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
            Popup::Units(choice) => {
                let mut index = index;
                let unit = if matches!(choice, UnitChoice::Filter) && index == 0 {
                    None
                } else {
                    if matches!(choice, UnitChoice::Filter) {
                        index -= 1;
                    }
                    Some(
                        units
                            .unit_types
                            .values()
                            .filter(|u| !u.is_hidden())
                            .nth(index)
                            .unwrap()
                            .id,
                    )
                };
                match choice {
                    UnitChoice::Filter => self.filter_type = unit,
                    UnitChoice::Add => {
                        self.next_key += 1;
                        self.keys.push(self.next_key);
                        self.graph.groups.push(SpawnGroup::new(unit.unwrap()));
                        self.expanded = Some(self.next_key);
                    }
                    UnitChoice::Change(k) => {
                        let i = self.index(k);
                        self.graph.groups[i].unit_type = unit.unwrap();
                    }
                }
                self.rebuild(units, metrics);
            }
            Popup::Effects(k) => {
                let value = if index == 0 {
                    None
                } else {
                    Some(
                        units
                            .status_effects
                            .iter()
                            .filter(|e| !e.is_hidden() && !e.reactive)
                            .nth(index - 1)
                            .unwrap()
                            .id,
                    )
                };
                let i = self.index(k);
                self.graph.groups[i].effect = value;
                self.rebuild(units, metrics);
            }
            Popup::Team(k) => {
                let i = self.index(k);
                self.graph.groups[i].team = if index == 0 {
                    None
                } else {
                    Some(Team::base_teams()[index - 1].id)
                };
            }
            Popup::Spawn(k, list, _) => {
                let i = self.index(k);
                self.graph.groups[i].spawn = if index == list.len() { -1 } else { list[index] };
            }
        }
        Ok(())
    }
    fn draw_icon(&self, list: &mut DrawList, styles: &Styles, b: Bounds, name: &str) {
        let state = if b.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        if let Some(drawable) = styles.get("emptyi").drawable(state) {
            drawable.draw(list, b, self.frame.scale, 1.0);
        }
        list.color = WHITE;
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(name).unwrap(),
            icon_font(name),
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
        );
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
            if *h == Hit::Filter {
                self.frame.button(list, bundle, styles, 0, *b, "", true);
                if let Some(unit) = self.filter_type {
                    let icon = units.unit_type(unit).ui_icon.as_ref().unwrap();
                    let factor = (32.0 * s / icon.width as f32).min(32.0 * s / icon.height as f32);
                    list.color = WHITE;
                    list.sprite(
                        icon.name.clone(),
                        b.x + b.width / 2.0,
                        b.y + b.height / 2.0,
                        icon.width as f32 * factor,
                        icon.height as f32 * factor,
                        0.0,
                    );
                } else {
                    self.draw_icon(list, styles, *b, "filter");
                }
            } else {
                self.frame.button(list, bundle, styles, 0, *b, label, true);
            }
        }
        list.push_clip(pane.rect());
        for &key in &self.visible {
            let b = self.row_bounds(key);
            list.color = rgba(0x242424ff);
            list.rect(b.x, b.y, b.width, b.height);
            let g = &self.graph.groups[self.index(key)];
            let u = units.unit_type(g.unit_type);
            list.color = WHITE;
            let icon = u.ui_icon.as_ref().unwrap();
            let ratio = icon.width as f32 / icon.height as f32;
            let (iw, ih) = if ratio > 1.0 {
                (32.0 * s, 32.0 * s / ratio)
            } else {
                (32.0 * s * ratio, 32.0 * s)
            };
            list.sprite(
                icon.name.clone(),
                b.x + 21.0 * s,
                b.y + b.height - 22.0 * s,
                iw,
                ih,
                0.0,
            );
            list.push_clip(
                Bounds::new(
                    b.x + 40.0 * s,
                    b.y + b.height - 46.0 * s,
                    110.0 * s,
                    46.0 * s,
                )
                .rect(),
            );
            list.text(
                &u.localized_name,
                [b.x + 40.0 * s, b.y + b.height - 22.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
            list.text(
                &g.begin.wrapping_add(1).to_string(),
                [b.x + 154.0 * s, b.y + b.height - 22.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            if self.expanded == Some(key) {
                for (text, dy) in [
                    ("@waves.every", 137.0),
                    ("@waves.perspawn", 181.0),
                    ("@waves.max", 225.0),
                    ("@waves.shields", 269.0),
                    ("@waves.team", 339.0),
                    ("@waves.spawn", 384.0),
                ] {
                    list.text(
                        bundle.resolve(text),
                        [b.x + 220.0 * s, b.y + b.height - dy * s],
                        s * 0.8,
                        0.0,
                        align::LEFT,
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
                match *h {
                    Hit::Copy(_) => self.draw_icon(list, styles, *b, "copySmall"),
                    Hit::Unit(_) => self.draw_icon(list, styles, *b, "unitsSmall"),
                    Hit::Remove(_) => self.draw_icon(list, styles, *b, "cancel"),
                    Hit::Effect(k) => {
                        let g = &self.graph.groups[self.index(k)];
                        if let Some(status) = g.effect {
                            let icon = units.status_effects[status as usize]
                                .ui_icon
                                .as_ref()
                                .unwrap();
                            list.color = WHITE;
                            list.sprite(
                                icon.name.clone(),
                                b.x + b.width / 2.0,
                                b.y + b.height / 2.0,
                                28.0 * s,
                                28.0 * s,
                                0.0,
                            );
                        } else {
                            self.draw_icon(list, styles, *b, "logicSmall");
                        }
                    }
                    Hit::Guardian(k) => self.frame.checkbox(
                        list,
                        bundle,
                        styles,
                        *b,
                        label,
                        self.graph.groups[self.index(k)].effect == Some(StatusEffects::BOSS),
                        true,
                    ),
                    Hit::Team(k) => {
                        self.frame.button(list, bundle, styles, 0, *b, "", true);
                        list.color = self.graph.groups[self.index(k)]
                            .team
                            .map(|t| Team::get(t as i32).color)
                            .unwrap_or(crate::arc::graphics::Color::CLEAR);
                        list.rect(
                            b.x + 8.0 * s,
                            b.y + 5.0 * s,
                            b.width - 16.0 * s,
                            b.height - 10.0 * s,
                        );
                    }
                    _ => self.frame.button(list, bundle, styles, 0, *b, label, true),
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
            list.text(
                bundle.resolve(if self.graph.groups.is_empty() {
                    "@waves.none"
                } else {
                    "@none.found"
                }),
                [pane.x + pane.width / 2.0, pane.y + pane.height / 2.0],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
        let search = &mut self.fields[0];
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
            list.push_clip(Bounds::new(b.x, b.y + 46.0 * s, b.width, b.height - 46.0 * s).rect());
            for (i, (label, enabled)) in self.popup_choices(units, world).into_iter().enumerate() {
                let bounds = self.choice_bounds(i);
                self.frame
                    .button(list, bundle, styles, i, bounds, &label, enabled);
                if self.popup_checked(i, units) {
                    list.color = crate::graphics::Pal::ACCENT;
                    list.rect(bounds.x, bounds.y, bounds.width, 3.0 * s);
                }
                let icon = match self.popup.as_ref().unwrap() {
                    Popup::Units(choice) => {
                        let offset = usize::from(matches!(choice, UnitChoice::Filter));
                        if i < offset {
                            None
                        } else {
                            units
                                .unit_types
                                .values()
                                .filter(|u| !u.is_hidden())
                                .nth(i - offset)
                                .unwrap()
                                .ui_icon
                                .as_ref()
                        }
                    }
                    Popup::Effects(_) => {
                        if i == 0 {
                            None
                        } else {
                            units
                                .status_effects
                                .iter()
                                .filter(|e| !e.is_hidden() && !e.reactive)
                                .nth(i - 1)
                                .unwrap()
                                .ui_icon
                                .as_ref()
                        }
                    }
                    _ => None,
                };
                if let Some(icon) = icon {
                    let factor = (32.0 * s / icon.width as f32).min(32.0 * s / icon.height as f32);
                    list.color = WHITE;
                    list.sprite(
                        icon.name.clone(),
                        bounds.x + 20.0 * s,
                        bounds.y + bounds.height / 2.0,
                        icon.width as f32 * factor,
                        icon.height as f32 * factor,
                        0.0,
                    );
                }
                if let Some(Popup::Team(_)) = self.popup {
                    if i > 0 {
                        list.color = Team::base_teams()[i - 1].color;
                        list.rect(
                            bounds.x + 8.0 * s,
                            bounds.y + 8.0 * s,
                            bounds.width - 16.0 * s,
                            bounds.height - 16.0 * s,
                        );
                    }
                }
            }
            if let Some(Popup::Spawn(_, ref entries, total)) = self.popup {
                if entries.is_empty() {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve("@waves.spawn.none"),
                        [b.x + b.width / 2.0, b.y + b.height / 2.0],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                } else if total >= 20 {
                    list.color = WHITE;
                    list.text(
                        bundle.format("waves.spawn.first", &["20".into()]),
                        [b.x + b.width / 2.0, b.y + b.height - 10.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            if matches!(self.popup, Some(Popup::Confirm(_))) {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@settings.clear.confirm"),
                    [b.x + b.width / 2.0, b.y + b.height - 15.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            list.pop_clip();
            self.frame.button(
                list,
                bundle,
                styles,
                usize::MAX,
                Bounds::new(b.x, b.y, b.width, 46.0 * s),
                "@back",
                true,
            );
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

fn group_equals(a: &SpawnGroup, b: &SpawnGroup) -> bool {
    a.unit_type == b.unit_type
        && a.effect == b.effect
        && a.items == b.items
        && a.begin == b.begin
        && a.end == b.end
        && a.spacing == b.spacing
        && a.max == b.max
        && a.unit_amount == b.unit_amount
        && java_float_cmp(a.unit_scaling, b.unit_scaling) == Ordering::Equal
        && java_float_cmp(a.shields, b.shields) == Ordering::Equal
        && java_float_cmp(a.shield_scaling, b.shield_scaling) == Ordering::Equal
}
