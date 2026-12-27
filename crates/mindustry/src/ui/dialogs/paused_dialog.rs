// Source: core/src/mindustry/ui/dialogs/PausedDialog.java
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java (pause lifecycle)
// Source: core/src/mindustry/core/UI.java (showConfirm)
use super::planet_dialog::PlanetCommand;
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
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
    AbandonSector,
    CustomizeRules,
    SavePlanetStats,
    SetFriendsOnly(bool),
    DisconnectQuietly,
    ResumeEditing,
    ResumeAfterPlaytest,
    ResetGame,
    SaveAndReset,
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

#[derive(Clone, Copy)]
enum Confirmation {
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
    playtesting: bool,
    was_paused: bool,
    confirmation: Option<Confirmation>,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<usize>,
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
            playtesting: false,
            was_paused: false,
            confirmation: None,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [0.0, 0.0],
            pressed: None,
        }
    }
}
impl PausedDialog {
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.pressed = None;
    }
    pub fn sync(&mut self, state: &GameState) {
        self.menu = state.is_menu();
        self.paused = state.is_paused();
        self.campaign = state.is_campaign();
        self.editor = state.is_editor();
        self.game_over = state.game_over;
        self.allow_edit_rules = state.rules.allow_edit_rules;
        self.sector = state.rules.sector;
        self.playtesting = state.playtesting_map.is_some();
        if self.menu {
            self.shown = false;
            self.confirmation = None;
            self.pressed = None;
        }
    }
    pub fn show(&mut self) -> Vec<UiAction> {
        self.shown = true;
        self.confirmation = None;
        self.pressed = None;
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
    fn hide(&mut self) -> Vec<UiAction> {
        self.shown = false;
        self.confirmation = None;
        self.pressed = None;
        if !self.menu && !self.network_active && !self.was_paused {
            vec![UiAction::SetPaused(false)]
        } else {
            Vec::new()
        }
    }
    /// Mirrors runExitSave's ordering; the core executes the resulting real operations.
    pub fn run_exit_save(&mut self, save: bool) -> Vec<UiAction> {
        let mut commands = Vec::new();
        if self.network_client {
            commands.push(PauseCommand::DisconnectQuietly);
        }
        if self.editor && !self.network_client {
            commands.push(PauseCommand::ResumeEditing);
        } else if self.playtesting {
            commands.push(PauseCommand::ResumeAfterPlaytest);
        } else if !self.save_autosave || self.network_client || self.game_over || self.disable_save
        {
            commands.push(PauseCommand::ResetGame);
        } else if save {
            commands.push(PauseCommand::SaveAndReset);
        }
        self.shown = false;
        self.confirmation = None;
        self.pressed = None;
        commands.into_iter().map(UiAction::PauseCommand).collect()
    }
    fn confirm(&mut self, confirmation: Confirmation) -> Vec<UiAction> {
        match confirmation {
            Confirmation::Quit => self.run_exit_save(true),
            Confirmation::Abandon(sector) => {
                // PlanetDialog.abandonSectorConfirm hides the paused dialog before
                // scheduling destruction of the current sector's cores.
                let mut actions = self.hide();
                actions.push(UiAction::PlanetCommand(PlanetCommand::AbandonSector(
                    sector,
                )));
                actions
            }
        }
    }

    fn confirmation_panel(&self) -> Bounds {
        let width = (if self.mobile { 400.0 } else { 500.0 }) + 32.0;
        Bounds::new(
            (self.width - width * self.scale) / 2.0,
            self.height / 2.0 - 100.0 * self.scale,
            width * self.scale,
            200.0 * self.scale,
        )
    }

    fn buttons(&self, confirming: bool) -> Vec<PauseButton> {
        let mut buttons = Vec::new();
        let mut add = |id, text, icon, bounds, enabled, command| {
            buttons.push(PauseButton {
                id,
                text,
                icon,
                bounds,
                enabled,
                command,
            })
        };
        let s = self.scale;
        if confirming {
            let y = self.confirmation_panel().y + 8.0 * s;
            add(
                20,
                "@cancel",
                "cancel",
                Bounds::new(self.width / 2.0 - 202.0 * s, y, 200.0 * s, 54.0 * s),
                true,
                None,
            );
            add(
                21,
                "@ok",
                "ok",
                Bounds::new(self.width / 2.0 + 2.0 * s, y, 200.0 * s, 54.0 * s),
                true,
                None,
            );
            return buttons;
        }
        let content_center = (self.height - 54.0 * s) / 2.0;
        if !self.mobile {
            let x = self.width / 2.0 - 225.0 * s;
            // The invisible abandon row retains its cell. Its -60 top padding cancels
            // its height and bottom padding; Steam reserves the checkbox row instead.
            let rows = if self.campaign || self.editor {
                3.0
            } else {
                4.0
            };
            let steam_height = if self.steam { 42.0 } else { 0.0 };
            let mut y = content_center + (rows * 65.0 / 2.0 - 60.0 - steam_height / 2.0) * s;
            if self.steam && self.network_server {
                add(
                    12,
                    "@steam.friendsonly",
                    "",
                    Bounds::new(x, y + 130.0 * s, 450.0 * s, 32.0 * s),
                    true,
                    None,
                );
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
                Bounds::new(self.width / 2.0 - 115.0 * s, y, 230.0 * s, 55.0 * s),
                true,
                None,
            );
        } else {
            let editor_grid = self.editor && !self.campaign;
            let x = self.width / 2.0 - (if editor_grid { 135.0 } else { 205.0 }) * s;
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
                Bounds::new(0.0, 0.0, 70.0 * s, 70.0 * s),
                true,
                Some(PauseCommand::CustomizeRules),
            );
        }
        buttons
    }
    fn hit(&self) -> Option<PauseButton> {
        self.buttons(self.confirmation.is_some())
            .into_iter()
            .rev()
            .find(|button| {
                button.enabled && button.bounds.contains(self.pointer[0], self.pointer[1])
            })
    }
    pub fn input(&mut self, event: UiInput) -> Vec<UiAction> {
        match event {
            UiInput::KeyEnter => {
                if let Some(confirmation) = self.confirmation {
                    return self.confirm(confirmation);
                }
            }
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                self.pressed = None;
                if self.confirmation.take().is_none() {
                    return self.hide();
                }
            }
            UiInput::PointerDown => self.pressed = self.hit().map(|button| button.id),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if let Some(button) = self.hit() {
                    if pressed == Some(button.id) {
                        match button.id {
                            0 => return self.hide(),
                            1 => return vec![UiAction::Settings],
                            3 if self.mobile && self.network_active => {
                                return vec![UiAction::Database];
                            }
                            6 => {
                                if self.confirm_exit {
                                    self.confirmation = Some(Confirmation::Quit);
                                } else {
                                    return self.run_exit_save(true);
                                }
                            }
                            11 => self.confirmation = self.sector.map(Confirmation::Abandon),
                            12 => {
                                self.friends_only = !self.friends_only;
                                return vec![UiAction::PauseCommand(PauseCommand::SetFriendsOnly(
                                    self.friends_only,
                                ))];
                            }
                            20 => self.confirmation = None,
                            21 => return self.confirm(self.confirmation.unwrap()),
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
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        let screen = Bounds::new(0.0, 0.0, self.width, self.height);
        let style = styles.get("defaultDialog");
        let stage = style.drawable("stageBackground").unwrap();
        stage.draw(list, screen, self.scale, 1.0);
        self.draw_title(list, bundle.resolve("@menu"), screen);
        self.draw_buttons(list, bundle, styles, false);
        if let Some(confirmation) = self.confirmation {
            let panel = self.confirmation_panel();
            stage.draw(list, screen, self.scale, 1.0);
            style
                .drawable("background")
                .unwrap()
                .draw(list, panel, self.scale, 1.0);
            self.draw_title(list, bundle.resolve("@confirm"), panel);
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(match confirmation {
                    Confirmation::Quit => "@quit.confirm",
                    Confirmation::Abandon(_) => "@sector.abandon.confirm",
                }),
                [self.width / 2.0, panel.y + 104.0 * self.scale],
                (if self.mobile { 400.0 } else { 500.0 }) * self.scale,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
            self.draw_buttons(list, bundle, styles, true);
        }
        list.reset();
    }
    fn draw_title(&self, list: &mut DrawList, text: &str, panel: Bounds) {
        let top = panel.y + panel.height;
        list.color = rgba(0xffd37fff);
        list.text(
            text,
            [self.width / 2.0, top - 30.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER,
            FontKind::Default,
        );
        list.rect(
            panel.x + 4.0 * self.scale,
            top - 54.0 * self.scale,
            panel.width - 8.0 * self.scale,
            3.0 * self.scale,
        );
    }
    fn draw_buttons(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        confirming: bool,
    ) {
        let s = self.scale;
        for button in self.buttons(confirming) {
            let b = button.bounds;
            let hovered = self.confirmation.is_some() == confirming
                && b.contains(self.pointer[0], self.pointer[1]);
            if button.id == 12 {
                let image = match (self.friends_only, hovered) {
                    (true, true) => "checkboxOnOver",
                    (true, false) => "checkboxOn",
                    (false, true) => "checkboxOver",
                    (false, false) => "checkboxOff",
                };
                styles.get("defaultCheck").drawable(image).unwrap().draw(
                    list,
                    Bounds::new(b.x, b.y, 32.0 * s, 32.0 * s),
                    s,
                    1.0,
                );
                list.color = WHITE;
                list.text(
                    bundle.resolve(button.text),
                    [b.x + 38.0 * s, b.y + b.height / 2.0],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                continue;
            }
            let state = if !button.enabled {
                "disabled"
            } else if self.pressed == Some(button.id) {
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
            } else if self.mobile && !confirming {
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(button.icon).unwrap(),
                    [b.x + b.width / 2.0, b.y + b.height * 0.65],
                );
                list.text_wrapped(
                    bundle.resolve(button.text),
                    [b.x + b.width / 2.0, b.y + 30.0 * self.scale],
                    b.width - 12.0 * self.scale,
                    self.scale,
                    align::CENTER,
                    FontKind::Default,
                );
            } else {
                crate::ui::icon_draw::centered(
                    list,
                    icon_code(button.icon).unwrap(),
                    [b.x + 26.0 * self.scale, b.y + b.height / 2.0],
                );
                list.text_wrapped(
                    bundle.resolve(button.text),
                    [
                        b.x + b.width / 2.0 + 15.0 * self.scale,
                        b.y + b.height / 2.0,
                    ],
                    b.width - 52.0 * self.scale,
                    self.scale,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
    }
}
