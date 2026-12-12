// Source: core/src/mindustry/ui/fragments/MenuFragment.java
//! Menu definitions, layout, submenu actions, and input. Background world rendering belongs to MenuRenderer.
use crate::arc::math::Interp;
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::ui::{
    UiAction, UiInput,
    bundle::Bundle,
    element::{Bounds, WHITE, alpha, rgba},
    fonts::icon_code,
    styles::Styles,
};

#[derive(Clone, Debug)]
pub struct MenuButton {
    pub id: u64,
    pub text: String,
    pub icon: String,
    pub action: Option<UiAction>,
    pub submenu: Vec<MenuButton>,
}

impl MenuButton {
    pub fn new(
        id: u64,
        text: impl Into<String>,
        icon: impl Into<String>,
        action: UiAction,
    ) -> Self {
        Self {
            id,
            text: text.into(),
            icon: icon.into(),
            action: Some(action),
            submenu: Vec::new(),
        }
    }
    pub fn submenu(
        id: u64,
        text: impl Into<String>,
        icon: impl Into<String>,
        children: Vec<Self>,
    ) -> Self {
        Self {
            id,
            text: text.into(),
            icon: icon.into(),
            action: None,
            submenu: children,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MenuPlatform {
    pub mobile: bool,
    pub ios: bool,
    pub steam: bool,
    pub mac_notch_height: f32,
    pub margin_top: f32,
    pub margin_bottom: f32,
    pub margin_left: f32,
    pub margin_right: f32,
}

impl Default for MenuPlatform {
    fn default() -> Self {
        Self {
            mobile: false,
            ios: false,
            steam: false,
            mac_notch_height: 0.0,
            margin_top: 0.0,
            margin_bottom: 0.0,
            margin_left: 0.0,
            margin_right: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
enum SubmenuAction {
    Idle,
    FadeIn { from: f32, elapsed: f32 },
    Opaque,
    FadeOut(f32),
    Clear,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuDialog {
    Settings,
    Custom,
    EditorMaps,
    Join,
}

// UI.loadSync installs linear 0.1 s actions. Dialog.hide keeps the actor in
// the scene until the two subsequent removeListener and remove actions.
#[derive(Clone, Copy)]
enum DialogAction {
    Transparent,
    FadeIn(f32),
    Shown,
    FadeOut { from: f32, elapsed: f32 },
    RemoveListener,
    Remove,
}

impl DialogAction {
    fn alpha(self) -> f32 {
        match self {
            Self::Transparent | Self::RemoveListener | Self::Remove => 0.0,
            Self::FadeIn(elapsed) => elapsed / 0.1,
            Self::Shown => 1.0,
            Self::FadeOut { from, elapsed } => from * (1.0 - elapsed / 0.1),
        }
    }

    fn hiding(self) -> bool {
        matches!(self, Self::FadeOut { .. } | Self::RemoveListener | Self::Remove)
    }

    fn act(self, delta: f32) -> Option<Self> {
        Some(match self {
            Self::Transparent => Self::FadeIn(0.0),
            Self::FadeIn(t) if t + delta >= 0.1 => Self::Shown,
            Self::FadeIn(t) => Self::FadeIn(t + delta),
            Self::Shown => Self::Shown,
            Self::FadeOut { elapsed, .. } if elapsed + delta >= 0.1 => Self::RemoveListener,
            Self::FadeOut { from, elapsed } => Self::FadeOut { from, elapsed: elapsed + delta },
            Self::RemoveListener => Self::Remove,
            Self::Remove => return None,
        })
    }
}

pub struct MenuFragment {
    pub desktop_buttons: Vec<MenuButton>,
    pub custom_buttons: Vec<MenuButton>,
    pub current_menu: Option<u64>,
    pub platform: MenuPlatform,
    pub visible: bool,
    pub console_shown: bool,
    pub content_errors: bool,
    pub logo_size: [f32; 2],
    pub logo_scale: f32,
    pub version: String,
    width: f32,
    height: f32,
    scale: f32,
    pointer: [f32; 2],
    pressed: Option<u64>,
    submenu: Vec<MenuButton>,
    submenu_top: f32,
    submenu_alpha: f32,
    submenu_action: SubmenuAction,
    dialog: Option<(MenuDialog, DialogAction)>,
    covered: bool,
}

impl MenuFragment {
    pub fn new(version: String) -> Self {
        use UiAction::*;
        Self {
            desktop_buttons: vec![
                MenuButton::submenu(
                    1,
                    "@play",
                    "play",
                    vec![
                        MenuButton::new(10, "@campaign", "play", Campaign),
                        MenuButton::new(11, "@joingame", "add", JoinGame),
                        MenuButton::new(12, "@customgame", "terrain", CustomGame),
                        MenuButton::new(13, "@loadgame", "download", LoadGame),
                    ],
                ),
                MenuButton::submenu(
                    2,
                    "@database.button",
                    "menu",
                    vec![
                        MenuButton::new(20, "@schematics", "paste", Schematics),
                        MenuButton::new(21, "@database", "book", Database),
                        MenuButton::new(22, "@about.button", "info", About),
                    ],
                ),
                MenuButton::new(3, "@editor", "terrain", Editor),
                MenuButton::new(4, "@mods", "book", Mods),
                MenuButton::new(5, "@settings", "settings", Settings),
            ],
            custom_buttons: Vec::new(),
            current_menu: None,
            platform: MenuPlatform::default(),
            visible: true,
            console_shown: false,
            content_errors: false,
            logo_size: [768.0, 107.0],
            logo_scale: 1.0,
            version,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [-1.0, -1.0],
            pressed: None,
            submenu: Vec::new(),
            submenu_top: 0.0,
            submenu_alpha: 0.0,
            submenu_action: SubmenuAction::Idle,
            dialog: None,
            covered: false,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.current_menu = None;
        self.pressed = None;
        self.submenu.clear();
        self.submenu_alpha = 0.0;
        self.submenu_action = SubmenuAction::Idle;
    }

    pub fn add_button(&mut self, button: MenuButton) {
        self.custom_buttons.push(button);
    }

    fn main_buttons(&self) -> Vec<MenuButton> {
        let mut result = self.desktop_buttons.clone();
        if self.platform.steam {
            result.insert(
                3,
                MenuButton::new(6, "@workshop", "steam", UiAction::Workshop),
            );
        }
        result.extend(self.custom_buttons.iter().cloned());
        result.push(MenuButton::new(7, "@quit", "exit", UiAction::Quit));
        result
    }

    fn mobile_rows(&self) -> Vec<Vec<MenuButton>> {
        use UiAction::*;
        let play = MenuButton::new(10, "@campaign", "play", Campaign);
        let custom = MenuButton::new(12, "@customgame", "rightOpenOut", CustomGame);
        let load = MenuButton::new(13, "@loadgame", "download", LoadGame);
        let join = MenuButton::new(11, "@joingame", "add", JoinGame);
        let editor = MenuButton::new(3, "@editor", "terrain", Editor);
        let settings = MenuButton::new(5, "@settings", "settings", Settings);
        let mods = MenuButton::new(4, "@mods", "book", Mods);
        let exit = if self.platform.ios {
            MenuButton::new(22, "@about.button", "info", About)
        } else {
            MenuButton::new(7, "@quit", "exit", Quit)
        };
        if self.width >= self.height {
            let mut top = vec![play, join, custom, load];
            top.extend(self.custom_buttons.iter().skip(1).step_by(2).cloned());
            let mut bottom = vec![editor, settings, mods];
            bottom.extend(self.custom_buttons.iter().step_by(2).cloned());
            bottom.push(exit);
            vec![top, bottom]
        } else {
            let mut rows = vec![vec![play, load], vec![custom, join], vec![editor, settings]];
            let mut row = vec![mods];
            for (index, button) in self.custom_buttons.iter().enumerate() {
                row.push(button.clone());
                if index % 2 == 0 {
                    rows.push(std::mem::take(&mut row));
                }
            }
            row.push(exit);
            rows.push(row);
            rows
        }
    }

    fn layout(&self) -> Vec<(MenuButton, Bounds, bool)> {
        let mut result = Vec::new();
        if self.platform.mobile {
            let rows = self.mobile_rows();
            let size = 120.0 * self.scale;
            let stride = 130.0 * self.scale;
            let y_top = (self.height + rows.len() as f32 * stride) / 2.0
                - if self.width >= self.height {
                    30.0 * self.scale
                } else {
                    0.0
                };
            for (row_index, row) in rows.into_iter().enumerate() {
                let x_start = (self.width - row.len() as f32 * stride) / 2.0 + 5.0 * self.scale;
                for (column, button) in row.into_iter().enumerate() {
                    result.push((
                        button,
                        Bounds::new(
                            x_start + column as f32 * stride,
                            y_top - (row_index + 1) as f32 * stride + 5.0 * self.scale,
                            size,
                            size,
                        ),
                        false,
                    ));
                }
            }
        } else {
            let buttons = self.main_buttons();
            let width = 230.0 * self.scale;
            let height = 70.0 * self.scale;
            let top = (self.height + buttons.len() as f32 * height) / 2.0;
            for (index, button) in buttons.into_iter().enumerate() {
                result.push((
                    button,
                    Bounds::new(
                        self.width / 10.0,
                        top - (index + 1) as f32 * height,
                        width,
                        height,
                    ),
                    false,
                ));
            }
            for (index, button) in self.submenu.iter().enumerate() {
                result.push((
                    button.clone(),
                    Bounds::new(
                        self.width / 10.0 + width,
                        self.submenu_top - (index + 1) as f32 * height,
                        width,
                        height,
                    ),
                    true,
                ));
            }
        }
        result
    }

    // Scene re-hits the mouse every act, even when closing a dialog did not
    // generate a pointer move. Never transfer its touch focus to a menu button.
    pub(crate) fn sync_scene(&mut self, pointer: [f32; 2], covered: bool, root: Option<MenuDialog>) {
        self.pointer = pointer;
        self.covered = covered;
        if let Some(root) = root {
            if !self.dialog.is_some_and(|(id, action)| id == root && !action.hiding()) {
                self.dialog = Some((root, DialogAction::Transparent));
            }
        } else if covered {
            self.dialog = None;
        } else if let Some((_, action)) = &mut self.dialog {
            if !action.hiding() {
                *action = DialogAction::FadeOut { from: action.alpha(), elapsed: 0.0 };
            }
        }
        if self.covered || self.dialog.is_some() {
            self.pressed = None;
        }
    }

    pub(crate) fn draw_dialog(
        &self, id: MenuDialog, shown: bool, list: &mut DrawList,
        draw: impl FnOnce(&mut DrawList),
    ) {
        let motion = self.dialog.filter(|(target, _)| *target == id);
        if shown || motion.is_some() {
            let first = list.commands.len();
            draw(list);
            if let Some((_, action)) = motion {
                let alpha = action.alpha();
                if alpha != 1.0 {
                    for command in &mut list.commands[first..] {
                        command.color.a *= alpha;
                    }
                }
            }
        }
    }

    pub fn update(&mut self, delta_seconds: f32) {
        self.dialog = self.dialog.and_then(|(id, action)| {
            action.act(delta_seconds).map(|next| (id, next))
        });
        // Arc SequenceAction advances a single child per act. clearChildren
        // follows the fade, not the click or the last alpha interpolation.
        match self.submenu_action {
            SubmenuAction::Idle => {}
            SubmenuAction::FadeIn { from, elapsed } => {
                let elapsed = elapsed + delta_seconds;
                if elapsed >= 0.15 {
                    self.submenu_alpha = 1.0;
                    self.submenu_action = SubmenuAction::Idle;
                } else {
                    self.submenu_alpha = Interp::FADE.apply_range(from, 1.0, elapsed / 0.15);
                    self.submenu_action = SubmenuAction::FadeIn { from, elapsed };
                }
            }
            SubmenuAction::Opaque => {
                self.submenu_alpha = 1.0;
                self.submenu_action = SubmenuAction::FadeOut(0.0);
            }
            SubmenuAction::FadeOut(t) => {
                let elapsed = t + delta_seconds;
                if elapsed >= 0.2 {
                    self.submenu_alpha = 0.0;
                    self.submenu_action = SubmenuAction::Clear;
                } else {
                    self.submenu_alpha = 1.0 - Interp::FADE.apply(elapsed / 0.2);
                    self.submenu_action = SubmenuAction::FadeOut(elapsed);
                }
            }
            SubmenuAction::Clear => {
                if self.submenu.iter().any(|b| Some(b.id) == self.pressed) {
                    self.pressed = None;
                }
                self.submenu.clear();
                self.submenu_action = SubmenuAction::Idle;
            }
        }
    }

    fn fade_out(&mut self) {
        if !self.submenu.is_empty() {
            self.submenu_action = SubmenuAction::Opaque;
        }
    }

    pub fn input(&mut self, input: UiInput) -> Vec<UiAction> {
        if !self.visible || self.covered || self.dialog.is_some() {
            return Vec::new();
        }
        match input {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                return Vec::new();
            }
            UiInput::PointerDown | UiInput::PointerUp => {}
            _ => return Vec::new(),
        }
        let hit = self.layout().into_iter().find(|(_, bounds, _)| {
            bounds.contains(self.pointer[0], self.pointer[1])
        });
        match input {
            UiInput::PointerDown => {
                self.pressed = hit.as_ref().map(|(button, _, _)| button.id);
                if !self.console_shown
                    && self
                        .discord_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    self.pressed = Some(u64::MAX);
                }
            }
            UiInput::PointerUp => {
                let pressed = self.pressed.take();
                if pressed == Some(u64::MAX)
                    && self
                        .discord_bounds()
                        .contains(self.pointer[0], self.pointer[1])
                {
                    return vec![UiAction::Discord];
                }
                if let Some((button, bounds, _)) = hit {
                    if pressed != Some(button.id) {
                        return Vec::new();
                    }
                    if self.current_menu == Some(button.id) {
                        self.current_menu = None;
                        self.fade_out();
                    } else if !self.platform.mobile && !button.submenu.is_empty() {
                        self.current_menu = Some(button.id);
                        self.submenu = button.submenu;
                        self.submenu_top = bounds.y + bounds.height;
                        self.submenu_action = SubmenuAction::FadeIn {
                            from: self.submenu_alpha,
                            elapsed: 0.0,
                        };
                    } else {
                        self.current_menu = None;
                        self.fade_out();
                        if let Some(action) = button.action {
                            if self.content_errors
                                && matches!(
                                    action,
                                    UiAction::Campaign
                                        | UiAction::CustomGame
                                        | UiAction::JoinGame
                                        | UiAction::LoadGame
                                        | UiAction::Editor
                                )
                            {
                                return vec![UiAction::ModContentError];
                            }
                            return vec![action];
                        }
                    }
                }
            }
            _ => {}
        }
        Vec::new()
    }

    fn discord_bounds(&self) -> Bounds {
        Bounds::new(
            self.width - 84.0 * self.scale,
            0.0,
            84.0 * self.scale,
            45.0 * self.scale,
        )
    }

    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        if !self.visible {
            return;
        }
        if !self.platform.mobile {
            list.color = alpha(rgba(0x000000ff), 0.6);
            list.rect(self.width / 10.0, 0.0, 230.0 * self.scale, self.height);
            if !self.submenu.is_empty() {
                list.color.a *= self.submenu_alpha;
                list.rect(
                    self.width / 10.0 + 230.0 * self.scale,
                    0.0,
                    230.0 * self.scale,
                    self.height,
                );
            }
        }
        for (button, bounds, submenu) in self.layout() {
            let opacity = if submenu { self.submenu_alpha } else { 1.0 };
            let hover = !self.covered && self.dialog.is_none()
                && bounds.contains(self.pointer[0], self.pointer[1]);
            let style = styles.get(if self.platform.mobile {
                "defaulti"
            } else {
                "flatToggleMenut"
            });
            let state = if self.current_menu == Some(button.id) {
                "checked"
            } else if self.pressed == Some(button.id) {
                "down"
            } else if hover {
                "over"
            } else {
                "up"
            };
            if let Some(drawable) = style.drawable(state) {
                drawable.draw(list, bounds, self.scale, opacity);
            }
            list.color = alpha(WHITE, opacity);
            if self.platform.mobile {
                if let Some(glyph) = icon_code(&button.icon) {
                    crate::ui::icon_draw::centered(
                        list,
                        glyph,
                        [
                            bounds.x + bounds.width / 2.0,
                            bounds.y + bounds.height * 0.64,
                        ],
                    );
                }
                list.text(
                    bundle.resolve(&button.text),
                    [bounds.x + bounds.width / 2.0, bounds.y + 23.0 * self.scale],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            } else {
                if let Some(glyph) = icon_code(&button.icon) {
                    crate::ui::icon_draw::centered(
                        list,
                        glyph,
                        [bounds.x + 26.0 * self.scale, bounds.y + bounds.height / 2.0],
                    );
                }
                list.text(
                    bundle.resolve(&button.text),
                    [bounds.x + 51.0 * self.scale, bounds.y + bounds.height / 2.0],
                    self.scale,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
            }
        }
        let logo_width =
            (self.logo_size[0] * self.scale * self.logo_scale).min(self.width - 20.0 * self.scale);
        let logo_height = logo_width * self.logo_size[1] / self.logo_size[0];
        let x = (self.width / 2.0) as i32 as f32;
        let y = (self.height - self.platform.margin_top - 6.0 - logo_height) as i32 as f32
            + logo_height / 2.0
            - if self.height > self.width {
                30.0 * self.scale
            } else {
                0.0
            }
            - self.platform.mac_notch_height * self.scale;
        list.color = WHITE;
        list.sprite("logo", x, y, logo_width, logo_height, 0.0);
        list.text(
            &self.version,
            [x, y - logo_height / 2.0 - 2.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        if !self.console_shown {
            let bounds = self.discord_bounds();
            list.sprite(
                "discord-banner",
                bounds.x + bounds.width / 2.0,
                bounds.y + bounds.height / 2.0,
                bounds.width,
                bounds.height,
                0.0,
            );
            crate::ui::icon_draw::centered(
                list,
                icon_code("discord").unwrap(),
                [
                    bounds.x + bounds.width / 2.0 + 5.0 * self.scale,
                    bounds.y + bounds.height / 2.0 - 4.5 * self.scale,
                ],
            );
        }
        list.reset();
    }
}
