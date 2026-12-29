// Source: core/src/mindustry/ui/fragments/MenuFragment.java
// Source: core/src/mindustry/ui/MobileButton.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Table.java (button, buttonRow)
// Source: Arc/arc-core/src/arc/scene/ui/ScrollPane.java (noBarPane)
//! Menu definitions, layout, submenu actions, and input. Background world rendering belongs to MenuRenderer.
use crate::arc::{
    math::Interp,
    scene::{
        event::ButtonPress,
        ui::tooltip::{Tooltip, TooltipTarget},
    },
    util::Time,
};
use crate::graphics::draw::{DrawList, FontKind, align};
use crate::input::{Gesture, TouchEvent, TouchPhase, mobile_input::GestureDetector};
use crate::ui::{
    UiAction, UiInput,
    bundle::Bundle,
    element::{Bounds, TextMetrics, WHITE, alpha, rgba},
    fonts::icon_code,
    menu_builder::MenuAssetSource,
    styles::Styles,
};

/// Fonts.getGlyph uses the glyph bitmap's largest dimension as its square
/// Image cell. MobileButton and Table.buttonRow center both rows together.
pub(crate) fn draw_button_label(
    list: &mut DrawList,
    bounds: Bounds,
    icon: Option<char>,
    label: &str,
    mobile: bool,
    paused: bool,
    scale: f32,
    metrics: &impl TextMetrics,
    atlas: &impl MenuAssetSource,
) {
    let [left, right, top, bottom] = if !mobile && !paused {
        [11.0 * scale, 0.0, 0.0, 0.0]
    } else {
        atlas.drawable_padding("button").map(|pad| pad * scale)
    };
    let icon_size = icon.map_or(0.0, |glyph| atlas.glyph_min_size(glyph, FontKind::Icon));
    let width = bounds.width - left - right;
    let center_x = bounds.x + left + width / 2.0;
    let center_y = bounds.y + (bounds.height + bottom - top) / 2.0;
    let (image_center, label_center, label_width) = if mobile {
        let pad = if paused { 4.0 * scale } else { 0.0 };
        let width = width - 2.0 * pad;
        let height = metrics.wrapped_height(label, FontKind::Default, scale, width);
        (
            [center_x, center_y + (height + pad) / 2.0],
            [center_x, center_y - (icon_size + pad) / 2.0],
            width,
        )
    } else {
        (
            [bounds.x + left + icon_size / 2.0, center_y],
            [center_x + icon_size / 2.0, center_y],
            width - icon_size,
        )
    };
    if let Some(glyph) = icon {
        let color = list.color;
        if paused && !mobile {
            // Only buttonRow sets the image tint when its button is disabled.
            list.color = WHITE;
        }
        crate::ui::icon_draw::centered(list, glyph, image_center);
        list.color = color;
    }
    list.text_wrapped(label, label_center, label_width, scale, align::CENTER, FontKind::Default);
}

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

