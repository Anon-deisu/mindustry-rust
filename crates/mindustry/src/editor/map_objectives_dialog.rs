// Source: core/src/mindustry/editor/MapObjectivesDialog.java
use super::{
    map_objective_fields::{MapObjectiveFieldEditor, ObjectiveFieldCommand},
    map_objectives_canvas::{CanvasCommand, MapObjectivesCanvas},
};
use crate::{
    arc::scene::ui::text_field::{TextFieldCommand, TextFieldInput, TextFieldKey},
    content::ContentRegistry,
    game::map_objectives::{MapObjective, MapObjectives, ObjectiveMembership, ObjectiveRef},
    graphics::draw::{DrawList, FontKind, align},
    ui::{
        Bundle, Styles, UiInput,
        dialogs::{database_context::DatabaseContext, network_widgets::DialogFrame},
        element::{Bounds, TextMetrics, WHITE, rgba},
        menu_builder::MenuAssetSource,
    },
    world::BlockStore,
};
use std::io;

#[derive(Clone, Debug, PartialEq)]
pub enum MapObjectivesCommand {
    Closed,
    Copy(String),
    PasteAll,
    PasteOne,
    EditLogic(String),
    Text(TextFieldCommand),
}
#[derive(Clone, Copy, PartialEq)]
enum Page {
    Canvas,
    Add,
    Menu,
    ConfirmClear,
}
#[derive(Clone, Copy, PartialEq)]
enum Hit {
    Back,
    Add,
    Menu,
    Copy,
    Paste,
    Clear,
    Confirm,
    Cancel,
    Type(usize),
    QueryCancel,
    QueryPlace,
}
const TYPES: [&str; 13] = [
    "Research",
    "Produce",
    "Item",
    "CoreItem",
    "BuildCount",
    "UnitCount",
    "DestroyUnits",
    "Timer",
    "DestroyBlock",
    "DestroyBlocks",
    "DestroyCore",
    "CommandMode",
    "Flag",
];

