// Source: core/src/mindustry/editor/MapEditorDialog.java
use super::{
    Bounds, Bundle, DrawList, EditorTool, Hit, MapEditor, MapEditorDialog, Styles, TextMetrics,
};
use crate::{
    arc::{graphics::Color, math::Mat, util::Time},
    game::Team,
    graphics::{
        Pal,
        draw::{FontKind, align},
    },
    ui::{dialogs::network_widgets::DialogFrame, fonts::icon_code, icon_draw},
};

impl MapEditorDialog {
    fn cell(&self) -> f32 {
        if self.mobile {
            50.0 * self.scale
        } else {
            58.0 * self.scale
        }
    }

    pub(super) fn toolbar_width(&self) -> f32 {
        self.cell() * 3.0 + 3.0 * self.scale
    }

    pub(super) fn mode_for(&self, tool: EditorTool) -> i32 {
        if tool == self.tool {
            self.mode
        } else {
            self.tool_modes[tool as usize]
        }
    }

    pub(super) fn set_mode(&mut self, tool: EditorTool, mode: i32) {
        self.tool_modes[tool as usize] = mode;
        if self.tool == tool {
            self.mode = mode;
        }
    }

    pub(super) fn select_tool(&mut self, tool: EditorTool) {
        self.tool_modes[self.tool as usize] = self.mode;
        self.tool = tool;
        self.mode = self.tool_modes[tool as usize];
    }

    pub(super) fn click_tool(&mut self, tool: EditorTool) {
        self.select_tool(tool);
        self.mode_menu = None;
        if self.mobile && !tool.modes().is_empty() {
            let now = Time::nanos();
            if self
                .last_tool_click
                .is_some_and(|(last, time)| last == tool && now - time <= 400_000_000)
            {
                self.mode_menu = Some(tool);
            }
            self.last_tool_click = Some((tool, now));
        }
    }

    fn brush_bounds(&self) -> Bounds {
        let s = self.scale;
        Bounds::new(
            11.5 * s,
            self.height - self.cell() * 6.0 - 47.0 * s,
            self.cell() * 3.0 - 20.0 * s,
            40.0 * s,
        )
    }

    pub(super) fn drag_brush(&mut self, x: f32) {
        let slider = self.brush_bounds();
        let knob = 29.0 * self.scale;
        let progress = ((x - slider.x - knob / 2.0) / (slider.width - knob)).clamp(0.0, 1.0);
        let index = (progress * (MapEditor::BRUSH_SIZES.len() - 1) as f32).round() as usize;
        self.editor.brush_size = MapEditor::BRUSH_SIZES[index];
    }

    fn toolbar_buttons(&self) -> Vec<(Hit, Bounds)> {
        let s = self.scale;
        let size = self.cell();
        let width = self.toolbar_width();
        let mut buttons = Vec::new();
        let mut menu_anchor = None;
        for (index, hit) in [
            Hit::Menu,
            Hit::Grid,
            Hit::Tool(EditorTool::Zoom),
            Hit::Undo,
            Hit::Redo,
            Hit::Tool(EditorTool::Pick),
            Hit::Tool(EditorTool::Line),
            Hit::Tool(EditorTool::Pencil),
            Hit::Tool(EditorTool::Eraser),
            Hit::Tool(EditorTool::Fill),
            Hit::Tool(EditorTool::Spray),
            Hit::Rotate,
        ]
        .into_iter()
        .enumerate()
        {
            let bounds = Bounds::new(
                1.5 * s + (index % 3) as f32 * size,
                self.height - (index / 3 + 1) as f32 * size,
                size,
                size,
            );
            if let Hit::Tool(tool) = hit {
                if self.mode_menu == Some(tool) {
                    menu_anchor = Some((tool, bounds));
                }
            }
            buttons.push((hit, bounds));
        }
        for team in Team::base_teams() {
            let index = team.id as usize;
            buttons.push((
                Hit::Team(team.id),
                Bounds::new(
                    1.5 * s + (index % 3) as f32 * size,
                    self.height - (index / 3 + 5) as f32 * size - 4.0 * s,
                    size,
                    size,
                ),
            ));
        }
        let slider = self.brush_bounds();
        buttons.push((Hit::Brush, slider));
        for (index, hit) in [Hit::Buildings, Hit::Terrain, Hit::Floor]
            .into_iter()
            .enumerate()
        {
            buttons.push((
                hit,
                Bounds::new(
                    2.0 * s,
                    slider.y - (42.0 + index as f32 * 36.0) * s,
                    width - 4.0 * s,
                    32.0 * s,
                ),
            ));
        }
        if !self.mobile {
            buttons.push((
                Hit::Center,
                Bounds::new(0.0, slider.y - 166.0 * s, width, 48.0 * s),
            ));
        }
        if let Some((tool, anchor)) = menu_anchor {
            for index in 0..tool.modes().len() {
                buttons.push((
                    Hit::Mode(tool, index as i32),
                    Bounds::new(
                        anchor.x,
                        anchor.y - (index + 1) as f32 * 70.0 * s,
                        300.0 * s,
                        70.0 * s,
                    ),
                ));
            }
        }
        buttons
    }

