// Source: core/src/mindustry/ui/dialogs/ContentInfoDialog.java
// Source: core/src/mindustry/world/meta/StatValues.java
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (setStats)
// Source: core/src/mindustry/entities/abilities/Ability.java
// Source: core/src/mindustry/entities/abilities/ArmorPlateAbility.java
// Source: core/src/mindustry/entities/abilities/EnergyFieldAbility.java
// Source: core/src/mindustry/entities/abilities/ForceFieldAbility.java
// Source: core/src/mindustry/entities/abilities/LiquidExplodeAbility.java
// Source: core/src/mindustry/entities/abilities/LiquidRegenAbility.java
// Source: core/src/mindustry/entities/abilities/MoveLightningAbility.java
// Source: core/src/mindustry/entities/abilities/RegenAbility.java
// Source: core/src/mindustry/entities/abilities/RepairFieldAbility.java
// Source: core/src/mindustry/entities/abilities/ShieldArcAbility.java
// Source: core/src/mindustry/entities/abilities/ShieldRegenFieldAbility.java
// Source: core/src/mindustry/entities/abilities/SpawnDeathAbility.java
// Source: core/src/mindustry/entities/abilities/StatusFieldAbility.java
// Source: core/src/mindustry/entities/abilities/SuppressionFieldAbility.java
// Source: core/src/mindustry/entities/abilities/UnitSpawnAbility.java
// Source: core/src/mindustry/type/Weapon.java
// Source: core/src/mindustry/type/weapons/PointDefenseWeapon.java
// Source: core/src/mindustry/type/weapons/RepairBeamWeapon.java
// Source: core/src/mindustry/type/TeamEntry.java
// Source: core/src/mindustry/world/meta/Stats.java
//! Native content tables read the canonical definitions, including nested ammunition.
use crate::arc::util::{floating_decimal::float_to_java_string, strings::auto_fixed};
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE},
    fonts::icon_code,
};
use crate::{
    ctype::{ContentKey, ContentRef, ContentType, ContentValue, UnlockableContent},
    graphics::draw::{DrawList, FontKind, RegionSource, TextureRegion, align},
    world::meta::{StatUnit, StatValue, Stats, stat_unit::StatIcon},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Instant,
};

/// Block information retains its original canonical body; other content keeps
/// its existing presentation representation until its own ownership migration.
pub enum DisplayedContent {
    Block(ContentRef),
    Other(UnlockableContent),
}
impl DisplayedContent {
    fn resolve<'a>(&'a self, world: &'a crate::core::World) -> &'a UnlockableContent {
        match self {
            Self::Block(reference) => &world.resolve_block(reference).content,
            Self::Other(content) => content,
        }
    }
}

pub struct ContentInfoDialog {
    pub shown: bool,
    pub content: Option<DisplayedContent>,
    pub stats: Stats,
    pub unlocked: bool,
    pub patched: bool,
    pub console: bool,
    pub class_name: String,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    content_height: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
    links: Vec<(Bounds, ContentValue, String)>,
    toggles: Vec<(Bounds, String)>,
    expanded: BTreeSet<String>,
    collapse_animation: BTreeMap<String, (Instant, f32)>,
    extra_text: Option<String>,
    scroll_x: f32,
    content_width: f32,
    pane_width: f32,
    pressed_toggle: Option<String>,
    drag_scroll: Option<bool>,
    info_tips: Vec<(Bounds, String)>,
    fields_bounds: Bounds,
}
impl Default for ContentInfoDialog {
    fn default() -> Self {
        Self {
            shown: false,
            content: None,
            stats: Stats::default(),
            unlocked: false,
            patched: false,
            console: false,
            class_name: String::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            content_height: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
            links: Vec::new(),
            toggles: Vec::new(),
            expanded: BTreeSet::new(),
            collapse_animation: BTreeMap::new(),
            extra_text: None,
            scroll_x: 0.0,
            content_width: 0.0,
            pane_width: 560.0,
            pressed_toggle: None,
            drag_scroll: None,
            info_tips: Vec::new(),
            fields_bounds: Bounds::default(),
        }
    }
}
#[derive(Clone)]
enum Cell {
    RowBreak,
    Text(String),
    Image {
        region: TextureRegion,
        size: f32,
        overlay: Option<String>,
    },
    UnitPlan(UnitPlanCell),
    ItemBoosters(ItemBoostersCell),
    UnitUpgrade([crate::ContentId; 2]),
    Table(InfoTable),
}

/// Presentation cells, not a second content/stat registry. All values are composed
/// from the live UnitType, Ability, Weapon and BulletDefinition during display.
#[derive(Clone)]
enum InfoCell {
    ContentButton(ContentValue),
    Space {
        width: f32,
        height: f32,
    },
    Glyph {
        character: char,
        font: FontKind,
        size: f32,
        color: crate::arc::graphics::Color,
    },
    Text {
        text: String,
        font: FontKind,
        width: Option<f32>,
        center: bool,
        link: Option<(ContentValue, String)>,
    },
    Image {
        region: TextureRegion,
        size: f32,
        bounded: bool,
        link: Option<(ContentValue, String)>,
        amount: Option<String>,
        amount_padding: bool,
    },
    Table(InfoTable),
    Collapse {
        key: String,
        label: String,
        table: InfoTable,
    },
}
#[derive(Clone, Default)]
struct InfoTable {
    rows: Vec<Vec<InfoCell>>,
    panel: bool,
    margin: f32,
    gap: f32,
    min_width: f32,
    uniform: bool,
    grow_column: Option<usize>,
    // Explicit Table.Cell.top() declarations; other cells retain Arc's center default.
    top_cells: Vec<(usize, usize)>,
    bottom_pads: Vec<(usize, usize, f32)>,
}
impl InfoTable {
    fn bottom_pad(&self, row: usize, column: usize) -> f32 {
        self.bottom_pads
            .iter()
            .find(|&&(r, c, _)| r == row && c == column)
            .map_or(0.0, |&(_, _, pad)| pad)
    }
    fn panel(compact: bool) -> Self {
        Self {
            panel: true,
            margin: if compact { 0.0 } else { 10.0 },
            gap: 3.0,
            ..Self::default()
        }
    }
    fn text(&mut self, text: impl Into<String>) {
        self.rows.push(vec![InfoCell::text(text)]);
    }
    fn description(&mut self, text: impl Into<String>, width: f32) {
        self.rows.push(vec![InfoCell::Text {
            text: text.into(),
            font: FontKind::Default,
            width: Some(width),
            center: false,
            link: None,
        }]);
    }
    fn table(&mut self, table: Self) {
        self.rows.push(vec![InfoCell::Table(table)]);
    }
}
impl InfoCell {
    fn text(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            font: FontKind::Default,
            width: None,
            center: false,
            link: None,
        }
    }
    fn outline(text: impl Into<String>) -> Self {
        Self::Text {
            text: text.into(),
            font: FontKind::Outline,
            width: None,
            center: false,
            link: None,
        }
    }
    fn content(content: &UnlockableContent, hidden: bool, size: f32) -> Self {
        Self::content_tooltip(content, hidden, size, false)
    }
    fn content_tooltip(
        content: &UnlockableContent,
        hidden: bool,
        size: f32,
        tooltip: bool,
    ) -> Self {
        Self::Image {
            region: content
                .ui_icon
                .clone()
                .expect("Content stat icon is loaded"),
            size,
            bounded: false,
            link: (!hidden).then(|| {
                (
                    content.content_value(),
                    if tooltip {
                        content.localized_name.clone()
                    } else {
                        String::new()
                    },
                )
            }),
            amount: None,
            amount_padding: false,
        }
    }
}
#[derive(Clone)]
struct ItemBoostersCell {
    unit: String,
    time_period: f32,
    speed_boost: f32,
    range_boost: f32,
    stacks: crate::world::consumers::RequirementArray<crate::type_::ItemStack>,
}

#[derive(Clone)]
struct UnitPlanCell {
    unit: crate::ContentId,
    time: f32,
    items: crate::world::consumers::RequirementArray<crate::type_::ItemStack>,
    payloads: Option<crate::world::consumers::RequirementArray<crate::type_::PayloadStack>>,
    liquids: Option<crate::world::consumers::RequirementArray<crate::type_::LiquidStack>>,
    tier: Option<usize>,
}
struct Row {
    label: Option<String>,
    info: Option<String>,
    cells: Vec<Cell>,
    color: crate::arc::graphics::Color,
    space: f32,
    wrap: bool,
    wrap_width: f32,
    inset: f32,
}
impl Row {
    fn text(
        text: impl Into<String>,
        color: crate::arc::graphics::Color,
        space: f32,
        wrap: bool,
    ) -> Self {
        Self {
            label: None,
            info: None,
            cells: vec![Cell::Text(text.into())],
            color,
            space,
            wrap,
            wrap_width: 500.0,
            inset: 0.0,
        }
    }
}

