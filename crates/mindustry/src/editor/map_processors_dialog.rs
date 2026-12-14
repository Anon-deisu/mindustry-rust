// Source: core/src/mindustry/editor/MapProcessorsDialog.java
// Source: core/src/mindustry/core/UI.java (showTextInput / showConfirm)
use crate::{
    arc::scene::ui::text_field::{
        TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle,
    },
    editor::map_info_dialog::EditorFieldIme,
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE},
        fonts::{icon_code, icon_font},
        menu_builder::MenuAssetSource,
    },
    world::{BuildingRef, blocks::logic::LogicBlock},
};

/// Presentation values captured by Java's rebuild(). The membership itself retains
/// the original Building references; native commands address those same objects.
pub struct MapProcessorRow {
    pub building: BuildingRef,
    pub tag: Option<String>,
    /// Fonts.getLargeIcon(...), or None for iconTag == 0 / Styles.none.
    pub icon: Option<TextureRegion>,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MapProcessorsCommand {
    Add,
    Edit(BuildingRef),
    ChooseIcon(BuildingRef),
    Rename(BuildingRef),
    SetTag(BuildingRef, String),
    View(BuildingRef),
    Delete(BuildingRef),
    /// Read current tag/icon fields through this unchanged processor membership.
    /// Search changes call rebuild(), not setup()'s whole-world scan.
    Rebuild(Vec<BuildingRef>),
    TextField(Vec<TextFieldCommand>),
}

enum Page {
    Main,
    Rename(BuildingRef),
    Delete(BuildingRef),
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Back,
    Add,
    Icon(usize),
    Edit(usize),
    Rename(usize),
    View(usize),
    Delete(usize),
    Cancel,
    Confirm,
}

pub struct MapProcessorsDialog {
    pub shown: bool,
    frame: DialogFrame,
    rows: Vec<MapProcessorRow>,
    page: Page,
    search: TextField,
    name: TextField,
    search_ime: EditorFieldIme,
    name_ime: EditorFieldIme,
    search_text: String,
    in_game_editor: bool,
    mobile: bool,
    scroll: f32,
    scroll_x: f32,
    pan_origin: Option<[f32; 2]>,
    panning: bool,
    pressed: Option<Hit>,
}

impl Default for MapProcessorsDialog {
    fn default() -> Self {
        let mut name = TextField::default();
        name.max_length = LogicBlock::MAX_NAME_LENGTH;
        Self {
            shown: false,
            frame: DialogFrame::default(),
            rows: Vec::new(),
            page: Page::Main,
            search: TextField::default(),
            name,
            search_ime: EditorFieldIme::default(),
            name_ime: EditorFieldIme::default(),
            search_text: String::new(),
            in_game_editor: false,
            mobile: false,
            scroll: 0.0,
            scroll_x: 0.0,
            pan_origin: None,
            panning: false,
            pressed: None,
        }
    }
}

impl MapProcessorsDialog {
    pub fn show(&mut self, rows: Vec<MapProcessorRow>, in_game_editor: bool, mobile: bool) {
        self.shown = true;
        self.page = Page::Main;
        self.in_game_editor = in_game_editor;
        self.mobile = mobile;
        self.pressed = None;
        self.pan_origin = None;
        self.panning = false;
        self.setup(rows);
    }

    /// Supply the current values after the host has performed setup's world scan
    /// or rebuild's refresh of the existing BuildingRef sequence.
    pub fn setup(&mut self, rows: Vec<MapProcessorRow>) {
        self.rows = rows;
        self.clamp_scroll();
    }

    pub fn references(&self) -> Vec<BuildingRef> {
        self.rows.iter().map(|row| row.building.clone()).collect()
    }

    pub fn remove(&mut self, building: &BuildingRef) {
        // Seq is ordered: removing one member does not swap the last row into it.
        if let Some(index) = self.rows.iter().position(|row| &row.building == building) {
            self.rows.remove(index);
        }
        self.clamp_scroll();
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.pressed = None;
        self.pan_origin = None;
        self.panning = false;
        self.search.set_focused(false);
        self.name.set_focused(false);
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.clamp_scroll();
    }