pub struct MapObjectivesDialog {
    pub shown: bool,
    pub canvas: MapObjectivesCanvas,
    pub fields: MapObjectiveFieldEditor,
    frame: DialogFrame,
    page: Page,
    pressed: Option<Hit>,
    field_target: Option<ObjectiveRef>,
    logic_target: Option<ObjectiveRef>,
    commit_target: Option<ObjectiveMembership>,
    clipboard_available: bool,
    mobile: bool,
    add_scroll: f32,
    add_scroll_drag: Option<(f32, f32)>,
}
impl Default for MapObjectivesDialog {
    fn default() -> Self {
        Self {
            shown: false,
            canvas: MapObjectivesCanvas::default(),
            fields: MapObjectiveFieldEditor::default(),
            frame: DialogFrame::default(),
            page: Page::Canvas,
            pressed: None,
            field_target: None,
            logic_target: None,
            commit_target: None,
            clipboard_available: false,
            mobile: false,
            add_scroll: 0.0,
            add_scroll_drag: None,
        }
    }
}
impl MapObjectivesDialog {
    pub(crate) fn child_dialog_shown(&self) -> bool {
        self.page != Page::Canvas
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        self.add_scroll_drag = None;
        self.add_scroll = self.add_scroll.clamp(0.0, self.max_add_scroll());
        self.canvas.resize(width, height, scale);
        self.fields.resize(width, height, scale);
    }
    pub fn set_mobile(&mut self, mobile: bool) {
        self.mobile = mobile;
        self.canvas.set_mobile(mobile);
    }
    pub fn show(&mut self, objectives: &MapObjectives) {
        // Seq.set copies membership, never the MapObjective bodies.
        self.canvas.rebuild(objectives.all().to_vec());
        self.commit_target = Some(objectives.membership());
        self.field_target = None;
        self.logic_target = None;
        self.fields.shown = false;
        self.page = Page::Canvas;
        self.pressed = None;
        self.shown = true;
    }
    pub fn set_clipboard_available(&mut self, text: Option<&str>) {
        self.clipboard_available = text.is_some_and(|text| text.starts_with('['));
    }
    pub fn commit_hidden(&mut self) {
        self.commit_target
            .take()
            .unwrap()
            .set_all(self.canvas.objectives.clone());
        self.field_target = None;
        self.logic_target = None;
        self.fields.shown = false;
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if self.shown && self.fields.shown {
            self.fields.focused_text_field_id()
        } else {
            None
        }
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.fields.cancel_native_repeat(id);
    }
    pub fn editing_logic(&self) -> bool {
        self.logic_target.is_some()
    }
    pub fn accepts_shortcuts(&self) -> bool {
        self.shown && !self.fields.shown && self.page == Page::Canvas
    }
    pub fn finish_logic(&mut self, code: Option<String>) {
        let target = self.logic_target.take().unwrap();
        if let Some(code) = code {
            self.fields.accept_logic(&mut target.borrow_mut(), code);
        }
    }
    pub fn receive_clipboard_all(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        world: &crate::core::World,
    ) -> io::Result<()> {
        self.page = Page::Canvas;
        let value = crate::io::json_reader::parse(text).map_err(io::Error::other)?;
        let objectives = MapObjectives::from_json(&value, registry).map_err(io::Error::other)?;
        objectives.bind_texture_buildings(world);
        self.canvas.rebuild(objectives.into_all());
        Ok(())
    }
    pub fn receive_clipboard_one(
        &mut self,
        text: &str,
        registry: &ContentRegistry,
        world: &crate::core::World,
    ) -> io::Result<()> {
        let value = crate::io::json_reader::parse(text).map_err(io::Error::other)?;
        if let Some(mut objective) =
            MapObjective::from_clipboard_json(&value, registry).map_err(io::Error::other)?
        {
            for marker in &mut objective.markers {
                marker.bind_texture_building(world);
            }
            self.canvas.paste_at_pointer(ObjectiveRef::new(objective));
        }
        Ok(())
    }
    fn add_pane(&self) -> Bounds {
        let s = self.frame.scale;
        let width = (599.0 * s).min((self.frame.width - 40.0 * s).max(0.0));
        let height = (TYPES.len().div_ceil(3) as f32 * 56.0 * s)
            .min((self.frame.height - 150.0 * s).max(0.0));
        Bounds::new(
            (self.frame.width - width) / 2.0,
            80.0 * s + (self.frame.height - 150.0 * s - height) / 2.0,
            width,
            height,
        )
    }
    fn max_add_scroll(&self) -> f32 {
        (TYPES.len().div_ceil(3) as f32 * 56.0 * self.frame.scale - self.add_pane().height).max(0.0)
    }
    fn add_scrollbar(&self) -> Option<(Bounds, Bounds)> {
        let pane = self.add_pane();
        let content = TYPES.len().div_ceil(3) as f32 * 56.0 * self.frame.scale;
        if content <= pane.height {
            return None;
        }
        let track = Bounds::new(
            pane.x + pane.width - 8.0 * self.frame.scale,
            pane.y,
            8.0 * self.frame.scale,
            pane.height,
        );
        let length = pane.height * pane.height / content;
        let offset = self.add_scroll / content * pane.height;
        Some((
            track,
            Bounds::new(
                track.x,
                pane.y + pane.height - length - offset,
                track.width,
                length,
            ),
        ))
    }
    fn menu_bounds(&self) -> Bounds {
        self.frame.center(312.0, 354.0)
    }
    fn menu_buttons(&self) -> Vec<(Hit, Bounds, &'static str, bool)> {
        let s = self.frame.scale;
        let panel = self.menu_bounds();
        let mut buttons = Vec::new();
        for (i, (hit, text, enabled)) in [
            (
                Hit::Copy,
                "@copy.clipboard",
                !self.canvas.objectives.is_empty(),
            ),
            (Hit::Paste, "@load.clipboard", self.clipboard_available),
            (Hit::Clear, "@clear", true),
        ]
        .into_iter()
        .enumerate()
        {
            buttons.push((
                hit,
                Bounds::new(
                    panel.x + (panel.width - 280.0 * s) / 2.0,
                    panel.y + panel.height - 60.0 * s - (i + 1) as f32 * 68.0 * s,
                    280.0 * s,
                    64.0 * s,
                ),
                text,
                enabled,
            ));
        }
        buttons.push((
            Hit::Cancel,
            Bounds::new(
                panel.x + (panel.width - 210.0 * s) / 2.0,
                panel.y + 8.0 * s,
                210.0 * s,
                64.0 * s,
            ),
            "@back",
            true,
        ));
        buttons
    }
    fn confirmation_bounds(&self) -> Bounds {
        self.frame
            .center(if self.mobile { 424.0 } else { 524.0 }, 210.0)
    }
    fn buttons(&self) -> Vec<(Hit, Bounds, &'static str, bool)> {
        let s = self.frame.scale;
        let mut buttons = Vec::new();
        match self.page {
            Page::Canvas => {
                let mut entries = vec![
                    (Hit::Back, "@back"),
                    (Hit::Add, "@add"),
                    (Hit::Menu, "@edit.menu"),
                ];
                if self.mobile && self.canvas.is_querying() {
                    entries.extend([(Hit::QueryCancel, "@cancel"), (Hit::QueryPlace, "@ok")]);
                }
                let total = entries.len() as f32 * 164.0 * s;
                for (i, (hit, text)) in entries.into_iter().enumerate() {
                    buttons.push((
                        hit,
                        Bounds::new(
                            (self.frame.width - total) / 2.0 + i as f32 * 164.0 * s,
                            5.0 * s,
                            160.0 * s,
                            64.0 * s,
                        ),
                        text,
                        true,
                    ));
                }
            }
            Page::Add => {
                let pane = self.add_pane();
                for i in 0..TYPES.len() {
                    buttons.push((
                        Hit::Type(i),
                        Bounds::new(
                            pane.x + (i % 3) as f32 * 195.0 * s,
                            pane.y + pane.height + self.add_scroll - (i / 3 + 1) as f32 * 56.0 * s,
                            195.0 * s,
                            56.0 * s,
                        ),
                        TYPES[i],
                        true,
                    ));
                }
                buttons.push((Hit::Cancel, self.frame.footer(0, 1), "@back", true));
            }
            Page::Menu => return self.menu_buttons(),
            Page::ConfirmClear => {
                let panel = self.confirmation_bounds();
                let left = (self.frame.width - 408.0 * s) / 2.0;
                buttons.push((
                    Hit::Cancel,
                    Bounds::new(left + 2.0 * s, panel.y + 10.0 * s, 200.0 * s, 54.0 * s),
                    "@cancel",
                    true,
                ));
                buttons.push((
                    Hit::Confirm,
                    Bounds::new(left + 206.0 * s, panel.y + 10.0 * s, 200.0 * s, 54.0 * s),
                    "@ok",
                    true,
                ));
            }
        }
        buttons
    }
    fn draw_panel(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        bounds: Bounds,
        title: &str,
    ) {
        styles
            .get("defaultDialog")
            .drawable("stageBackground")
            .unwrap()
            .draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                self.frame.scale,
                1.0,
            );
        styles
            .get("defaultDialog")
            .drawable("background")
            .unwrap()
            .draw(list, bounds, self.frame.scale, 1.0);
        let s = self.frame.scale;
        list.color = styles.get("defaultDialog").color("titleFontColor").unwrap();
        list.text(
            bundle.resolve(title),
            [
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height - 28.0 * s,
            ],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            bounds.x + 4.0 * s,
            bounds.y + bounds.height - 49.0 * s,
            bounds.width - 8.0 * s,
            3.0 * s,
        );
    }
    fn draw_button(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        hit: Hit,
        bounds: Bounds,
        text: &str,
        enabled: bool,
        active: bool,
    ) {
        use crate::ui::fonts::{icon_code, icon_font};
        let style_name = match hit {
            Hit::Type(_) => "flatt",
            Hit::Copy | Hit::Paste | Hit::Clear => "cleart",
            _ => "defaultt",
        };
        let style = styles.get(style_name);
        // TextButton only substitutes disabledDrawable when the style defines it.
        let state = if !enabled && style.drawable("disabled").is_some() {
            "disabled"
        } else if active && self.pressed == Some(hit) {
            "down"
        } else if active && bounds.contains(self.frame.pointer[0], self.frame.pointer[1]) {
            "over"
        } else {
            "up"
        };
        style
            .drawable(state)
            .unwrap()
            .draw(list, bounds, self.frame.scale, 1.0);
        list.color = style
            .color(if enabled {
                "fontColor"
            } else {
                "disabledFontColor"
            })
            .unwrap();
        let caption = if let Hit::Type(index) = hit {
            let key = format!("objective.{}.name", TYPES[index].to_lowercase());
            bundle.get(&key).unwrap_or(TYPES[index]).to_owned()
        } else {
            bundle.resolve(text).to_owned()
        };
        let s = self.frame.scale;
        if matches!(hit, Hit::Type(_)) {
            list.text(
                caption,
                [bounds.x + 5.0 * s, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        } else {
            let icon = match hit {
                Hit::Back => "left",
                Hit::Add => "add",
                Hit::Menu => "edit",
                Hit::Copy => "copy",
                Hit::Paste => "download",
                Hit::Clear => "none",
                Hit::Confirm | Hit::QueryPlace => "ok",
                Hit::QueryCancel => "cancel",
                Hit::Cancel if self.page == Page::ConfirmClear && active => "cancel",
                Hit::Cancel => "left",
                Hit::Type(_) => unreachable!(),
            };
            let code = icon_code(icon).unwrap();
            let font = icon_font(icon);
            let icon_size = assets.glyph_min_size(code, font);
            let margin = if style_name == "cleart" {
                12.0 * s
            } else {
                0.0
            };
            let label_width = metrics.width(&caption, FontKind::Default, s);
            let group_width = icon_size + label_width;
            let x = bounds.x + margin + (bounds.width - margin - group_width) / 2.0;
            list.glyph_drawable(
                code,
                font,
                [
                    x,
                    bounds.y + (bounds.height - icon_size) / 2.0,
                    icon_size,
                    icon_size,
                ],
            );
            list.text(
                caption,
                [x + icon_size, bounds.y + bounds.height / 2.0],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
        }
    }
    fn draw_menu_panel(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        active: bool,
    ) {
        let panel = self.menu_bounds();
        self.draw_panel(list, bundle, styles, panel, "@edit.menu");
        let s = self.frame.scale;
        list.color = WHITE;
        list.nine_patch(
            "button",
            [
                panel.x + (panel.width - 284.0 * s) / 2.0,
                panel.y + 88.0 * s,
                284.0 * s,
                204.0 * s,
            ],
            s,
        );
        for (hit, bounds, text, enabled) in self.menu_buttons() {
            self.draw_button(
                list, bundle, styles, metrics, assets, hit, bounds, text, enabled, active,
            );
        }
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
        context: &DatabaseContext<'_>,
        delta: f32,
        time: f32,
    ) {
        if !self.shown {
            return;
        }
        list.color = rgba(0x00000080);
        list.rect(0.0, 0.0, self.frame.width, self.frame.height);
        self.canvas.draw(list, bundle, styles, metrics, delta, time);
        let s = self.frame.scale;
        list.color = styles.get("defaultDialog").color("titleFontColor").unwrap();
        list.text(
            bundle.resolve("@editor.objectives"),
            [self.frame.width / 2.0, self.frame.height - 30.0 * s],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            7.0 * s,
            self.frame.height - 54.0 * s,
            self.frame.width - 14.0 * s,
            3.0 * s,
        );
        match self.page {
            Page::Canvas => {
                for (hit, bounds, text, enabled) in self.buttons() {
                    self.draw_button(
                        list, bundle, styles, metrics, assets, hit, bounds, text, enabled, true,
                    );
                }
            }
            Page::Add => {
                self.add_scroll = self.add_scroll.clamp(0.0, self.max_add_scroll());
                self.draw_panel(
                    list,
                    bundle,
                    styles,
                    Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                    "@add",
                );
                let pane = self.add_pane();
                list.color = WHITE;
                list.nine_patch("button", pane.rect(), s);
                list.push_clip(pane.rect());
                for (hit, bounds, text, enabled) in self
                    .buttons()
                    .into_iter()
                    .filter(|(hit, _, _, _)| matches!(hit, Hit::Type(_)))
                {
                    self.draw_button(
                        list,
                        bundle,
                        styles,
                        metrics,
                        assets,
                        hit,
                        bounds,
                        text,
                        enabled,
                        pane.contains(self.frame.pointer[0], self.frame.pointer[1]),
                    );
                }
                list.pop_clip();
                if let Some((track, knob)) = self.add_scrollbar() {
                    styles
                        .get("defaultPane")
                        .drawable("vScroll")
                        .unwrap()
                        .draw(list, track, s, 1.0);
                    styles
                        .get("defaultPane")
                        .drawable("vScrollKnob")
                        .unwrap()
                        .draw(list, knob, s, 1.0);
                }
                let (hit, bounds, text, enabled) = self.buttons().pop().unwrap();
                self.draw_button(
                    list, bundle, styles, metrics, assets, hit, bounds, text, enabled, true,
                );
            }
            Page::Menu => self.draw_menu_panel(list, bundle, styles, metrics, assets, true),
            Page::ConfirmClear => {
                self.draw_menu_panel(list, bundle, styles, metrics, assets, false);
                let panel = self.confirmation_bounds();
                self.draw_panel(list, bundle, styles, panel, "@confirm");
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve("@settings.clear.confirm"),
                    [panel.x + panel.width / 2.0, panel.y + panel.height / 2.0],
                    (panel.width - 16.0 * s).max(0.0),
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
                for (hit, bounds, text, enabled) in self.buttons() {
                    self.draw_button(
                        list, bundle, styles, metrics, assets, hit, bounds, text, enabled, true,
                    );
                }
            }
        }
        if self.fields.shown {
            let target = self.field_target.as_ref().unwrap();
            self.fields.draw(
                list,
                &target.borrow(),
                bundle,
                styles,
                metrics,
                assets,
                context,
            );
        }
        list.reset();
    }
    pub fn input(
        &mut self,
        event: UiInput,
        bundle: &Bundle,
        metrics: &impl TextMetrics,
        context: &DatabaseContext<'_>,
    ) -> io::Result<Vec<MapObjectivesCommand>> {
        if self.fields.shown {
            let target = self.field_target.as_ref().unwrap().clone();
            let commands =
                self.fields
                    .input(event, &mut target.borrow_mut(), bundle, metrics, context);
            let mut out = Vec::new();
            for command in commands {
                out.push(match command {
                    ObjectiveFieldCommand::Text(command) => MapObjectivesCommand::Text(command),
                    ObjectiveFieldCommand::EditLogic(code) => {
                        self.logic_target = Some(target.clone());
                        MapObjectivesCommand::EditLogic(code)
                    }
                });
            }
            return Ok(out);
        }
        if let UiInput::PointerMoved { x, y } = event {
            self.frame.pointer = [x, y];
        }
        if self.page != Page::Add {
            self.add_scroll_drag = None;
        }
        if let Some((start_y, start_scroll)) = self.add_scroll_drag {
            match event {
                UiInput::PointerMoved { y, .. } => {
                    let (track, knob) = self.add_scrollbar().unwrap();
                    self.add_scroll = (start_scroll
                        + (start_y - y) / (track.height - knob.height) * self.max_add_scroll())
                    .clamp(0.0, self.max_add_scroll());
                    return Ok(Vec::new());
                }
                UiInput::PointerUp => {
                    self.add_scroll_drag = None;
                    return Ok(Vec::new());
                }
                _ => {}
            }
        }
        if self.page == Page::Add && event == UiInput::PointerDown {
            if let Some((track, knob)) = self.add_scrollbar() {
                if track.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                    if knob.contains(self.frame.pointer[0], self.frame.pointer[1]) {
                        self.add_scroll_drag = Some((self.frame.pointer[1], self.add_scroll));
                    } else {
                        let step = if self.frame.pointer[1] < knob.y {
                            track.height
                        } else {
                            -track.height
                        };
                        self.add_scroll =
                            (self.add_scroll + step).clamp(0.0, self.max_add_scroll());
                    }
                    self.pressed = None;
                    return Ok(Vec::new());
                }
            }
        }
        if let UiInput::Scroll { amount } = &event {
            if self.page == Page::Add
                && self
                    .add_pane()
                    .contains(self.frame.pointer[0], self.frame.pointer[1])
            {
                self.add_scroll = (self.add_scroll + amount * 40.0 * self.frame.scale)
                    .clamp(0.0, self.max_add_scroll());
                return Ok(Vec::new());
            }
        }
        if let UiInput::TextField(TextFieldInput::KeyDown { key, modifiers }) = &event {
            if self.page == Page::Canvas && (modifiers.control || modifiers.command) {
                match key {
                    TextFieldKey::C => {
                        if let Some(index) = self.canvas.copy_target() {
                            let json = self.canvas.objectives[index]
                                .borrow()
                                .to_clipboard_json(context.registry, &context.logic.world.blocks)
                                .map_err(io::Error::other)?;
                            return Ok(vec![MapObjectivesCommand::Copy(json.to_string())]);
                        }
                        return Ok(Vec::new());
                    }
                    TextFieldKey::V => return Ok(vec![MapObjectivesCommand::PasteOne]),
                    _ => {}
                }
            }
        }
        if event == UiInput::KeyEscape {
            if self.page != Page::Canvas {
                self.page = if self.page == Page::ConfirmClear {
                    Page::Menu
                } else {
                    Page::Canvas
                };
                return Ok(Vec::new());
            }
            self.shown = false;
            return Ok(vec![MapObjectivesCommand::Closed]);
        }
        if event == UiInput::KeyEnter && self.page == Page::ConfirmClear {
            return self.activate(Hit::Confirm, context.registry, &context.logic.world.blocks);
        }
        let hit = self
            .buttons()
            .into_iter()
            .find(|(hit, r, _, enabled)| {
                *enabled
                    && r.contains(self.frame.pointer[0], self.frame.pointer[1])
                    && (!matches!(hit, Hit::Type(_))
                        || self
                            .add_pane()
                            .contains(self.frame.pointer[0], self.frame.pointer[1]))
            })
            .map(|(hit, _, _, _)| hit);
        match event {
            UiInput::PointerDown if hit.is_some() => {
                self.pressed = hit;
                return Ok(Vec::new());
            }
            UiInput::PointerUp if self.pressed.is_some() => {
                let pressed = self.pressed.take();
                if hit == pressed {
                    return self.activate(
                        hit.unwrap(),
                        context.registry,
                        &context.logic.world.blocks,
                    );
                }
                return Ok(Vec::new());
            }
            _ => {}
        }
        if self.page == Page::Canvas {
            self.canvas.layout(bundle, metrics);
            if let Some(command) = self.canvas.input(event) {
                match command {
                    CanvasCommand::Edit(target) => {
                        self.fields.show(&target.borrow(), metrics);
                        self.field_target = Some(target);
                    }
                    CanvasCommand::Delete(index) => self.canvas.delete(index),
                }
            }
        }
        Ok(Vec::new())
    }
    fn activate(
        &mut self,
        hit: Hit,
        registry: &ContentRegistry,
        blocks: &BlockStore,
    ) -> io::Result<Vec<MapObjectivesCommand>> {
        Ok(match hit {
            Hit::Back => {
                self.shown = false;
                vec![MapObjectivesCommand::Closed]
            }
            Hit::Add => {
                self.add_scroll = 0.;
                self.page = Page::Add;
                Vec::new()
            }
            Hit::Menu => {
                self.page = Page::Menu;
                Vec::new()
            }
            Hit::Copy => {
                let json = MapObjectives::from_refs(self.canvas.objectives.clone())
                    .to_json(registry, blocks)
                    .map_err(io::Error::other)?;
                self.page = Page::Canvas;
                vec![MapObjectivesCommand::Copy(json.to_string())]
            }
            Hit::Paste => vec![MapObjectivesCommand::PasteAll],
            Hit::Clear => {
                self.page = Page::ConfirmClear;
                Vec::new()
            }
            Hit::Cancel => {
                self.page = if self.page == Page::ConfirmClear {
                    Page::Menu
                } else {
                    Page::Canvas
                };
                Vec::new()
            }
            Hit::Confirm => {
                self.canvas.rebuild(Vec::new());
                self.page = Page::Canvas;
                Vec::new()
            }
            Hit::Type(index) => {
                let mut objectives = MapObjectives::from_json(
                    &serde_json::json!([{"class":TYPES[index]}]),
                    registry,
                )
                .map_err(io::Error::other)?
                .into_all();
                self.canvas.query(objectives.remove(0));
                self.page = Page::Canvas;
                Vec::new()
            }
            Hit::QueryCancel => {
                self.canvas.stop_query();
                Vec::new()
            }
            Hit::QueryPlace => {
                self.canvas.place_query();
                Vec::new()
            }
        })
    }
}
