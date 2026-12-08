// Source: core/src/mindustry/ui/dialogs/LoadoutDialog.java
use crate::ui::{
    Bundle, Styles, UiInput,
    element::{Bounds, TextMetrics, WHITE},
    menu_builder::MenuAssetSource,
    fonts::icon_code,
};
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldInput, TextFieldKey, TextFieldStyle},
    graphics::draw::{DrawList, FontKind, align},
    type_::{Item, ItemSeq, ItemStackRef, ItemStackSeqRef, ItemStore},
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Max,
    Reset,
    Minus(usize),
    Plus(usize),
    Edit(usize),
    Accept,
    Cancel,
}
pub enum LoadoutAction {
    Updated,
    Hidden,
    Reset,
    InvalidAmount(i32),
}
pub struct LoadoutDialog {
    pub shown: bool,
    pub mobile: bool,
    capacity: i32,
    stacks: ItemStackSeqRef,
    editing: Option<(usize, String)>,
    amount_editor: Option<TextField>,
    field_style: TextFieldStyle,
    text_commands: Vec<TextFieldCommand>,
    width: f32,
    height: f32,
    scale: f32,
    scroll: f32,
    pointer: [f32; 2],
    pressed: Option<Hit>,
}
impl Default for LoadoutDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            capacity: 0,
            stacks: ItemStackSeqRef::new(),
            editing: None,
            amount_editor: None,
            field_style: TextFieldStyle::default(),
            text_commands: Vec::new(),
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            scroll: 0.0,
            pointer: [0.0, 0.0],
            pressed: None,
        }
    }
}
impl LoadoutDialog {
    pub fn set_text_styles(&mut self, styles: &Styles, assets: &impl MenuAssetSource) {
        self.field_style = TextFieldStyle::from_style(styles.get("defaultField"), assets, self.scale);
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.editing.is_none() { return None; }
        self.amount_editor.as_ref().filter(|field| field.focused()).map(TextField::instance_id)
    }
    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        if let Some(field) = &mut self.amount_editor { field.cancel_native_repeat(field_id); }
    }
    pub fn take_text_commands(&mut self) -> Vec<TextFieldCommand> {
        std::mem::take(&mut self.text_commands)
    }
    fn field_bounds(&self) -> Bounds {
        Bounds::new(self.width / 2.0 - 200.0 * self.scale,
            self.height / 2.0 - 20.0 * self.scale, 400.0 * self.scale, 50.0 * self.scale)
    }
    pub fn prepare_text(&mut self, metrics: &impl TextMetrics) {
        let bounds = self.field_bounds();
        if let Some(field) = &mut self.amount_editor {
            field.style = self.field_style.clone();
            field.scale = self.scale;
            field.mobile = self.mobile;
            field.set_focused(self.shown && self.editing.is_some());
            field.set_bounds(bounds, metrics);
            field.prepare(metrics);
            field.input(&UiInput::PointerMoved { x: self.pointer[0], y: self.pointer[1] }, metrics);
        }
    }
    fn close_editor(&mut self) {
        self.editing = None;
        self.amount_editor = None;
    }
    fn input_text(&mut self, event: &UiInput, metrics: &impl TextMetrics) -> bool {
        let Some(field) = &mut self.amount_editor else { return false; };
        let response = field.input(event, metrics);
        if response.changed { self.editing.as_mut().unwrap().1 = field.text().unwrap(); }
        for command in response.commands {
            match command {
                TextFieldCommand::Typed(_) => {},
                // Only one field belongs to this modal popup.
                TextFieldCommand::TraverseFocus { .. } =>
                    self.text_commands.push(TextFieldCommand::OnscreenKeyboard(false)),
                command => self.text_commands.push(command),
            }
        }
        response.handled
    }
    pub fn show(
        &mut self,
        capacity: i32,
        original: &ItemStackSeqRef,
        items: &ItemStore,
        validator: impl Fn(&Item) -> bool,
    ) {
        self.close_editor();
        self.capacity = capacity;
        self.reseed(original, items, validator);
        self.shown = true;
        self.scroll = 0.0;
    }
    pub fn reseed(
        &mut self,
        original: &ItemStackSeqRef,
        items: &ItemStore,
        validator: impl Fn(&Item) -> bool,
    ) {
        self.stacks = ItemStackSeqRef::from_stacks(original.iter().map(|stack| stack.copy(&crate::content::Items::copper_reference())).collect());
        for item in items {
            if validator(item)
                && !item.is_hidden()
                && !self.stacks.iter().any(|stack| stack.borrow().item.as_ref() == Some(&item.reference()))
            {
                self.stacks.push(ItemStackRef::from_item(item.reference(), 0));
            }
        }
        self.stacks.sort_by_key(|stack| items.resolve(stack.borrow().item.as_ref().unwrap()).id());
    }
    pub fn hide(&mut self, original: &mut ItemStackSeqRef) {
        original.clear();
        original.extend(self.stacks.iter().filter(|stack| stack.amount() > 0));
        self.shown = false;
        self.close_editor();
    }
    pub fn max_items(&mut self, total: Option<&ItemSeq>, items: &ItemStore) {
        for stack in &self.stacks {
            let amount = total.map_or(self.capacity, |total| self.capacity.min(total.get(items.resolve(stack.borrow().item.as_ref().unwrap()).id())).max(0));
            stack.borrow_mut().amount = amount;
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
        self.width = width;
        self.height = height;
        self.scale = scale;
    }
    fn columns(&self) -> usize {
        if self.mobile && self.height > self.width {
            1
        } else {
            2
        }
    }
    fn pane(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - self.columns() as f32 * 134.0 * self.scale,
            82.0 * self.scale,
            self.columns() as f32 * 268.0 * self.scale,
            self.height - 154.0 * self.scale,
        )
    }
    fn row(&self, index: usize) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + (index % self.columns()) as f32 * 268.0 * self.scale,
            pane.y + pane.height + self.scroll
                - (index / self.columns() + 1) as f32 * 52.0 * self.scale,
            264.0 * self.scale,
            48.0 * self.scale,
        )
    }
    fn footer(&self, index: usize) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 315.0 * self.scale + index as f32 * 210.0 * self.scale,
            8.0 * self.scale,
            210.0 * self.scale,
            64.0 * self.scale,
        )
    }
    fn popup_button(&self, accept: bool) -> Bounds {
        Bounds::new(
            self.width / 2.0
                + if accept {
                    4.0 * self.scale
                } else {
                    -124.0 * self.scale
                },
            self.height / 2.0 - 90.0 * self.scale,
            120.0 * self.scale,
            54.0 * self.scale,
        )
    }
    fn hit(&self) -> Option<Hit> {
        if let Some((_, text)) = &self.editing {
            if self
                .popup_button(false)
                .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Cancel);
            }
            if !text.is_empty()
                && self
                    .popup_button(true)
                    .contains(self.pointer[0], self.pointer[1])
            {
                return Some(Hit::Accept);
            }
            return None;
        }
        for (index, hit) in [Hit::Back, Hit::Max, Hit::Reset].into_iter().enumerate() {
            if self
                .footer(index)
                .contains(self.pointer[0], self.pointer[1])
            {
                return Some(hit);
            }
        }
        if self.pane().contains(self.pointer[0], self.pointer[1]) {
            for (index, _) in self.stacks.iter().enumerate() {
                let row = self.row(index);
                for i in 0..3 {
                    if Bounds::new(
                        row.x + 4.0 * self.scale + i as f32 * 40.0 * self.scale,
                        row.y + 4.0 * self.scale,
                        40.0 * self.scale,
                        40.0 * self.scale,
                    )
                    .contains(self.pointer[0], self.pointer[1])
                    {
                        return Some(match i {
                            0 => Hit::Minus(index),
                            1 => Hit::Plus(index),
                            2 => Hit::Edit(index),
                            _ => unreachable!(),
                        });
                    }
                }
            }
        }
        None
    }
    pub fn enter(&mut self) -> Option<LoadoutAction> {
        if self
            .editing
            .as_ref()
            .is_none_or(|(_, text)| text.is_empty())
        {
            return None;
        }
        let (index, text) = self.editing.take()?;
        self.amount_editor = None;
        let amount = crate::arc::util::strings::parse_int(&text, i32::MIN);
        match amount {
            amount if amount >= 0 && amount <= self.capacity => {
                self.stacks.get(index).unwrap().borrow_mut().amount = amount;
                Some(LoadoutAction::Updated)
            }
            _ => Some(LoadoutAction::InvalidAmount(self.capacity)),
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        original: &mut ItemStackSeqRef,
        total: Option<&ItemSeq>,
        items: &ItemStore,
        metrics: &impl TextMetrics,
    ) -> Option<LoadoutAction> {
        if let UiInput::PointerMoved { x, y } = &event { self.pointer = [*x, *y]; }
        self.prepare_text(metrics);
        if matches!(&event, UiInput::KeyEnter | UiInput::KeyShiftEnter
            | UiInput::TextField(TextFieldInput::KeyDown { key: TextFieldKey::Enter, .. }))
        { return self.enter(); }
        if !matches!(&event, UiInput::KeyEscape) && self.input_text(&event, metrics) { return None; }
        match event {
            UiInput::KeyEnter => return self.enter(),
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                if self.editing.is_some() {
                    self.close_editor();
                } else {
                    self.hide(original);
                    return Some(LoadoutAction::Hidden);
                }
            }
            UiInput::PointerDown => self.pressed = self.hit(),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    match pressed {
                        Some(Hit::Back) => {
                            self.hide(original);
                            return Some(LoadoutAction::Hidden);
                        }
                        Some(Hit::Max) => {
                            self.max_items(total, items);
                            return Some(LoadoutAction::Updated);
                        }
                        Some(Hit::Reset) => return Some(LoadoutAction::Reset),
                        Some(Hit::Cancel) => self.close_editor(),
                        Some(Hit::Accept) => return self.enter(),
                        Some(Hit::Minus(index)) => {
                            let reference = self.stacks.get(index).unwrap();
                            let mut stack = reference.borrow_mut();
                            stack.amount = (stack.amount - Self::step(stack.amount)).max(0);
                            return Some(LoadoutAction::Updated);
                        }
                        Some(Hit::Plus(index)) => {
                            let reference = self.stacks.get(index).unwrap();
                            let mut stack = reference.borrow_mut();
                            stack.amount = stack
                                .amount
                                .wrapping_add(Self::step(stack.amount))
                                .min(self.capacity);
                            return Some(LoadoutAction::Updated);
                        }
                        Some(Hit::Edit(index)) => {
                            let text = self.stacks.get(index).unwrap().amount().to_string();
                            let mut field = TextField::new(&text, metrics);
                            field.max_length = 10;
                            field.filter = Some(TextFieldFilter::DigitsOnly);
                            field.set_cursor_position(text.encode_utf16().count());
                            field.set_focused(true);
                            self.amount_editor = Some(field);
                            self.editing = Some((index, text));
                            self.prepare_text(metrics);
                        }
                        None => {}
                    }
                }
            }
            UiInput::Scroll { amount } if self.editing.is_none() => {
                let height = self.stacks.len().div_ceil(self.columns()) as f32 * 52.0 * self.scale;
                self.scroll = (self.scroll + amount * 40.0 * self.scale)
                    .clamp(0.0, (height - self.pane().height).max(0.0));
            }
            _ => {}
        }
        None
    }
    pub fn edited_item(&self) -> Option<crate::ctype::ContentRef> {
        self.editing
            .as_ref()
            .map(|(index, _)| self.stacks.get(*index).unwrap().borrow().item.as_ref().unwrap().clone())
    }
    pub fn draw(&mut self, list: &mut DrawList, items: &ItemStore, bundle: &Bundle, styles: &Styles, metrics: &impl TextMetrics) {
        self.prepare_text(metrics);
        list.z = crate::graphics::Layer::MAX + 1.0;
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
            bundle.resolve("@configure"),
            [self.width / 2.0, self.height - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            20.0 * self.scale,
            self.height - 54.0 * self.scale,
            self.width - 40.0 * self.scale,
            3.0 * self.scale,
        );
        list.push_clip(self.pane().rect());
        for (index, stack) in self.stacks.iter().enumerate() {
            let row = self.row(index);
            list.color = WHITE;
            list.nine_patch("pane", row.rect(), self.scale);
            for i in 0..3 {
                let bounds = Bounds::new(
                    row.x + 4.0 * self.scale + i as f32 * 40.0 * self.scale,
                    row.y + 4.0 * self.scale,
                    40.0 * self.scale,
                    40.0 * self.scale,
                );
                styles
                    .get(if i == 2 { "flati" } else { "flatt" })
                    .drawable(if bounds.contains(self.pointer[0], self.pointer[1]) {
                        "over"
                    } else {
                        "up"
                    })
                    .unwrap()
                    .draw(list, bounds, self.scale, 1.0);
                list.color = WHITE;
                let center = [bounds.x + 20.0 * self.scale, bounds.y + 20.0 * self.scale];
                if i == 2 {
                    crate::ui::icon_draw::centered(list, icon_code("pencil").unwrap(), center);
                } else {
                    list.text(
                        if i == 0 { "-" } else { "+" },
                        center,
                        self.scale,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            let item_ref = stack.borrow().item.as_ref().unwrap().clone();
            let item = items.resolve(&item_ref);
            let icon = item
                .ui_icon
                .as_ref()
                .expect("Loadout item icons are loaded");
            list.color = WHITE;
            list.sprite(
                &icon.name,
                row.x + 140.0 * self.scale,
                row.y + 24.0 * self.scale,
                24.0 * self.scale,
                24.0 * self.scale,
                0.0,
            );
            list.text(
                stack.amount().to_string(),
                [row.x + 156.0 * self.scale, row.y + 24.0 * self.scale],
                self.scale,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        list.pop_clip();
        for (index, label) in ["@back", "@max", "@settings.reset"].into_iter().enumerate() {
            let bounds = self.footer(index);
            styles
                .get("defaultt")
                .drawable("up")
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
            list.color = WHITE;
            list.text(
                bundle.resolve(label),
                [bounds.x + bounds.width / 2.0, bounds.y + 32.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        if let Some((index, text)) = &self.editing {
            list.color = crate::arc::graphics::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.9,
            };
            list.rect(0.0, 0.0, self.width, self.height);
            list.color = crate::graphics::Pal::ACCENT;
            list.text(
                bundle.resolve("@configure"),
                [self.width / 2.0, self.height / 2.0 + 100.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.color = WHITE;
            list.text(
                &items.resolve(self.stacks.get(*index).unwrap().borrow().item.as_ref().unwrap()).localized_name,
                [self.width / 2.0, self.height / 2.0 + 55.0 * self.scale],
                self.scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            self.amount_editor.as_mut().unwrap().draw(list, metrics, 1.0);
            for accept in [false, true] {
                let bounds = self.popup_button(accept);
                let enabled = !accept || !text.is_empty();
                styles
                    .get("defaultt")
                    .drawable(if enabled { "up" } else { "disabled" })
                    .unwrap()
                    .draw(list, bounds, self.scale, 1.0);
                list.color = if enabled {
                    WHITE
                } else {
                    crate::arc::graphics::Color::GRAY
                };
                list.text(
                    bundle.resolve(if accept { "@ok" } else { "@cancel" }),
                    [bounds.x + 60.0 * self.scale, bounds.y + 27.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        list.reset();
    }
}