    pub fn resume_pointer(&mut self, pointer: [f32; 2]) {
        self.frame.pointer = pointer;
    }

    pub fn begin_rename(
        &mut self,
        building: BuildingRef,
        tag: Option<&str>,
        metrics: &impl TextMetrics,
    ) {
        self.page = Page::Rename(building);
        self.search.set_focused(false);
        // UI.showTextInput creates a new field with def before applying maxLength.
        self.name = TextField::new(tag.unwrap_or(""), metrics);
        self.name.max_length = LogicBlock::MAX_NAME_LENGTH;
        self.name.set_cursor_position(self.name.text_utf16().len());
        self.name.set_focused(true);
        self.pressed = None;
    }

    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown {
            return None;
        }
        let field = match self.page {
            Page::Main => &self.search,
            Page::Rename(_) => &self.name,
            Page::Delete(_) => return None,
        };
        field.focused().then(|| field.instance_id())
    }

    pub fn cancel_native_repeat(&mut self, field_id: u64) {
        self.search.cancel_native_repeat(field_id);
        self.name.cancel_native_repeat(field_id);
    }

    fn visible(&self) -> Vec<usize> {
        let query = self.search_text.to_lowercase();
        self.rows
            .iter()
            .enumerate()
            .filter(|(_, row)| {
                query.is_empty()
                    || row
                        .tag
                        .as_ref()
                        .is_some_and(|tag| tag.to_lowercase().contains(&query))
            })
            .map(|(index, _)| index)
            .collect()
    }

    fn search_bounds(&self) -> Bounds {
        let s = self.frame.scale;
        let table_width = 440.0 * s;
        let icon_width = 32.0 * s;
        Bounds::new(
            (self.frame.width - table_width) / 2.0 + icon_width + 8.0 * s,
            self.frame.height - 108.0 * s,
            table_width - icon_width - 8.0 * s,
            46.0 * s,
        )
    }

