// Source: core/src/mindustry/ui/dialogs/PausedDialog.java
// Source: core/src/mindustry/ui/dialogs/BaseDialog.java (pause lifecycle)
use crate::ui::{
    Bundle, Styles, UiAction, UiInput,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
};
use crate::{
    game::GameState,
    graphics::draw::{DrawList, FontKind, align},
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
    has_sector: bool,
    playtesting: bool,
    was_paused: bool,
    confirming_quit: bool,
    confirming_abandon: bool,
    confirmation_height: f32,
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
            has_sector: false,
            playtesting: false,
            was_paused: false,
            confirming_quit: false,
            confirming_abandon: false,
            confirmation_height: 0.0,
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
    }
    pub fn set_pointer(&mut self, pointer: [f32; 2]) {
        self.pointer = pointer;
    }
    pub fn sync(&mut self, state: &GameState) {
        self.menu = state.is_menu();
        self.paused = state.is_paused();
        self.campaign = state.is_campaign();
        self.editor = state.is_editor();
        self.game_over = state.game_over;
        self.allow_edit_rules = state.rules.borrow().allow_edit_rules;
        self.has_sector = state.rules.borrow().sector.is_some();
        self.playtesting = state.playtesting_map.is_some();
        if self.menu {
            self.shown = false;
        }
    }
    pub fn show(&mut self) -> Vec<UiAction> {
        self.shown = true;
        self.pressed = None;
        self.confirming_quit = false;
        self.confirming_abandon = false;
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
        self.confirming_quit = false;
        self.confirming_abandon = false;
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
        self.confirming_quit = false;
        self.confirming_abandon = false;
        commands.into_iter().map(UiAction::PauseCommand).collect()
    }
    pub(in crate::ui) fn confirming(&self) -> bool {
        self.confirming_quit || self.confirming_abandon
    }
    fn confirmation_key(&self) -> &'static str {
        if self.confirming_abandon { "@sector.abandon.confirm" } else { "@quit.confirm" }
    }
    // UI.showConfirm is a second, non-fill-parent BaseDialog. Measure the
    // wrapped message before both input and drawing, including after resize.
    pub(crate) fn prepare(&mut self, bundle: &Bundle, metrics: &impl TextMetrics) {
        if self.shown && !self.mobile && self.confirming() {
            let s = self.scale;
            self.confirmation_height = 126.0 * s + metrics.wrapped_height(
                bundle.resolve(self.confirmation_key()), FontKind::Default, s, 500.0 * s,
            );
        }
    }
    fn confirmation_panel(&self) -> Bounds {
        Bounds::new(
            self.width / 2.0 - 260.0 * self.scale,
            (self.height - self.confirmation_height) / 2.0,
            520.0 * self.scale,
            self.confirmation_height,
        )
    }
    fn confirmation_buttons(&self) -> [PauseButton; 2] {
        let s = self.scale;
        let (width, pad, y) = if self.mobile {
            (150.0, 10.0, self.height / 2.0 - 70.0 * s)
        } else {
            (200.0, 2.0, self.confirmation_panel().y + 8.0 * s)
        };
        [
            (20, "@cancel", "cancel", -width - pad),
            (21, "@ok", "ok", pad),
        ].map(|(id, text, icon, offset)| PauseButton {
            id,
            text,
            icon,
            bounds: Bounds::new(self.width / 2.0 + offset * s, y, width * s, 54.0 * s),
            enabled: true,
            command: None,
        })
    }
    fn buttons(&self) -> Vec<PauseButton> {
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
        if !self.mobile {
            let x = self.width / 2.0 - 225.0 * s;
            let mut y = self.height / 2.0 + 55.0 * s;
            if self.has_sector {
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
                        Some(PauseCommand::AbandonSector),
                    );
                } else {
                    add(
                        11,
                        "@abandon",
                        "cancel",
                        Bounds::new(x, y + 65.0 * s, 450.0 * s, 55.0 * s),
                        !self.network_client && !self.game_over,
                        Some(PauseCommand::AbandonSector),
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
            if self.steam && self.network_server {
                add(
                    12,
                    "@steam.friendsonly",
                    if self.friends_only { "ok" } else { "cancel" },
                    Bounds::new(x, self.height / 2.0 + 190.0 * s, 450.0 * s, 45.0 * s),
                    true,
                    None,
                );
            }
        } else {
            let x = self.width / 2.0 - 205.0 * s;
            let y = self.height / 2.0 + 5.0 * s;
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
            add(
                4,
                "@hostserver.mobile",
                "host",
                Bounds::new(x + 140.0 * s, y - 140.0 * s, size, size),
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
                Bounds::new(x + 280.0 * s, y - 140.0 * s, size, size),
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
        let hit = |button: &PauseButton| {
            button.enabled && button.bounds.contains(self.pointer[0], self.pointer[1])
        };
        if self.confirming() {
            self.confirmation_buttons().into_iter().find(hit)
        } else {
            self.buttons().into_iter().find(hit)
        }
    }
    fn accept_abandon(&mut self) -> Vec<UiAction> {
        // PlanetDialog.abandonSectorConfirm invokes PausedDialog.hide before
        // scheduling the original seven-tick destruction of actual cores.
        let mut actions = self.hide();
        actions.push(UiAction::PauseCommand(PauseCommand::AbandonSector));
        actions
    }
    pub fn input(&mut self, event: UiInput, clicked: &mut bool) -> Vec<UiAction> {
        match event {
            UiInput::KeyEnter if self.confirming_abandon => return self.accept_abandon(),
            UiInput::KeyEnter if self.confirming_quit => return self.run_exit_save(true),
            UiInput::PointerMoved { x, y } => self.pointer = [x, y],
            UiInput::KeyEscape => {
                self.pressed = None;
                if self.confirming() {
                    self.confirming_quit = false;
                    self.confirming_abandon = false;
                } else {
                    return self.hide();
                }
            }
            UiInput::PointerDown => self.pressed = self.hit().map(|button| button.id),
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if let Some(button) = self.hit() {
                    if pressed == Some(button.id) {
                        *clicked = true;
                        match button.id {
                            0 => return self.hide(),
                            1 => return vec![UiAction::Settings],
                            3 if self.mobile && self.network_active => {
                                return vec![UiAction::Database];
                            }
                            6 => {
                                if self.confirm_exit {
                                    self.confirming_quit = true;
                                } else {
                                    return self.run_exit_save(true);
                                }
                            }
                            12 => {
                                self.friends_only = !self.friends_only;
                                return vec![UiAction::PauseCommand(PauseCommand::SetFriendsOnly(
                                    self.friends_only,
                                ))];
                            }
                            20 => {
                                self.confirming_quit = false;
                                self.confirming_abandon = false;
                            }
                            21 if self.confirming_abandon => return self.accept_abandon(),
                            21 => return self.run_exit_save(true),
                            _ => {
                                if let Some(command) = button.command {
                                    if command == PauseCommand::AbandonSector {
                                        self.confirming_abandon = true;
                                        return Vec::new();
                                    }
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
        let style = styles.get("defaultDialog");
        let screen = Bounds::new(0.0, 0.0, self.width, self.height);
        let shade = style.drawable("stageBackground").unwrap();
        shade.draw(list, screen, self.scale, 1.0);
        let mobile_confirm = self.mobile && self.confirming();
        list.color = rgba(0xffd37fff);
        list.text(
            bundle.resolve(if mobile_confirm { "@confirm" } else { "@menu" }),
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
        if !mobile_confirm {
            self.draw_buttons(list, bundle, styles, self.buttons(), !self.confirming());
        }
        if mobile_confirm {
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(self.confirmation_key()),
                [self.width / 2.0, self.height / 2.0 + 30.0 * self.scale],
                400.0 * self.scale,
                self.scale,
                align::CENTER,
                FontKind::Default,
            );
        } else if self.confirming() {
            let s = self.scale;
            let panel = self.confirmation_panel();
            let top = panel.y + panel.height;
            list.color = WHITE;
            shade.draw(list, screen, s, 1.0);
            style.drawable("background").unwrap().draw(list, panel, s, 1.0);
            list.color = crate::graphics::Pal::ACCENT;
            list.text(
                bundle.resolve("@confirm"),
                [self.width / 2.0, top - 24.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(panel.x + 4.0 * s, top - 48.0 * s, panel.width - 8.0 * s, 3.0 * s);
            list.color = WHITE;
            list.text_wrapped(
                bundle.resolve(self.confirmation_key()),
                [self.width / 2.0, top - 54.0 * s],
                500.0 * s,
                s,
                align::TOP | align::CENTER,
                FontKind::Default,
            );
        }
        if self.confirming() {
            self.draw_buttons(list, bundle, styles, self.confirmation_buttons(), true);
        }
        list.reset();
    }
    fn draw_buttons(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        buttons: impl IntoIterator<Item = PauseButton>,
        active: bool,
    ) {
        for button in buttons {
            let state = if !button.enabled {
                "disabled"
            } else if active && self.pressed == Some(button.id) {
                "down"
            } else if active && button.bounds.contains(self.pointer[0], self.pointer[1]) {
                "over"
            } else {
                "up"
            };
            styles.get("defaultt").drawable(state).unwrap().draw(
                list,
                button.bounds,
                self.scale,
                1.0,
            );
            list.color = if button.enabled {
                WHITE
            } else {
                crate::arc::graphics::Color::GRAY
            };
            let b = button.bounds;
            if self.mobile && !self.confirming() {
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
                list.text(
                    bundle.resolve(button.text),
                    [
                        b.x + b.width / 2.0 + 10.0 * self.scale,
                        b.y + b.height / 2.0,
                    ],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
        }
    }
}