    fn menu_buttons(&self) -> Vec<(Hit, Bounds, &'static str, &'static str)> {
        let s = self.scale;
        let x = self.width / 2.0;
        let y = self.height / 2.0;
        if self.confirming_exit {
            return vec![
                (
                    Hit::CancelExit,
                    Bounds::new(x - 202.0 * s, y - 86.0 * s, 200.0 * s, 54.0 * s),
                    "@cancel",
                    "cancel",
                ),
                (
                    Hit::ConfirmExit,
                    Bounds::new(x + 2.0 * s, y - 86.0 * s, 200.0 * s, 54.0 * s),
                    "@ok",
                    "ok",
                ),
            ];
        }
        let mut rows = Vec::new();
        let workshop_offset = if self.steam_player_name.is_some() { 32.5 * s } else { 0.0 };
        for (slot, (hit, label, icon)) in [
            (Hit::Save, "@editor.savemap", "save"),
            (Hit::Info, "@editor.mapinfo", "pencil"),
            (Hit::Generate, "@editor.generate", "terrain"),
            (Hit::Resize, "@editor.resize", "resize"),
            (Hit::Import, "@editor.import", "download"),
            (Hit::Export, "@editor.export", "upload"),
            (Hit::EditInGame, "@editor.ingame", "right"),
            (Hit::Playtest, "@editor.playtest", "play"),
        ]
        .into_iter()
        .enumerate()
        {
            rows.push((
                hit,
                Bounds::new(
                    x - 185.0 * s + (slot % 2) as f32 * 190.0 * s,
                    y + workshop_offset + 160.0 * s - (slot / 2) as f32 * 65.0 * s,
                    180.0 * s,
                    60.0 * s,
                ),
                label,
                icon,
            ));
        }
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        if let Some(player_name) = &self.steam_player_name {
            let tags = &self.editor.tags;
            let label = if !tags.contains_key("steamid") {
                "@editor.publish.workshop"
            } else if tags.get("author").map_or("", String::as_str) == player_name {
                "@workshop.listing"
            } else {
                "@view.workshop"
            };
            rows.push((
                Hit::PublishWorkshop,
                Bounds::new(x - 185.0 * s, y + workshop_offset - 100.0 * s, 370.0 * s, 60.0 * s),
                label,
                "link",
            ));
        }
        let y = y - workshop_offset;
        rows.push((
            Hit::SectorGenerate,
            Bounds::new(x - 185.0 * s, y - 100.0 * s, 370.0 * s, 60.0 * s),
            "@editor.sectorgenerate",
            "terrain",
        ));
        rows.push((
            Hit::Exit,
            Bounds::new(x - 185.0 * s, y - 165.0 * s, 370.0 * s, 60.0 * s),
            "@quit",
            "exit",
        ));
        rows.push((
            Hit::Back,
            Bounds::new(x - 105.0 * s, y - 235.0 * s, 210.0 * s, 64.0 * s),
            "@back",
            "left",
        ));
        rows
    }