    fn row_width(&self) -> f32 {
        let name_width = if self.mobile { 390.0 } else { 450.0 };
        let icon_count = if self.in_game_editor { 4.0 } else { 3.0 };
        (name_width + 8.0 + icon_count * 58.0) * self.frame.scale
    }

    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        let width = self.row_width().min(self.frame.width - 24.0 * s);
        Bounds::new(
            (self.frame.width - width) / 2.0,
            80.0 * s,
            width,
            self.search_bounds().y - 84.0 * s,
        )
    }

    fn clamp_scroll(&mut self) {
        let height = self.visible().len() as f32 * 58.0 * self.frame.scale;
        self.scroll = self
            .scroll
            .clamp(0.0, (height - self.pane().height).max(0.0));
        self.scroll_x = self
            .scroll_x
            .clamp(0.0, (self.row_width() - self.pane().width).max(0.0));
    }

    fn row_buttons(&self, position: usize, index: usize) -> Vec<(Hit, Bounds)> {
        let s = self.frame.scale;
        let pane = self.pane();
        let mut x = pane.x - self.scroll_x + 4.0 * s;
        let y = pane.y + pane.height - (position as f32 * 58.0 + 54.0) * s + self.scroll;
        let square = 50.0 * s;
        let mut buttons = vec![(Hit::Icon(index), Bounds::new(x, y, square, square))];
        x += 58.0 * s;
        let width = if self.mobile { 390.0 } else { 450.0 } * s;
        buttons.push((Hit::Edit(index), Bounds::new(x, y, width, square)));
        x += width + 8.0 * s;
        buttons.push((Hit::Rename(index), Bounds::new(x, y, square, square)));
        x += 58.0 * s;
        if self.in_game_editor {
            buttons.push((Hit::View(index), Bounds::new(x, y, square, square)));
            x += 58.0 * s;
        }
        buttons.push((Hit::Delete(index), Bounds::new(x, y, square, square)));
        buttons
    }

    fn footer(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            (self.frame.width - 420.0 * s) / 2.0 + index as f32 * 210.0 * s,
            8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }

    fn popup(&self) -> Bounds {
        self.frame.center(
            match self.page {
                Page::Delete(_) if !self.mobile => 532.0,
                _ => 432.0,
            },
            244.0,
        )
    }

    fn name_bounds(&self) -> Bounds {
        let popup = self.popup();
        let s = self.frame.scale;
        Bounds::new(popup.x + 16.0 * s, popup.y + 82.0 * s, 400.0 * s, 50.0 * s)
    }

    fn popup_button(&self, index: usize) -> Bounds {
        let popup = self.popup();
        let s = self.frame.scale;
        let (width, gap) = match self.page {
            Page::Delete(_) => (200.0, 4.0),
            _ => (120.0, 8.0),
        };
        Bounds::new(
            popup.x
                + (popup.width - (width * 2.0 + gap) * s) / 2.0
                + index as f32 * (width + gap) * s,
            popup.y + 12.0 * s,
            width * s,
            54.0 * s,
        )
    }

    fn confirm_enabled(&self) -> bool {
        !matches!(self.page, Page::Rename(_)) || !self.name.text_utf16().is_empty()
    }

    fn buttons(&self) -> Vec<(Hit, Bounds)> {
        match self.page {
            Page::Main => {
                let mut buttons = vec![(Hit::Back, self.footer(0)), (Hit::Add, self.footer(1))];
                for (position, index) in self.visible().into_iter().enumerate() {
                    buttons.extend(self.row_buttons(position, index));
                }
                buttons
            }
            _ => {
                let mut buttons = vec![(Hit::Cancel, self.popup_button(0))];
                if self.confirm_enabled() {
                    buttons.push((Hit::Confirm, self.popup_button(1)));
                }
                buttons
            }
        }
    }

    fn hit(&self) -> Option<Hit> {
        let [x, y] = self.frame.pointer;
        self.buttons()
            .into_iter()
            .find(|(hit, bounds)| {
                bounds.contains(x, y)
                    && (matches!(hit, Hit::Back | Hit::Add | Hit::Cancel | Hit::Confirm)
                        || self.pane().contains(x, y))
            })
            .map(|(hit, _)| hit)
    }

    pub fn hand_cursor(&self) -> bool {
        self.shown && self.hit().is_some()
    }

    /// ScrollPane's original horizontal-wheel path, for native two-axis input.
    pub fn scroll_horizontal(&mut self, amount: f32) {
        if !matches!(self.page, Page::Main) { return; }
        let width = self.pane().width;
        self.scroll_x += width.min(width * 0.9 / 4.0) * amount;
        self.clamp_scroll();
    }

    fn cancel(&mut self) {
        self.page = Page::Main;
        self.name.set_focused(false);
        self.pressed = None;
    }

    fn activate(&mut self, hit: Hit) -> Vec<MapProcessorsCommand> {
        let command = match hit {
            Hit::Back => {
                self.hide();
                return Vec::new();
            }
            Hit::Add => MapProcessorsCommand::Add,
            Hit::Icon(index) => MapProcessorsCommand::ChooseIcon(self.rows[index].building.clone()),
            Hit::Edit(index) => MapProcessorsCommand::Edit(self.rows[index].building.clone()),
            Hit::Rename(index) => MapProcessorsCommand::Rename(self.rows[index].building.clone()),
            Hit::View(index) => {
                let building = self.rows[index].building.clone();
                self.hide();
                MapProcessorsCommand::View(building)
            }
            Hit::Delete(index) => {
                self.page = Page::Delete(self.rows[index].building.clone());
                self.search.set_focused(false);
                return Vec::new();
            }
            Hit::Cancel => {
                self.cancel();
                return Vec::new();
            }
            Hit::Confirm => {
                let command = match &self.page {
                    Page::Rename(building) => {
                        MapProcessorsCommand::SetTag(building.clone(), self.name.text().unwrap())
                    }
                    Page::Delete(building) => MapProcessorsCommand::Delete(building.clone()),
                    Page::Main => unreachable!(),
                };
                self.cancel();
                command
            }
        };
        vec![command]
    }

    pub fn input(
        &mut self,
        event: UiInput,
        _bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Vec<MapProcessorsCommand> {
        if let UiInput::PointerMoved { x, y } = &event {
            let previous = self.frame.pointer;
            self.frame.pointer = [*x, *y];
            if let Some(origin) = self.pan_origin {
                // ElementGestureListener's default tap rectangle is 20 screen pixels.
                if self.panning || (*x - origin[0]).abs() >= 20.0 || (*y - origin[1]).abs() >= 20.0
                {
                    self.panning = true;
                    self.pressed = None;
                    self.scroll_x -= *x - previous[0];
                    self.scroll += *y - previous[1];
                    self.clamp_scroll();
                }
            }
        }
        let composing = match self.page {
            Page::Main => self.search.composition.is_some(),
            Page::Rename(_) => self.name.composition.is_some(),
            Page::Delete(_) => false,
        };
        let event = match event {
            UiInput::KeyEscape if composing => UiInput::TextField(TextFieldInput::ImeCancel),
            UiInput::KeyEnter
            | UiInput::TextField(TextFieldInput::KeyDown {
                key: TextFieldKey::Enter,
                ..
            }) if composing => return Vec::new(),
            event => event,
        };
        if matches!(event, UiInput::KeyEscape) {
            if matches!(self.page, Page::Main) {
                self.hide();
            } else {
                self.cancel();
            }
            return Vec::new();
        }
        if !matches!(self.page, Page::Main)
            && matches!(
                event,
                UiInput::KeyEnter
                    | UiInput::TextField(TextFieldInput::KeyDown {
                        key: TextFieldKey::Enter,
                        ..
                    })
            )
            && self.confirm_enabled()
        {
            return self.activate(Hit::Confirm);
        }

        let bounds = match self.page {
            Page::Main => self.search_bounds(),
            Page::Rename(_) => self.name_bounds(),
            Page::Delete(_) => Bounds::default(),
        };
        let field = match self.page {
            Page::Main => Some(&mut self.search),
            Page::Rename(_) => Some(&mut self.name),
            Page::Delete(_) => None,
        };
        let mut commands = Vec::new();
        if let Some(field) = field {
            field.set_bounds(bounds, metrics);
            if matches!(event, UiInput::PointerDown) {
                field.input(
                    &UiInput::PointerMoved {
                        x: self.frame.pointer[0],
                        y: self.frame.pointer[1],
                    },
                    metrics,
                );
            }
            if matches!(event, UiInput::PointerDown) && field.composition.is_some() {
                match self.page {
                    Page::Main => self.search_ime.cancel(field, metrics),
                    Page::Rename(_) => self.name_ime.cancel(field, metrics),
                    Page::Delete(_) => unreachable!(),
                }
            }
            let response = match self.page {
                Page::Main => self.search_ime.input(field, &event, metrics),
                Page::Rename(_) => self.name_ime.input(field, &event, metrics),
                Page::Delete(_) => unreachable!(),
            };
            let mut native = Vec::new();
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => {
                        field.set_focused(false);
                        native.push(TextFieldCommand::OnscreenKeyboard(false));
                    }
                    command => native.push(command),
                }
            }
            if !native.is_empty() {
                commands.push(MapProcessorsCommand::TextField(native));
            }
        }
        if matches!(self.page, Page::Main) {
            let search_text = self.search.text().unwrap();
            if self.search_text != search_text {
                self.search_text = search_text;
                commands.push(MapProcessorsCommand::Rebuild(self.references()));
            }
        }
        match event {
            UiInput::PointerDown => {
                self.pressed = self.hit();
                self.pan_origin = (matches!(self.page, Page::Main)
                    && self
                        .pane()
                        .contains(self.frame.pointer[0], self.frame.pointer[1]))
                .then_some(self.frame.pointer);
                self.panning = false;
                if self.pressed.is_some() {
                    self.search.set_focused(false);
                }
            }
            UiInput::PointerUp => {
                self.pan_origin = None;
                if self.panning {
                    self.panning = false;
                    self.pressed = None;
                    return commands;
                }
                let pressed = self.pressed.take();
                if pressed == self.hit() {
                    if let Some(hit) = pressed {
                        commands.extend(self.activate(hit));
                    }
                }
            }
            UiInput::Scroll { amount } if matches!(self.page, Page::Main) => {
                let height = self.pane().height;
                self.scroll += height.min(height * 0.9 / 4.0) * amount;
                self.clamp_scroll();
            }
            _ => {}
        }
        commands
    }

    fn button_background(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        hit: Hit,
        bounds: Bounds,
        style: &str,
    ) {
        let state = if self.pressed == Some(hit) {
            "down"
        } else if bounds.contains(self.frame.pointer[0], self.frame.pointer[1])
            && match self.page {
                Page::Main => match hit {
                    Hit::Back | Hit::Add => true,
                    Hit::Cancel | Hit::Confirm => false,
                    _ => self
                        .pane()
                        .contains(self.frame.pointer[0], self.frame.pointer[1]),
                },
                _ => matches!(hit, Hit::Cancel | Hit::Confirm),
            }
        {
            "over"
        } else {
            "up"
        };
        if let Some(drawable) = styles.get(style).drawable(state) {
            drawable.draw(list, bounds, self.frame.scale, 1.0);
        }
        list.color = if style == "graySquarei" {
            styles
                .get(style)
                .color(if state == "down" {
                    "imageDownColor"
                } else {
                    "imageUpColor"
                })
                .unwrap()
        } else {
            WHITE
        };
    }

    fn icon(&self, list: &mut DrawList, bounds: Bounds, name: &str) {
        let size = 32.0 * self.frame.scale;
        list.glyph_drawable(
            icon_code(name).unwrap(),
            icon_font(name),
            [
                bounds.x + (bounds.width - size) / 2.0,
                bounds.y + (bounds.height - size) / 2.0,
                size,
                size,
            ],
        );
    }

    fn footer_draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        index: usize,
        label: &str,
        icon: &str,
    ) {
        let bounds = self.footer(index);
        let hit = if index == 0 { Hit::Back } else { Hit::Add };
        self.button_background(list, styles, hit, bounds, "defaultt");
        let s = self.frame.scale;
        self.icon(
            list,
            Bounds::new(bounds.x + 16.0 * s, bounds.y, 40.0 * s, bounds.height),
            icon,
        );
        list.text(
            bundle.resolve(label),
            [
                bounds.x + bounds.width / 2.0 + 14.0 * s,
                bounds.y + bounds.height / 2.0,
            ],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        self.frame
            .background(list, bundle, styles, "@editor.worldprocessors");
        self.clamp_scroll();
        let s = self.frame.scale;
        let search_bounds = self.search_bounds();
        self.search.scale = s;
        self.search.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
        self.search.message_text = Some(bundle.resolve("@players.search").to_owned());
        self.search.set_bounds(search_bounds, metrics);
        self.search.prepare(metrics);
        self.search.draw(list, metrics, 1.0);
        list.color = WHITE;
        self.icon(
            list,
            Bounds::new(
                search_bounds.x - 40.0 * s,
                search_bounds.y,
                32.0 * s,
                search_bounds.height,
            ),
            "zoom",
        );

        let pane = self.pane();
        list.push_clip(pane.rect());
        if self.rows.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve("@editor.worldprocessors.none"),
                [self.frame.width / 2.0, pane.y + pane.height - 24.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        }
        for (position, index) in self.visible().into_iter().enumerate() {
            let row = &self.rows[index];
            for (hit, bounds) in self.row_buttons(position, index) {
                self.button_background(
                    list,
                    styles,
                    hit,
                    bounds,
                    if matches!(hit, Hit::Edit(_)) {
                        "grayt"
                    } else {
                        "graySquarei"
                    },
                );
                match hit {
                    Hit::Icon(_) => {
                        if let Some(region) = &row.icon {
                            let fit = (32.0 * s / region.width).min(32.0 * s / region.height);
                            list.sprite(
                                &region.name,
                                bounds.x + bounds.width / 2.0,
                                bounds.y + bounds.height / 2.0,
                                region.width * fit,
                                region.height * fit,
                                0.0,
                            );
                        }
                    }
                    Hit::Edit(_) => {
                        let name = match &row.tag {
                            Some(tag) => format!("[accent]{tag}\n"),
                            None => "<no name>\n".to_owned(),
                        };
                        list.push_clip(bounds.rect());
                        list.text(
                            format!("{name}[lightgray][[{}, {}]", row.x, row.y),
                            [bounds.x + 10.0 * s, bounds.y + bounds.height / 2.0],
                            s,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                        list.pop_clip();
                    }
                    Hit::Rename(_) => self.icon(list, bounds, "pencil"),
                    Hit::View(_) => self.icon(list, bounds, "eyeSmall"),
                    Hit::Delete(_) => self.icon(list, bounds, "trash"),
                    _ => unreachable!(),
                }
            }
        }
        list.pop_clip();
        self.footer_draw(list, bundle, styles, 0, "@back", "left");
        self.footer_draw(list, bundle, styles, 1, "@add", "add");

        if !matches!(self.page, Page::Main) {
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
            let popup = self.popup();
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(list, popup, s, 1.0);
            let title = match self.page {
                Page::Delete(_) => "@confirm",
                _ => "",
            };
            list.color = Pal::ACCENT;
            list.text(
                bundle.resolve(title),
                [
                    popup.x + popup.width / 2.0,
                    popup.y + popup.height - 22.0 * s,
                ],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                popup.x + 16.0 * s,
                popup.y + popup.height - 45.0 * s,
                popup.width - 32.0 * s,
                4.0 * s,
            );
            list.color = WHITE;
            match self.page {
                Page::Rename(_) => {
                    list.text(
                        bundle.resolve("@editor.name"),
                        [popup.x + popup.width / 2.0, popup.y + 156.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    self.name.scale = s;
                    self.name.style =
                        TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
                    self.name.set_bounds(self.name_bounds(), metrics);
                    self.name.prepare(metrics);
                    self.name.draw(list, metrics, 1.0);
                }
                Page::Delete(_) => list.text_wrapped(
                    bundle.resolve("@editor.worldprocessors.delete.confirm"),
                    [popup.x + popup.width / 2.0, popup.y + 132.0 * s],
                    popup.width - 32.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                ),
                Page::Main => unreachable!(),
            }
            for (index, hit, label) in [(0, Hit::Cancel, "@cancel"), (1, Hit::Confirm, "@ok")] {
                let bounds = self.popup_button(index);
                let enabled = index == 0 || self.confirm_enabled();
                if enabled {
                    self.button_background(list, styles, hit, bounds, "defaultt");
                } else {
                    styles
                        .get("defaultt")
                        .drawable("disabled")
                        .unwrap()
                        .draw(list, bounds, s, 1.0);
                    list.color = crate::arc::graphics::Color::GRAY;
                }
                let label_x = if matches!(self.page, Page::Delete(_)) {
                    self.icon(
                        list,
                        Bounds::new(bounds.x + 12.0 * s, bounds.y, 36.0 * s, bounds.height),
                        if index == 0 { "cancel" } else { "ok" },
                    );
                    bounds.x + bounds.width / 2.0 + 12.0 * s
                } else {
                    bounds.x + bounds.width / 2.0
                };
                list.text(
                    bundle.resolve(label),
                    [label_x, bounds.y + bounds.height / 2.0],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
        list.reset();
    }
}