/// MenuFragment and HudFragment paint the side insets in full screen coordinates.
pub(super) fn draw_side_gutters(
    list: &mut DrawList,
    width: f32,
    height: f32,
    scale: f32,
    left: f32,
    right: f32,
) {
    if left > 0.0 {
        list.nine_patch("pane-right", [0.0, 0.0, left, height], scale);
    }
    if right > 0.0 {
        list.nine_patch("pane-left", [width - right, 0.0, right, height], scale);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MenuTarget {
    Button(u64),
    Discord,
    Info,
    BeCheck,
}

#[derive(Clone, Copy)]
enum SubmenuAction {
    None,
    FadeIn { from: f32, elapsed: f32 },
    Opaque,
    FadeOut { elapsed: f32 },
    Clear,
}

struct MenuLayout {
    buttons: Vec<(MenuButton, Bounds, bool)>,
    scroll_max: [f32; 2],
    desktop_x: f32,
}

pub struct MenuFragment {
    pub desktop_buttons: Vec<MenuButton>,
    pub custom_buttons: Vec<MenuButton>,
    pub current_menu: Option<u64>,
    pub platform: MenuPlatform,
    pub visible: bool,
    pub console: super::console_fragment::ConsoleRef,
    pub content_errors: bool,
    pub version: String,
    pub be_check: bool,
    pub be_update_available: bool,
    pub be_time: f32,
    discord_tooltip: Tooltip,
    ui_scale: f32,
    width: f32,
    height: f32,
    scale: f32,
    pub(in crate::ui) pointer: [f32; 2],
    pressed: ButtonPress<MenuTarget>,
    scroll: [f32; 2],
    visual_scroll: [f32; 2],
    gesture: GestureDetector,
    panning: bool,
    velocity: [f32; 2],
    fling_time: f32,
    submenu: Vec<MenuButton>,
    submenu_top: f32,
    submenu_alpha: f32,
    submenu_action: SubmenuAction,
}

impl MenuFragment {
    pub fn console_shown(&self) -> bool {
        self.console.borrow().shown()
    }

    pub fn new(version: String, bundle: &Bundle, ui_scale: i32) -> Self {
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
            console: Default::default(),
            content_errors: false,
            be_check: false,
            be_update_available: false,
            be_time: 0.0,
            discord_tooltip: Tooltip::new(bundle.resolve("@discord")),
            ui_scale: ui_scale.max(25) as f32 / 100.0,
            version,
            width: 0.0,
            height: 0.0,
            scale: 1.0,
            pointer: [-1.0, -1.0],
            pressed: ButtonPress::default(),
            scroll: [0.0; 2],
            visual_scroll: [0.0; 2],
            gesture: GestureDetector::default(),
            panning: false,
            velocity: [0.0; 2],
            fling_time: 0.0,
            submenu: Vec::new(),
            submenu_top: 0.0,
            submenu_alpha: 0.0,
            submenu_action: SubmenuAction::None,
        }
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.width = width;
        self.height = height;
        self.scale = scale;
        self.current_menu = None;
        self.pressed.reset();
        self.gesture.reset();
        self.panning = false;
        self.fling_time = 0.0;
        self.submenu.clear();
        self.submenu_top = 0.0;
        self.submenu_alpha = 0.0;
        self.submenu_action = SubmenuAction::None;
        // ResizeEvent rebuilds the children, not the surrounding ScrollPane.
        for (axis, max) in self.layout().scroll_max.into_iter().enumerate() {
            self.scroll[axis] = self.scroll[axis].min(max);
            self.visual_scroll[axis] = self.visual_scroll[axis].min(max);
        }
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

    fn pane(&self) -> Bounds {
        let p = self.platform;
        Bounds::new(
            p.margin_left,
            p.margin_bottom,
            self.width - p.margin_left - p.margin_right,
            self.height - p.margin_top - p.margin_bottom,
        )
    }

    fn layout(&self) -> MenuLayout {
        let pane = self.pane();
        let s = self.scale;
        let mut buttons = Vec::new();
        let scroll_max;
        let mut desktop_x = 0.0;
        if self.platform.mobile {
            let rows = self.mobile_rows();
            let columns = rows.iter().map(Vec::len).max().unwrap();
            let margin = if self.width >= self.height {
                60.0 * s
            } else {
                0.0
            };
            let grid_width = columns as f32 * 130.0 * s;
            // size(120).pad(5).padTop(4): every row shares the table's column widths.
            let grid_height = rows.len() as f32 * 129.0 * s;
            scroll_max = [
                (grid_width - pane.width).max(0.0),
                (grid_height + margin - pane.height).max(0.0),
            ];
            let x_start = pane.x - self.visual_scroll[0].min(scroll_max[0]).trunc();
            let y_top = pane.y + pane.height + scroll_max[1]
                - (scroll_max[1] - self.visual_scroll[1]).max(0.0).trunc();
            let left = (pane.width - grid_width).max(0.0) / 2.0 + 5.0 * s;
            let top = margin + (pane.height - grid_height - margin).max(0.0) / 2.0 + 4.0 * s;
            let size = (120.0 * s).round();
            for (row_index, row) in rows.into_iter().enumerate() {
                for (column, button) in row.into_iter().enumerate() {
                    buttons.push((
                        button,
                        Bounds::new(
                            x_start + (left + column as f32 * 130.0 * s).round(),
                            y_top - (top + row_index as f32 * 129.0 * s).round() - size,
                            size,
                            size,
                        ),
                        false,
                    ));
                }
            }
        } else {
            let main = self.main_buttons();
            let width = 230.0 * s;
            let height = 70.0 * s;
            // Cell.width applies Scl.product to graphics.getWidth()/10.
            // The physical width already contains the window's DPI factor.
            let left = self.width / 10.0 * self.ui_scale;
            let main_height = main.len() as f32 * height;
            let submenu_height = self.submenu_top + self.submenu.len() as f32 * height;
            scroll_max = [
                (left + width * 2.0 - pane.width).max(0.0),
                (main_height.max(submenu_height) - pane.height).max(0.0),
            ];
            let x = pane.x - self.visual_scroll[0].min(scroll_max[0]).trunc();
            desktop_x = x + left.round();
            let top = pane.y + pane.height + scroll_max[1]
                - (scroll_max[1] - self.visual_scroll[1]).max(0.0).trunc();
            let main_pad = ((pane.height + scroll_max[1]).round() - main_height) / 2.0;
            for (index, button) in main.into_iter().enumerate() {
                buttons.push((
                    button,
                    Bounds::new(
                        desktop_x,
                        top - (main_pad + index as f32 * height).round() - height.round(),
                        width.round(),
                        height.round(),
                    ),
                    false,
                ));
            }
            for (index, button) in self.submenu.iter().enumerate() {
                buttons.push((
                    button.clone(),
                    Bounds::new(
                        x + (left + width).round(),
                        top - (self.submenu_top + index as f32 * height).round() - height.round(),
                        width.round(),
                        height.round(),
                    ),
                    true,
                ));
            }
        }
        MenuLayout {
            buttons,
            scroll_max,
            desktop_x,
        }
    }

    pub fn update(&mut self, delta_seconds: f32) {
        // Arc SequenceAction advances a single child each frame, including
        // the zero-duration alpha(1) and the final clearChildren runnable.
        match self.submenu_action {
            SubmenuAction::None => {}
            SubmenuAction::FadeIn { from, elapsed } => {
                let elapsed = elapsed + delta_seconds;
                self.submenu_alpha = Interp::FADE.apply_range(from, 1.0, (elapsed / 0.15).min(1.0));
                self.submenu_action = if elapsed >= 0.15 {
                    SubmenuAction::None
                } else {
                    SubmenuAction::FadeIn { from, elapsed }
                };
            }
            SubmenuAction::Opaque => {
                self.submenu_alpha = 1.0;
                self.submenu_action = SubmenuAction::FadeOut { elapsed: 0.0 };
            }
            SubmenuAction::FadeOut { elapsed } => {
                let elapsed = elapsed + delta_seconds;
                self.submenu_alpha = 1.0 - Interp::FADE.apply((elapsed / 0.2).min(1.0));
                self.submenu_action = if elapsed >= 0.2 {
                    SubmenuAction::Clear
                } else {
                    SubmenuAction::FadeOut { elapsed }
                };
            }
            SubmenuAction::Clear => {
                self.submenu.clear();
                self.submenu_top = 0.0;
                self.submenu_action = SubmenuAction::None;
            }
        }
        if self.fling_time > 0.0 {
            for (axis, max) in self.layout().scroll_max.into_iter().enumerate() {
                self.scroll[axis] = (self.scroll[axis] + self.velocity[axis] * self.fling_time * delta_seconds)
                    .clamp(0.0, max);
            }
            self.fling_time -= delta_seconds;
        }
        if self.panning || self.fling_time > 0.0 {
            self.visual_scroll = self.scroll;
        } else {
            for (visual, target) in self.visual_scroll.iter_mut().zip(self.scroll) {
                let distance = target - *visual;
                let step = (200.0 * delta_seconds).max(distance.abs() * 7.0 * delta_seconds);
                *visual += distance.clamp(-step, step);
            }
        }
    }

    fn fade_out(&mut self) {
        if !self.submenu.is_empty() {
            self.submenu_action = SubmenuAction::Opaque;
        }
    }

    fn touch(&mut self, phase: TouchPhase) {
        for gesture in self.gesture.handle(TouchEvent {
            phase,
            pointer: 0,
            position: self.pointer,
            time_ns: Time::nanos() as u64,
        }) {
            match gesture {
                Gesture::Pan { delta: [dx, dy], .. } => {
                    self.panning = true;
                    let [mx, my] = self.layout().scroll_max;
                    self.scroll[0] = (self.scroll[0] - dx).clamp(0.0, mx);
                    self.scroll[1] = (self.scroll[1] + dy).clamp(0.0, my);
                    if (mx > 0.0 && dx != 0.0) || (my > 0.0 && dy != 0.0) {
                        self.pressed.cancel();
                    }
                }
                Gesture::PanStop => self.panning = false,
                Gesture::Fling { velocity: [vx, vy] } => {
                    let [mx, my] = self.layout().scroll_max;
                    self.velocity = [
                        if mx > 0.0 && vx.abs() > 150.0 { -vx } else { 0.0 },
                        if my > 0.0 && vy.abs() > 150.0 { vy } else { 0.0 },
                    ];
                    if self.velocity != [0.0; 2] {
                        self.fling_time = 1.0;
                        self.pressed.cancel();
                    }
                }
                _ => {}
            }
        }
    }

    pub fn scroll_horizontal(&mut self, amount: f32) {
        let max_x = self.layout().scroll_max[0];
        self.scroll[0] =
            (self.scroll[0] + amount * self.pane().width * 0.9 / 4.0).clamp(0.0, max_x);
    }

    pub fn input(&mut self, input: UiInput) -> Vec<UiAction> {
        if !self.visible {
            return Vec::new();
        }
        let pane = self.pane();
        match input {
            UiInput::PointerMoved { x, y } => {
                self.pointer = [x, y];
                if self.gesture.touched(0) {
                    self.touch(TouchPhase::Drag);
                }
                return Vec::new();
            }
            UiInput::Scroll { amount } => {
                let max_y = self.layout().scroll_max[1];
                self.scroll[1] =
                    (self.scroll[1] - amount * pane.height * 0.9 / 4.0).clamp(0.0, max_y);
                return Vec::new();
            }
            UiInput::PointerDown | UiInput::PointerUp => {}
            _ => return Vec::new(),
        }
        let [x, y] = self.pointer;
        let layout = self.layout();
        let hit = layout.buttons.into_iter().find(|(_, bounds, _)| {
            pane.contains(x, y) && bounds.contains(x, y)
        });
        let target = if self.be_check && self.be_bounds().contains(x, y) {
            Some(MenuTarget::BeCheck)
        } else if !self.console_shown() && self.discord_bounds().contains(x, y) {
            Some(MenuTarget::Discord)
        } else if self.platform.mobile && !self.console_shown() && self.info_bounds().contains(x, y) {
            Some(MenuTarget::Info)
        } else {
            hit.as_ref()
                .map(|(button, _, _)| MenuTarget::Button(button.id))
        };
        match input {
            UiInput::PointerDown => {
                self.pressed.touch_down(target);
                if pane.contains(x, y)
                    && !matches!(target, Some(MenuTarget::Discord | MenuTarget::Info | MenuTarget::BeCheck))
                {
                    self.fling_time = 0.0;
                    self.touch(TouchPhase::Down);
                }
            }
            UiInput::PointerUp => {
                if self.gesture.touched(0) {
                    self.touch(TouchPhase::Up);
                }
                if self.pressed.release() != target {
                    return Vec::new();
                }
                match target {
                    Some(MenuTarget::BeCheck) => {
                        return vec![UiAction::MenuCommand(crate::ui::menus::MenuCommand::CheckBeUpdate)];
                    }
                    Some(MenuTarget::Discord) => return vec![UiAction::Discord],
                    Some(MenuTarget::Info) => return vec![UiAction::About],
                    Some(MenuTarget::Button(_)) => {}
                    None => return Vec::new(),
                }
                if let Some((button, bounds, _)) = hit {
                    if self.current_menu == Some(button.id) {
                        self.current_menu = None;
                        self.fade_out();
                    } else if !self.platform.mobile && !button.submenu.is_empty() {
                        self.current_menu = Some(button.id);
                        self.submenu = button.submenu;
                        // getY(Align.topLeft) is local to the main button table,
                        // not a stage coordinate. Negative spacer rows occupy zero.
                        let parent_y = pane.y - (layout.scroll_max[1] - self.visual_scroll[1]).max(0.0).trunc();
                        self.submenu_top = (pane.height - (bounds.y + bounds.height - parent_y)).max(0.0);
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

    fn be_bounds(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + pane.width - 200.0 * self.scale,
            pane.y,
            200.0 * self.scale,
            60.0 * self.scale,
        )
    }

    fn discord_bounds(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(
            pane.x + pane.width - 84.0 * self.scale,
            pane.y,
            84.0 * self.scale,
            45.0 * self.scale,
        )
    }

    pub fn discord_tooltip_target(&self) -> TooltipTarget {
        TooltipTarget {
            bounds: self.discord_bounds(),
            tooltip: self.discord_tooltip.clone(),
        }
    }

    fn info_bounds(&self) -> Bounds {
        let pane = self.pane();
        Bounds::new(pane.x, pane.y, 84.0 * self.scale, 45.0 * self.scale)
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
        if !self.visible {
            return;
        }
        let pane = self.pane();
        let layout = self.layout();
        list.push_clip(pane.rect());
        if !self.platform.mobile {
            let width = (230.0 * self.scale).round();
            let background = &styles.drawables["black6"];
            background.draw(
                list,
                Bounds::new(layout.desktop_x, pane.y, width, pane.height),
                self.scale,
                1.0,
            );
            if !self.submenu.is_empty() {
                background.draw(
                    list,
                    Bounds::new(layout.desktop_x + width, pane.y, width, pane.height),
                    self.scale,
                    self.submenu_alpha,
                );
            }
        }
        for (button, bounds, submenu) in layout.buttons {
            let opacity = if submenu { self.submenu_alpha } else { 1.0 };
            let hover = active && pane.contains(self.pointer[0], self.pointer[1])
                && bounds.contains(self.pointer[0], self.pointer[1]);
            let style = styles.get(if self.platform.mobile {
                "defaulti"
            } else {
                "flatToggleMenut"
            });
            let state = if self.pressed.is_visual_pressed(MenuTarget::Button(button.id), hover) {
                "down"
            } else if self.current_menu == Some(button.id) {
                "checked"
            } else if hover {
                "over"
            } else {
                "up"
            };
            if let Some(drawable) = style.drawable(state) {
                drawable.draw(list, bounds, self.scale, opacity);
            }
            list.color = alpha(WHITE, opacity);
            draw_button_label(
                list,
                bounds,
                icon_code(&button.icon),
                bundle.resolve(&button.text),
                self.platform.mobile,
                false,
                self.scale,
                metrics,
                atlas,
            );
        }
        list.pop_clip();
        if !self.console_shown() {
            list.color = WHITE;
            let bounds = self.discord_bounds();
            if active {
                list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
            }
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
        if self.platform.mobile {
            list.color = WHITE;
            let p = self.platform;
            draw_side_gutters(
                list,
                self.width,
                self.height,
                self.scale,
                p.margin_left,
                p.margin_right,
            );
            if p.margin_bottom > 0.0 {
                list.nine_patch(
                    "pane-top",
                    [pane.x, 0.0, pane.width, p.margin_bottom],
                    self.scale,
                );
            }
            if !self.console_shown() {
                let info = self.info_bounds();
                if active {
                    list.cursor_hit(info.rect(), crate::ui::fonts::Cursor::Hand);
                }
                list.sprite(
                    "info-banner",
                    info.x + info.width / 2.0,
                    info.y + info.height / 2.0,
                    info.width,
                    info.height,
                    0.0,
                );
            }
        }
        if self.be_check {
            let bounds = self.be_bounds();
            let over = active && bounds.contains(self.pointer[0], self.pointer[1]);
            if active {
                list.cursor_hit(bounds.rect(), crate::ui::fonts::Cursor::Hand);
            }
            let state = if self.pressed.is_visual_pressed(MenuTarget::BeCheck, over) {
                "down"
            } else if over {
                "over"
            } else {
                "up"
            };
            styles.get("defaultt").drawable(state).unwrap().draw(list, bounds, self.scale, 1.0);
            list.color = if self.be_update_available {
                crate::ui::element::lerp_color(
                    WHITE,
                    crate::graphics::Pal::ACCENT,
                    crate::arc::math::Mathf::absin(self.be_time, 5.0, 1.0),
                )
            } else {
                WHITE
            };
            draw_button_label(
                list, bounds, icon_code("refresh"), bundle.resolve("@be.check"),
                false, true, self.scale, metrics, atlas,
            );
        }
        let logo = atlas.region("logo");
        // TextureRegion.scale includes Draw.scl in world space; MenuFragment
        // needs only the atlas region multiplier, including mod overrides.
        let logo_scale = logo.scale / 0.25;
        let logo_width =
            (logo.width * self.scale * logo_scale).min(self.width - 20.0 * self.scale);
        let logo_height = logo_width * logo.height / logo.width;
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
        list.color = if self.version == "custom build" {
            rgba(0xfc8140aa)
        } else {
            rgba(0xffffffba)
        };
        list.text(
            &self.version,
            [x, y - logo_height / 2.0 - 2.0 * self.scale],
            self.scale,
            0.0,
            align::CENTER | align::TOP,
            FontKind::Outline,
        );
        list.reset();
    }
}