impl ContentInfoDialog {
    fn collapse_progress(&self, key: &str) -> f32 {
        let target = if self.expanded.contains(key) {
            1.0
        } else {
            0.0
        };
        match self.collapse_animation.get(key) {
            Some((started, from)) => {
                from + (target - from) * (started.elapsed().as_secs_f32() / 0.1).min(1.0)
            }
            None => target,
        }
    }
    pub fn set_extra_text(&mut self, text: String) {
        self.extra_text = Some(text);
    }
    fn info_cell_size(&self, cell: &InfoCell, metrics: &impl TextMetrics) -> [f32; 2] {
        let line = metrics.line_height(FontKind::Default, self.scale);
        match cell {
            InfoCell::ContentButton(_) => [40.0 * self.scale; 2],
            InfoCell::Space { width, height } => [width * self.scale, height * self.scale],
            InfoCell::Glyph { size, .. } => [size * self.scale, size * self.scale],
            InfoCell::Text {
                text, font, width, ..
            } => match width {
                Some(width) => [
                    width * self.scale,
                    metrics.wrapped_height(text, *font, self.scale, width * self.scale),
                ],
                None => [
                    metrics.width(text, *font, self.scale),
                    // Width zero disables automatic wrapping in GlyphLayout;
                    // preserve only the label's original explicit line breaks.
                    metrics.wrapped_height(text, *font, self.scale, 0.0),
                ],
            },
            InfoCell::Image {
                size,
                amount,
                amount_padding,
                ..
            } => [
                size * self.scale
                    + if *amount_padding {
                        amount.as_ref().map_or(0.0, |amount| {
                            ((amount.encode_utf16().count() as f32 - 1.0) * 10.0).max(0.0)
                                * self.scale
                        })
                    } else {
                        0.0
                    },
                size * self.scale,
            ],
            InfoCell::Table(table) => self.info_table_size(table, metrics),
            InfoCell::Collapse { key, label, table } => {
                let heading =
                    metrics.width(label, FontKind::Default, self.scale) + 40.0 * self.scale;
                let progress = self.collapse_progress(key);
                if progress > 0.0 {
                    let child = self.info_table_size(table, metrics);
                    [
                        heading.max(child[0]),
                        line + (5.0 * self.scale + child[1]) * progress,
                    ]
                } else {
                    [heading, line]
                }
            }
        }
    }
    fn info_table_size(&self, table: &InfoTable, metrics: &impl TextMetrics) -> [f32; 2] {
        let mut width = table.min_width * self.scale;
        let mut height = 0.0;
        let uniform = if table.uniform {
            table
                .rows
                .iter()
                .flatten()
                .map(|cell| self.info_cell_size(cell, metrics)[0])
                .fold(0.0_f32, f32::max)
        } else {
            0.0
        };
        for (row_index, row) in table.rows.iter().enumerate() {
            let sizes: Vec<_> = row
                .iter()
                .map(|cell| self.info_cell_size(cell, metrics))
                .collect();
            let row_width = sizes.iter().map(|size| size[0].max(uniform)).sum::<f32>()
                + row.len().saturating_sub(1) as f32 * table.gap * self.scale;
            width = width.max(row_width);
            height += sizes
                .iter()
                .enumerate()
                .map(|(column_index, size)| {
                    size[1] + table.bottom_pad(row_index, column_index) * self.scale
                })
                .fold(0.0_f32, f32::max)
                + table.gap * self.scale;
        }
        [
            width + table.margin * 2.0 * self.scale,
            height
                - if table.rows.is_empty() {
                    0.0
                } else {
                    table.gap * self.scale
                }
                + table.margin * 2.0 * self.scale,
        ]
    }
    fn draw_info_table(
        &mut self,
        list: &mut DrawList,
        table: &InfoTable,
        styles: &Styles,
        metrics: &impl TextMetrics,
        x: f32,
        y: f32,
        grow: f32,
    ) -> [f32; 2] {
        let mut size = self.info_table_size(table, metrics);
        size[0] = size[0].max(grow);
        if table.panel {
            styles.drawables["grayPanel"].draw(
                list,
                Bounds::new(x, y - size[1], size[0], size[1]),
                self.scale,
                1.0,
            );
        }
        let uniform = if table.uniform {
            table
                .rows
                .iter()
                .flatten()
                .map(|cell| self.info_cell_size(cell, metrics)[0])
                .fold(0.0_f32, f32::max)
        } else {
            0.0
        };
        let margin = table.margin * self.scale;
        let mut cy = y - margin;
        for (row_index, row) in table.rows.iter().enumerate() {
            let mut cx = x + margin;
            // Arc Table measures the entire row before positioning any child.
            let sizes: Vec<_> = row
                .iter()
                .map(|cell| self.info_cell_size(cell, metrics))
                .collect();
            let height = sizes
                .iter()
                .enumerate()
                .map(|(column_index, size)| {
                    size[1] + table.bottom_pad(row_index, column_index) * self.scale
                })
                .fold(0.0_f32, f32::max);
            let extra = if table.grow_column.is_some() {
                let used = sizes.iter().map(|s| s[0].max(uniform)).sum::<f32>()
                    + row.len().saturating_sub(1) as f32 * table.gap * self.scale;
                (size[0] - 2.0 * margin - used).max(0.0)
            } else {
                0.0
            };
            for (column_index, (cell, &cell_size)) in row.iter().zip(&sizes).enumerate() {
                let cy = if table.top_cells.contains(&(row_index, column_index)) {
                    cy
                } else {
                    cy - (height
                        - cell_size[1]
                        - table.bottom_pad(row_index, column_index) * self.scale)
                        / 2.0
                };
                let width = if table.grow_column == Some(column_index) {
                    cell_size[0].max(uniform) + extra
                } else if row.len() == 1 && !table.uniform {
                    cell_size[0].max(size[0] - margin * 2.0)
                } else {
                    cell_size[0].max(uniform)
                };
                match cell {
                    InfoCell::ContentButton(content) => {
                        let side = cell_size[0];
                        let bounds = Bounds::new(cx, cy - side, side, side);
                        let state = if self.pressed == Some(self.links.len() + 2) {
                            "down"
                        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
                            "over"
                        } else {
                            "up"
                        };
                        styles
                            .get("flatBordert")
                            .drawable(state)
                            .unwrap()
                            .draw(list, bounds, self.scale, 1.0);
                        list.color = WHITE;
                        list.text(
                            "?",
                            [cx + side / 2.0, cy - side / 2.0],
                            self.scale,
                            0.0,
                            align::CENTER,
                            FontKind::Default,
                        );
                        self.links.push((bounds, content.clone(), String::new()));
                    }
                    InfoCell::Space { .. } => { /* Table padding occupies layout without a drawable. */
                    }
                    InfoCell::Glyph {
                        character,
                        font,
                        size,
                        color,
                    } => {
                        list.color = *color;
                        let side = size * self.scale;
                        list.glyph_region_fit(*character, *font, [cx, cy - side, side, side]);
                    }
                    InfoCell::Text {
                        text,
                        font,
                        width: wrap,
                        center,
                        link,
                    } => {
                        list.color = WHITE;
                        let tx = if *center { cx + width / 2.0 } else { cx };
                        // Label's default alignment centers its GlyphLayout inside
                        // the measured label actor, independently of Cell.top().
                        let align = if *center { align::CENTER } else { align::LEFT };
                        let center_y = cy - cell_size[1] / 2.0;
                        if let Some(wrap) = wrap {
                            list.text_wrapped(
                                text,
                                [tx, center_y],
                                wrap * self.scale,
                                self.scale,
                                align,
                                *font,
                            );
                        } else {
                            list.text(text, [tx, center_y], self.scale, 0.0, align, *font);
                        }
                        if let Some((key, name)) = link {
                            self.links.push((
                                Bounds::new(cx, cy - cell_size[1], cell_size[0], cell_size[1]),
                                key.clone(),
                                name.clone(),
                            ));
                        }
                    }
                    InfoCell::Image {
                        region,
                        size,
                        bounded,
                        link,
                        amount,
                        ..
                    } => {
                        let side = size * self.scale;
                        let fit = (side / region.width).min(side / region.height);
                        let fit = if *bounded { fit.min(self.scale) } else { fit };
                        list.color = WHITE;
                        list.sprite(
                            &region.name,
                            cx + side / 2.0,
                            cy - side / 2.0,
                            region.width * fit,
                            region.height * fit,
                            0.0,
                        );
                        if let Some(amount) = amount {
                            list.text(
                                amount,
                                [cx, cy - side],
                                self.scale,
                                0.0,
                                align::LEFT | align::BOTTOM,
                                FontKind::Outline,
                            );
                        }
                        if let Some((key, name)) = link {
                            self.links.push((
                                Bounds::new(cx, cy - side, side, side),
                                key.clone(),
                                name.clone(),
                            ));
                        }
                    }
                    InfoCell::Table(table) => {
                        self.draw_info_table(list, table, styles, metrics, cx, cy, width);
                    }
                    InfoCell::Collapse { key, label, table } => {
                        let line = metrics.line_height(FontKind::Default, self.scale);
                        list.color = WHITE;
                        list.text(
                            label,
                            [cx, cy - line / 2.0],
                            self.scale,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                        let expanded = self.expanded.contains(key);
                        let bx = cx
                            + metrics.width(label, FontKind::Default, self.scale)
                            + 16.0 * self.scale;
                        let bounds =
                            Bounds::new(bx - 8.0 * self.scale, cy - line, 24.0 * self.scale, line);
                        list.color = if bounds.contains(self.pointer[0], self.pointer[1]) {
                            crate::graphics::Pal::ACCENT
                        } else {
                            WHITE
                        };
                        crate::ui::icon_draw::centered(
                            list,
                            icon_code(if expanded { "upOpen" } else { "downOpen" }).unwrap(),
                            [bx + 4.0 * self.scale, cy - line / 2.0],
                        );
                        self.toggles.push((bounds, key.clone()));
                        let progress = self.collapse_progress(key);
                        if progress > 0.0 {
                            let clip =
                                Bounds::new(cx, cy - cell_size[1], width, cell_size[1] - line);
                            let first_link = self.links.len();
                            let first_toggle = self.toggles.len();
                            list.push_clip([cx, cy - cell_size[1], width, cell_size[1] - line]);
                            self.draw_info_table(
                                list,
                                table,
                                styles,
                                metrics,
                                cx,
                                cy - line - 5.0 * self.scale,
                                width,
                            );
                            list.pop_clip();
                            let links = self.links.split_off(first_link);
                            self.links.extend(links.into_iter().filter_map(
                                |(bounds, key, name)| {
                                    Self::intersect_bounds(bounds, clip)
                                        .map(|bounds| (bounds, key, name))
                                },
                            ));
                            let toggles = self.toggles.split_off(first_toggle);
                            self.toggles
                                .extend(toggles.into_iter().filter_map(|(bounds, key)| {
                                    Self::intersect_bounds(bounds, clip).map(|bounds| (bounds, key))
                                }));
                        }
                    }
                }
                cx += width + table.gap * self.scale;
            }
            cy -= height + table.gap * self.scale;
        }
        size
    }
    fn intersect_bounds(a: Bounds, b: Bounds) -> Option<Bounds> {
        let x = a.x.max(b.x);
        let y = a.y.max(b.y);
        let right = (a.x + a.width).min(b.x + b.width);
        let top = (a.y + a.height).min(b.y + b.height);
        (right > x && top > y).then(|| Bounds::new(x, y, right - x, top - y))
    }
    fn stat_content<'a>(
        logic: &'a crate::core::Logic,
        value: &ContentValue,
    ) -> (&'a UnlockableContent, bool) {
        let key = match value {
            ContentValue::Block(reference) => {
                let block = logic.world.resolve_block(reference);
                return (
                    &block.content,
                    block.is_hidden(
                        &logic.state.rules,
                        Some(&logic.build_visibility()),
                        logic.advanced_launch_pad_unlocked(),
                    ),
                );
            }
            ContentValue::Other(key) => key,
        };
        match key.content_type {
            ContentType::Item => {
                let value = &logic.world.items[key.id as usize];
                (&value.unlockable, value.is_hidden())
            }
            ContentType::Liquid => {
                let value = &logic.world.liquids[key.id as usize];
                (&value.unlockable, value.is_hidden())
            }
            ContentType::Unit => {
                let value = logic.units.unit_type(key.id);
                (&value.unlockable, value.is_hidden())
            }
            ContentType::Status => {
                let value = &logic.units.status_effects[key.id as usize];
                (&value.unlockable, value.is_hidden())
            }
            _ => unreachable!(
                "Stat content links reference items, liquids, units, blocks or statuses"
            ),
        }
    }
    fn content_line(
        content: &UnlockableContent,
        hidden: bool,
        clickable: bool,
        icons: &crate::ui::fonts::ContentIcons,
    ) -> Vec<InfoCell> {
        vec![InfoCell::Text {
            text: format!(
                "{}[stat]{}",
                icons.unicode_str(&content.name),
                content.localized_name
            ),
            font: FontKind::Default,
            width: None,
            center: false,
            link: (clickable && !hidden).then(|| (content.content_value(), String::new())),
        }]
    }
    fn status_line(
        status: crate::ContentId,
        duration: f32,
        chance: f32,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        icons: &crate::ui::fonts::ContentIcons,
    ) -> Vec<InfoCell> {
        let status = &logic.units.status_effects[status as usize];
        let chance = if chance < 1.0 {
            bundle.format("stat.chance", &[&auto_fixed(chance * 100.0, 4)])
        } else {
            String::new()
        };
        let emoji = if icons.has_unicode_str(&status.name) {
            format!("{} ", icons.unicode_str(&status.name))
        } else {
            String::new()
        };
        let duration = if status.reactive {
            String::new()
        } else {
            format!(
                "[lightgray] ~ [stat]{}[lightgray] {}",
                auto_fixed(duration / 60.0, 1),
                bundle.get("unit.seconds").unwrap()
            )
        };
        vec![InfoCell::Text {
            text: format!("{chance}{emoji}[stat]{}{duration}", status.localized_name),
            font: FontKind::Default,
            width: None,
            center: false,
            link: (!status.is_hidden()).then(|| (status.content_value(), String::new())),
        }]
    }
    fn table_info(table: &mut InfoTable, key: &str, bundle: &Bundle) {
        if let Some(text) = bundle.get(key) {
            let mut info = InfoTable::default();
            info.rows.push(vec![
                InfoCell::Space {
                    width: 12.0,
                    height: 0.0,
                },
                InfoCell::Glyph {
                    character: icon_code("info").unwrap(),
                    font: FontKind::Icon,
                    size: 20.0,
                    color: crate::arc::graphics::Color::LIGHT_GRAY,
                },
                InfoCell::Space {
                    width: 8.0,
                    height: 0.0,
                },
                InfoCell::text(format!("[lightgray]{text}")),
            ]);
            // The source pads only the label's cell, not the whole info row.
            info.bottom_pads.push((0, 3, 10.0));
            table.table(info);
        }
    }
    fn ability_table(
        ability: &crate::entities::abilities::Ability,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        icons: &crate::ui::fonts::ContentIcons,
    ) -> InfoTable {
        use crate::entities::abilities::Ability;
        let mut table = InfoTable::panel(false);
        table.min_width = 350.0;
        let name = match ability {
            Ability::UnitSpawn(value) => bundle.format(
                "ability.unitspawn",
                &[&logic
                    .units
                    .unit_type(value.unit.expect("Displayed unit-spawn ability has a unit"))
                    .localized_name],
            ),
            _ => bundle.resolve(&format!("@{}", ability.bundle())).to_owned(),
        };
        table.rows.push(vec![InfoCell::Text {
            text: format!("[accent]{name}"),
            font: FontKind::Default,
            width: None,
            center: true,
            link: None,
        }]);
        let description_key = match ability {
            Ability::EnergyField(value) if value.display_heal => {
                format!("{}.healdescription", ability.bundle())
            }
            _ => format!("{}.description", ability.bundle()),
        };
        if let Some(description) = bundle.get(&description_key) {
            table.description(description, 350.0);
        }
        let stat =
            |key: &str, value: String| bundle.format(&format!("ability.stat.{key}"), &[&value]);
        let bullet = |key: &str, value: f32| {
            bundle.format(&format!("bullet.{key}"), &[&auto_fixed(value, 2)])
        };
        let heal_multiplier = |value: f32| {
            stat(
                "sametypehealmultiplier",
                format!(
                    "{}{}",
                    if value < 1.0 { "[negstat]" } else { "" },
                    auto_fixed(value * 100.0, 2)
                ),
            )
        };
        let status_line = |id: crate::ContentId, clickable: bool| {
            let status = &logic.units.status_effects[id as usize];
            Self::content_line(&status.unlockable, status.is_hidden(), clickable, icons)
        };
        match ability {
            Ability::Regen(value) => {
                let flat = value.amount >= 0.001;
                let percent = value.percent_amount >= 0.001;
                if flat || percent {
                    table.text(stat(
                        "regen",
                        format!(
                            "{}{}{}",
                            if flat {
                                auto_fixed(value.amount * 60.0, 2)
                            } else {
                                String::new()
                            },
                            if flat && percent {
                                " [lightgray]+[stat] "
                            } else {
                                ""
                            },
                            if percent {
                                format!("{}%", auto_fixed(value.percent_amount * 60.0, 2))
                            } else {
                                String::new()
                            }
                        ),
                    ));
                }
            }
            Ability::LiquidExplode(value) => {
                let liquid = &logic.world.liquids[value.liquid as usize];
                table.rows.push(Self::content_line(
                    &liquid.unlockable,
                    liquid.is_hidden(),
                    false,
                    icons,
                ));
            }
            Ability::LiquidRegen(value) => {
                let liquid = &logic.world.liquids[value
                    .liquid
                    .expect("Displayed liquid-regeneration ability has a liquid")
                    as usize];
                table.rows.push(Self::content_line(
                    &liquid.unlockable,
                    liquid.is_hidden(),
                    false,
                    icons,
                ));
                table.text(stat("slurpheal", auto_fixed(value.regen_per_slurp, 2)));
            }
            Ability::RepairField(value) => {
                table.text(bullet("range", value.range / crate::world::TILE_SIZE));
                table.text(stat("firingrate", auto_fixed(60.0 / value.reload, 2)));
                if value.amount > 0.0 {
                    table.text(format!(
                        "{}[lightgray] ~ []{}",
                        bullet("healamount", value.amount),
                        stat(
                            "repairspeed",
                            auto_fixed(value.amount * 60.0 / value.reload, 2)
                        )
                    ));
                }
                if value.heal_percent > 0.0 {
                    table.text(format!(
                        "{}[lightgray] ~ []{}",
                        bullet("healpercent", value.heal_percent),
                        stat(
                            "repairspeed",
                            format!(
                                "{}%",
                                auto_fixed(value.heal_percent * 60.0 / value.reload, 2)
                            )
                        )
                    ));
                }
                if value.same_type_heal_mult != 1.0 {
                    table.text(heal_multiplier(value.same_type_heal_mult));
                }
                if value.max_targets > 0 {
                    table.text(stat("maxtargets", value.max_targets.to_string()));
                }
            }
            Ability::ShieldRegenField(value) => {
                table.text(bullet("range", value.range / crate::world::TILE_SIZE));
                table.text(stat("firingrate", auto_fixed(60.0 / value.reload, 2)));
                table.text(format!(
                    "{}[lightgray] ~ []{}",
                    stat("pulseregen", auto_fixed(value.amount, 2)),
                    stat("regen", auto_fixed(value.amount * 60.0 / value.reload, 2))
                ));
                table.text(stat("shield", auto_fixed(value.max, 2)));
            }
            Ability::ForceField(value) => {
                table.text(bullet("range", value.radius / crate::world::TILE_SIZE));
                table.text(stat("shield", auto_fixed(value.max, 2)));
                table.text(stat("repairspeed", auto_fixed(value.regen * 60.0, 2)));
                table.text(stat("cooldown", auto_fixed(value.cooldown / 60.0, 2)));
            }
            Ability::SpawnDeath(value) => {
                let unit = logic.units.unit_type(
                    value
                        .unit
                        .expect("Displayed spawn-death ability has a unit"),
                );
                let amount = if value.rand_amount > 0 {
                    format!("{}x-{}", value.amount, value.amount + value.rand_amount)
                } else {
                    value.amount.to_string()
                };
                table.text(format!(
                    "[stat]{amount}x[] {}[stat]{}",
                    icons.unicode_str(&unit.name),
                    unit.localized_name
                ));
            }
            Ability::EmptyData(_) | Ability::MoveEffect(_) => { /* Source inherits Ability.addStats: description only. */
            }
            Ability::StatusField(value) => {
                table.text(bullet("range", value.range / crate::world::TILE_SIZE));
                table.text(stat("firingrate", auto_fixed(60.0 / value.reload, 2)));
                table.rows.push(status_line(
                    value
                        .effect
                        .expect("Displayed status-field ability has an effect"),
                    false,
                ));
            }
            Ability::EnergyField(value) => {
                table.text(bullet("range", value.range / crate::world::TILE_SIZE));
                table.text(stat("firingrate", auto_fixed(60.0 / value.reload, 2)));
                table.text(stat("maxtargets", value.max_targets.to_string()));
                table.text(bundle.format("bullet.damage", &[&float_to_java_string(value.damage)]));
                if value.status != crate::content::StatusEffects::NONE {
                    table.rows.push(status_line(value.status, true));
                }
                if value.display_heal {
                    table.text(bullet("healpercent", value.heal_percent));
                    table.text(heal_multiplier(value.same_type_heal_mult));
                }
            }
            Ability::SuppressionField(value) => {
                table.text(bullet("range", value.range / crate::world::TILE_SIZE));
                table.text(stat("duration", auto_fixed(value.reload / 60.0, 2)));
            }
            Ability::ShieldArc(value) => {
                table.text(stat("shield", auto_fixed(value.max, 2)));
                table.text(stat("repairspeed", auto_fixed(value.regen * 60.0, 2)));
                table.text(stat("cooldown", auto_fixed(value.cooldown / 60.0, 2)));
                if value.chance_deflect > 0.0 {
                    table.text(stat(
                        "deflectchance",
                        auto_fixed(value.chance_deflect * 100.0, 2),
                    ));
                }
            }
            Ability::MoveLightning(value) => {
                table.text(stat(
                    "minspeed",
                    auto_fixed(value.min_speed * 60.0 / crate::world::TILE_SIZE, 2),
                ));
                table.text(bundle.format("bullet.damage", &[&float_to_java_string(value.damage)]));
            }
            Ability::ArmorPlate(value) => table.text(stat(
                "damagereduction",
                auto_fixed(-value.health_multiplier * 100.0, 1),
            )),
            Ability::UnitSpawn(value) => {
                table.text(stat("buildtime", auto_fixed(value.spawn_time / 60.0, 2)));
                let unit = logic
                    .units
                    .unit_type(value.unit.expect("Displayed unit-spawn ability has a unit"));
                table.rows.push(Self::content_line(
                    &unit.unlockable,
                    unit.is_hidden(),
                    false,
                    icons,
                ));
            }
        }
        table
    }
    fn weapons_table(
        &self,
        unit_id: crate::ContentId,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        icons: &crate::ui::fonts::ContentIcons,
        atlas: &impl RegionSource,
        path: &str,
    ) -> InfoTable {
        use crate::type_::weapon::WeaponBehavior;
        let unit = logic.units.unit_type(unit_id);
        let mut table = InfoTable {
            gap: 10.0,
            margin: 5.0,
            ..InfoTable::default()
        };
        for (index, weapon) in unit.weapons.iter().enumerate() {
            if weapon.flip_sprite || !weapon.has_stats() {
                continue;
            }
            let mut card = InfoTable::panel(false);
            if !weapon.name.is_empty() && weapon.show_stat_sprite {
                let preview = format!("{}-preview", weapon.name);
                let region = if atlas.has_region(&preview) {
                    Some(atlas.region(&preview))
                } else if atlas.has_region(&weapon.name) {
                    Some(atlas.region(&weapon.name))
                } else {
                    None
                };
                if let Some(region) = region {
                    card.rows.push(vec![InfoCell::Image {
                        region,
                        size: 60.0,
                        bounded: true,
                        link: None,
                        amount: None,
                        amount_padding: false,
                    }]);
                }
            }
            Self::table_info(
                &mut card,
                &format!("unit.{}.weapon.{index}.info", unit.name),
                bundle,
            );
            if let WeaponBehavior::RepairBeam(repair) = &weapon.behavior {
                card.text(format!(
                    "[lightgray]{}: {}[white]{} {}",
                    bundle.get("stat.repairspeed").unwrap(),
                    if weapon.mirror { "2x " } else { "" },
                    repair.repair_stat_per_second(),
                    bundle.get("unit.persecond").unwrap()
                ));
            } else {
                if matches!(weapon.behavior, WeaponBehavior::PointDefense(_)) {
                    card.text(bundle.get("weapon.pointdefense").unwrap());
                }
                if weapon.inaccuracy > 0.0 {
                    card.text(format!(
                        "[lightgray]{}: [white]{} {}",
                        bundle.get("stat.inaccuracy").unwrap(),
                        weapon.inaccuracy as i32,
                        bundle.get("unit.degrees").unwrap()
                    ));
                }
                let bullet = &logic.combat.bullet_types[weapon.bullet as usize];
                if !weapon.always_continuous && weapon.reload > 0.0 && !bullet.kill_shooter {
                    card.text(format!(
                        "[lightgray]{}: {}[white]{} {}",
                        bundle.get("stat.reload").unwrap(),
                        if weapon.mirror { "2x " } else { "" },
                        auto_fixed(60.0 / weapon.reload * weapon.shoot.base().shots as f32, 2),
                        bundle.get("unit.persecond").unwrap()
                    ));
                }
                card.table(self.ammo_table(
                    &unit.content_value(),
                    weapon.bullet,
                    false,
                    false,
                    None,
                    logic,
                    bundle,
                    icons,
                    &format!("{path}/weapon/{index}"),
                ));
            }
            table.table(card);
        }
        table
    }
    fn ammo_table(
        &self,
        key: &ContentValue,
        bullet_id: crate::ContentId,
        nested: bool,
        show_unit: bool,
        block_name: Option<&str>,
        logic: &crate::core::Logic,
        bundle: &Bundle,
        icons: &crate::ui::fonts::ContentIcons,
        path: &str,
    ) -> InfoTable {
        use crate::{
            arc::{math::Mathf, util::strings::fixed},
            entities::bullet::BulletDefinition,
            world::TILE_SIZE,
        };
        let bullet = &logic.combat.bullet_types[bullet_id as usize];
        if let Some(unit) = bullet.spawn_unit {
            if let Some(weapon) = logic.units.unit_type(unit).weapons.first() {
                return self.ammo_table(
                    key,
                    weapon.bullet,
                    nested,
                    false,
                    block_name,
                    logic,
                    bundle,
                    icons,
                    path,
                );
            }
        }
        let compact = (key.key().content_type == ContentType::Unit && !show_unit) || nested;
        let (content, hidden) = Self::stat_content(logic, key);
        let turret = (matches!(key, ContentValue::Block(_)))
            .then(|| logic.world.defense.turrets.blocks.get(&content.object_id()))
            .flatten()
            .map(|definition| definition.borrow());
        let mut table = InfoTable::panel(compact);
        let f = |key: &str, args: &[String]| {
            bundle.format(key, &args.iter().map(String::as_str).collect::<Vec<_>>())
        };
        let ammo_stat = |value: f32| {
            format!(
                "{}{}",
                if value > 0.0 { "[stat]+" } else { "[negstat]" },
                auto_fixed(value, 1)
            )
        };
        if !compact && turret.is_none() {
            // StatValues.ammo explicitly top-aligns only the icon and name;
            // an optional consumption-rate label uses the default cell center.
            table.top_cells.extend([(0, 0), (0, 1)]);
            let mut row = vec![
                InfoCell::content(content, hidden, 24.0),
                InfoCell::text(&content.localized_name),
            ];
            if bullet.display_ammo_multiplier && bullet.stat_liquid_consumed > 0.0 {
                row.push(InfoCell::text(format!(
                    "[stat]{} [lightgray]{}",
                    auto_fixed(
                        bullet.stat_liquid_consumed / bullet.ammo_multiplier * 60.0,
                        3
                    ),
                    bundle.get("unit.persecond").unwrap()
                )));
            }
            table.rows.push(row);
        }
        if let Some(block) = block_name {
            Self::table_info(
                &mut table,
                &format!("block.{block}.{}.info", content.name),
                bundle,
            );
        }
        if bullet.damage > 0.0 && (bullet.collides || bullet.splash_damage <= 0.0) {
            let mut damage = f("bullet.damage", &[float_to_java_string(bullet.damage)]);
            if bullet.continuous_damage() > 0.0 {
                damage.push_str(&format!(
                    "[lightgray] ~ [stat]{}{}",
                    f(
                        "bullet.damage",
                        &[float_to_java_string(bullet.continuous_damage())]
                    ),
                    bundle.get("unit.persecond").unwrap()
                ));
            }
            table.text(damage);
        }
        if bullet.building_damage_multiplier != 1.0 {
            table.text(f(
                "bullet.buildingdamage",
                &[ammo_stat(
                    (bullet.building_damage_multiplier * 100.0 - 100.0) as i32 as f32,
                )],
            ));
        }
        if bullet.range_change != 0.0 && !compact {
            table.text(f(
                "bullet.range",
                &[ammo_stat(bullet.range_change / TILE_SIZE)],
            ));
        }
        if bullet.shield_damage_multiplier != 1.0 {
            table.text(f(
                "bullet.shielddamage",
                &[ammo_stat(
                    (bullet.shield_damage_multiplier * 100.0 - 100.0) as i32 as f32,
                )],
            ));
        }
        if bullet.splash_damage > 0.0 {
            table.text(f(
                "bullet.splashdamage",
                &[
                    (bullet.splash_damage as i32).to_string(),
                    fixed(bullet.splash_damage_radius / TILE_SIZE, 1),
                ],
            ));
        }
        if bullet.stat_liquid_consumed <= 0.0
            && !compact
            && !Mathf::equal(bullet.ammo_multiplier, 1.0)
            && bullet.display_ammo_multiplier
            && turret.is_none_or(|turret| turret.display_ammo_multiplier)
        {
            table.text(f(
                "bullet.multiplier",
                &[(bullet.ammo_multiplier as i32).to_string()],
            ));
        }
        if !compact && !Mathf::equal(bullet.reload_multiplier, 1.0) {
            table.text(f(
                "bullet.reload",
                &[ammo_stat(
                    (bullet.reload_multiplier * 100.0 - 100.0) as i32 as f32,
                )],
            ));
        }
        if bullet.knockback > 0.0 {
            table.text(f("bullet.knockback", &[auto_fixed(bullet.knockback, 2)]));
        }
        if bullet.heal_percent > 0.0 {
            table.text(f(
                "bullet.healpercent",
                &[auto_fixed(bullet.heal_percent, 2)],
            ));
        }
        if bullet.heal_amount > 0.0 {
            table.text(f("bullet.healamount", &[auto_fixed(bullet.heal_amount, 2)]));
        }
        if bullet.pierce || bullet.pierce_cap != -1 {
            table.text(if bullet.pierce_cap == -1 {
                bundle.get("bullet.infinitepierce").unwrap().to_owned()
            } else {
                f("bullet.pierce", &[bullet.pierce_cap.to_string()])
            });
        }
        if bullet.incend_amount > 0 {
            table.text(bundle.get("bullet.incendiary").unwrap());
        }
        if bullet.homing_power > 0.01 {
            table.text(bundle.get("bullet.homing").unwrap());
        }
        if bullet.lightning > 0 {
            table.text(f(
                "bullet.lightning",
                &[
                    bullet.lightning.to_string(),
                    float_to_java_string(if bullet.lightning_damage < 0.0 {
                        bullet.damage
                    } else {
                        bullet.lightning_damage
                    }),
                ],
            ));
        }
        if let BulletDefinition::Laser(laser) = bullet {
            if laser.lightning_spacing > 0.0 {
                table.text(f(
                    "bullet.lightning",
                    &[
                        ((laser.length / laser.lightning_spacing) as i32 * 2 + 2).to_string(),
                        float_to_java_string(if bullet.lightning_damage < 0.0 {
                            bullet.damage
                        } else {
                            bullet.lightning_damage
                        }),
                    ],
                ));
                let length = if bullet.lightning_length_rand > 0 {
                    format!(
                        "{}[]-[stat]{}",
                        bullet.lightning_length,
                        bullet.lightning_length + bullet.lightning_length_rand
                    )
                } else {
                    bullet.lightning_length.to_string()
                };
                table.rows.push(vec![
                    InfoCell::Glyph {
                        character: icon_code("arrowNoteSmall").unwrap(),
                        font: FontKind::Default,
                        size: 15.0,
                        color: crate::graphics::Pal::STAT,
                    },
                    InfoCell::text(f(
                        "bullet.lightninginterval",
                        &[auto_fixed(laser.lightning_spacing / TILE_SIZE, 2), length],
                    )),
                ]);
            }
        }
        if let BulletDefinition::Emp(emp) = bullet {
            if emp.radius > 0.0 {
                table.text(f("bullet.empradius", &[fixed(emp.radius / TILE_SIZE, 1)]));
                if emp.time_duration > 0.0 && emp.time_increase > 1.0 {
                    table.text(format!(
                        "{} {}",
                        f(
                            "bullet.empboost",
                            &[
                                auto_fixed(emp.time_increase * 100.0, 2),
                                auto_fixed(emp.time_duration / 60.0, 1)
                            ]
                        ),
                        bundle.get("unit.seconds").unwrap()
                    ));
                }
                if emp.time_duration > 0.0 && emp.power_scl_decrease < 1.0 {
                    table.text(format!(
                        "{} {}",
                        f(
                            "bullet.empslowdown",
                            &[
                                format!(
                                    "[negstat]{}",
                                    auto_fixed((emp.power_scl_decrease - 1.0) * 100.0, 2)
                                ),
                                auto_fixed(emp.time_duration / 60.0, 1)
                            ]
                        ),
                        bundle.get("unit.seconds").unwrap()
                    ));
                }
                if !Mathf::equal(emp.power_damage_scl, 1.0) {
                    table.text(f(
                        "bullet.empdamage",
                        &[auto_fixed(emp.power_damage_scl * 100.0, 2)],
                    ));
                }
                if emp.hit_units {
                    table.text(f(
                        "bullet.empunitdamage",
                        &[format!(
                            "{}{}",
                            if emp.unit_damage_scl < 1.0 {
                                "[negstat]"
                            } else {
                                ""
                            },
                            auto_fixed(emp.unit_damage_scl * 100.0, 2)
                        )],
                    ));
                }
            }
        }
        if bullet.pierce_armor {
            table.text(bundle.get("bullet.armorpierce").unwrap());
        } else {
            for (multiplier, weakness, partial, anti) in [
                (
                    bullet.armor_multiplier,
                    "bullet.armorweakness",
                    "bullet.partialarmorpierce",
                    "bullet.antiarmor",
                ),
                (
                    bullet.block_armor_multiplier,
                    "bullet.blockarmorweakness",
                    "bullet.blockpartialarmorpierce",
                    "bullet.blockantiarmor",
                ),
            ] {
                if multiplier != 1.0 {
                    table.text(if multiplier > 1.0 {
                        f(weakness, &[float_to_java_string(multiplier)])
                    } else if multiplier >= 0.0 {
                        f(
                            partial,
                            &[(((1.0 - multiplier) * 100.0) as i32).to_string()],
                        )
                    } else {
                        f(anti, &[float_to_java_string(-multiplier)])
                    });
                }
            }
        }
        if bullet.max_damage_fraction > 0.0 {
            table.text(f(
                "bullet.maxdamagefraction",
                &[((bullet.max_damage_fraction * 100.0) as i32).to_string()],
            ));
        }
        if bullet.suppression_range > 0.0 {
            table.text(f(
                "bullet.suppression",
                &[
                    auto_fixed(bullet.suppression_duration / 60.0, 2),
                    fixed(bullet.suppression_range / TILE_SIZE, 1),
                ],
            ));
        }
        if bullet.status != crate::content::StatusEffects::NONE && bullet.status_chance > 0.0 {
            table.rows.push(Self::status_line(
                bullet.status,
                bullet.status_duration,
                bullet.status_chance,
                logic,
                bundle,
                icons,
            ));
        }
        if !bullet.target_missiles {
            table.text(bundle.get("bullet.notargetsmissiles").unwrap());
        }
        if !bullet.target_blocks {
            table.text(bundle.get("bullet.notargetsbuildings").unwrap());
        }
        for (suffix, label, child) in [
            (
                "interval",
                f(
                    "bullet.interval",
                    &[auto_fixed(
                        bullet.interval_bullets as f32 / bullet.bullet_interval * 60.0,
                        2,
                    )],
                ),
                bullet.interval_bullet,
            ),
            (
                "frag",
                f("bullet.frags", &[bullet.frag_bullets.to_string()]),
                bullet.frag_bullet,
            ),
        ] {
            if let Some(child) = child {
                let path = format!("{path}/{suffix}");
                let child_table =
                    if self.expanded.contains(&path) || self.collapse_progress(&path) > 0.0 {
                        self.ammo_table(key, child, true, false, None, logic, bundle, icons, &path)
                    } else {
                        InfoTable::default()
                    };
                table.rows.push(vec![InfoCell::Collapse {
                    key: path,
                    label,
                    table: child_table,
                }]);
            }
        }
        if !bullet.spawn_bullets.is_empty() {
            let path = format!("{path}/spawn");
            let label = f(
                "bullet.spawnBullets",
                &[bullet.spawn_bullets.len().to_string()],
            );
            let shown: Vec<_> = bullet
                .spawn_bullets
                .iter()
                .enumerate()
                .filter(|(_, id)| logic.combat.bullet_types[**id as usize].show_stats)
                .collect();
            if shown.is_empty() {
                table.text(label);
            } else {
                let mut children = InfoTable {
                    gap: 5.0,
                    ..InfoTable::default()
                };
                if self.expanded.contains(&path) || self.collapse_progress(&path) > 0.0 {
                    for (index, id) in shown {
                        children.table(self.ammo_table(
                            key,
                            *id,
                            true,
                            false,
                            None,
                            logic,
                            bundle,
                            icons,
                            &format!("{path}/{index}"),
                        ));
                    }
                }
                table.rows.push(vec![InfoCell::Collapse {
                    key: path,
                    label,
                    table: children,
                }]);
            }
        }
        table
    }
    fn content_icon(
        &mut self,
        list: &mut DrawList,
        content: &UnlockableContent,
        hidden: bool,
        bounds: Bounds,
        amount: Option<String>,
        tooltip: bool,
    ) {
        let region = content
            .ui_icon
            .as_ref()
            .expect("Stat content icon is loaded");
        let fit = (bounds.width / region.width).min(bounds.height / region.height);
        list.color = WHITE;
        list.sprite(
            &region.name,
            bounds.x + bounds.width / 2.0,
            bounds.y + bounds.height / 2.0,
            region.width * fit,
            region.height * fit,
            0.0,
        );
        if let Some(amount) = amount {
            list.text(
                amount,
                [bounds.x, bounds.y],
                self.scale,
                0.0,
                align::LEFT | align::BOTTOM,
                FontKind::Outline,
            );
        }
        if !hidden {
            self.links.push((
                bounds,
                content.content_value(),
                if tooltip {
                    content.localized_name.clone()
                } else {
                    String::new()
                },
            ));
        }
    }
    fn draw_unit_plan(
        &mut self,
        list: &mut DrawList,
        plan: &UnitPlanCell,
        logic: &crate::core::Logic,
        client: bool,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        x: f32,
        y: f32,
        width: f32,
    ) -> (f32, f32) {
        let unit = logic.units.unit_type(plan.unit);
        let banned = logic.state.rules.is_unit_banned(plan.unit);
        let unlocked = unit.unlocked_now_rules(
            logic.state.is_campaign(),
            client,
            &logic.state.rules.researched,
        );
        if banned || !unlocked {
            let size = if plan.tier.is_some() { 60.0 } else { 40.0 } * self.scale;
            styles.drawables["grayPanel"].draw(
                list,
                Bounds::new(x, y - size, width, size),
                self.scale,
                1.0,
            );
            list.color = if banned {
                crate::graphics::Pal::REMOVE
            } else {
                crate::graphics::Pal::DARKER_GRAY
            };
            crate::ui::icon_draw::centered(
                list,
                icon_code(if banned { "cancel" } else { "lock" }).unwrap(),
                [x + width / 2.0, y - size / 2.0],
            );
            return (width, size + 10.0 * self.scale);
        }
        let line = metrics.line_height(FontKind::Default, self.scale);
        let mut solid: Vec<(&UnlockableContent, bool, i32, Option<String>)> = Vec::new();
        for stack in plan.items.borrow().iter() {
            let stack = stack.borrow();
            let item = &logic.world.items[stack.item as usize];
            let description = plan.tier.is_none().then(|| {
                format!(
                    "{}\n[lightgray]{}{}",
                    item.localized_name,
                    auto_fixed(stack.amount as f32 / (plan.time / 60.0), 3),
                    bundle.get("unit.persecond").unwrap()
                )
            });
            solid.push((
                &item.unlockable,
                item.is_hidden(),
                stack.amount,
                description,
            ));
        }
        let payload_requirements = plan.payloads.as_ref().map(|array| array.borrow());
        for stack in payload_requirements.iter().flat_map(|array| array.iter()) {
            let stack = stack.borrow();
            let value = match &stack.item {
                crate::world::blocks::payloads::PayloadContent::Block(reference) => {
                    ContentValue::Block(reference.clone())
                }
                crate::world::blocks::payloads::PayloadContent::Unit(id) => {
                    ContentValue::Other(ContentKey {
                        content_type: ContentType::Unit,
                        id: *id,
                    })
                }
                crate::world::blocks::payloads::PayloadContent::Other(key) => {
                    ContentValue::Other(*key)
                }
            };
            let (content, hidden) = Self::stat_content(logic, &value);
            solid.push((content, hidden, stack.amount, None));
        }
        let mut columns = [0.0_f32; 6];
        let mut row_heights = vec![0.0_f32; solid.len().div_ceil(6)];
        for (index, (_, _, _, description)) in solid.iter().enumerate() {
            let text_width = description.as_ref().map_or(0.0, |text| {
                metrics.width(text, FontKind::Outline, self.scale) + 7.0 * self.scale
            });
            columns[index % 6] = columns[index % 6].max(42.0 * self.scale + text_width);
            row_heights[index / 6] = row_heights[index / 6].max(
                (32.0 * self.scale).max(if description.is_some() {
                    line * 2.0
                } else {
                    0.0
                }) + 10.0 * self.scale,
            );
        }
        let solids_width = columns.iter().sum::<f32>();
        let liquid_requirements = plan.liquids.as_ref().map(|array| array.borrow());
        let liquid_width = liquid_requirements
            .iter()
            .flat_map(|array| array.iter())
            .map(|stack| {
                let stack = stack.borrow();
                let liquid = &logic.world.liquids[stack.liquid as usize];
                let amount = stack.amount * 60.0;
                let text = format!(
                    "{}{}",
                    if amount != 0.0 {
                        format!("[lightgray]{}[] ", bundle.get("unit.persecond").unwrap())
                    } else {
                        String::new()
                    },
                    liquid.localized_name
                );
                let pad = 3.0
                    + if amount != 0.0 {
                        (auto_fixed(amount, 3).encode_utf16().count() as f32 - 1.0) * 10.0
                    } else {
                        0.0
                    };
                metrics.width(&text, FontKind::Default, self.scale) + (32.0 + pad) * self.scale
            })
            .fold(0.0_f32, f32::max);
        let liquid_height = liquid_requirements.as_ref().map_or(0, |array| array.len()) as f32
            * (32.0 * self.scale + 4.0 * self.scale);
        let requirements_height = row_heights.iter().sum::<f32>() + liquid_height;
        let info_height = line
            * if plan.tier.is_some_and(|tier| tier > 0) {
                3.0
            } else {
                2.0
            };
        let height = (40.0 * self.scale)
            .max(info_height)
            .max(requirements_height)
            + 20.0 * self.scale;
        let info_width = metrics
            .width(&unit.localized_name, FontKind::Default, self.scale)
            .max(metrics.width(
                &format!(
                    "{} {}",
                    auto_fixed(plan.time / 60.0, 1),
                    bundle.get("unit.seconds").unwrap()
                ),
                FontKind::Default,
                self.scale,
            ));
        let width = width.max(80.0 * self.scale + info_width + solids_width.max(liquid_width));
        styles.drawables["grayPanel"].draw(
            list,
            Bounds::new(x, y - height, width, height),
            self.scale,
            1.0,
        );
        self.content_icon(
            list,
            &unit.unlockable,
            unit.is_hidden(),
            Bounds::new(
                x + 10.0 * self.scale,
                y - height / 2.0 - 20.0 * self.scale,
                40.0 * self.scale,
                40.0 * self.scale,
            ),
            None,
            false,
        );
        let info_x = x + 60.0 * self.scale;
        let info_y = y - (height - info_height) / 2.0;
        list.color = WHITE;
        list.text(
            &unit.localized_name,
            [info_x, info_y],
            self.scale,
            0.0,
            align::LEFT | align::TOP,
            FontKind::Default,
        );
        list.color = crate::arc::graphics::Color::LIGHT_GRAY;
        list.text(
            format!(
                "{} {}",
                auto_fixed(plan.time / 60.0, 1),
                bundle.get("unit.seconds").unwrap()
            ),
            [info_x, info_y - line],
            self.scale,
            0.0,
            align::LEFT | align::TOP,
            FontKind::Default,
        );
        if let Some(tier) = plan.tier.filter(|tier| *tier > 0) {
            list.text(
                format!(
                    "{}: {tier}",
                    crate::world::meta::Stat::MODULE_TIER
                        .localized(|key| bundle.get(key).unwrap().to_owned())
                ),
                [info_x, info_y - line * 2.0],
                self.scale,
                0.0,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
        }
        let req_x = x + width - 10.0 * self.scale - solids_width;
        let mut req_y = y - 10.0 * self.scale;
        for (row, entries) in solid.chunks(6).enumerate() {
            let mut req_x = req_x;
            for (column, (content, hidden, amount, description)) in entries.iter().enumerate() {
                self.content_icon(
                    list,
                    content,
                    *hidden,
                    Bounds::new(
                        req_x + 5.0 * self.scale,
                        req_y - 37.0 * self.scale,
                        32.0 * self.scale,
                        32.0 * self.scale,
                    ),
                    (*amount != 0)
                        .then(|| crate::ui::format::format_amount(*amount as i64, bundle)),
                    description.is_none(),
                );
                if let Some(description) = description {
                    list.color = WHITE;
                    list.text(
                        description,
                        [req_x + 39.0 * self.scale, req_y - 5.0 * self.scale],
                        self.scale,
                        0.0,
                        align::LEFT | align::TOP,
                        FontKind::Outline,
                    );
                }
                req_x += columns[column];
            }
            req_y -= row_heights[row];
        }
        for stack in liquid_requirements.iter().flat_map(|array| array.iter()) {
            let stack = stack.borrow();
            let liquid = &logic.world.liquids[stack.liquid as usize];
            let amount = stack.amount * 60.0;
            let text = format!(
                "{}{}",
                if amount != 0.0 {
                    format!("[lightgray]{}[] ", bundle.get("unit.persecond").unwrap())
                } else {
                    String::new()
                },
                liquid.localized_name
            );
            let amount_text = auto_fixed(amount, 3);
            let label_width = metrics.width(&text, FontKind::Default, self.scale);
            let pad =
                (3.0 + if amount != 0.0 {
                    (amount_text.encode_utf16().count() as f32 - 1.0) * 10.0
                } else {
                    0.0
                }) * self.scale;
            let icon_x = x + width - 10.0 * self.scale - label_width - pad - 32.0 * self.scale;
            self.content_icon(
                list,
                &liquid.unlockable,
                liquid.is_hidden(),
                Bounds::new(
                    icon_x,
                    req_y - 32.0 * self.scale,
                    32.0 * self.scale,
                    32.0 * self.scale,
                ),
                (amount != 0.0).then_some(amount_text),
                false,
            );
            list.color = WHITE;
            list.text(
                text,
                [icon_x + 32.0 * self.scale + pad, req_y - 16.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            req_y -= 36.0 * self.scale;
        }
        (width, height + 10.0 * self.scale)
    }
    fn draw_upgrade(
        &mut self,
        list: &mut DrawList,
        pair: [crate::ContentId; 2],
        logic: &crate::core::Logic,
        styles: &Styles,
        metrics: &impl TextMetrics,
        x: f32,
        y: f32,
    ) -> (f32, f32) {
        let from = logic.units.unit_type(pair[0]);
        let to = logic.units.unit_type(pair[1]);
        let height = 60.0 * self.scale;
        let arrow_width = 60.0 * self.scale;
        let from_width =
            80.0 * self.scale + metrics.width(&from.localized_name, FontKind::Default, self.scale);
        let to_width =
            80.0 * self.scale + metrics.width(&to.localized_name, FontKind::Default, self.scale);
        for (bounds, unit) in [
            (Bounds::new(x, y - height, from_width, height), from),
            (
                Bounds::new(x + from_width + arrow_width, y - height, to_width, height),
                to,
            ),
        ] {
            styles.drawables["grayPanel"].draw(list, bounds, self.scale, 1.0);
            self.content_icon(
                list,
                &unit.unlockable,
                unit.is_hidden(),
                Bounds::new(
                    bounds.x + 10.0 * self.scale,
                    bounds.y + 10.0 * self.scale,
                    40.0 * self.scale,
                    40.0 * self.scale,
                ),
                None,
                false,
            );
            list.color = WHITE;
            list.text(
                &unit.localized_name,
                [bounds.x + 70.0 * self.scale, bounds.y + height / 2.0],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        let arrow = Bounds::new(x + from_width, y - height, arrow_width, height);
        styles.drawables["grayPanel"].draw(list, arrow, self.scale, 1.0);
        list.color = crate::graphics::Pal::DARKISH_GRAY;
        crate::ui::icon_draw::centered(
            list,
            icon_code("right").unwrap(),
            [arrow.x + arrow.width / 2.0, arrow.y + height / 2.0],
        );
        let line = metrics.line_height(FontKind::Default, self.scale);
        (
            from_width + arrow_width + to_width,
            height.max(line) + 10.0 * self.scale,
        )
    }
    pub fn show(
        &mut self,
        content: &UnlockableContent,
        stats: &Stats,
        unlocked: bool,
        patched: bool,
        console: bool,
        class_name: impl Into<String>,
    ) {
        self.content = Some(if content.content_type == ContentType::Block {
            DisplayedContent::Block(content.reference())
        } else {
            DisplayedContent::Other(content.clone())
        });
        self.stats = stats.clone();
        self.unlocked = unlocked;
        self.patched = patched;
        self.console = console;
        self.class_name = class_name.into();
        self.scroll = 0.0;
        self.scroll_x = 0.0;
        self.content_width = 0.0;
        self.content_height = 0.0;
        self.links.clear();
        self.toggles.clear();
        self.expanded.clear();
        self.collapse_animation.clear();
        self.extra_text = None;
        self.pressed = None;
        self.pressed_toggle = None;
        self.drag_scroll = None;
        self.shown = true;
    }
    pub fn content_name<'a>(&'a self, world: &'a crate::core::World) -> Option<&'a str> {
        self.content
            .as_ref()
            .map(|content| content.resolve(world).name.as_str())
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.pane_width =
            (self.width - 40.0 * self.scale).min(self.content_width.max(560.0 * self.scale));
    }
    fn pane(&self) -> Bounds {
        let width =
            (self.width - 40.0 * self.scale).min(self.content_width.max(560.0 * self.scale));
        Bounds::new(
            (self.width - width) / 2.0,
            82.0 * self.scale,
            width,
            self.height - 154.0 * self.scale,
        )
    }
    fn back(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 105.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn view_fields(&self) -> Bounds {
        self.fields_bounds
    }
    fn horizontal_track(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x,
            pane.y,
            pane.width - 12.0 * self.scale,
            10.0 * self.scale,
        )
    }
    fn vertical_track(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + pane.width - 10.0 * self.scale,
            pane.y + 12.0 * self.scale,
            10.0 * self.scale,
            pane.height - 12.0 * self.scale,
        )
    }
    fn drag_scrollbar(&mut self, horizontal: bool) {
        let pane = self.pane();
        if horizontal {
            let track = self.horizontal_track();
            let thumb = track.width * pane.width / self.content_width;
            self.scroll_x = ((self.pointer[0] - track.x - thumb / 2.0) / (track.width - thumb))
                .clamp(0.0, 1.0)
                * (self.content_width - pane.width);
        } else {
            let track = self.vertical_track();
            let thumb = track.height * pane.height / self.content_height;
            self.scroll = (1.0
                - (self.pointer[1] - track.y - thumb / 2.0) / (track.height - thumb))
                .clamp(0.0, 1.0)
                * (self.content_height - pane.height);
        }
    }
    fn draw_scrollbars(&self, list: &mut DrawList, styles: &Styles) {
        let pane = self.pane();
        if self.content_width > pane.width {
            let track = self.horizontal_track();
            let thumb = track.width * pane.width / self.content_width;
            let x =
                track.x + self.scroll_x / (self.content_width - pane.width) * (track.width - thumb);
            styles
                .get("horizontalPane")
                .drawable("hScroll")
                .unwrap()
                .draw(list, track, self.scale, 1.0);
            styles
                .get("horizontalPane")
                .drawable("hScrollKnob")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(x, track.y, thumb, track.height),
                    self.scale,
                    1.0,
                );
        }
        if self.content_height > pane.height {
            let track = self.vertical_track();
            let thumb = track.height * pane.height / self.content_height;
            let y = track.y
                + (1.0 - self.scroll / (self.content_height - pane.height))
                    * (track.height - thumb);
            styles
                .get("horizontalPane")
                .drawable("vScroll")
                .unwrap()
                .draw(list, track, self.scale, 1.0);
            styles
                .get("horizontalPane")
                .drawable("vScrollKnob")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(track.x, y, track.width, thumb),
                    self.scale,
                    1.0,
                );
        }
    }
    fn hit(&self) -> Option<usize> {
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(0);
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            for (index, (bounds, _, _)) in self.links.iter().enumerate() {
                if bounds.contains(self.pointer[0], self.pointer[1]) {
                    return Some(index + 2);
                }
            }
        }
        if self.console
            && self.pane().contains(self.pointer[0], self.pointer[1])
            && self
                .view_fields()
                .contains(self.pointer[0], self.pointer[1])
        {
            return Some(1);
        }
        None
    }
    pub fn input(&mut self, input: UiInput) -> Vec<UiAction> {
        match input {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if let Some(horizontal) = self.drag_scroll {
                    self.drag_scrollbar(horizontal);
                }
            }
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                if self.content_width > self.pane().width
                    && self
                        .horizontal_track()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    self.scroll_x = (self.scroll_x + amount * 40.0 * self.scale)
                        .clamp(0.0, self.content_width - self.pane().width);
                } else {
                    self.scroll = (self.scroll + amount * 40.0 * self.scale)
                        .clamp(0.0, (self.content_height - self.pane().height).max(0.0));
                }
            }
            UiInput::PointerDown => {
                if self.content_width > self.pane().width
                    && self
                        .horizontal_track()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    self.drag_scroll = Some(true);
                } else if self.content_height > self.pane().height
                    && self
                        .vertical_track()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    self.drag_scroll = Some(false);
                } else {
                    self.pressed = self.hit();
                    self.pressed_toggle = self
                        .toggles
                        .iter()
                        .find(|(bounds, _)| {
                            self.pane().contains(self.pointer[0], self.pointer[1])
                                && bounds.contains(self.pointer[0], self.pointer[1])
                        })
                        .map(|(_, key)| key.clone());
                }
                if let Some(horizontal) = self.drag_scroll {
                    self.drag_scrollbar(horizontal);
                }
            }
            UiInput::PointerUp => {
                if self.drag_scroll.take().is_some() {
                    return Vec::new();
                }
                if let Some(key) = self.pressed_toggle.take() {
                    if self.pane().contains(self.pointer[0], self.pointer[1])
                        && self.toggles.iter().any(|(bounds, current)| {
                            current == &key && bounds.contains(self.pointer[0], self.pointer[1])
                        })
                    {
                        let from = self.collapse_progress(&key);
                        if !self.expanded.remove(&key) {
                            self.expanded.insert(key.clone());
                        }
                        self.collapse_animation.insert(key, (Instant::now(), from));
                        self.pressed = None;
                        return Vec::new();
                    }
                }
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(0) => self.shown = false,
                        Some(1) => {
                            return vec![UiAction::OpenUri(format!(
                                "https://mindustrygame.github.io/wiki/Modding%20Classes/{}",
                                self.class_name
                            ))];
                        }
                        Some(index) if index >= 2 => {
                            return vec![UiAction::ShowContentInfo(
                                self.links[index - 2].1.clone(),
                            )];
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    fn rows(
        &self,
        logic: &crate::core::Logic,
        network_client: bool,
        bundle: &Bundle,
        atlas: &impl RegionSource,
        icons: &crate::ui::fonts::ContentIcons,
    ) -> Vec<Row> {
        let content = self.content.as_ref().unwrap().resolve(&logic.world);
        let mut rows = Vec::new();
        rows.push(Row {
            label: None,
            info: None,
            cells: vec![
                Cell::Image {
                    region: content.ui_icon.clone().expect("Content icon is loaded"),
                    size: 48.0,
                    overlay: None,
                },
                Cell::Text(format!(
                    "[accent]{}{}",
                    content.localized_name,
                    if self.console {
                        format!("\n[gray]{}", content.name)
                    } else {
                        String::new()
                    }
                )),
            ],
            color: WHITE,
            space: 0.0,
            wrap: false,
            wrap_width: 500.0,
            inset: 0.0,
        });
        if logic.state.is_game() && self.patched {
            rows.push(Row::text(
                format!(
                    "{} {}",
                    icon_code("info").unwrap(),
                    bundle.resolve("@database.patched")
                ),
                crate::graphics::Pal::LIGHTISH_GRAY,
                4.0,
                false,
            ));
        }
        let any = !self.stats.to_map().is_empty();
        if let Some(description) =
            content.display_description(|name| bundle.format("mod.display", &[name]))
        {
            if any {
                rows.push(Row::text(
                    bundle.resolve("@category.purpose"),
                    crate::graphics::Pal::ACCENT,
                    10.0,
                    false,
                ));
            }
            let mut description = Row::text(
                crate::ui::format::format_icons(&description, icons),
                crate::arc::graphics::Color::LIGHT_GRAY,
                if any { 0.0 } else { 10.0 },
                true,
            );
            description.inset = if any { 10.0 } else { 0.0 };
            rows.push(description);
            if !self.stats.use_categories && any {
                rows.push(Row::text(
                    bundle.resolve("@category.general"),
                    crate::graphics::Pal::ACCENT,
                    0.0,
                    false,
                ));
            }
        }
        for (category, stats) in self.stats.to_map() {
            if stats.is_empty() {
                continue;
            }
            if self.stats.use_categories {
                rows.push(Row::text(
                    category.localized(|key| bundle.get(key).unwrap().to_owned()),
                    crate::graphics::Pal::ACCENT,
                    0.0,
                    false,
                ));
            }
            for (stat, values) in stats {
                let mut cells = Vec::new();
                for (index, value) in values.iter().enumerate() {
                    self.stat_cells(
                        value,
                        logic,
                        network_client,
                        bundle,
                        icons,
                        atlas,
                        &format!("{}/{index}", stat.name),
                        &mut cells,
                    );
                }
                let custom_info = if content.content_type == ContentType::Block {
                    logic
                        .world
                        .logistics
                        .reactor_stat_tooltip(&content.reference(), stat, bundle)
                } else {
                    None
                };
                rows.push(Row {
                    label: Some(format!(
                        "[lightgray]{}:[] ",
                        stat.localized(|key| bundle.get(key).unwrap().to_owned())
                    )),
                    info: custom_info.or_else(|| {
                        self.stats
                            .stat_info(stat, |key| bundle.get(key).is_some())
                            .map(|key| bundle.resolve(&key).to_owned())
                    }),
                    cells,
                    color: WHITE,
                    space: 0.0,
                    wrap: false,
                    wrap_width: 500.0,
                    inset: 10.0,
                });
            }
        }
        if let Some(details) = &content.details {
            let text = if self.unlocked || !content.hide_details {
                crate::ui::format::format_icons(details, icons)
            } else {
                format!(
                    "{} {}",
                    icon_code("lock").unwrap(),
                    bundle.get("unlock.incampaign").unwrap()
                )
            };
            let mut detail = Row::text(text, crate::arc::graphics::Color::GRAY, 20.0, true);
            detail.wrap_width = 400.0;
            detail.inset = 6.0;
            rows.push(detail);
        }
        if let Some(credit) = &content.credit {
            rows.push(Row::text(
                bundle.format("content.createdby", &[credit]),
                crate::arc::graphics::Color::GRAY,
                40.0,
                false,
            ));
        }
        rows
    }
    fn stat_cells(
        &self,
        value: &StatValue,
        logic: &crate::core::Logic,
        network_client: bool,
        bundle: &Bundle,
        icons: &crate::ui::fonts::ContentIcons,
        atlas: &impl RegionSource,
        path: &str,
        cells: &mut Vec<Cell>,
    ) {
        let world = &logic.world;
        let in_game = logic.state.is_game();
        match value {
            StatValue::StatusEffect {
                status,
                duration,
                chance,
            } => {
                let mut table = InfoTable {
                    gap: 3.0,
                    ..InfoTable::default()
                };
                table.rows.push(Self::status_line(
                    *status, *duration, *chance, logic, bundle, icons,
                ));
                cells.push(Cell::Table(table));
            }
            StatValue::Boosters {
                reload,
                max_used,
                multiplier,
                base_reload,
                liquids,
            } => {
                let mut table = InfoTable {
                    gap: 10.0,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                for liquid in &world.liquids {
                    if !liquids.accepts(world, liquid) {
                        continue;
                    }
                    let mut panel = InfoTable::panel(false);
                    let rate = if *base_reload { 1.0 } else { 0.0 }
                        + max_used * multiplier * liquid.heat_capacity;
                    let standard = if *base_reload {
                        *reload
                    } else {
                        reload / (max_used * multiplier * 0.4)
                    };
                    let result = standard / (reload / rate);
                    panel.rows.push(vec![
                        InfoCell::content(&liquid.unlockable, liquid.is_hidden(), 40.0),
                        InfoCell::text(format!(
                            "{}\n[lightgray]{}{}",
                            liquid.localized_name,
                            auto_fixed(max_used * 60.0, 2),
                            bundle.get("unit.persecond").unwrap()
                        )),
                        InfoCell::text(
                            bundle.format("bullet.reload", &[&auto_fixed(result * 100.0, 2)]),
                        ),
                    ]);
                    table.table(panel);
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(table));
            }
            StatValue::CoreUnit { unit } => {
                let unit = logic.units.unit_type(*unit);
                let mut names = InfoTable::default();
                names.text(&unit.localized_name);
                if self.console {
                    names.text(format!("[lightgray]{}", unit.name));
                }
                let button = if unit.unlocked_now_rules(
                    logic.state.is_campaign(),
                    network_client,
                    &logic.state.rules.researched,
                ) {
                    InfoCell::ContentButton(unit.content_value())
                } else {
                    // Element.visible(false) keeps the button's Table cell occupied.
                    InfoCell::Space {
                        width: 40.0,
                        height: 40.0,
                    }
                };
                let mut panel = InfoTable::panel(false);
                panel.gap = 10.0;
                panel.grow_column = Some(1);
                panel.rows.push(vec![
                    // Only the question button links to the unit's content dialog.
                    InfoCell::content(&unit.unlockable, true, 40.0),
                    InfoCell::Table(names),
                    button,
                ]);
                let mut card = InfoTable {
                    margin: 5.0,
                    ..InfoTable::default()
                };
                card.table(panel);
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(card));
            }
            StatValue::UnitAbilities { unit } => {
                let abilities: Vec<_> = logic
                    .units
                    .unit_type(*unit)
                    .abilities
                    .iter()
                    .filter(|ability| ability.data().display)
                    .collect();
                let mut table = InfoTable {
                    uniform: true,
                    gap: 10.0,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                for pair in abilities.chunks(2) {
                    table.rows.push(
                        pair.iter()
                            .map(|ability| {
                                InfoCell::Table(Self::ability_table(ability, logic, bundle, icons))
                            })
                            .collect(),
                    );
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(table));
            }
            StatValue::UnitWeapons { unit } => {
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(
                    self.weapons_table(*unit, logic, bundle, icons, atlas, path),
                ));
            }
            StatValue::StatusEffects { effects } => {
                let mut table = InfoTable {
                    gap: 4.0,
                    ..InfoTable::default()
                };
                if effects.is_empty() {
                    table.text(bundle.resolve("@none"));
                }
                for group in effects.chunks(5) {
                    let mut row = Vec::new();
                    for id in group {
                        let status = &logic.units.status_effects[*id as usize];
                        if let Some(region) = &status.ui_icon {
                            if atlas.has_region(&region.name) {
                                row.push(InfoCell::content(
                                    &status.unlockable,
                                    status.is_hidden(),
                                    24.0,
                                ));
                            }
                        }
                        row.push(InfoCell::text(&status.localized_name));
                    }
                    table.rows.push(row);
                }
                cells.push(Cell::Table(table));
            }
            StatValue::Ammo {
                entries,
                show_unit,
                block_name,
            } => {
                cells.push(Cell::RowBreak);
                let mut entries = entries.clone();
                entries.sort_by_key(|(key, _)| match key {
                    crate::world::blocks::payloads::PayloadContent::Block(reference) => {
                        logic.world.resolve_block(reference).id
                    }
                    crate::world::blocks::payloads::PayloadContent::Unit(id) => {
                        logic.units.unit_type(*id).id
                    }
                    crate::world::blocks::payloads::PayloadContent::Other(key) => key.id,
                });
                let mut table = InfoTable {
                    gap: 10.0,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                for (index, (key, bullet)) in entries.into_iter().enumerate() {
                    let key = match key {
                        crate::world::blocks::payloads::PayloadContent::Block(reference) => {
                            ContentValue::Block(reference)
                        }
                        crate::world::blocks::payloads::PayloadContent::Unit(id) => {
                            ContentValue::Other(ContentKey {
                                content_type: ContentType::Unit,
                                id,
                            })
                        }
                        crate::world::blocks::payloads::PayloadContent::Other(key) => {
                            ContentValue::Other(key)
                        }
                    };
                    table.table(self.ammo_table(
                        &key,
                        bullet,
                        false,
                        *show_unit,
                        block_name.as_deref(),
                        logic,
                        bundle,
                        icons,
                        &format!("{path}/ammo/{index}"),
                    ));
                }
                cells.push(Cell::Table(table));
            }
            StatValue::UnitPlans { plans } => {
                for (unit, time, items) in plans {
                    cells.push(Cell::RowBreak);
                    cells.push(Cell::UnitPlan(UnitPlanCell {
                        unit: *unit,
                        time: *time,
                        items: items.clone(),
                        payloads: None,
                        liquids: None,
                        tier: None,
                    }));
                }
            }
            StatValue::UnitUpgrades { upgrades } => {
                for upgrade in upgrades {
                    if !upgrade.iter().all(|id| {
                        logic.units.unit_type(*id).unlocked_now_rules(
                            logic.state.is_campaign(),
                            network_client,
                            &logic.state.rules.researched,
                        )
                    }) {
                        continue;
                    }
                    cells.push(Cell::RowBreak);
                    cells.push(Cell::UnitUpgrade(*upgrade));
                }
            }
            StatValue::AssemblerPlans { plans } => {
                for (tier, (unit, time, payloads, items, liquids)) in plans.iter().enumerate() {
                    cells.push(Cell::RowBreak);
                    cells.push(Cell::UnitPlan(UnitPlanCell {
                        unit: *unit,
                        time: *time,
                        items: items.clone(),
                        payloads: Some(payloads.clone()),
                        liquids: Some(liquids.clone()),
                        tier: Some(tier),
                    }));
                }
            }
            StatValue::RequiredPayload { stack } => {
                let stack = stack.borrow();
                let (content, hidden) = Self::payload_stat_content(logic, &stack.item);
                let mut icon = InfoCell::content_tooltip(content, hidden, 32.0, true);
                if let InfoCell::Image { amount, .. } = &mut icon {
                    *amount = (stack.amount != 0).then(|| {
                        crate::ui::format::format_amount(i64::from(stack.amount), bundle)
                    });
                }
                cells.push(Cell::Table(InfoTable {
                    gap: 4.0,
                    rows: vec![vec![icon, InfoCell::text(&content.localized_name)]],
                    ..InfoTable::default()
                }));
            }
            StatValue::PayloadList { entries } => {
                let mut table = InfoTable {
                    gap: 4.0,
                    ..InfoTable::default()
                };
                if entries.is_empty() {
                    table.text(bundle.resolve("@none.inmap"));
                }
                for group in entries.chunks(5) {
                    let mut row = Vec::new();
                    for content in group {
                        let (content, hidden) = Self::payload_stat_content(logic, content);
                        if let Some(region) = &content.ui_icon
                            && atlas.has_region(&region.name)
                        {
                            row.push(InfoCell::content(content, hidden, 24.0));
                        }
                        row.push(InfoCell::text(&content.localized_name));
                    }
                    table.rows.push(row);
                }
                cells.push(Cell::Table(table));
            }
            StatValue::ItemFilter {
                consumer,
                time_period,
            } => {
                let visible = world.items.iter().filter(|item| {
                    consumer.accepts_item(item)
                        && item.unlocked_now_rules(
                            logic.state.is_campaign(),
                            network_client,
                            &logic.state.rules.researched,
                        )
                        && !item.is_hidden()
                });
                for (index, item) in visible.enumerate() {
                    if index != 0 {
                        cells.push(Cell::Text("/".into()));
                    }
                    Self::item_stack_cells(
                        &crate::type_::ItemStack::new(item.id, i32::from(*time_period > 0.0)),
                        world,
                        true,
                        (*time_period > 0.0).then_some(*time_period),
                        bundle,
                        cells,
                    );
                }
            }
            StatValue::ItemEfficiency {
                consumer,
                time_period,
            } => {
                let mut table = InfoTable {
                    margin: 5.0,
                    gap: 5.0,
                    ..InfoTable::default()
                };
                for item in &world.items {
                    if !consumer.accepts_item(item)
                        || !item.unlocked_now_rules(
                            logic.state.is_campaign(),
                            network_client,
                            &logic.state.rules.researched,
                        )
                        || item.is_hidden()
                    {
                        continue;
                    }
                    let (efficiency, duration_multiplier) = consumer.item_efficiency_stat(item);
                    let time = 1.0 / (time_period * duration_multiplier / 60.0);
                    let label = if *time_period > 0.0 {
                        format!(
                            "{}\n[lightgray]{}{}",
                            item.localized_name,
                            auto_fixed(time, if time < 0.01 { 4 } else { 2 }),
                            bundle.get("unit.persecond").unwrap()
                        )
                    } else {
                        item.localized_name.clone()
                    };
                    let mut panel = InfoTable::panel(false);
                    panel.grow_column = Some(1);
                    panel.rows.push(vec![
                        InfoCell::Image {
                            region: item.ui_icon.clone().expect("Content icon is loaded"),
                            size: 40.0,
                            bounded: true,
                            link: None,
                            amount: None,
                            amount_padding: false,
                        },
                        InfoCell::text(label),
                        InfoCell::text(format!(
                            "[stat]{}",
                            bundle.format("stat.efficiency", &[&auto_fixed(efficiency * 100.0, 3)])
                        )),
                    ]);
                    table.table(panel);
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(table));
                cells.push(Cell::RowBreak);
            }
            StatValue::LiquidFilter { consumer, amount }
            | StatValue::LiquidEfficiency { consumer, amount } => {
                let efficiency = matches!(value, StatValue::LiquidEfficiency { .. });
                let mut table = InfoTable {
                    margin: 5.0,
                    gap: 5.0,
                    ..InfoTable::default()
                };
                let visible = world.liquids.iter().filter(|liquid| {
                    consumer.accepts_liquid(liquid)
                        && liquid.unlocked_now_rules(
                            logic.state.is_campaign(),
                            network_client,
                            &logic.state.rules.researched,
                        )
                        && !liquid.is_hidden()
                });
                for (index, liquid) in visible.enumerate() {
                    let display = Self::liquid_table(liquid, *amount, true, bundle);
                    if efficiency {
                        let mut panel = InfoTable::panel(false);
                        panel.grow_column = Some(0);
                        panel.rows.push(vec![
                            InfoCell::Table(display),
                            InfoCell::text(format!(
                                "[stat]{}",
                                bundle.format(
                                    "stat.efficiency",
                                    &[&auto_fixed(liquid.flammability * 100.0, 3)],
                                )
                            )),
                        ]);
                        table.table(panel);
                    } else {
                        if index != 0 {
                            cells.push(Cell::Text("/".into()));
                        }
                        cells.push(Cell::Table(display));
                    }
                }
                if efficiency {
                    cells.push(Cell::RowBreak);
                    cells.push(Cell::Table(table));
                    cells.push(Cell::RowBreak);
                }
            }
            StatValue::ItemPercent {
                item,
                percent,
                display_name,
            } => {
                let item = &world.items[*item as usize];
                let mut table = InfoTable {
                    gap: 2.0,
                    ..InfoTable::default()
                };
                table.rows.push(vec![
                    InfoCell::content_tooltip(
                        &item.unlockable,
                        item.is_hidden(),
                        32.0,
                        !*display_name,
                    ),
                    InfoCell::outline(format!(
                        "{}[lightgray]{percent}%",
                        if *display_name {
                            format!("{}\n", item.localized_name)
                        } else {
                            String::new()
                        }
                    )),
                ]);
                cells.push(Cell::Table(table));
            }
            StatValue::Drillables {
                drill_time,
                hardness_multiplier,
                size,
                multipliers,
                blocks,
            } => {
                let mut grid = InfoTable {
                    gap: 10.0,
                    uniform: true,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                for group in blocks.chunks(2) {
                    let mut row = Vec::new();
                    for reference in group {
                        let block = world.resolve_block(reference);
                        let item = &world.items
                            [block.item_drop.expect("Drillable block drops an item") as usize];
                        let mut card = InfoTable::panel(false);
                        let mut info = InfoTable {
                            gap: 3.0,
                            ..InfoTable::default()
                        };
                        info.text(&block.localized_name);
                        info.rows.push(vec![InfoCell::Text {
                            text: icons.unicode_str(&item.name).to_owned(),
                            font: FontKind::Default,
                            width: None,
                            center: false,
                            link: (!item.is_hidden())
                                .then(|| (item.content_value(), String::new())),
                        }]);
                        let mut cells = vec![
                            InfoCell::Image {
                                region: block.ui_icon.clone().expect("Drillable icon loaded"),
                                size: 40.0,
                                bounded: false,
                                link: None,
                                amount: None,
                                amount_padding: false,
                            },
                            InfoCell::Table(info),
                        ];
                        if let Some(multipliers) = multipliers {
                            let multiplier = multipliers
                                .iter()
                                .find(|(id, _)| *id == item.id)
                                .map_or(1.0, |(_, value)| *value);
                            let rate = 60.0
                                / ((drill_time + hardness_multiplier * item.hardness as f32)
                                    .max(*drill_time)
                                    / multiplier)
                                * size;
                            cells.push(InfoCell::text(format!(
                                "[lightgray]{}{}",
                                auto_fixed(rate, 2),
                                bundle.get("unit.persecond").unwrap()
                            )));
                        }
                        card.rows.push(cells);
                        row.push(InfoCell::Table(card));
                    }
                    grid.rows.push(row);
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(grid));
            }
            StatValue::ForceCoolants { block } => {
                let definition = world.defense.blocks[&block.object_id()].borrow();
                let crate::world::blocks::defense::runtime::DefenseBlock::Force(force) = &*definition
                else {
                    unreachable!()
                };
                let block = world.resolve_block(block);
                let mut table = InfoTable {
                    gap: 10.0,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                for liquid in &world.liquids {
                    if !block.consumes_liquid(liquid.id) {
                        continue;
                    }
                    let heat = 1.0 + (liquid.heat_capacity - 0.4) * 0.9;
                    let multiplier = force.cooldown_liquid * heat;
                    let regen = (force.cooldown_normal * multiplier - force.cooldown_normal) * 60.0;
                    let cooldown = (force.shield_health / (force.cooldown_broken_base * multiplier)
                        - force.shield_health / force.cooldown_broken_base)
                        / 60.0;
                    let mut effects = InfoTable {
                        gap: 10.0,
                        margin: 5.0,
                        ..InfoTable::default()
                    };
                    effects.text(format!(
                        "[lightgray]+{}",
                        bundle.format("bar.regenerationrate", &[&auto_fixed(regen, 2)]),
                    ));
                    effects.text(bundle.format("ability.stat.cooldown", &[&auto_fixed(cooldown, 2)]));
                    let mut panel = InfoTable::panel(false);
                    panel.gap = 10.0;
                    panel.grow_column = Some(1);
                    panel.rows.push(vec![
                        InfoCell::content(&liquid.unlockable, liquid.is_hidden(), 40.0),
                        InfoCell::text(format!(
                            "{}\n[lightgray]{}{}",
                            liquid.localized_name,
                            auto_fixed(force.coolant_consumption * 60.0, 2),
                            bundle.get("unit.persecond").unwrap(),
                        )),
                        InfoCell::Table(effects),
                    ]);
                    table.table(panel);
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(table));
                cells.push(Cell::RowBreak);
            }
            StatValue::ItemBoosters {
                unit,
                time_period,
                speed_boost,
                range_boost,
                stacks,
            } => {
                cells.push(Cell::RowBreak);
                cells.push(Cell::ItemBoosters(ItemBoostersCell {
                    unit: unit.clone(),
                    time_period: *time_period,
                    speed_boost: *speed_boost,
                    range_boost: *range_boost,
                    stacks: stacks.clone(),
                }));
                cells.push(Cell::RowBreak);
            }
            StatValue::SpeedBoosters {
                unit,
                amount,
                speed,
                strength,
                liquids,
            } => {
                let mut table = InfoTable {
                    gap: 10.0,
                    margin: 5.0,
                    ..InfoTable::default()
                };
                // Original StatValues evaluates its captured predicate at
                // display time against the current canonical liquid sequence.
                for liquid in &world.liquids {
                    if !liquids.accepts(world, liquid) {
                        continue;
                    }
                    let mut card = InfoTable::panel(false);
                    let mut row = vec![
                        InfoCell::content(&liquid.unlockable, liquid.is_hidden(), 40.0),
                        InfoCell::text(format!(
                            "{}\n[lightgray]{}{}",
                            liquid.localized_name,
                            auto_fixed(amount * 60.0, 2),
                            bundle.get("unit.persecond").unwrap()
                        )),
                    ];
                    if *speed != f32::MAX {
                        let value = speed * if *strength { liquid.heat_capacity } else { 1.0 }
                            + if *strength { 1.0 } else { 0.0 };
                        row.push(InfoCell::text(unit.replace(
                            "{0}",
                            &format!("[stat]{}[lightgray]", auto_fixed(value, 2)),
                        )));
                    }
                    card.rows.push(row);
                    table.table(card);
                }
                cells.push(Cell::RowBreak);
                cells.push(Cell::Table(table));
            }
            StatValue::Number { value, unit, merge } => {
                Self::number_cells(auto_fixed(*value, 3), unit, *merge, bundle, cells)
            }
            StatValue::Squared { value, unit } => Self::number_cells(
                format!("{}x{}", auto_fixed(*value, 3), auto_fixed(*value, 3)),
                unit,
                false,
                bundle,
                cells,
            ),
            StatValue::MultiplierModifier { value, unit, merge } => Self::number_cells(
                format!(
                    "{}{}",
                    if *value >= 1.0 { "[stat]" } else { "[negstat]" },
                    auto_fixed(*value, 2)
                ),
                unit,
                *merge,
                bundle,
                cells,
            ),
            StatValue::PercentModifier { value, unit, merge } => {
                let value = (*value - 1.0) * 100.0;
                Self::number_cells(
                    format!(
                        "{}{}",
                        if value > 0.0 { "[stat]+" } else { "[negstat]" },
                        auto_fixed(value, 1)
                    ),
                    unit,
                    *merge,
                    bundle,
                    cells,
                );
            }
            StatValue::Bool(value) => cells.push(Cell::Text(
                bundle
                    .resolve(if *value { "@yes" } else { "@no" })
                    .to_owned(),
            )),
            StatValue::Text(text) => cells.push(Cell::Text(bundle.resolve(text).to_owned())),
            StatValue::Items {
                stacks,
                display_name,
                time_period,
            } => {
                for stack in stacks {
                    Self::item_stack_cells(
                        stack,
                        world,
                        *display_name,
                        *time_period,
                        bundle,
                        cells,
                    );
                }
            }
            StatValue::RequiredItems {
                stacks,
                display_name,
                time_period,
            } => {
                for stack in stacks.borrow().iter() {
                    Self::item_stack_cells(
                        &stack.borrow(),
                        world,
                        *display_name,
                        *time_period,
                        bundle,
                        cells,
                    );
                }
            }
            StatValue::RequiredLiquids {
                stacks,
                time_period,
                per_second,
            } => {
                for stack in stacks.borrow().iter() {
                    let stack = stack.borrow();
                    self.stat_cells(
                        &StatValue::Liquid {
                            liquid: stack.liquid,
                            amount: stack.amount * (60.0 / time_period),
                            per_second: *per_second,
                        },
                        logic,
                        network_client,
                        bundle,
                        icons,
                        atlas,
                        path,
                        cells,
                    );
                }
            }
            StatValue::Liquid {
                liquid,
                amount,
                per_second,
            } => {
                let liquid = &world.liquids[*liquid as usize];
                cells.push(Cell::Table(Self::liquid_table(
                    liquid, *amount, *per_second, bundle,
                )));
            }
            StatValue::Attribute {
                attribute,
                floating,
                scale,
                start_zero,
                check_floors,
                output,
            } => {
                if output.is_some() {
                    cells.push(Cell::RowBreak);
                }
                if !in_game {
                    cells.push(Cell::Text(bundle.resolve("@stat.showinmap").to_owned()));
                    return;
                }
                let mut blocks: Vec<_> = world
                    .blocks
                    .active()
                    .filter(|block| {
                        block.attributes.get(*attribute) != 0.0
                            && world
                                .floor(&block.reference())
                                .map_or(!*check_floors, |floor| !floor.is_deep() || *floating)
                            && world.block_indexer.is_block_present(block.id)
                    })
                    .collect();
                blocks.sort_by(|a, b| {
                    a.attributes
                        .get(*attribute)
                        .total_cmp(&b.attributes.get(*attribute))
                });
                if blocks.is_empty() {
                    cells.push(Cell::Text(bundle.resolve("@none.inmap").to_owned()));
                    return;
                }
                if let Some(output) = output {
                    let mut table = InfoTable {
                        margin: 5.0,
                        gap: 10.0,
                        ..InfoTable::default()
                    };
                    for block in blocks {
                        let value = block.attributes.get(*attribute);
                        let efficiency = 1.0 + value * scale;
                        let mut panel = InfoTable::panel(false);
                        panel.gap = 10.0;
                        panel.grow_column = Some(1);
                        let mut items = InfoTable {
                            gap: 14.0,
                            ..InfoTable::default()
                        };
                        if let Some(stacks) = output.stacks.as_ref().filter(|s| !s.is_empty()) {
                            let mut row = Vec::new();
                            for stack in stacks {
                                let amount = stack.amount as f32 * (1.0 + value * output.scale);
                                row.push(InfoCell::Table(Self::scaled_item_table(
                                    &world.items[stack.item as usize],
                                    amount,
                                    output.time_period / efficiency,
                                    bundle,
                                )));
                            }
                            items.rows.push(row);
                        } else {
                            items.text(bundle.resolve("@none"));
                        }
                        panel.rows.push(vec![
                            InfoCell::Image {
                                region: block.ui_icon.clone().expect("Block stat icon is loaded"),
                                size: 40.0,
                                bounded: false,
                                link: None,
                                amount: None,
                                amount_padding: false,
                            },
                            InfoCell::Table(items),
                            InfoCell::text(format!(
                                "{}{}",
                                if efficiency < 1.0 { "[negstat]" } else { "[stat]" },
                                bundle.format(
                                    "stat.efficiency",
                                    &[&auto_fixed(efficiency * 100.0, 3)],
                                )
                            )),
                        ]);
                        table.table(panel);
                    }
                    cells.push(Cell::Table(table));
                    return;
                }
                for (index, block) in blocks.into_iter().enumerate() {
                    if index > 0 && index % 5 == 0 {
                        cells.push(Cell::RowBreak);
                    }
                    let value = block.attributes.get(*attribute) * scale;
                    cells.push(Cell::Image {
                        region: block.ui_icon.clone().expect("Block stat icon is loaded"),
                        size: 64.0,
                        overlay: Some(format!(
                            "{}{}%",
                            if value < 0.0 {
                                "[scarlet]"
                            } else if *start_zero {
                                "[accent]"
                            } else {
                                "[accent]+"
                            },
                            (value * 100.0) as i32
                        )),
                    });
                }
            }
            StatValue::Sequence(values) => {
                for (index, value) in values.iter().enumerate() {
                    self.stat_cells(
                        value,
                        logic,
                        network_client,
                        bundle,
                        icons,
                        atlas,
                        &format!("{path}/{index}"),
                        cells,
                    );
                }
            }
        }
    }
    fn payload_stat_content<'a>(
        logic: &'a crate::core::Logic,
        payload: &crate::world::blocks::payloads::PayloadContent,
    ) -> (&'a UnlockableContent, bool) {
        use crate::world::blocks::payloads::PayloadContent;
        let value = match payload {
            PayloadContent::Block(block) => ContentValue::Block(block.clone()),
            PayloadContent::Unit(id) => ContentValue::Other(ContentKey {
                content_type: ContentType::Unit,
                id: *id,
            }),
            PayloadContent::Other(key) => ContentValue::Other(*key),
        };
        Self::stat_content(logic, &value)
    }

    fn liquid_table(
        liquid: &crate::type_::Liquid,
        amount: f32,
        per_second: bool,
        bundle: &Bundle,
    ) -> InfoTable {
        let mut icon = InfoCell::content(&liquid.unlockable, liquid.is_hidden(), 32.0);
        if let InfoCell::Image {
            amount: overlay,
            amount_padding,
            ..
        } = &mut icon
        {
            *overlay = (amount != 0.0).then(|| auto_fixed(amount, 3));
            *amount_padding = true;
        }
        let mut row = vec![icon];
        if per_second && amount != 0.0 {
            row.push(InfoCell::outline(format!(
                "[lightgray]{}",
                bundle.get("unit.persecond").unwrap()
            )));
        }
        row.push(InfoCell::text(&liquid.localized_name));
        InfoTable {
            gap: 3.0,
            rows: vec![row],
            ..InfoTable::default()
        }
    }

    fn scaled_item_table(
        item: &crate::type_::Item,
        amount: f32,
        period: f32,
        bundle: &Bundle,
    ) -> InfoTable {
        let mut icon = InfoCell::content(&item.unlockable, item.is_hidden(), 32.0);
        if let InfoCell::Image { amount: label, .. } = &mut icon {
            *label = (amount != 0.0).then(|| {
                let integer = amount as i32;
                if amount >= 1000.0 || crate::arc::math::Mathf::equal(amount, integer as f32) {
                    crate::ui::format::format_amount(i64::from(integer), bundle)
                } else {
                    float_to_java_string(amount)
                }
            });
        }
        InfoTable {
            gap: 8.0,
            rows: vec![vec![
                icon,
                InfoCell::outline(format!(
                    "{}\n[lightgray]{}{}",
                    item.localized_name,
                    auto_fixed(amount / (period / 60.0), 3),
                    bundle.get("unit.persecond").unwrap(),
                )),
            ]],
            ..InfoTable::default()
        }
    }

    fn item_stack_cells(
        stack: &crate::type_::ItemStack,
        world: &crate::core::World,
        display_name: bool,
        time_period: Option<f32>,
        bundle: &Bundle,
        cells: &mut Vec<Cell>,
    ) {
        cells.push(Cell::Table(Self::item_stack_table(
            stack,
            world,
            display_name,
            time_period,
            bundle,
        )));
    }

    fn item_stack_table(
        stack: &crate::type_::ItemStack,
        world: &crate::core::World,
        display_name: bool,
        time_period: Option<f32>,
        bundle: &Bundle,
    ) -> InfoTable {
        let item = &world.items[stack.item as usize];
        let mut table = InfoTable {
            gap: if time_period.is_some() {
                2.0
            } else if stack.amount.wrapping_add(4) > 99 {
                4.0
            } else {
                0.0
            },
            ..InfoTable::default()
        };
        let mut icon =
            InfoCell::content_tooltip(&item.unlockable, item.is_hidden(), 32.0, !display_name);
        if let InfoCell::Image { amount, .. } = &mut icon {
            *amount = (stack.amount != 0)
                .then(|| crate::ui::format::format_amount(i64::from(stack.amount), bundle));
        }
        let mut row = vec![icon];
        if let Some(period) = time_period {
            row.push(InfoCell::outline(format!(
                "{}[lightgray]{}{}",
                if display_name {
                    format!("{}\n", item.localized_name)
                } else {
                    String::new()
                },
                auto_fixed(stack.amount as f32 / (period / 60.0), 3),
                bundle.get("unit.persecond").unwrap()
            )));
        } else if display_name {
            row.push(InfoCell::text(&item.localized_name));
        }
        table.rows.push(row);
        table
    }

    fn draw_item_boosters(
        &mut self,
        list: &mut DrawList,
        booster: &ItemBoostersCell,
        world: &crate::core::World,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        x: f32,
        y: f32,
        grow: f32,
    ) -> [f32; 2] {
        let scale = self.scale;
        let timed = !(booster.time_period < 0.0);
        let mut items = Vec::new();
        let mut items_width = 0.0_f32;
        let mut items_height = 0.0;
        for stack in booster.stacks.borrow().iter() {
            let stack = stack.borrow();
            let mut table = Self::item_stack_table(
                &stack,
                world,
                true,
                timed.then_some(booster.time_period),
                bundle,
            );
            // displayItem's two overloads have distinct label padding.
            table.gap = if timed {
                2.0
            } else if 4 + stack.amount > 99 {
                4.0
            } else {
                0.0
            };
            if timed {
                table.rows[0][1] = InfoCell::outline(format!(
                    "{}\n[lightgray]{}{}",
                    world.items[stack.item as usize].localized_name,
                    auto_fixed(stack.amount as f32 / (booster.time_period / 60.0), 3),
                    bundle.get("unit.persecond").unwrap(),
                ));
            }
            let mut size = self.info_table_size(&table, metrics);
            if timed {
                size[0] += 5.0 * scale;
            }
            items_width = items_width.max(size[0] + 25.0 * scale);
            items_height += size[1] + 20.0 * scale;
            items.push((table, size));
        }
        let mut info = InfoTable::default();
        if booster.range_boost != 0.0 {
            info.text(format!(
                "[lightgray]+[stat]{}[lightgray] {}",
                auto_fixed(booster.range_boost / crate::world::TILE_SIZE, 2),
                StatUnit::BLOCKS.localized(|key| bundle.get(key).unwrap().to_owned()),
            ));
        }
        if booster.speed_boost != 0.0 {
            info.text(format!(
                "[lightgray]{}",
                booster.unit.replace(
                    "{0}",
                    &format!("[stat]{}[lightgray]", auto_fixed(booster.speed_boost, 2)),
                )
            ));
        }
        let info_size = self.info_table_size(&info, metrics);
        // The inner right-aligned table has a 3 px default right cell pad.
        let panel_width = (items_width + info_size[0] + 28.0 * scale).max(grow - 10.0 * scale);
        let panel_height = items_height.max(info_size[1] + 20.0 * scale);
        let panel_x = x + 5.0 * scale;
        let panel_y = y - 5.0 * scale;
        styles.drawables["grayPanel"].draw(
            list,
            Bounds::new(panel_x, panel_y - panel_height, panel_width, panel_height),
            scale,
            1.0,
        );
        let mut item_y = panel_y - (panel_height - items_height) / 2.0;
        for (table, size) in items {
            self.draw_info_table(
                list,
                &table,
                styles,
                metrics,
                panel_x + 15.0 * scale,
                item_y - 10.0 * scale,
                0.0,
            );
            item_y -= size[1] + 20.0 * scale;
        }
        self.draw_info_table(
            list,
            &info,
            styles,
            metrics,
            panel_x + panel_width - 18.0 * scale - info_size[0],
            panel_y - 10.0 * scale,
            0.0,
        );
        // StatValues uses padTop(5) and padBottom(-5) around this panel.
        [panel_width + 10.0 * scale, panel_height]
    }

    fn number_cells(
        value: String,
        unit: &StatUnit,
        merge: bool,
        bundle: &Bundle,
        cells: &mut Vec<Cell>,
    ) {
        let icon = unit.icon.map(|icon| {
            icon_code(match icon {
                StatIcon::Power => "power",
                StatIcon::Liquid => "liquid",
                StatIcon::Waves => "waves",
            })
            .unwrap()
        });
        let first = format!(
            "{}{value}",
            icon.map(|icon| format!("{icon} ")).unwrap_or_default()
        );
        let second = format!(
            "{}{}",
            if unit.space { " " } else { "" },
            unit.localized(|key| bundle.get(key).unwrap().to_owned())
        );
        if merge {
            cells.push(Cell::Text(first + &second));
        } else {
            let mut table = InfoTable::default();
            table
                .rows
                .push(vec![InfoCell::text(first), InfoCell::text(second)]);
            cells.push(Cell::Table(table));
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        logic: &crate::core::Logic,
        network_client: bool,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl crate::ui::menu_builder::MenuAssetSource,
        icons: &crate::ui::fonts::ContentIcons,
    ) {
        self.links.clear();
        self.toggles.clear();
        self.info_tips.clear();
        self.collapse_animation
            .retain(|_, (start, _)| start.elapsed().as_secs_f32() < 0.1);
        self.pane_width =
            (self.width - 40.0 * self.scale).min(self.content_width.max(560.0 * self.scale));
        let pane = self.pane();
        self.content_width = 0.0;
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.width, self.height),
                self.scale,
                1.0,
            );
        list.color = crate::graphics::Pal::ACCENT;
        list.text(
            bundle.resolve("@info.title"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            pane.x,
            self.height - 54.0 * self.scale,
            pane.width,
            3.0 * self.scale,
        );
        list.push_clip(pane.rect());
        let line_height = metrics.line_height(FontKind::Default, self.scale);
        let mut y = pane.y + pane.height + self.scroll - 10.0 * self.scale;
        for (row_index, row) in self
            .rows(logic, network_client, bundle, atlas, icons)
            .into_iter()
            .enumerate()
        {
            y -= row.space * self.scale;
            let mut x = pane.x + (10.0 + row.inset) * self.scale - self.scroll_x;
            if row_index == 0 {
                let header_width = row
                    .cells
                    .iter()
                    .map(|cell| match cell {
                        Cell::Image { size, .. } => (size + 5.0) * self.scale,
                        Cell::Text(text) => metrics.width(text, FontKind::Default, self.scale),
                        _ => unreachable!("Content title is icon and text"),
                    })
                    .sum::<f32>();
                x = pane.x + (pane.width - header_width) / 2.0 - self.scroll_x;
            }
            if let Some(label) = row.label {
                // ContentInfoDialog explicitly puts the statistic label's CELL
                // at the top. Its Label still centers text inside its own
                // measured actor, including the font descent space.
                let label_height =
                    metrics.wrapped_height(&label, FontKind::Default, self.scale, 0.0);
                list.color = WHITE;
                list.text(
                    &label,
                    [x, y - label_height / 2.0],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                let width = metrics.width(&label, FontKind::Default, self.scale);
                if let Some(info) = row.info {
                    self.info_tips
                        .push((Bounds::new(x, y - label_height, width, label_height), info));
                }
                x += width;
            }
            // ContentInfoDialog's title1 is one Table row: its Image and Label
            // use the default vertical center, not a shared top text anchor.
            let title_height = (row_index == 0).then(|| {
                row.cells
                    .iter()
                    .map(|cell| match cell {
                        Cell::Image { size, .. } => size * self.scale,
                        Cell::Text(text) => {
                            metrics.wrapped_height(text, FontKind::Default, self.scale, 0.0)
                        }
                        _ => unreachable!("Content title is icon and text"),
                    })
                    .fold(0.0_f32, f32::max)
            });
            let mut row_height = title_height.unwrap_or(line_height);
            list.color = row.color;
            for cell in row.cells {
                match cell {
                    Cell::Table(table) => {
                        let grow = if table.panel
                            || table
                                .rows
                                .iter()
                                .flatten()
                                .any(|cell| matches!(cell, InfoCell::Table(_)))
                        {
                            pane.width - (40.0 + row.inset) * self.scale
                        } else {
                            0.0
                        };
                        let size = self.draw_info_table(list, &table, styles, metrics, x, y, grow);
                        x += size[0] + 10.0 * self.scale;
                        row_height = row_height.max(size[1]);
                    }
                    Cell::ItemBoosters(booster) => {
                        let size = self.draw_item_boosters(
                            list,
                            &booster,
                            &logic.world,
                            bundle,
                            styles,
                            metrics,
                            x,
                            y,
                            pane.width - (40.0 + row.inset) * self.scale,
                        );
                        x += size[0] + 10.0 * self.scale;
                        row_height = row_height.max(size[1]);
                    }
                    Cell::UnitPlan(plan) => {
                        let (width, height) = self.draw_unit_plan(
                            list,
                            &plan,
                            logic,
                            network_client,
                            bundle,
                            styles,
                            metrics,
                            x,
                            y,
                            pane.width - (40.0 + row.inset) * self.scale,
                        );
                        x += width + 10.0 * self.scale;
                        row_height = row_height.max(height);
                    }
                    Cell::UnitUpgrade(pair) => {
                        let (width, height) =
                            self.draw_upgrade(list, pair, logic, styles, metrics, x, y);
                        x += width + 10.0 * self.scale;
                        row_height = row_height.max(height);
                    }
                    Cell::RowBreak => {
                        self.content_width = self
                            .content_width
                            .max(x - pane.x + self.scroll_x + 20.0 * self.scale);
                        y -= row_height + 5.0 * self.scale;
                        x = pane.x + (10.0 + row.inset) * self.scale - self.scroll_x;
                        row_height = line_height;
                    }
                    Cell::Text(text) => {
                        let width = metrics.width(&text, FontKind::Default, self.scale);
                        let wrap_width = row.wrap_width * self.scale;
                        if row.wrap {
                            let height = metrics.wrapped_height(
                                &text,
                                FontKind::Default,
                                self.scale,
                                wrap_width,
                            );
                            row_height = row_height.max(height);
                            list.text_wrapped(
                                text,
                                [x, y],
                                wrap_width,
                                self.scale,
                                align::LEFT | align::TOP,
                                FontKind::Default,
                            );
                        } else {
                            row_height = row_height.max(text.lines().count() as f32 * line_height);
                            list.text(
                                text,
                                [x, title_height.map_or(y, |height| y - height / 2.0)],
                                self.scale,
                                0.0,
                                if title_height.is_some() {
                                    align::LEFT
                                } else {
                                    align::LEFT | align::TOP
                                },
                                FontKind::Default,
                            );
                        }
                        x += if row.wrap { wrap_width } else { width } + 10.0 * self.scale;
                    }
                    Cell::Image {
                        region,
                        size,
                        overlay,
                    } => {
                        let size = size * self.scale;
                        let fit = (size / region.width).min(size / region.height);
                        list.color = WHITE;
                        list.sprite(
                            &region.name,
                            x + size / 2.0,
                            y - title_height.unwrap_or(size) / 2.0,
                            region.width * fit,
                            region.height * fit,
                            0.0,
                        );
                        if let Some(overlay) = overlay {
                            list.text(
                                overlay,
                                [x + size, y],
                                self.scale,
                                0.0,
                                align::RIGHT | align::TOP,
                                FontKind::Outline,
                            );
                        }
                        x += size + if row_index == 0 { 5.0 } else { 10.0 } * self.scale;
                        row_height = row_height.max(size);
                        list.color = row.color;
                    }
                }
            }
            self.content_width = self
                .content_width
                .max(x - pane.x + self.scroll_x + 20.0 * self.scale);
            y -= row_height + 3.0 * self.scale;
        }
        if self.console {
            y -= 16.0 * self.scale;
            self.fields_bounds = Bounds::new(
                pane.x + (pane.width - 300.0 * self.scale) / 2.0 - self.scroll_x,
                y - 50.0 * self.scale,
                300.0 * self.scale,
                50.0 * self.scale,
            );
            let button = self.view_fields();
            let state = if self.pressed == Some(1) {
                "down"
            } else if button.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get("grayt")
                .drawable(state)
                .unwrap()
                .draw(list, button, self.scale, 1.0);
            list.color = WHITE;
            // The source button has a separate Image and a growing Label.
            let glyph = icon_code("link").unwrap();
            let image_size = atlas.glyph_min_size(glyph, FontKind::Icon);
            let inner_left = button.x + 8.0 * self.scale;
            let inner_right = button.x + button.width - 8.0 * self.scale;
            let center_y = button.y + button.height / 2.0;
            crate::ui::icon_draw::centered(list, glyph, [inner_left + image_size / 2.0, center_y]);
            list.text(
                bundle.resolve("@viewfields"),
                [(inner_left + image_size + inner_right) / 2.0, center_y],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            y -= 54.0 * self.scale;
        }
        if let Some(extra) = &self.extra_text {
            y -= 20.0 * self.scale;
            let text = crate::ui::format::format_icons(extra, icons);
            let width = 400.0 * self.scale;
            let height = metrics.wrapped_height(&text, FontKind::Default, self.scale, width);
            list.color = WHITE;
            list.text_wrapped(
                text,
                [pane.x + 16.0 * self.scale - self.scroll_x, y],
                width,
                self.scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            y -= height + 6.0 * self.scale;
            self.content_width = self.content_width.max(width + 42.0 * self.scale);
        }
        self.content_height = pane.y + pane.height + self.scroll - y + 10.0 * self.scale;
        self.scroll = self
            .scroll
            .min((self.content_height - pane.height).max(0.0));
        self.scroll_x = self
            .scroll_x
            .min((self.content_width - pane.width).max(0.0));
        list.pop_clip();
        self.draw_scrollbars(list, styles);
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            if let Some((_, _, name)) = self.links.iter().find(|(bounds, _, name)| {
                !name.is_empty() && bounds.contains(self.pointer[0], self.pointer[1])
            }) {
                list.color = WHITE;
                list.text(
                    name,
                    [self.pointer[0], self.pointer[1] + 20.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            if let Some((_, text)) = self
                .info_tips
                .iter()
                .find(|(bounds, _)| bounds.contains(self.pointer[0], self.pointer[1]))
            {
                let width = 400.0 * self.scale;
                let height = metrics.wrapped_height(text, FontKind::Default, self.scale, width);
                let x = self.pointer[0].min(self.width - width - 20.0 * self.scale);
                let y = self.pointer[1] + 20.0 * self.scale;
                styles.drawables["grayPanel"].draw(
                    list,
                    Bounds::new(
                        x - 8.0 * self.scale,
                        y,
                        width + 16.0 * self.scale,
                        height + 16.0 * self.scale,
                    ),
                    self.scale,
                    1.0,
                );
                list.color = WHITE;
                list.text_wrapped(
                    text,
                    [x, y + height + 8.0 * self.scale],
                    width,
                    self.scale,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
            }
        }
        let back = self.back();
        let state = if self.pressed == Some(0) {
            "down"
        } else if back.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        };
        styles
            .get("defaultt")
            .drawable(state)
            .unwrap()
            .draw(list, back, self.scale, 1.0);
        list.color = WHITE;
        let glyph = icon_code("left").unwrap();
        let image_size = atlas.glyph_min_size(glyph, FontKind::Icon);
        let padding = atlas.drawable_padding("button");
        let inner_left = back.x + padding[0] * self.scale;
        let inner_right = back.x + back.width - padding[1] * self.scale;
        let center_y = back.y + back.height / 2.0;
        crate::ui::icon_draw::centered(list, glyph, [inner_left + image_size / 2.0, center_y]);
        list.text(
            bundle.resolve("@back"),
            [(inner_left + image_size + inner_right) / 2.0, center_y],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}
