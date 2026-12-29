// Source: core/src/mindustry/editor/SectorGenerateDialog.java
use crate::{
    ContentId,
    arc::{
        scene::ui::text_field::{TextField, TextFieldCommand, TextFieldStyle},
        util::strings::parse_int,
    },
    content::Planets,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, align},
    },
    type_::{Planet, SectorId},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::{network_widgets::DialogFrame, settings_menu_dialog::SettingsScroll},
        element::{Bounds, TextMetrics, WHITE},
        fonts::{icon_code, icon_font},
        menu_builder::MenuAssetSource,
    },
};
use std::rc::Rc;

#[derive(Clone, Debug, PartialEq)]
pub enum SectorGenerateCommand {
    Apply { sector: SectorId, seed: i32 },
    TextField(TextFieldCommand),
}

pub struct SectorGenerateDialog {
    pub shown: bool,
    frame: DialogFrame,
    planet: ContentId,
    sector: i32,
    seed: i32,
    fields: [TextField; 2],
    fields_initialized: bool,
    validation_planet: Option<(ContentId, usize)>,
    label_width: f32,
    choosing_planet: bool,
    planet_scroll: SettingsScroll,
}

impl Default for SectorGenerateDialog {
    fn default() -> Self {
        Self {
            shown: false,
            frame: DialogFrame::default(),
            planet: Planets::EREKIR,
            sector: 0,
            seed: 0,
            fields: [TextField::default(), TextField::default()],
            fields_initialized: false,
            validation_planet: None,
            label_width: 110.0,
            choosing_planet: false,
            planet_scroll: SettingsScroll::default(),
        }
    }
}

impl SectorGenerateDialog {
    pub(crate) fn act_scroll(&mut self, delta: f32) {
        if self.choosing_planet {
            self.planet_scroll.act(delta);
        }
    }

    pub fn show(&mut self, mobile: bool) {
        for field in &mut self.fields {
            field.mobile = mobile;
        }
        self.shown = true;
        self.choosing_planet = false;
        self.frame.pressed = None;
    }

    pub fn hide(&mut self) {
        self.close();
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        for field in &mut self.fields {
            field.scale = scale;
        }
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown || self.choosing_planet {
            return None;
        }
        self.fields
            .iter()
            .find(|field| field.focused())
            .map(TextField::instance_id)
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        for field in &mut self.fields {
            field.cancel_native_repeat(field_id);
        }
    }

    fn close(&mut self) {
        self.shown = false;
        self.frame.pressed = None;
        for field in &mut self.fields {
            field.set_focused(false);
        }
    }

    fn available(planets: &Planets) -> Vec<&Planet> {
        planets
            .all
            .iter()
            .filter(|planet| {
                planet.generator.is_some() && !planet.sectors.is_empty() && planet.accessible
            })
            .collect()
    }

    fn row(&self, row: usize) -> Bounds {
        let s = self.frame.scale;
        let width = self.label_width + 210.0 * s;
        Bounds::new(
            (self.frame.width - width) / 2.0 + self.label_width + 10.0 * s,
            self.frame.height / 2.0 + (1.0 - row as f32) * 40.0 * s,
            200.0 * s,
            40.0 * s,
        )
    }

    fn prepare_fields(&mut self, planets: &Planets, metrics: &impl TextMetrics) {
        if !self.fields_initialized {
            self.fields[0].set_text("0", metrics);
            self.fields[1].set_text("0", metrics);
            self.fields[1].set_validator(Some(Rc::new(|text| {
                parse_int(&String::from_utf16_lossy(text), i32::MIN) != i32::MIN
            })));
            self.fields_initialized = true;
        }
        let count = planets.all[self.planet as usize].sectors.len();
        if self.validation_planet != Some((self.planet, count)) {
            self.fields[0].set_validator(Some(Rc::new(move |text| {
                let text = String::from_utf16_lossy(text);
                count as i32 > parse_int(&text, 99999) && parse_int(&text, 9999) >= 0
            })));
            self.validation_planet = Some((self.planet, count));
        }
        for index in 0..self.fields.len() {
            let bounds = self.row(index + 1);
            self.fields[index].set_bounds(bounds, metrics);
        }
    }

    fn picker(&self, count: usize) -> Bounds {
        let height = count.div_ceil(4) as f32 * 45.0 + 102.0;
        let scroll = if height * self.frame.scale > self.frame.height - 100.0 * self.frame.scale {
            SettingsScroll::WIDTH
        } else {
            0.0
        };
        self.frame
            .center(count.min(4) as f32 * 110.0 + 20.0 + scroll, height)
    }

