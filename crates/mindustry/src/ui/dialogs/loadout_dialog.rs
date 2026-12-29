// Source: core/src/mindustry/ui/dialogs/LoadoutDialog.java
use super::{
    base_dialog::{BaseDialogLayout, draw_dialog_button},
    network_widgets::DialogFrame,
};
use crate::{
    ContentId,
    arc::scene::ui::scroll_pane::ScrollPane,
    graphics::draw::{DrawList, FontKind, align},
    type_::{Item, ItemSeq, ItemStack},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{Cursor, icon_code},
        menu_builder::MenuAssetSource,
    },
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Max,
    Reset,
    Minus(usize),
    Plus(usize),
    Edit(usize),
}

/// A text-input result or posted hide belongs to the dialog that requested it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadoutOwner {
    Launch,
    Editor,
    Game,
    Custom,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LoadoutCommand {
    PostHide,
    Edit {
        index: usize,
        item: ContentId,
        amount: i32,
    },
    SetAmount {
        owner: LoadoutOwner,
        index: usize,
        text: String,
    },
}

pub enum LoadoutAction {
    Command(LoadoutCommand),
    Updated,
    Hide,
    Reset,
}

#[derive(Default)]
pub struct LoadoutDialog {
    pub shown: bool,
    pub mobile: bool,
    capacity: i32,
    stacks: Vec<ItemStack>,
    frame: DialogFrame,
    pane: ScrollPane,
    rows: Bounds,
    footer: Bounds,
    pressed: Option<Hit>,
}

const FOOTER: [(Hit, &str, &str); 3] = [
    (Hit::Back, "@back", "left"),
    (Hit::Max, "@max", "export"),
    (Hit::Reset, "@settings.reset", "refresh"),
];