    pub(super) fn hit(&self) -> Option<Hit> {
        let [x, y] = self.pointer;
        if self.menu_shown || self.confirming_exit {
            self.menu_buttons()
                .into_iter()
                .find(|(_, b, ..)| b.contains(x, y))
                .map(|row| row.0)
        } else {
            self.toolbar_buttons()
                .into_iter()
                .rev()
                .find(|(_, b)| b.contains(x, y))
                .map(|row| row.0)
        }
    }

    fn state(&self, hit: &Hit, bounds: Bounds, checked: bool) -> &'static str {
        if self.pressed.as_ref() == Some(hit) {
            "down"
        } else if checked {
            "checked"
        } else if bounds.contains(self.pointer[0], self.pointer[1]) {
            "over"
        } else {
            "up"
        }
    }

    fn draw_icon_text(
        &self,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        b: Bounds,
        label: &str,
        icon: &str,
    ) {
        let s = self.scale;
        let glyph_space = 40.0 * s;
        let text_width = metrics.width(label, FontKind::Default, s);
        let text_scale = if text_width + glyph_space > b.width - 8.0 * s {
            s * (b.width - glyph_space - 8.0 * s) / text_width
        } else {
            s
        };
        let x = b.x + (b.width - glyph_space - text_width * text_scale / s) / 2.0;
        let y = b.y + b.height / 2.0;
        list.color = Color::WHITE;
        icon_draw::centered(list, icon_code(icon).unwrap(), [x + 16.0 * s, y]);
        list.text(
            label,
            [x + glyph_space, y],
            text_scale,
            0.0,
            align::LEFT,
            FontKind::Default,
        );
    }

    pub(super) fn draw_toolbar(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
    ) {
        let s = self.scale;
        let frame = DialogFrame {
            width: self.width,
            height: self.height,
            scale: s,
            pointer: self.pointer,
            pressed: None,
        };
        list.color = Pal::GRAY;
        list.rect(
            0.0,
            self.height - self.cell() * 4.0 - 4.0 * s,
            self.toolbar_width(),
            4.0 * s,
        );
        for (hit, b) in self.toolbar_buttons() {
            let cx = b.x + b.width / 2.0;
            let cy = b.y + b.height / 2.0;
            match hit {
                Hit::Team(team) => {
                    let state = self.state(&hit, b, self.editor.draw_team == team);
                    styles
                        .get("clearNoneTogglei")
                        .drawable(state)
                        .unwrap()
                        .draw(list, b, s, 1.0);
                    list.color = Team::get(team as i32).color;
                    list.rect(
                        b.x + 4.0 * s,
                        b.y + 4.0 * s,
                        b.width - 8.0 * s,
                        b.height - 8.0 * s,
                    );
                }
                Hit::Brush => {
                    list.color = Color::WHITE;
                    list.nine_patch(
                        "underline",
                        [
                            0.0,
                            b.y - 6.0 * s,
                            self.toolbar_width(),
                            b.height + 10.0 * s,
                        ],
                        s,
                    );
                    let style = styles.get("defaultSlider");
                    style.drawable("background").unwrap().draw(list, b, s, 1.0);
                    let knob = if self.pressed == Some(Hit::Brush) {
                        "knobDown"
                    } else if b.contains(self.pointer[0], self.pointer[1]) {
                        "knobOver"
                    } else {
                        "knob"
                    };
                    let index = MapEditor::BRUSH_SIZES
                        .iter()
                        .position(|size| *size == self.editor.brush_size)
                        .unwrap();
                    let progress = index as f32 / (MapEditor::BRUSH_SIZES.len() - 1) as f32;
                    let w = 29.0 * s;
                    style.drawable(knob).unwrap().draw(
                        list,
                        Bounds::new(b.x + progress * (b.width - w), b.y, w, b.height),
                        s,
                        1.0,
                    );
                    list.color = Color::WHITE;
                    list.text(
                        bundle.resolve("@editor.brush"),
                        [cx, cy],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
                Hit::Buildings | Hit::Terrain | Hit::Floor => {
                    let (label, checked) = match hit {
                        Hit::Buildings => ("@editor.showblocks", self.editor.show_buildings),
                        Hit::Terrain => ("@editor.showterrain", self.editor.show_terrain),
                        _ => ("@editor.showfloor", self.editor.show_floor),
                    };
                    frame.checkbox(list, bundle, styles, b, label, checked, true);
                }
                Hit::Center => {
                    styles
                        .get("flatt")
                        .drawable(self.state(&hit, b, false))
                        .unwrap()
                        .draw(list, b, s, 1.0);
                    self.draw_icon_text(list, metrics, b, bundle.resolve("@editor.center"), "move");
                }
                Hit::Mode(tool, mode) => {
                    let state = self.state(&hit, b, self.mode_for(tool) == mode);
                    styles
                        .get("flatTogglet")
                        .drawable(state)
                        .unwrap()
                        .draw(list, b, s, 1.0);
                    let key = format!("@toolmode.{}", tool.modes()[mode as usize]);
                    list.color = Color::WHITE;
                    list.text(
                        bundle.resolve(&key),
                        [b.x + 6.0 * s, cy + 14.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.color = Color::LIGHT_GRAY;
                    list.text_wrapped(
                        bundle.resolve(&format!("{key}.description")),
                        [b.x + 6.0 * s, cy - 2.0 * s],
                        b.width - 12.0 * s,
                        s,
                        align::TOP | align::LEFT,
                        FontKind::Default,
                    );
                }
                _ => {
                    let (name, style, checked) = match hit {
                        Hit::Tool(tool) => (tool.name(), "squareTogglei", self.tool == tool),
                        Hit::Menu => ("menu", "flati", false),
                        Hit::Grid => ("grid", "squareTogglei", self.grid),
                        Hit::Undo => ("undo", "flati", false),
                        Hit::Redo => ("redo", "flati", false),
                        Hit::Rotate => ("right", "flati", false),
                        _ => unreachable!(),
                    };
                    styles
                        .get(style)
                        .drawable(self.state(&hit, b, checked))
                        .unwrap()
                        .draw(list, b, s, 1.0);
                    list.color = if (hit == Hit::Undo && !self.editor.can_undo())
                        || (hit == Hit::Redo && !self.editor.can_redo())
                    {
                        Color::GRAY
                    } else {
                        Color::WHITE
                    };
                    if hit == Hit::Rotate {
                        let mut transform = Mat::new();
                        transform
                            .set_to_translation(cx, cy)
                            .rotate(self.editor.rotation as f32 * 90.0);
                        list.push_transform(transform);
                        icon_draw::centered(list, icon_code(name).unwrap(), [0.0, 0.0]);
                        list.pop_transform();
                    } else {
                        icon_draw::centered(list, icon_code(name).unwrap(), [cx, cy]);
                    }
                    if let Hit::Tool(tool) = hit {
                        let mode = self.mode_for(tool);
                        if mode >= 0 {
                            list.color = Pal::REMOVE;
                            list.text(
                                format!("M{} ", mode + 1),
                                [b.x + b.width, b.y],
                                s,
                                0.0,
                                align::BOTTOM | align::RIGHT,
                                FontKind::Default,
                            );
                        }
                    }
                }
            }
        }
        if self.menu_shown || self.confirming_exit {
            frame.background(
                list,
                bundle,
                styles,
                if self.confirming_exit {
                    "@confirm"
                } else {
                    "@menu"
                },
            );
            if self.confirming_exit {
                list.color = Color::WHITE;
                list.text_wrapped(
                    bundle.resolve("@editor.unsaved"),
                    [self.width / 2.0, self.height / 2.0 + 22.0 * s],
                    440.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            for (hit, b, label, icon) in self.menu_buttons() {
                styles
                    .get("defaultt")
                    .drawable(self.state(&hit, b, false))
                    .unwrap()
                    .draw(list, b, s, 1.0);
                self.draw_icon_text(list, metrics, b, bundle.resolve(label), icon);
            }
        }
    }
}