    fn picker_pane(&self, count: usize) -> Bounds {
        let panel = self.picker(count);
        let s = self.frame.scale;
        Bounds::new(
            panel.x + 10.0 * s,
            panel.y + 82.0 * s,
            panel.width - 20.0 * s,
            panel.height - 92.0 * s,
        )
    }

    fn picker_close(&self, count: usize) -> Bounds {
        let panel = self.picker(count);
        let s = self.frame.scale;
        Bounds::new(
            panel.x + (panel.width - 210.0 * s) / 2.0,
            panel.y + 8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }

    fn planet_bounds(&self, index: usize, count: usize) -> Bounds {
        let pane = self.picker_pane(count);
        let s = self.frame.scale;
        Bounds::new(
            pane.x + (index % 4) as f32 * 110.0 * s,
            pane.y + pane.height + self.planet_scroll.offset(pane, self.planet_height(count))
                - (index / 4 + 1) as f32 * 45.0 * s,
            110.0 * s,
            45.0 * s,
        )
    }

    fn planet_height(&self, count: usize) -> f32 {
        count.div_ceil(4) as f32 * 45.0 * self.frame.scale
    }

    fn hit(&self, planets: &Planets) -> Option<usize> {
        let [x, y] = self.frame.pointer;
        if self.choosing_planet {
            let available = Self::available(planets);
            if self.picker_close(available.len()).contains(x, y) {
                return Some(3);
            }
            if self.picker_pane(available.len()).contains(x, y) {
                for index in 0..available.len() {
                    if self.planet_bounds(index, available.len()).contains(x, y) {
                        return Some(4 + index);
                    }
                }
            }
        } else {
            if self.frame.footer(0, 2).contains(x, y) {
                return Some(0);
            }
            if self.frame.footer(1, 2).contains(x, y) {
                return Some(1);
            }
            if self.row(0).contains(x, y) {
                return Some(2);
            }
        }
        None
    }

    fn footer_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        id: usize,
        bounds: Bounds,
        text: &str,
        icon: &str,
    ) {
        self.frame
            .button(list, bundle, styles, id, bounds, "", true);
        let s = self.frame.scale;
        let text = bundle.resolve(text);
        let width = metrics.width(text, FontKind::Default, s);
        let left = bounds.x + (bounds.width - width - 40.0 * s) / 2.0;
        let center_y = bounds.y + bounds.height / 2.0;
        list.color = WHITE;
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            crate::ui::fonts::icon_font(icon),
            [left + 16.0 * s, center_y],
        );
        list.text(
            text,
            [left + 40.0 * s, center_y],
            s,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }

