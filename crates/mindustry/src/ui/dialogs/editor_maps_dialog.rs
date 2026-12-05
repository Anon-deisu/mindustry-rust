// Source: core/src/mindustry/ui/dialogs/EditorMapsDialog.java
// Source: core/src/mindustry/core/UI.java (showTextInput, showConfirm)
use std::{path::PathBuf, string::FromUtf16Error};

use super::{map_list_dialog::MapListDialog, network_widgets::DialogFrame};
use crate::{
    arc::scene::ui::text_field::{
        TextField, TextFieldCommand, TextFieldInput, TextFieldKey, TextFieldStyle,
    },
    graphics::{
        Pal,
        draw::{DrawList, FontKind, Primitive, align},
    },
    maps::{Map, map::MapRef},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
    },
};

#[derive(Clone, Debug, PartialEq)]
pub enum EditorMapsCommand {
    NewMap(String),
    Import,
    Open(PathBuf),
    Delete(MapRef),
    ViewWorkshop(PathBuf),
    ConfirmImport { source: PathBuf, conflict: MapRef },
    TextField(TextFieldCommand),
}

enum Confirmation {
    Delete(Map),
    Import {
        source: PathBuf,
        conflict: Map,
        imported_name: String,
    },
}

pub struct EditorMapsDialog {
    pub list: MapListDialog,
    pub steam: bool,
    frame: DialogFrame,
    selected: Option<Map>,
    name: Option<TextField>,
    confirmations: Vec<Confirmation>,
    description_scroll: f32,
}

impl Default for EditorMapsDialog {
    fn default() -> Self {
        let mut list = MapListDialog::new("@maps", true);
        list.footer_slots = 3;
        Self {
            list,
            steam: false,
            frame: DialogFrame::default(),
            selected: None,
            name: None,
            confirmations: Vec::new(),
            description_scroll: 0.0,
        }
    }
}