impl LoadoutDialog {
    pub fn show(
        &mut self,
        capacity: i32,
        original: &[ItemStack],
        items: &[Item],
        validator: impl Fn(&Item) -> bool,
    ) {
        self.capacity = capacity;
        self.reseed(original, items, validator);
        self.shown = true;
        self.pressed = None;
    }
    pub fn reseed(
        &mut self,
        original: &[ItemStack],
        items: &[Item],
        validator: impl Fn(&Item) -> bool,
    ) {
        self.stacks = original.to_vec();
        for item in items {
            if validator(item)
                && !item.is_hidden()
                && !self.stacks.iter().any(|stack| stack.item == item.id)
            {
                self.stacks.push(ItemStack::new(item.id, 0));
            }
        }
        self.stacks.sort_by_key(|stack| stack.item);
    }
    pub fn hide(&mut self, original: &mut Vec<ItemStack>) {
        original.clear();
        original.extend(self.stacks.iter().copied().filter(|stack| stack.amount > 0));
        self.shown = false;
        self.pane.cancel();
    }
    pub fn max_items(&mut self, total: Option<&ItemSeq>) {
        for stack in &mut self.stacks {
            stack.amount = total.map_or(self.capacity, |total| {
                self.capacity.min(total.get(stack.item)).max(0)
            });
        }
    }
    pub fn step(amount: i32) -> i32 {
        if amount < 1000 {
            100
        } else if amount < 2000 {
            200
        } else if amount < 5000 {
            500
        } else {
            1000
        }
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn act(&mut self, delta: f32) {
        if self.shown {
            self.pane.act(delta);
        }
    }
    pub fn scroll_horizontal(&mut self, amount: f32) {
        self.pane.wheel(amount, 0.0);
    }
    fn columns(&self) -> usize {
        if self.mobile && self.frame.height > self.frame.width {
            1
        } else {
            2
        }
    }
    fn row(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        let columns = self.columns();
        Bounds::new(
            self.rows.x + (12.0 + (index % columns) as f32 * 256.0) * s,
            self.rows.y + self.rows.height - (60.0 + (index / columns) as f32 * 50.0) * s,
            254.0 * s,
            48.0 * s,
        )
    }
    fn control(&self, row: Bounds, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            row.x + (4.0 + index as f32 * 40.0) * s,
            row.y + 4.0 * s,
            40.0 * s,
            40.0 * s,
        )
    }
    fn footer(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.footer.x + index as f32 * 216.0 * s,
            self.footer.y,
            210.0 * s,
            64.0 * s,
        )
    }
    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        for (index, (hit, _, _)) in FOOTER.into_iter().enumerate() {
            if self.footer(index).contains(x, y) {
                return Some(hit);
            }
        }
        if self.pane.area.contains(x, y) {
            for index in 0..self.stacks.len() {
                let row = self.row(index);
                for (i, hit) in [Hit::Minus(index), Hit::Plus(index), Hit::Edit(index)]
                    .into_iter()
                    .enumerate()
                {
                    if self.control(row, i).contains(x, y) {
                        return Some(hit);
                    }
                }
            }
        }
        None
    }
    pub fn set_amount(&mut self, index: usize, text: &str) -> Result<(), i32> {
        let amount = crate::arc::util::strings::parse_int(text, i32::MIN);
        if !(0..=self.capacity).contains(&amount) {
            return Err(self.capacity);
        }
        self.stacks[index].amount = amount;
        Ok(())
    }
    pub fn input(&mut self, event: UiInput, total: Option<&ItemSeq>) -> Option<LoadoutAction> {
        match event {
            UiInput::KeyEscape => return Some(LoadoutAction::Command(LoadoutCommand::PostHide)),
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [x, y];
                if self.pane.drag([x, y]) {
                    self.pressed = None;
                }
            }
            UiInput::PointerDown => {
                self.pressed = if self.pane.press(self.frame.pointer, true) {
                    None
                } else {
                    self.hit()
                };
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if self.pane.release(self.frame.pointer) || pressed != self.hit() {
                    return None;
                }
                match pressed? {
                    Hit::Back => return Some(LoadoutAction::Hide),
                    Hit::Max => self.max_items(total),
                    Hit::Reset => return Some(LoadoutAction::Reset),
                    Hit::Minus(index) => {
                        let stack = &mut self.stacks[index];
                        stack.amount = stack.amount.wrapping_sub(Self::step(stack.amount)).max(0);
                        return Some(LoadoutAction::Updated);
                    }
                    Hit::Plus(index) => {
                        let stack = &mut self.stacks[index];
                        stack.amount = stack
                            .amount
                            .wrapping_add(Self::step(stack.amount))
                            .min(self.capacity);
                        return Some(LoadoutAction::Updated);
                    }
                    Hit::Edit(index) => {
                        let stack = self.stacks[index];
                        return Some(LoadoutAction::Command(LoadoutCommand::Edit {
                            index,
                            item: stack.item,
                            amount: stack.amount,
                        }));
                    }
                }
            }
            UiInput::Scroll { amount } => self.pane.wheel(0.0, amount),
            _ => {}
        }
        None
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        items: &[Item],
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        let s = self.frame.scale;
        let screen = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        let style = styles.get("defaultDialog");
        style
            .drawable("stageBackground")
            .unwrap()
            .draw(list, screen, s, 1.0);
        style
            .drawable("background")
            .unwrap()
            .draw(list, screen, s, 1.0);
        let [left, right, top, bottom] = assets.drawable_padding("window-empty").map(|p| p * s);
        let inner = Bounds::new(
            left,
            bottom,
            screen.width - left - right,
            screen.height - top - bottom,
        );
        let layout =
            BaseDialogLayout::new(inner, Some(metrics.line_height(FontKind::Default, s)), s);
        layout.draw_title(list, styles, bundle.resolve("@configure"), metrics);
        self.footer = Bounds::new(
            inner.x + (inner.width - 642.0 * s) * 0.5,
            layout.close.y,
            642.0 * s,
            64.0 * s,
        );
        let cols = self.columns();
        let row_count = self.stacks.len().div_ceil(cols);
        // 4 + 3*40 controls + 4 + 24 + 4 icon + 90 label + 8 right margin.
        // Adjacent Arc cells collapse their 2-unit padding to one gap.
        let size = [
            (22.0 + cols.min(self.stacks.len()) as f32 * 256.0) * s,
            (22.0 + row_count as f32 * 50.0) * s,
        ];
        let pane_style = styles.get("defaultPane");
        self.pane.set_style(pane_style, assets, s);
        let preferred = self.pane.preferred_size(size);
        let w = preferred[0].min(layout.cont.width);
        let h = preferred[1].min(layout.cont.height);
        let bounds = Bounds::new(
            layout.cont.x + (layout.cont.width - w) * 0.5,
            layout.cont.y + (layout.cont.height - h) * 0.5,
            w,
            h,
        );
        let widget = self.pane.layout(bounds, size);
        self.rows = Bounds::new(
            widget.x,
            widget.y + (widget.height - size[1]) * 0.5,
            size[0],
            size[1],
        );
        list.push_clip(self.pane.area.rect());
        for (index, stack) in self.stacks.iter().enumerate() {
            let row = self.row(index);
            list.color = WHITE;
            list.nine_patch("pane", row.rect(), s);
            for (i, hit) in [Hit::Minus(index), Hit::Plus(index), Hit::Edit(index)]
                .into_iter()
                .enumerate()
            {
                let bounds = self.control(row, i);
                list.cursor_hit(bounds.rect(), Cursor::Hand);
                let over = bounds.contains(self.frame.pointer[0], self.frame.pointer[1]);
                let state = if over && self.pressed == Some(hit) {
                    "down"
                } else if over {
                    "over"
                } else {
                    "up"
                };
                let style = styles.get(if i == 2 { "flati" } else { "flatt" });
                style.drawable(state).unwrap().draw(list, bounds, s, 1.0);
                let center = [bounds.x + 20.0 * s, bounds.y + 20.0 * s];
                list.color = WHITE;
                if i == 2 {
                    crate::ui::icon_draw::centered(list, icon_code("pencil").unwrap(), center);
                } else {
                    list.text(
                        if i == 0 { "-" } else { "+" },
                        center,
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            let icon = items[stack.item as usize]
                .ui_icon
                .as_ref()
                .expect("Loadout item icons are loaded");
            list.color = WHITE;
            list.sprite(
                &icon.name,
                row.x + 140.0 * s,
                row.y + 24.0 * s,
                24.0 * s,
                24.0 * s,
                0.0,
            );
            list.text(
                stack.amount.to_string(),
                [row.x + 156.0 * s, row.y + 24.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        self.pane.draw_bars(list, pane_style, s, WHITE);
        self.frame.pressed = FOOTER
            .iter()
            .position(|(hit, _, _)| self.pressed == Some(*hit));
        for (i, (_, key, icon)) in FOOTER.into_iter().enumerate() {
            draw_dialog_button(
                &self.frame,
                list,
                styles,
                bundle,
                metrics,
                assets,
                i,
                self.footer(i),
                key,
                Some(icon),
            );
        }
        list.reset();
    }
}

impl crate::ui::Ui {
    pub fn active_loadout_owner(&self) -> Option<LoadoutOwner> {
        if self.planet_dialog.loadouts.shown && self.planet_dialog.loadouts.loadout.shown {
            return Some(LoadoutOwner::Launch);
        }
        [
            (LoadoutOwner::Editor, &self.editor.info_rules),
            (LoadoutOwner::Game, &self.game_rules),
            (LoadoutOwner::Custom, &self.custom.play.custom_rules),
        ]
        .into_iter()
        .find(|(_, rules)| rules.shown && rules.loadout.shown)
        .map(|(owner, _)| owner)
    }

    pub fn loadout_mut(&mut self, owner: LoadoutOwner) -> &mut LoadoutDialog {
        match owner {
            LoadoutOwner::Launch => &mut self.planet_dialog.loadouts.loadout,
            LoadoutOwner::Editor => &mut self.editor.info_rules.loadout,
            LoadoutOwner::Game => &mut self.game_rules.loadout,
            LoadoutOwner::Custom => &mut self.custom.play.custom_rules.loadout,
        }
    }

    pub fn hide_game_loadout(&mut self) {
        self.game_rules
            .hide_loadout(self.game_rules_value.as_mut().unwrap());
    }
}