    pub fn input(
        &mut self,
        event: UiInput,
        planets: &Planets,
        metrics: &impl TextMetrics,
    ) -> Vec<SectorGenerateCommand> {
        self.prepare_fields(planets, metrics);
        let previous = self.frame.pointer;
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
        }
        let mut commands = Vec::new();
        if self.choosing_planet {
            let count = Self::available(planets).len();
            let pane = self.picker_pane(count);
            let height = self.planet_height(count);
            let pointer = self.frame.pointer;
            let s = self.frame.scale;
            match event {
                UiInput::PointerDown if self.planet_scroll.press(pointer, pane, height, s) => {
                    self.frame.pressed = None;
                    return commands;
                }
                UiInput::PointerMoved { .. }
                    if self.planet_scroll.drag(previous, pointer, pane, height, s) =>
                {
                    self.frame.pressed = None;
                    return commands;
                }
                UiInput::PointerUp => self.planet_scroll.release(),
                UiInput::Scroll { amount } if pane.contains(pointer[0], pointer[1]) => {
                    self.planet_scroll.wheel(amount, pane, height);
                }
                _ => {}
            }
        } else {
            let mut traverse = None;
            for index in 0..self.fields.len() {
                let bounds = self.row(index + 1);
                let field = &mut self.fields[index];
                if matches!(event, UiInput::PointerDown)
                    && !bounds.contains(self.frame.pointer[0], self.frame.pointer[1])
                {
                    field.set_focused(false);
                }
                let response = field.input(&event, metrics);
                // Arc Elem.newField only invokes its change listener for valid text.
                if response.changed && field.is_valid() {
                    let value = parse_int(&String::from_utf16_lossy(field.text_utf16()), i32::MIN);
                    if index == 0 {
                        self.sector = value;
                    } else {
                        self.seed = value;
                    }
                }
                for command in response.commands {
                    match command {
                        TextFieldCommand::Typed(_) => {}
                        TextFieldCommand::TraverseFocus { .. } => traverse = Some(1 - index),
                        command => commands.push(SectorGenerateCommand::TextField(command)),
                    }
                }
            }
            if let Some(next) = traverse {
                for (index, field) in self.fields.iter_mut().enumerate() {
                    field.set_focused(index == next);
                    if index == next {
                        field.select_all();
                    }
                }
                commands.push(SectorGenerateCommand::TextField(
                    TextFieldCommand::OnscreenKeyboard(true),
                ));
            }
        }
        match event {
            UiInput::KeyEscape => {
                if self.choosing_planet {
                    self.choosing_planet = false;
                } else {
                    self.close();
                }
                self.frame.pressed = None;
            }
            UiInput::PointerDown => self.frame.pressed = self.hit(planets),
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                if pressed == self.hit(planets) {
                    match pressed {
                        Some(0) => self.close(),
                        Some(1) => {
                            commands.push(SectorGenerateCommand::Apply {
                                sector: SectorId {
                                    planet: self.planet,
                                    id: self.sector,
                                },
                                seed: self.seed,
                            });
                        }
                        Some(2) => {
                            self.choosing_planet = true;
                            self.planet_scroll = SettingsScroll::default();
                            for field in &mut self.fields {
                                field.set_focused(false);
                            }
                        }
                        Some(3) => self.choosing_planet = false,
                        Some(id) => {
                            let selected = Self::available(planets)[id - 4];
                            self.planet = selected.id;
                            self.sector = self.sector.min(selected.sectors.len() as i32 - 1);
                            self.seed = 0;
                            self.choosing_planet = false;
                            // setup() creates the fields once; changing planet does not replace their text.
                            self.prepare_fields(planets, metrics);
                        }
                        None => {}
                    }
                }
            }
            _ => {}
        }
        commands
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        planets: &Planets,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        let labels = ["@editor.planet", "@editor.sector", "@editor.seed"];
        self.label_width = labels
            .iter()
            .map(|key| metrics.width(bundle.resolve(key), FontKind::Default, s))
            .fold(0.0, f32::max);
        self.prepare_fields(planets, metrics);
        self.frame
            .background(list, bundle, styles, "@editor.sectorgenerate");
        for (index, label) in labels.into_iter().enumerate() {
            let bounds = self.row(index);
            list.color = WHITE;
            list.text(
                bundle.resolve(label),
                [
                    bounds.x - self.label_width - 10.0 * s,
                    bounds.y + bounds.height / 2.0,
                ],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
        let planet = &planets.all[self.planet as usize];
        self.frame.button(
            list,
            bundle,
            styles,
            2,
            self.row(0),
            &planet.localized_name,
            true,
        );
        for field in &mut self.fields {
            field.scale = s;
            field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            field.prepare(metrics);
            field.draw(list, metrics, 1.0);
        }
        let size = planet.get_sector(self.sector).get_size(planet);
        list.color = Pal::ACCENT;
        list.text(
            format!("[ {size}x{size} ]"),
            [self.frame.width / 2.0, self.row(2).y - 25.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        self.footer_button(
            list,
            bundle,
            styles,
            metrics,
            0,
            self.frame.footer(0, 2),
            "@back",
            "left",
        );
        self.footer_button(
            list,
            bundle,
            styles,
            metrics,
            1,
            self.frame.footer(1, 2),
            "@editor.apply",
            "ok",
        );
        if self.choosing_planet {
            let available = Self::available(planets);
            let count = available.len();
            let panel = self.picker(count);
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                    s,
                    1.0,
                );
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(list, panel, s, 1.0);
            let pane = self.picker_pane(count);
            list.color = WHITE;
            list.nine_patch(
                "button",
                [
                    pane.x - 10.0 * s,
                    pane.y - 10.0 * s,
                    pane.width + 20.0 * s,
                    pane.height + 20.0 * s,
                ],
                s,
            );
            list.push_clip(pane.rect());
            let hovered = self.hit(planets);
            for (index, planet) in available.into_iter().enumerate() {
                let bounds = self.planet_bounds(index, count);
                list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
                let state = if self.frame.pressed == Some(index + 4) {
                    "down"
                } else if planet.id == self.planet {
                    "checked"
                } else if hovered == Some(index + 4) {
                    "over"
                } else {
                    "up"
                };
                styles
                    .get("flatTogglet")
                    .drawable(state)
                    .unwrap()
                    .draw(list, bounds, s, 1.0);
                list.color = WHITE;
                list.text(
                    &planet.localized_name,
                    [
                        bounds.x + bounds.width / 2.0,
                        bounds.y + bounds.height / 2.0,
                    ],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            list.pop_clip();
            self.planet_scroll
                .draw(list, styles, pane, self.planet_height(count), s);
            self.footer_button(
                list,
                bundle,
                styles,
                metrics,
                3,
                self.picker_close(count),
                "@back",
                "left",
            );
        }
        list.reset();
    }
}
