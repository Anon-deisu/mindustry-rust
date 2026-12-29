// Source: core/src/mindustry/ui/dialogs/PausedDialog.java
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java (pause lifecycle)
// Source: core/src/mindustry/core/UI.java (showConfirm)
// Source: Arc/arc-core/src/arc/scene/ui/{layout/Table,CheckBox}.java
use super::network_widgets::DialogTooltips;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, ellipsis, rgba},
    fonts::icon_code,
    fragments::menu_fragment::MenuPlatform,
    menu_builder::MenuAssetSource,
    menus::{MenuCommand, Menus},
};
use crate::{
    arc::scene::{event::ButtonPress, ui::tooltip::TooltipTarget},
    game::GameState,
    graphics::draw::{DrawList, FontKind, align},
    type_::SectorId,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PauseCommand {
    SaveGame,
    LoadGame,
    HostServer,
    InviteFriends,
    WorldProcessors,
    Research,
    PlanetMap,
    Objective,
    CustomizeRules,
    SavePlanetStats,
    SetFriendsOnly(bool),
}

#[derive(Clone, Debug)]
struct PauseButton {
    id: usize,
    text: &'static str,
    icon: &'static str,
    bounds: Bounds,
    enabled: bool,
    command: Option<PauseCommand>,
}

// Table.layout rounds each child in its own table's top-left coordinates
// before converting the rounded height and y to scene coordinates.
fn cell(parent: Bounds, x: f32, top: f32, width: f32, height: f32) -> Bounds {
    let height = height.round();
    Bounds::new(
        parent.x + (x + 0.5).floor(),
        parent.y + parent.height - (top + 0.5).floor() - height,
        width.round(),
        height,
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PauseConfirmation {
    Quit,
    Abandon(SectorId),
}

pub struct PausedDialog {
    pub shown: bool,
    pub mobile: bool,
    pub steam: bool,
    pub network_active: bool,
    pub network_client: bool,
    pub network_server: bool,
    pub save_autosave: bool,
    pub disable_save: bool,
    pub confirm_exit: bool,
    pub objective_description: Option<String>,
    pub friends_only: bool,
    menu: bool,
    paused: bool,
    campaign: bool,
    editor: bool,
    game_over: bool,
    allow_edit_rules: bool,
    sector: Option<SectorId>,
    was_paused: bool,
    tooltips: DialogTooltips,
    frame: Bounds,
    title: Bounds,
    title_line: Bounds,
    content: Bounds,
    friends_height: Option<f32>,
    scale: f32,
    pub(super) pointer: [f32; 2],
    pressed: ButtonPress<usize>,
}

impl Default for PausedDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            steam: false,
            network_active: false,
            network_client: false,
            network_server: false,
            save_autosave: false,
            disable_save: false,
            confirm_exit: true,
            objective_description: None,
            friends_only: true,
            menu: true,
            paused: false,
            campaign: false,
            editor: false,
            game_over: false,
            allow_edit_rules: false,
            sector: None,
            was_paused: false,
            tooltips: DialogTooltips::default(),
            frame: Bounds::default(),
            title: Bounds::default(),
            title_line: Bounds::default(),
            content: Bounds::default(),
            friends_height: None,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: ButtonPress::default(),
        }
    }
}
impl PausedDialog {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32, platform: MenuPlatform) {
        self.frame = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            width - platform.margin_left - platform.margin_right,
            height - platform.margin_top - platform.margin_bottom,
        );
        self.steam = platform.steam;
        self.mobile = platform.mobile;
        self.scale = scale;
        self.pressed.reset();
    }
    pub fn prepare(&mut self, metrics: &impl TextMetrics, atlas: &impl MenuAssetSource) {
        let s = self.scale;
        let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|p| p * s);
        let frame = self.frame;
        // PausedDialog.clearChildren re-adds the title and content stack using
        // Dialog.defaults().pad(3). BaseDialog's line has height 3 and pad 4.
        let title_height = metrics.line_height(FontKind::Default, s);
        let x = left + 3.0 * s;
        let width = frame.width - left - right - 6.0 * s;
        let header = title_height + 11.0 * s;
        let table = cell(frame, x, top + 3.0 * s, width, header);
        let offset = (table.height - header) / 2.0;
        self.title = cell(table, 0.0, offset, table.width, title_height);
        self.title_line = cell(
            table,
            4.0 * s,
            offset + title_height + 4.0 * s,
            table.width - 8.0 * s,
            3.0 * s,
        );
        let y = top + 9.0 * s + header;
        self.content = cell(frame, x, y, width, frame.height - y - bottom - 3.0 * s);
        if self.steam && !self.mobile && self.friends_height.is_none() {
            self.friends_height = Some(atlas.region("check-off").height.max(title_height / s));
        }
    }
    pub fn sync(&mut self, state: &GameState) {
        self.menu = state.is_menu();
        self.paused = state.is_paused();
        self.campaign = state.is_campaign();
        self.editor = state.is_editor();
        self.game_over = state.game_over;
        self.allow_edit_rules = state.rules.allow_edit_rules;
        self.sector = state.rules.sector;
        if self.menu {
            self.shown = false;
            self.pressed.reset();
        }
    }
    pub fn show(&mut self) -> Vec<UiAction> {
        self.shown = true;
        self.pressed.reset();
        // cont.clear() keeps the previous rebuild's defaults().height(55).
        // On first show the Steam checkbox instead uses its preferred height.
        if self.friends_height.is_some() {
            self.friends_height = Some(55.0);
        }
        let mut actions = Vec::new();
        if !self.menu && !self.network_active {
            self.was_paused = self.paused;
            actions.push(UiAction::SetPaused(true));
        }
        if self.campaign {
            actions.push(UiAction::PauseCommand(PauseCommand::SavePlanetStats));
        }
        actions
    }
    /// BaseDialog.hidden checks the live state *after* the quit callback.
    pub fn close(&mut self, in_game: bool, network_active: bool) -> bool {
        self.shown = false;
        self.pressed.reset();
        in_game && !network_active && !self.was_paused
    }
    fn hide(&mut self) -> Vec<UiAction> {
        if self.close(!self.menu, self.network_active) {
            vec![UiAction::SetPaused(false)]
        } else {
            Vec::new()
        }
    }
    fn buttons(&self) -> Vec<PauseButton> {
        let mut buttons = Vec::new();
        let mut add = |id, text, icon, bounds: Bounds, enabled, command| {
            buttons.push(PauseButton {
                id,
                text,
                icon,
                bounds: cell(
                    self.content,
                    bounds.x - self.content.x,
                    self.content.y + self.content.height - bounds.y - bounds.height,
                    bounds.width,
                    bounds.height,
                ),
                enabled,
                command,
            })
        };
        let s = self.scale;
        let center_x = self.content.x + self.content.width / 2.0;
        let content_center = self.content.y + self.content.height / 2.0;
        if !self.mobile {
            let x = center_x - 225.0 * s;
            // The invisible abandon row keeps its cell. In non-Steam builds
            // its -60 top pad cancels the height and bottom pad.
            let rows = if self.campaign || self.editor {
                3.0
            } else {
                4.0
            };
            let mut y = content_center + (rows * 65.0 / 2.0 - 60.0) * s;
            if self.steam && let Some(height) = self.friends_height {
                // Steam moves the -60 top pad to the check row, whose bottom
                // pad is 10. The abandon row then contributes 55 + 5.
                let row = (height - 50.0).max(0.0);
                y -= (60.0 + row) / 2.0 * s;
                if self.network_server {
                    let grid_top = y + (120.0 + row) * s;
                    let bottom = grid_top - (row + height - 70.0) / 2.0 * s;
                    add(
                        12,
                        "@steam.friendsonly",
                        "",
                        Bounds::new(center_x - 220.0 * s, bottom, 440.0 * s, height * s),
                        true,
                        None,
                    );
                }
            }
            if self.sector.is_some() {
                if self.objective_description.is_some() {
                    add(
                        10,
                        "@objective",
                        "info",
                        Bounds::new(x, y + 65.0 * s, 220.0 * s, 55.0 * s),
                        true,
                        Some(PauseCommand::Objective),
                    );
                    add(
                        11,
                        "@abandon",
                        "cancel",
                        Bounds::new(x + 230.0 * s, y + 65.0 * s, 220.0 * s, 55.0 * s),
                        !self.network_client && !self.game_over,
                        None,
                    );
                } else {
                    add(
                        11,
                        "@abandon",
                        "cancel",
                        Bounds::new(x, y + 65.0 * s, 450.0 * s, 55.0 * s),
                        !self.network_client && !self.game_over,
                        None,
                    );
                }
            }
            add(
                0,
                "@back",
                "left",
                Bounds::new(x, y, 220.0 * s, 55.0 * s),
                true,
                None,
            );
            add(
                1,
                "@settings",
                "settings",
                Bounds::new(x + 230.0 * s, y, 220.0 * s, 55.0 * s),
                true,
                None,
            );
            y -= 65.0 * s;
            if !self.campaign && !self.editor {
                add(
                    2,
                    "@savegame",
                    "save",
                    Bounds::new(x, y, 220.0 * s, 55.0 * s),
                    true,
                    Some(PauseCommand::SaveGame),
                );
                add(
                    3,
                    "@loadgame",
                    "upload",
                    Bounds::new(x + 230.0 * s, y, 220.0 * s, 55.0 * s),
                    !self.network_active,
                    Some(PauseCommand::LoadGame),
                );
                y -= 65.0 * s;
            }
            let invite = self.network_server && self.steam;
            add(
                4,
                if invite {
                    "@invitefriends"
                } else if self.editor {
                    "@hostserver.mobile"
                } else {
                    "@hostserver"
                },
                "host",
                Bounds::new(
                    x,
                    y,
                    if self.editor { 220.0 * s } else { 450.0 * s },
                    55.0 * s,
                ),
                invite || !self.network_active,
                Some(if invite {
                    PauseCommand::InviteFriends
                } else {
                    PauseCommand::HostServer
                }),
            );
            if self.editor {
                add(
                    5,
                    "@editor.worldprocessors",
                    "logic",
                    Bounds::new(x + 230.0 * s, y, 220.0 * s, 55.0 * s),
                    true,
                    Some(PauseCommand::WorldProcessors),
                );
            }
            y -= 65.0 * s;
            add(
                6,
                if self.save_autosave {
                    "@save.quit"
                } else {
                    "@quit"
                },
                "exit",
                Bounds::new(center_x - 115.0 * s, y, 230.0 * s, 55.0 * s),
                true,
                None,
            );
        } else {
            let editor_grid = self.editor && !self.campaign;
            let x = center_x - (if editor_grid { 135.0 } else { 205.0 }) * s;
            let y = content_center + 5.0 * s;
            let size = 130.0 * s;
            add(
                0,
                "@back",
                "play",
                Bounds::new(x, y, size, size),
                true,
                None,
            );
            add(
                1,
                "@settings",
                "settings",
                Bounds::new(x + 140.0 * s, y, size, size),
                true,
                None,
            );
            if !self.campaign && !self.editor {
                add(
                    2,
                    "@save",
                    "save",
                    Bounds::new(x + 280.0 * s, y, size, size),
                    true,
                    Some(PauseCommand::SaveGame),
                );
                add(
                    3,
                    if self.network_active {
                        "@database"
                    } else {
                        "@load"
                    },
                    if self.network_active {
                        "book"
                    } else {
                        "download"
                    },
                    Bounds::new(x, y - 140.0 * s, size, size),
                    true,
                    if self.network_active {
                        None
                    } else {
                        Some(PauseCommand::LoadGame)
                    },
                );
            } else if self.campaign {
                add(
                    7,
                    "@research",
                    "tree",
                    Bounds::new(x + 280.0 * s, y, size, size),
                    true,
                    Some(PauseCommand::Research),
                );
                add(
                    8,
                    "@planetmap",
                    "map",
                    Bounds::new(x, y - 140.0 * s, size, size),
                    true,
                    Some(PauseCommand::PlanetMap),
                );
            }
            let host_x = if editor_grid { x } else { x + 140.0 * s };
            add(
                4,
                "@hostserver.mobile",
                "host",
                Bounds::new(host_x, y - 140.0 * s, size, size),
                !self.network_active,
                Some(PauseCommand::HostServer),
            );
            add(
                6,
                if self.save_autosave {
                    "@save.quit"
                } else {
                    "@quit"
                },
                "exit",
                Bounds::new(host_x + 140.0 * s, y - 140.0 * s, size, size),
                true,
                None,
            );
        }
        if self.allow_edit_rules && (self.network_server || !self.network_active) {
            add(
                9,
                "",
                "book",
                Bounds::new(self.content.x, self.content.y, 70.0 * s, 70.0 * s),
                true,
                Some(PauseCommand::CustomizeRules),
            );
        }
        buttons
    }
    fn hit(&self) -> Option<PauseButton> {
        self.buttons()
            .into_iter()
            .rev()
            .find(|button| {
                button.enabled && button.bounds.contains(self.pointer[0], self.pointer[1])
            })
    }
    pub fn tooltip_targets(&mut self, bundle: &Bundle) -> Vec<TooltipTarget> {
        self.buttons()
            .into_iter()
            .filter_map(|button| {
                let key = match button.id {
                    9 => "@customize",
                    12 => return Some(self.tooltips.description(
                        button.id,
                        button.bounds,
                        bundle.resolve("@steam.friendsonly.tooltip"),
                    )),
                    _ => return None,
                };
                Some(self.tooltips.target(button.id, button.bounds, bundle.resolve(key)))
            })
            .collect()
    }
    pub fn input(&mut self, event: UiInput, menus: &mut Menus) -> Vec<UiAction> {
        match event {
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => return self.hide(),
            UiInput::PointerDown => {
                let target = self.hit().map(|button| button.id);
                self.pressed.touch_down(target);
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.release();
                if let Some(button) = self.hit() {
                    if pressed == Some(button.id) {
                        match button.id {
                            0 => return self.hide(),
                            1 => return vec![UiAction::Settings],
                            3 if self.mobile && self.network_active => {
                                return vec![UiAction::Database];
                            }
                            6 => {
                                let quit = MenuCommand::Pause(PauseConfirmation::Quit);
                                if self.confirm_exit {
                                    menus.confirm("@confirm", "@quit.confirm", quit);
                                } else {
                                    return vec![UiAction::MenuCommand(quit)];
                                }
                            }
                            11 => menus.confirm(
                                "@confirm",
                                "@sector.abandon.confirm",
                                MenuCommand::Pause(PauseConfirmation::Abandon(self.sector.unwrap())),
                            ),
                            12 => {
                                self.friends_only = !self.friends_only;
                                return vec![UiAction::PauseCommand(PauseCommand::SetFriendsOnly(
                                    self.friends_only,
                                ))];
                            }
                            _ => {
                                if let Some(command) = button.command {
                                    let mut actions = if matches!(
                                        command,
                                        PauseCommand::WorldProcessors | PauseCommand::PlanetMap
                                    ) {
                                        self.hide()
                                    } else {
                                        Vec::new()
                                    };
                                    actions.push(UiAction::PauseCommand(command));
                                    return actions;
                                }
                            }
                        }
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        atlas: &impl MenuAssetSource,
        active: bool,
    ) {
        let s = self.scale;
        let style = styles.get("defaultDialog");
        style.drawable("stageBackground").unwrap().draw(list, self.frame, s, 1.0);
        style.drawable("background").unwrap().draw(list, self.frame, s, 1.0);
        let title = self.title;
        list.color = rgba(0xffd37fff);
        list.text(
            ellipsis(bundle.resolve("@menu"), title.width, FontKind::Default, metrics, s),
            [title.x + title.width / 2.0, title.y + title.height / 2.0],
            s,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        let line = self.title_line;
        list.rect(line.x, line.y, line.width, line.height);
        for button in self.buttons() {
            let b = button.bounds;
            let hovered = active && b.contains(self.pointer[0], self.pointer[1]);
            if button.id == 12 {
                if active {
                    list.cursor_hit(b.rect(), crate::ui::fonts::Cursor::Hand);
                }
                let image = match (self.friends_only, hovered) {
                    (true, true) => "checkboxOnOver",
                    (true, false) => "checkboxOn",
                    (false, true) => "checkboxOver",
                    (false, false) => "checkboxOff",
                };
                let label = bundle.resolve(button.text);
                let check = atlas.region("check-off");
                let (w, h) = (check.width * s, check.height * s);
                let label_width = metrics.width(label, FontKind::Default, s);
                let label_height = metrics.line_height(FontKind::Default, s);
                let x = (b.width - w - 4.0 * s - label_width) / 2.0;
                let icon = cell(b, x, (b.height - h) / 2.0, w, h);
                let text = cell(
                    b,
                    x + w + 4.0 * s,
                    (b.height - label_height) / 2.0,
                    label_width,
                    label_height,
                );
                styles.get("defaultCheck").drawable(image).unwrap().draw(list, icon, s, 1.0);
                list.color = WHITE;
                list.text(
                    label,
                    [text.x, text.y + text.height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                continue;
            }
            let state = if !button.enabled {
                "disabled"
            } else if self.pressed.is_visual_pressed(button.id, hovered) {
                "down"
            } else if hovered {
                "over"
            } else {
                "up"
            };
            let style = if button.id == 9 {
                "defaulti"
            } else {
                "defaultt"
            };
            styles
                .get(style)
                .drawable(state)
                .unwrap()
                .draw(list, b, s, 1.0);
            list.color = if button.enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            if button.id == 9 {
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(button.icon).unwrap(),
                    [b.x + b.width / 2.0, b.y + b.height / 2.0],
                );
            } else {
                crate::ui::fragments::menu_fragment::draw_button_label(
                    list,
                    b,
                    icon_code(button.icon),
                    bundle.resolve(button.text),
                    self.mobile,
                    true,
                    s,
                    metrics,
                    atlas,
                );
            }
        }
        list.reset();
    }
}