impl EditorMapsDialog {
    pub fn shown(&self) -> bool {
        self.list.shown
            || self.selected.is_some()
            || self.name.is_some()
            || !self.confirmations.is_empty()
    }
    pub fn show(&mut self) {
        self.list.show();
        self.frame.pressed = None;
    }
    pub fn hide(&mut self) {
        self.list.shown = false;
        self.close_map_info();
        self.name = None;
        self.confirmations.clear();
    }
    /// The host closes map information after scheduling beginEditMap, or after removeMap succeeds.
    pub fn close_map_info(&mut self) {
        self.selected = None;
        self.description_scroll = 0.0;
        self.frame.pressed = None;
    }
    /// UI.showTextInput invokes its confirmed callback before hiding this dialog.
    pub fn close_name_prompt(&mut self) {
        self.name = None;
        self.frame.pressed = None;
    }
    pub fn show_import_conflict(&mut self, source: PathBuf, conflict: Map, imported_name: String) {
        self.confirmations.push(Confirmation::Import {
            source,
            conflict,
            imported_name,
        });
        self.frame.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let changed = self.frame.width != width || self.frame.height != height;
        self.frame.resize(width, height, scale);
        self.list.resize(width, height, scale);
        // BaseDialog.onResize only invokes MapList.setup while this list is topmost.
        if changed
            && self.list.shown
            && self.selected.is_none()
            && self.name.is_none()
            && self.confirmations.is_empty()
            && !self.list.filters.shown
        {
            self.list.show();
        }
        if let Some(field) = &mut self.name {
            field.scale = scale;
        }
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.confirmations.is_empty() {
            return None;
        }
        self.name
            .as_ref()
            .filter(|field| field.focused())
            .map(TextField::instance_id)
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        if let Some(field) = &mut self.name {
            field.cancel_native_repeat(id);
        }
    }
    pub fn with_text_field<R>(
        &mut self,
        id: u64,
        f: impl FnOnce(&mut TextField) -> R,
    ) -> Option<R> {
        self.name
            .as_mut()
            .filter(|field| field.instance_id() == id)
            .map(f)
    }
    pub fn prepare_text_field(&mut self, style: TextFieldStyle, metrics: &impl TextMetrics) {
        let bounds = self.name_field_bounds();
        if let Some(field) = &mut self.name {
            field.style = style;
            field.set_bounds(bounds, metrics);
        }
    }
    fn name_field_bounds(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 200.0 * s,
            self.frame.height / 2.0 - 7.0 * s,
            400.0 * s,
            50.0 * s,
        )
    }
    fn name_button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 124.0 * s + index as f32 * 128.0 * s,
            self.frame.height / 2.0 - 80.0 * s,
            120.0 * s,
            54.0 * s,
        )
    }
    fn confirmation_button(&self, index: usize) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 202.0 * s + index as f32 * 204.0 * s,
            self.frame.height / 2.0 - 86.0 * s,
            200.0 * s,
            54.0 * s,
        )
    }
    fn map_size(&self) -> f32 {
        (if self.frame.height > self.frame.width {
            160.0
        } else {
            300.0
        }) * self.frame.scale
    }
    fn preview_bounds(&self) -> Bounds {
        let size = self.map_size();
        Bounds::new(
            self.frame.width / 2.0 - size,
            self.frame.height / 2.0 - size / 2.0 + 32.0 * self.frame.scale,
            size,
            size,
        )
    }
    fn description_bounds(&self) -> Bounds {
        let p = self.preview_bounds();
        Bounds::new(p.x + p.width, p.y, p.width, p.height)
    }
    fn map_button(&self, index: usize) -> Bounds {
        let p = self.preview_bounds();
        Bounds::new(
            p.x + index as f32 * p.width,
            p.y - 54.0 * self.frame.scale,
            p.width,
            54.0 * self.frame.scale,
        )
    }
    fn map_close_button(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            self.frame.width / 2.0 - 105.0 * s,
            8.0 * s,
            210.0 * s,
            64.0 * s,
        )
    }
    fn name_hit(&self) -> Option<usize> {
        self.frame.hits([
            (20, self.name_button(0), true),
            (
                21,
                self.name_button(1),
                !self.name.as_ref().unwrap().text_utf16().is_empty(),
            ),
        ])
    }
    fn map_hit(&self) -> Option<usize> {
        let map = self.selected.as_ref().unwrap();
        self.frame.hits([
            (10, self.map_button(0), true),
            (11, self.map_button(1), map.workshop || map.custom),
            (12, self.map_close_button(), true),
        ])
    }
    fn confirmation_hit(&self) -> Option<usize> {
        self.frame.hits([
            (30, self.confirmation_button(0), true),
            (31, self.confirmation_button(1), true),
        ])
    }
    fn footer_hit(&self) -> Option<usize> {
        self.frame.hits([
            (1, self.list.footer_button_bounds(1), true),
            (2, self.list.footer_button_bounds(2), true),
        ])
    }
    fn accept_name(&mut self) -> Result<Vec<EditorMapsCommand>, FromUtf16Error> {
        let text = self.name.as_ref().unwrap().text()?;
        Ok(vec![EditorMapsCommand::NewMap(text)])
    }
    fn accept_confirmation(&mut self) -> Vec<EditorMapsCommand> {
        match self.confirmations.pop().unwrap() {
            Confirmation::Delete(map) => vec![EditorMapsCommand::Delete(map.reference())],
            Confirmation::Import {
                source, conflict, ..
            } => vec![EditorMapsCommand::ConfirmImport {
                source,
                conflict: conflict.reference(),
            }],
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
    ) -> Result<Vec<EditorMapsCommand>, FromUtf16Error> {
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
            self.list.set_pointer([*x, *y]);
        }
        if !self.confirmations.is_empty() {
            match event {
                UiInput::KeyEscape => {
                    self.confirmations.pop();
                }
                UiInput::KeyEnter => return Ok(self.accept_confirmation()),
                UiInput::PointerDown => self.frame.pressed = self.confirmation_hit(),
                UiInput::PointerUp => {
                    let pressed = self.frame.pressed.take();
                    if pressed == self.confirmation_hit() {
                        match pressed {
                            Some(30) => {
                                self.confirmations.pop();
                            }
                            Some(31) => return Ok(self.accept_confirmation()),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            return Ok(Vec::new());
        }
        if self.name.is_some() {
            match event {
                UiInput::KeyEscape => {
                    self.name = None;
                    return Ok(Vec::new());
                }
                UiInput::KeyEnter
                | UiInput::KeyShiftEnter
                | UiInput::TextField(TextFieldInput::KeyDown {
                    key: TextFieldKey::Enter,
                    ..
                }) if !self.name.as_ref().unwrap().text_utf16().is_empty() => {
                    return self.accept_name();
                }
                UiInput::PointerDown => self.frame.pressed = self.name_hit(),
                UiInput::PointerUp => {
                    let pressed = self.frame.pressed.take();
                    if pressed == self.name_hit() {
                        match pressed {
                            Some(20) => {
                                self.name = None;
                                return Ok(Vec::new());
                            }
                            Some(21) => return self.accept_name(),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
            let response = self.name.as_mut().unwrap().input(&event, metrics);
            return Ok(response
                .commands
                .into_iter()
                .filter_map(|command| match command {
                    TextFieldCommand::Typed(_) => None,
                    TextFieldCommand::TraverseFocus { .. } => Some(EditorMapsCommand::TextField(
                        TextFieldCommand::OnscreenKeyboard(false),
                    )),
                    command => Some(EditorMapsCommand::TextField(command)),
                })
                .collect());
        }
        if self.selected.is_some() {
            match event {
                UiInput::KeyEscape => self.close_map_info(),
                UiInput::PointerDown => self.frame.pressed = self.map_hit(),
                UiInput::PointerUp => {
                    let pressed = self.frame.pressed.take();
                    if pressed == self.map_hit() {
                        match pressed {
                            Some(10) => {
                                return Ok(vec![EditorMapsCommand::Open(
                                    self.selected.as_ref().unwrap().file.clone(),
                                )]);
                            }
                            Some(11) => {
                                let map = self.selected.as_ref().unwrap();
                                if map.workshop && self.steam {
                                    return Ok(vec![EditorMapsCommand::ViewWorkshop(
                                        map.file.clone(),
                                    )]);
                                }
                                self.confirmations.push(Confirmation::Delete(map.clone()));
                            }
                            Some(12) => self.close_map_info(),
                            _ => {}
                        }
                    }
                }
                UiInput::Scroll { amount }
                    if self
                        .description_bounds()
                        .contains(self.frame.pointer[0], self.frame.pointer[1]) =>
                {
                    let max = (self.description_height(bundle, metrics)
                        - self.description_bounds().height)
                        .max(0.0);
                    self.description_scroll = (self.description_scroll
                        + amount * 40.0 * self.frame.scale)
                        .clamp(0.0, max);
                }
                _ => {}
            }
            return Ok(Vec::new());
        }
        if self.list.filters.shown {
            self.list.input(event);
            return Ok(Vec::new());
        }
        match event {
            UiInput::PointerDown => {
                self.frame.pressed = self.footer_hit();
                if self.frame.pressed.is_some() {
                    return Ok(Vec::new());
                }
            }
            UiInput::PointerUp if self.frame.pressed.is_some() => {
                let pressed = self.frame.pressed.take();
                if pressed == self.footer_hit() {
                    match pressed {
                        Some(1) => {
                            let mut field = TextField::default();
                            field.max_length = 32;
                            field.scale = self.frame.scale;
                            field.set_bounds(self.name_field_bounds(), metrics);
                            field.set_focused(true);
                            field.input(
                                &UiInput::PointerMoved {
                                    x: self.frame.pointer[0],
                                    y: self.frame.pointer[1],
                                },
                                metrics,
                            );
                            self.name = Some(field);
                        }
                        Some(2) => return Ok(vec![EditorMapsCommand::Import]),
                        _ => {}
                    }
                }
                return Ok(Vec::new());
            }
            _ => {}
        }
        if let Some(index) = self.list.input(event) {
            self.selected = Some(self.list.maps[index].clone());
            self.description_scroll = 0.0;
            self.frame.pressed = None;
        }
        Ok(Vec::new())
    }
    fn description_rows<'a>(&'a self, bundle: &'a Bundle) -> Vec<(&'a str, &'a str)> {
        let map = self.selected.as_ref().unwrap();
        let author = if !map.custom && map.tags.get("author").is_none_or(String::is_empty) {
            "Anuke"
        } else {
            map.author()
        };
        let mut rows = vec![
            (bundle.resolve("@editor.mapname"), map.name()),
            (bundle.resolve("@editor.author"), author),
        ];
        if map
            .tags
            .get("description")
            .is_some_and(|value| !value.is_empty())
        {
            rows.push((bundle.resolve("@editor.description"), map.description()));
        }
        rows
    }
    fn description_height(&self, bundle: &Bundle, metrics: &impl TextMetrics) -> f32 {
        let s = self.frame.scale;
        let width = self.description_bounds().width - 12.0 * s;
        12.0 * s
            + self
                .description_rows(bundle)
                .iter()
                .enumerate()
                .map(|(i, (_, value))| {
                    (if i == 0 { 2.0 } else { 12.0 }) * s
                        + metrics.line_height(FontKind::Default, s)
                        + metrics.wrapped_height(value, FontKind::Default, s, width)
                })
                .sum::<f32>()
    }
    fn panel(&self, list: &mut DrawList, styles: &Styles, bounds: Bounds, title: &str) {
        let s = self.frame.scale;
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
            .draw(list, bounds, s, 1.0);
        list.color = Pal::ACCENT;
        list.text(
            title,
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height - 28.0 * s,
            ],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
    }
    fn icon_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        id: usize,
        bounds: Bounds,
        text: &str,
        icon: &str,
        enabled: bool,
        metrics: &impl TextMetrics,
    ) {
        self.frame
            .button(list, bundle, styles, id, bounds, "", enabled);
        let s = self.frame.scale;
        let label = bundle.resolve(text);
        let text_width = metrics.width(label, FontKind::Default, s);
        let center_x = bounds.x + bounds.width / 2.0;
        let center_y = bounds.y + bounds.height / 2.0;
        list.color = if enabled { WHITE } else { rgba(0x808080ff) };
        crate::ui::icon_draw::centered_font(
            list,
            icon_code(icon).unwrap(),
            crate::ui::fonts::icon_font(icon),
            [center_x - text_width / 2.0 - 16.0 * s, center_y],
        );
        list.text(
            label,
            [center_x + 16.0 * s, center_y],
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
    ) {
        if self.list.shown {
            self.list.draw(list, bundle, styles);
            if !self.list.filters.shown {
                self.icon_button(
                    list,
                    bundle,
                    styles,
                    1,
                    self.list.footer_button_bounds(1),
                    "@editor.newmap",
                    "add",
                    true,
                    metrics,
                );
                self.icon_button(
                    list,
                    bundle,
                    styles,
                    2,
                    self.list.footer_button_bounds(2),
                    "@editor.importmap",
                    "upload",
                    true,
                    metrics,
                );
            }
        }
        if let Some(map) = &self.selected {
            self.frame
                .background(list, bundle, styles, "@editor.mapinfo");
            let preview = self.preview_bounds();
            // Map.safeTexture uses the content error texture until its preview has loaded.
            let (name, width, height) = match self.list.previews.get(&map.reference()) {
                Some(region) => (region.name.as_str(), region.width, region.height),
                None => ("error", 1.0, 1.0),
            };
            let fit = (preview.width / width).min(preview.height / height);
            list.color = WHITE;
            list.sprite(
                name,
                preview.x + preview.width / 2.0,
                preview.y + preview.height / 2.0,
                width * fit,
                height * fit,
                0.0,
            );
            list.color = rgba(0x454545ff);
            let [x, y] = [
                preview.x + (preview.width - width * fit) / 2.0,
                preview.y + (preview.height - height * fit) / 2.0,
            ];
            list.push(Primitive::Polyline {
                points: vec![
                    [x, y],
                    [x + width * fit, y],
                    [x + width * fit, y + height * fit],
                    [x, y + height * fit],
                ],
                stroke: 4.0 * self.frame.scale,
                closed: true,
            });
            let desc = self.description_bounds();
            list.color = rgba(0x000000ff);
            list.rect(desc.x, desc.y, desc.width, desc.height);
            list.push_clip(desc.rect());
            let s = self.frame.scale;
            let mut y = desc.y + desc.height - 6.0 * s + self.description_scroll;
            for (i, (label, value)) in self.description_rows(bundle).into_iter().enumerate() {
                if i != 0 {
                    y -= 10.0 * s;
                }
                list.color = rgba(0x7f7f7fff);
                list.text(
                    label,
                    [desc.x + 6.0 * s, y],
                    s,
                    0.0,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                y -= metrics.line_height(FontKind::Default, s) + 2.0 * s;
                list.color = WHITE;
                list.text_wrapped(
                    value,
                    [desc.x + 6.0 * s, y],
                    desc.width - 12.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                y -= metrics.wrapped_height(value, FontKind::Default, s, desc.width - 12.0 * s);
            }
            list.pop_clip();
            self.icon_button(
                list,
                bundle,
                styles,
                10,
                self.map_button(0),
                "@editor.openin",
                "export",
                true,
                metrics,
            );
            self.icon_button(
                list,
                bundle,
                styles,
                11,
                self.map_button(1),
                if map.workshop && self.steam {
                    "@view.workshop"
                } else {
                    "@delete"
                },
                if map.workshop && self.steam {
                    "link"
                } else {
                    "trash"
                },
                map.workshop || map.custom,
                metrics,
            );
            self.icon_button(
                list,
                bundle,
                styles,
                12,
                self.map_close_button(),
                "@back",
                "left",
                true,
                metrics,
            );
        }
        if self.name.is_some() {
            let s = self.frame.scale;
            let panel = Bounds::new(
                self.frame.width / 2.0 - 216.0 * s,
                self.frame.height / 2.0 - 96.0 * s,
                432.0 * s,
                230.0 * s,
            );
            self.panel(list, styles, panel, bundle.resolve("@editor.newmap"));
            list.color = Pal::ACCENT;
            list.rect(
                self.frame.width / 2.0 - 200.0 * s,
                self.frame.height / 2.0 + 87.0 * s,
                400.0 * s,
                4.0 * s,
            );
            list.color = WHITE;
            list.text(
                bundle.resolve("@editor.mapname"),
                [self.frame.width / 2.0, self.frame.height / 2.0 + 64.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            let bounds = self.name_field_bounds();
            let field = self.name.as_mut().unwrap();
            field.set_bounds(bounds, metrics);
            field.draw(list, metrics, 1.0);
            let enabled = !field.text_utf16().is_empty();
            self.frame.button(
                list,
                bundle,
                styles,
                20,
                self.name_button(0),
                "@cancel",
                true,
            );
            self.frame.button(
                list,
                bundle,
                styles,
                21,
                self.name_button(1),
                "@ok",
                enabled,
            );
        }
        for confirmation in &self.confirmations {
            let text = match confirmation {
                Confirmation::Delete(map) => bundle.format("map.delete", &[map.name()]),
                Confirmation::Import { imported_name, .. } => {
                    bundle.format("editor.overwrite.confirm", &[imported_name])
                }
            };
            let s = self.frame.scale;
            let panel = Bounds::new(
                self.frame.width / 2.0 - 264.0 * s,
                self.frame.height / 2.0 - 102.0 * s,
                528.0 * s,
                240.0 * s,
            );
            self.panel(list, styles, panel, bundle.resolve("@confirm"));
            list.color = WHITE;
            list.text_wrapped(
                text,
                [self.frame.width / 2.0, self.frame.height / 2.0 + 58.0 * s],
                500.0 * s,
                s,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
            self.icon_button(
                list,
                bundle,
                styles,
                30,
                self.confirmation_button(0),
                "@cancel",
                "cancel",
                true,
                metrics,
            );
            self.icon_button(
                list,
                bundle,
                styles,
                31,
                self.confirmation_button(1),
                "@ok",
                "ok",
                true,
                metrics,
            );
        }
        list.reset();
    }
}
