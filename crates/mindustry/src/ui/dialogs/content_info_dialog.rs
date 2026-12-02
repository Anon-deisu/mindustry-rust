// Source: core/src/mindustry/ui/dialogs/ContentInfoDialog.java
//! Displays the content's computed canonical Stats. Java reflection and displayExtra remain pending.
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    core::World,
    ctype::UnlockableContent,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    world::meta::{StatUnit, StatValue, Stats, stat_unit::StatIcon},
};

pub struct ContentInfoDialog {
    pub shown: bool,
    pub content: Option<UnlockableContent>,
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
}
struct Row {
    label: Option<String>,
    cells: Vec<Cell>,
    color: crate::arc::graphics::Color,
    space: f32,
    wrap: bool,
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
            cells: vec![Cell::Text(text.into())],
            color,
            space,
            wrap,
        }
    }
}

impl ContentInfoDialog {
    pub fn show(
        &mut self,
        content: &UnlockableContent,
        stats: &Stats,
        unlocked: bool,
        patched: bool,
        console: bool,
        class_name: impl Into<String>,
    ) {
        self.content = Some(content.clone());
        self.stats = stats.clone();
        self.unlocked = unlocked;
        self.patched = patched;
        self.console = console;
        self.class_name = class_name.into();
        self.scroll = 0.0;
        self.shown = true;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 280.0 * self.scale,
            82.0 * self.scale,
            560.0 * self.scale,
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
        let pane = self.pane();
        Bounds::new(
            self.width / 2.0 - 150.0 * self.scale,
            pane.y + pane.height + self.scroll - self.content_height,
            300.0 * self.scale,
            50.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<usize> {
        if self.back().contains(self.pointer[0], self.pointer[1]) {
            return Some(0);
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
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => self.shown = false,
            UiInput::Scroll { amount } => {
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (self.content_height - self.pane().height).max(0.0))
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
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
                        _ => {}
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    fn rows(&self, world: &World, in_game: bool, bundle: &Bundle) -> Vec<Row> {
        let content = self.content.as_ref().unwrap();
        let mut rows = Vec::new();
        rows.push(Row {
            label: None,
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
        });
        if self.patched {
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
            rows.push(Row::text(
                description,
                crate::arc::graphics::Color::LIGHT_GRAY,
                if any { 0.0 } else { 10.0 },
                true,
            ));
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
                for value in values {
                    Self::stat_cells(value, world, in_game, bundle, &mut cells);
                }
                rows.push(Row {
                    label: Some(format!(
                        "[lightgray]{}:[] ",
                        stat.localized(|key| bundle.get(key).unwrap().to_owned())
                    )),
                    cells,
                    color: WHITE,
                    space: 0.0,
                    wrap: false,
                });
            }
        }
        if let Some(details) = &content.details {
            let text = if self.unlocked || !content.hide_details {
                details.clone()
            } else {
                format!(
                    "{} {}",
                    icon_code("lock").unwrap(),
                    bundle.get("unlock.incampaign").unwrap()
                )
            };
            rows.push(Row::text(
                text,
                crate::arc::graphics::Color::GRAY,
                20.0,
                true,
            ));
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
        value: &StatValue,
        world: &World,
        in_game: bool,
        bundle: &Bundle,
        cells: &mut Vec<Cell>,
    ) {
        match value {
            StatValue::ItemPercent {
                item,
                percent,
                display_name,
            } => {
                let item = &world.items[*item as usize];
                cells.push(Cell::Image {
                    region: item.ui_icon.clone().expect("Stat item icon is loaded"),
                    size: 32.0,
                    overlay: None,
                });
                cells.push(Cell::Text(format!(
                    "{}[lightgray]{percent}%",
                    if *display_name {
                        format!("{}\n", item.localized_name)
                    } else {
                        String::new()
                    }
                )));
            }
            StatValue::Drillables {
                drill_time,
                hardness_multiplier,
                size,
                multipliers,
                blocks,
            } => {
                cells.push(Cell::RowBreak);
                for (index, id) in blocks.iter().enumerate() {
                    if index > 0 {
                        cells.push(Cell::RowBreak);
                    }
                    let block = &world.blocks[*id as usize];
                    let item = &world.items
                        [block.item_drop.expect("Drillable block drops an item") as usize];
                    cells.push(Cell::Image {
                        region: block
                            .ui_icon
                            .clone()
                            .expect("Drillable block icon is loaded"),
                        size: 40.0,
                        overlay: None,
                    });
                    cells.push(Cell::Text(block.localized_name.clone()));
                    cells.push(Cell::Image {
                        region: item.ui_icon.clone().expect("Drillable item icon is loaded"),
                        size: 24.0,
                        overlay: None,
                    });
                    let multiplier = multipliers
                        .iter()
                        .find(|(id, _)| *id == item.id)
                        .map_or(1.0, |(_, value)| *value);
                    let rate = 60.0
                        / ((drill_time + hardness_multiplier * item.hardness as f32)
                            .max(*drill_time)
                            / multiplier)
                        * size;
                    cells.push(Cell::Text(format!(
                        "[lightgray]{}{}",
                        auto_fixed(rate, 2),
                        bundle.get("unit.persecond").unwrap()
                    )));
                }
            }
            StatValue::SpeedBoosters {
                unit,
                amount,
                speed,
                strength,
                liquids,
            } => {
                cells.push(Cell::RowBreak);
                for (index, id) in liquids.iter().enumerate() {
                    if index > 0 {
                        cells.push(Cell::RowBreak);
                    }
                    let liquid = &world.liquids[*id as usize];
                    cells.push(Cell::Image {
                        region: liquid
                            .ui_icon
                            .clone()
                            .expect("Booster liquid icon is loaded"),
                        size: 40.0,
                        overlay: None,
                    });
                    cells.push(Cell::Text(format!(
                        "{}\n[lightgray]{}{}",
                        liquid.localized_name,
                        auto_fixed(amount * 60.0, 2),
                        bundle.get("unit.persecond").unwrap()
                    )));
                    if *speed != f32::MAX {
                        let value = speed * if *strength { liquid.heat_capacity } else { 1.0 }
                            + if *strength { 1.0 } else { 0.0 };
                        cells.push(Cell::Text(unit.replace(
                            "{0}",
                            &format!("[stat]{}[lightgray]", auto_fixed(value, 2)),
                        )));
                    }
                }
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
            StatValue::Text(text) => cells.push(Cell::Text(text.clone())),
            StatValue::Items {
                stacks,
                display_name,
                time_period,
            } => {
                for stack in stacks {
                    let item = &world.items[stack.item as usize];
                    cells.push(Cell::Image {
                        region: item.ui_icon.clone().expect("Stat item icon is loaded"),
                        size: 32.0,
                        overlay: (stack.amount != 0).then(|| stack.amount.to_string()),
                    });
                    if *display_name {
                        cells.push(Cell::Text(item.localized_name.clone()));
                    }
                    if let Some(period) = time_period {
                        cells.push(Cell::Text(format!(
                            "{}{}",
                            auto_fixed(stack.amount as f32 * 60.0 / period, 2),
                            bundle.get("unit.persecond").unwrap()
                        )));
                    }
                }
            }
            StatValue::Liquid {
                liquid,
                amount,
                per_second,
            } => {
                let liquid = &world.liquids[*liquid as usize];
                cells.push(Cell::Image {
                    region: liquid.ui_icon.clone().expect("Stat liquid icon is loaded"),
                    size: 32.0,
                    overlay: (*amount != 0.0).then(|| auto_fixed(*amount, 2)),
                });
                cells.push(Cell::Text(format!(
                    "{}{}",
                    liquid.localized_name,
                    if *per_second {
                        bundle.get("unit.persecond").unwrap()
                    } else {
                        ""
                    }
                )));
            }
            StatValue::Attribute {
                attribute,
                floating,
                scale,
                start_zero,
            } => {
                if !in_game {
                    cells.push(Cell::Text(bundle.resolve("@stat.showinmap").to_owned()));
                    return;
                }
                let mut floors: Vec<_> = world
                    .floors
                    .values()
                    .filter(|floor| {
                        floor.block.attributes.get(*attribute) != 0.0
                            && (!floor.is_deep() || *floating)
                            && world.tiles.array.iter().any(|tile| {
                                tile.floor == floor.block.id || tile.overlay == floor.block.id
                            })
                    })
                    .collect();
                floors.sort_by(|a, b| {
                    a.block
                        .attributes
                        .get(*attribute)
                        .total_cmp(&b.block.attributes.get(*attribute))
                });
                if floors.is_empty() {
                    cells.push(Cell::Text(bundle.resolve("@none.inmap").to_owned()));
                }
                for floor in floors {
                    let value = floor.block.attributes.get(*attribute) * scale;
                    cells.push(Cell::Image {
                        region: floor
                            .block
                            .ui_icon
                            .clone()
                            .expect("Floor stat icon is loaded"),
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
                for value in values {
                    Self::stat_cells(value, world, in_game, bundle, cells);
                }
            }
        }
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
            cells.push(Cell::Text(first));
            cells.push(Cell::Text(second));
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        world: &World,
        in_game: bool,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let pane = self.pane();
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
        for row in self.rows(world, in_game, bundle) {
            y -= row.space * self.scale;
            let mut x = pane.x + 10.0 * self.scale;
            if let Some(label) = row.label {
                list.color = WHITE;
                list.text(
                    &label,
                    [x, y],
                    self.scale,
                    0.0,
                    align::LEFT | align::TOP,
                    FontKind::Default,
                );
                x += metrics.width(&label, FontKind::Default, self.scale);
            }
            let mut row_height = line_height;
            list.color = row.color;
            for cell in row.cells {
                match cell {
                    Cell::RowBreak => {
                        y -= row_height + 5.0 * self.scale;
                        x = pane.x + 10.0 * self.scale;
                        row_height = line_height;
                    }
                    Cell::Text(text) => {
                        let width = metrics.width(&text, FontKind::Default, self.scale);
                        let wrap_width = pane.width - 40.0 * self.scale;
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
                                [x, y],
                                self.scale,
                                0.0,
                                align::LEFT | align::TOP,
                                FontKind::Default,
                            );
                        }
                        x += width + 10.0 * self.scale;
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
                            y - size / 2.0,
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
                        x += size + 10.0 * self.scale;
                        row_height = row_height.max(size);
                        list.color = row.color;
                    }
                }
            }
            y -= row_height + 3.0 * self.scale;
        }
        self.content_height = pane.y + pane.height + self.scroll - y + 10.0 * self.scale;
        if self.console {
            self.content_height += 66.0 * self.scale;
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
            list.text(
                bundle.resolve("@viewfields"),
                [
                    button.x + button.width / 2.0,
                    button.y + button.height / 2.0,
                ],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        list.pop_clip();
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
        list.text(
            bundle.resolve("@back"),
            [self.width / 2.0, back.y + back.height / 2.0],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.reset();
    }
}

fn auto_fixed(mut value: f32, max: i32) -> String {
    let factor = 10.0_f32.powi(max);
    value = (value * factor + 0.001).floor() / factor;
    let precision = if (value.floor() - value).abs() < 0.0001 {
        0
    } else if ((value * 10.0).floor() - value * 10.0).abs() < 0.0001 {
        1
    } else if ((value * 100.0).floor() - value * 100.0).abs() < 0.0001 {
        2
    } else if ((value * 1000.0).floor() - value * 1000.0).abs() < 0.0001 {
        3
    } else {
        4
    };
    let decimals = max.min(precision) as usize;
    let digits =
        ((value.abs() as f64 * 10.0_f64.powi(decimals as i32) + 0.0001_f32 as f64) as f32) as i32;
    let sign = if value < 0.0 { "-" } else { "" };
    if decimals == 0 {
        return format!("{sign}{digits}");
    }
    let divisor = 10_i32.pow(decimals as u32);
    format!(
        "{sign}{}.{:0width$}",
        digits / divisor,
        digits % divisor,
        width = decimals
    )
}
