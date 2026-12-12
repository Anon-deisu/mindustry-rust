// Source: core/src/mindustry/editor/WaveInfoDialog.java
use super::{WaveGraph, WaveGraphLayout};
use crate::{
    ctype::ContentRef,
    world::TileRef,
    ai::WaveSpawner,
    arc::{
        math::{Mathf, Rand},
        util::strings,
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
    },
    content::{Blocks, ContentRegistry},
    core::World,
    entities::UnitWorld,
    game::{Rules, SpawnGroup, SpawnGroupRef, SpawnGroups, Team, Waves},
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
    scroll: f32,
    popup: Option<Popup>,
    popup_scroll: f32,
    pressed: Option<Hit>,
    middle_group: Option<SpawnGroupRef>,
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
            middle_group: None,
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
        self.clamp_scroll();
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
        self.graph_down = None;
        self.graph_panning = false;
        self.checked_spawns = false;
        self.popup = None;
        self.scroll = 0.0;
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
        for f in &mut self.fields {
            f.field.set_focused(false);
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
        self.clamp_scroll();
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
        let top = p.y + p.height + self.scroll
            - self.visible.iter().take(row).map(|group| self.row_height(group)).sum::<f32>();
        let height = self.row_height(&self.visible[row]);
        Bounds::new(
            p.x + 16.0 * self.frame.scale,
            top - height,
            340.0 * self.frame.scale,
            height - 16.0 * self.frame.scale,
        )
    }
    fn clamp_scroll(&mut self) {
        let total: f32 = self.visible.iter().map(|group| self.row_height(group)).sum();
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
                    Bounds::new(b.x + 120.0 * s, top - 357.0 * s, 80.0 * s, 36.0 * s),
                    g.team
                        .map(|t| Team::get(t as i32).name.clone())
                        .unwrap_or_else(|| "@none".into()),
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
        self.pressed = None;
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            self.open(Popup::Edit);
        } else {
            self.popup = None;
        }
    }
    fn popup_columns(&self) -> usize {
        match self.popup {
            Some(Popup::Units(..) | Popup::Effects(..)) => 3,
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
            Popup::Spawn(_, list, _, all_checked) => {
                if index == list.len() { *all_checked } else { list[index].checked }
            }
            Popup::Team(key) => {
                key.borrow().team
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
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            self.frame.center(528.0, 240.0)
        } else {
            self.frame.center(720.0, 500.0)
        }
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
        let cols = self.popup_columns();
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
        if matches!(self.popup, Some(Popup::Confirm(_))) {
            return (0..2).find(|&i| self.choice_bounds(i).contains(x, y)).map(Hit::Choice);
        }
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
    fn open_units(&mut self, choice: UnitChoice, _registry: &ContentRegistry, units: &UnitWorld) {
        let references = units.unit_types.values()
            .filter(|unit| !unit.is_hidden())
            .map(|unit| unit.reference())
            .collect();
        self.open(Popup::Units(choice, references));
    }
    fn open(&mut self, popup: Popup) {
        self.pressed = None;
        self.middle_group = None;
        self.popup = Some(popup);
        self.popup_scroll = 0.0;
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
            let previous = self.frame.pointer;
            self.frame.pointer = [x, y];
            if self.popup.is_some() {
                self.graph.input(UiInput::PointerMoved { x, y });
            } else if let Some(start) = self.graph_down {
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
        if self.popup.is_some() {
            match event {
                UiInput::KeyEscape => self.close_popup(),
                UiInput::KeyEnter | UiInput::KeyShiftEnter
                    if matches!(self.popup, Some(Popup::Confirm(_))) =>
                {
                    self.pressed = None;
                    self.choose(1, units, registry, world, waves, metrics, &mut out)?;
                }
                UiInput::Scroll { amount } if !matches!(self.popup, Some(Popup::Confirm(_))) => {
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
            UiInput::PointerMiddleDown => self.middle_group = self.group_header(),
            UiInput::PointerMiddleUp => {
                if let Some(group) = self.middle_group.take() {
                    if self.group_header().as_ref() == Some(&group) {
                        self.copy_group(group, registry, units, metrics).map_err(invalid)?;
                    }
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
                                Waves::generate_for_sector(0.1, &mut random, registry, |reference| {
                                    let u = units.resolve_unit_type(reference);
                                    (u.flying, u.naval)
                                })
                                .map_err(invalid)?;
                            self.replace_groups(groups);
                            self.rebuild(units, metrics);
                        }
                        Some(Hit::Add) => self.open_units(UnitChoice::Add, registry, units),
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
            if h == &Hit::Filter {
                self.frame.button(list, bundle, styles, 0, *b, "", true);
                if let Some(unit) = &self.filter_type {
                    let icon = units.resolve_unit_type(unit).ui_icon.as_ref().unwrap();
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
        for (row, key) in self.visible.iter().enumerate() {
            let b = self.row_bounds(row);
            list.color = rgba(0x242424ff);
            list.rect(b.x, b.y, b.width, b.height);
            let g = key.borrow();
            let reference = g.unit_type_ref().unwrap();
            let u = units.resolve_unit_type(&reference);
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
            if self.expanded.as_ref() == Some(key) {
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
                    Hit::Copy(_) => self.draw_icon(list, styles, *b, "copySmall"),
                    Hit::Unit(_) => self.draw_icon(list, styles, *b, "unitsSmall"),
                    Hit::Remove(_) => self.draw_icon(list, styles, *b, "cancel"),
                    Hit::Effect(k) => {
                        let g = k.borrow();
                        if let Some(status) = &g.effect {
                            let icon = units.status_effects.resolve(status)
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
                        k.borrow().effect.as_ref() == Some(&units.boss_status),
                        true,
                    ),
                    Hit::Team(k) => {
                        self.frame.button(list, bundle, styles, 0, *b, "", true);
                        list.color = k.borrow().team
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
                    let bounds = self.choice_bounds(i);
                    let state = if self.pressed == Some(Hit::Choice(i)) { "down" }
                        else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) { "over" }
                        else { "up" };
                    styles.get("defaultt").drawable(state).unwrap().draw(list, bounds, s, 1.0);
                    list.color = WHITE;
                    let y = bounds.y + bounds.height / 2.0;
                    crate::ui::icon_draw::centered(list, icon_code(icon).unwrap(), [bounds.x + 28.0 * s, y]);
                    list.text(bundle.resolve(&label), [bounds.x + bounds.width / 2.0 + 16.0 * s, y],
                        s, 0.0, align::CENTER, FontKind::Default);
                }
                list.reset();
                return;
            }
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
                    Popup::Units(choice, references) => {
                        let offset = usize::from(matches!(choice, UnitChoice::Filter));
                        if i < offset {
                            None
                        } else {
                            units.resolve_unit_type(&references[i - offset]).ui_icon.as_ref()
                        }
                    }
                    Popup::Effects(_, references) => {
                        if i == 0 {
                            None
                        } else {
                            units.status_effects.resolve(&references[i - 1]).ui_icon.as_ref()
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
            if let Some(Popup::Spawn(_, ref entries, total, _)) = self.popup {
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

fn group_equals(a: &SpawnGroupRef, b: &SpawnGroupRef) -> bool {
    *a.borrow() == *b.borrow()
}
