// Source: core/src/mindustry/input/{MobileInput,InputHandler}.java
// Source: core/src/mindustry/ui/fragments/{HudFragment,PlacementFragment}.java
//! Scene controls for the native mobile backend. Touch focus lives in the host;
//! the same button cells supply hit testing, visual state and release actions.
use super::Application;
use mindustry::{
    arc::{graphics::Color, math::Mat, util::Time},
    core::runtime_context::UnitFrameContext,
    game::{
        SchematicLibraryContext,
        event_type::{SchematicCreateEvent, Trigger},
    },
    graphics::{
        Layer, Pal,
        draw::{DrawList, FontKind, align},
    },
    input::{MobileAction, PlaceMode},
    ui::{
        Styles, UiAction,
        dialogs::research_dialog::CampaignView,
        element::{Bounds, TextMetrics, WHITE},
        fonts::icon_code,
        fragments::placement_fragment::PlacementCommand,
        icon_draw,
    },
};
use std::{cell::RefCell, io, rc::Rc};

#[derive(Default)]
pub(super) struct MobileUiState {
    visual_pressed: Option<(MobileButton, i64)>,
    console_messages: Vec<String>,
    console_history: Vec<String>,
    console_scroll: usize,
    mobile_text_input: bool,
}
impl MobileUiState {
    // Arc ClickListener.touchDown/isVisualPressed: preserve taps shorter
    // than one render frame, including taps released between two redraws.
    pub(super) fn press(&mut self, button: Option<MobileButton>) {
        self.visual_pressed = button.map(|button| (button, Time::millis() + 100));
    }
    fn pressed(&self) -> Option<MobileButton> {
        self.visual_pressed
            .filter(|(_, until)| *until > Time::millis())
            .map(|(button, _)| button)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MobileButton {
    Menu,
    Flip,
    Schematics,
    PauseOrPlayers,
    ChatOrLibrary,
    Respawn,
    ConsoleInput,
    ConsoleUp,
    ConsoleDown,
    ConsoleFile,
    ConsoleClose,
    SaveSchematic,
    Input(MobileAction),
    Placement(PlacementCommand),
    Disabled,
}

struct Control {
    action: MobileButton,
    bounds: Bounds,
    icon: &'static str,
    style: &'static str,
    label: Option<&'static str>,
    checked: bool,
    rotation: f32,
}
impl Control {
    fn new(action: MobileButton, bounds: Bounds, icon: &'static str) -> Self {
        Self {
            action,
            bounds,
            icon,
            style: "clearNonei",
            label: None,
            checked: false,
            rotation: 0.0,
        }
    }
    fn toggle(mut self, checked: bool) -> Self {
        self.style = "clearNoneTogglei";
        self.checked = checked;
        self
    }
    fn enabled(mut self, enabled: bool) -> Self {
        if !enabled {
            self.action = MobileButton::Disabled;
        }
        self
    }
    fn label(mut self, text: &'static str) -> Self {
        self.style = "clearTogglet";
        self.label = Some(text);
        self
    }
    fn draw(
        &self,
        list: &mut DrawList,
        styles: &Styles,
        bundle: &mindustry::ui::Bundle,
        metrics: &impl TextMetrics,
        scale: f32,
        pressed: bool,
    ) {
        let disabled = self.action == MobileButton::Disabled;
        let style = styles.get(self.style);
        let state = if disabled && style.drawable("disabled").is_some() {
            "disabled"
        } else if pressed && !disabled {
            "down"
        } else if self.checked {
            "checked"
        } else {
            "up"
        };
        style
            .drawable(state)
            .unwrap()
            .draw(list, self.bounds, scale, 1.0);
        list.color = if disabled { Color::GRAY } else { WHITE };
        let x = self.bounds.x + self.bounds.width * 0.5;
        let y = self.bounds.y + self.bounds.height * 0.5;
        let icon = icon_code(self.icon).unwrap();
        if let Some(label) = self.label {
            let text = bundle.resolve(label);
            let width = metrics.width(text, FontKind::Default, scale);
            let icon_width = metrics.width(&icon.to_string(), FontKind::Icon, scale);
            let gap = 4.0 * scale;
            icon_draw::centered(list, icon, [x - (width + gap) * 0.5, y]);
            list.text(
                text,
                [x + (icon_width + gap) * 0.5, y],
                scale,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        } else if self.rotation != 0.0
            || self.action == MobileButton::Input(MobileAction::RotateSchematic)
        {
            let mut image = Mat::new();
            image.translate(x, y);
            if self.action == MobileButton::Input(MobileAction::RotateSchematic) {
                image.scale(-1.0, 1.0);
            } else {
                image.rotate(self.rotation);
            }
            list.push_transform(image);
            icon_draw::centered(list, icon, [0.0, 0.0]);
            list.pop_transform();
        } else {
            icon_draw::centered(list, icon, [x, y]);
        }
    }
}

#[derive(Default)]
struct MobileLayout {
    top: Option<Bounds>,
    schematic: Option<Bounds>,
    bottom_inset: Option<Bounds>,
    buttons: Vec<Control>,
}
impl MobileLayout {
    fn hit(&self, [x, y]: [f32; 2]) -> Option<MobileButton> {
        self.buttons
            .iter()
            .rev()
            .find(|cell| cell.bounds.contains(x, y))
            .map(|cell| cell.action)
    }

    fn add_schematic(&mut self, left: f32, bottom: f32, scale: f32, can_save: bool) {
        use MobileButton::{Input, SaveSchematic};
        self.schematic = Some(Bounds::new(left, bottom, 108.0 * scale, 158.0 * scale));
        for (index, (button, icon)) in [
            (SaveSchematic, "save"),
            (Input(MobileAction::CancelSchematic), "cancel"),
            (Input(MobileAction::FlipX), "flipX"),
            (Input(MobileAction::FlipY), "flipY"),
            (Input(MobileAction::RotateSchematic), "rotate"),
        ]
        .into_iter()
        .enumerate()
        {
            let bounds = Bounds::new(
                left + (4.0 + (index % 2) as f32 * 50.0) * scale,
                bottom + (104.0 - (index / 2) as f32 * 50.0) * scale,
                50.0 * scale,
                50.0 * scale,
            );
            self.buttons
                .push(Control::new(button, bounds, icon).enabled(index != 0 || can_save));
        }
    }
}

impl Application {
    pub(super) fn cancel_mobile_buttons(&mut self) {
        self.mobile_ui.press(None);
        self.ui.hud.cancel_pointer();
        self.ui.menus.cancel_pointer();
        self.ui.tooltips.cancel_touch_focus();
    }

    pub(super) fn sync_native_mobile_ui(&mut self) {
        let platform = self.ui.menu.platform;
        self.ui.hud.set_mobile_platform(platform);
        if !self.logic.state.is_game() || !self.ui.settings.settings.get_bool("console") {
            self.ui.menu.console_shown = false;
        } else {
            self.ui.hud.shown = true;
        }
        let pressed = match self.mobile_button {
            Some(MobileButton::Placement(command))
                if self.ui.placement.command_at(self.input.pointer) == Some(command) =>
            {
                Some(command)
            }
            _ => match self.mobile_ui.pressed() {
                Some(MobileButton::Placement(command)) => Some(command),
                _ => None,
            },
        };
        self.ui.placement.set_mobile_input(
            self.mobile_input.is_some(),
            self.ui.hud.shown() && self.logic.state.is_game(),
            platform,
            &self.desktop_input.handler,
            &self.logic,
            pressed,
        );
    }

    fn mobile_layout(&self) -> MobileLayout {
        use MobileButton::{ChatOrLibrary, Flip, Input, Menu, PauseOrPlayers, Schematics};
        let mut layout = MobileLayout::default();
        let window = &self.native.as_ref().unwrap().window;
        let scale = window.scale_factor() as f32 * self.ui_scale;
        let platform = self.ui.menu.platform;
        let left = platform.margin_left;
        let bottom = platform.margin_bottom;
        let state = &self.logic.state;
        let handler = &self.desktop_input.handler;
        let settings = &self.ui.settings.settings;
        // HudFragment is a platform preference, even with Settings.keyboard enabled.
        if platform.ios || !handler.logic_hide_hud {
            let top = self.ui.hud.mobile_bar();
            let y = top.y;
            layout.top = Some(top);
            let online = self.net.active();
            let flip = if settings.get_bool("console") {
                "terminal"
            } else if self.ui.hud.shown {
                "downOpen"
            } else {
                "upOpen"
            };
            let pause = if online {
                "players"
            } else if state.is_paused() {
                "play"
            } else {
                "pause"
            };
            let chat = if online {
                "chat"
            } else if state.is_campaign() {
                "tree"
            } else {
                "book"
            };
            let can_pause = online
                || !(state.rules.pause_disabled || (state.is_campaign() && state.after_game_over));
            for (index, (action, icon)) in [
                (Menu, "menu"),
                (Flip, flip),
                (Schematics, "paste"),
                (PauseOrPlayers, pause),
                (ChatOrLibrary, chat),
            ]
            .into_iter()
            .enumerate()
            {
                let bounds = Bounds::new(
                    left + index as f32 * 65.0 * scale,
                    y,
                    65.0 * scale,
                    65.0 * scale,
                );
                layout.buttons.push(
                    Control::new(action, bounds, icon)
                        .enabled(action != PauseOrPlayers || can_pause),
                );
            }
        }
        if let Some(native) = &self.mobile_input
            && self.ui.placement.mobile_toolbar_shown()
        {
            self.add_mobile_toolbar(&mut layout, &native.input);
        }
        if self.ui.menu.console_shown {
            for (index, (action, icon)) in [
                (MobileButton::ConsoleInput, "chat"),
                (MobileButton::ConsoleUp, "upOpen"),
                (MobileButton::ConsoleDown, "downOpen"),
                (MobileButton::ConsoleFile, "fileText"),
                (MobileButton::ConsoleClose, "cancel"),
            ]
            .into_iter()
            .enumerate()
            {
                let bounds = Bounds::new(
                    left + (index as f32 * 62.0 + 4.0) * scale,
                    bottom + 4.0 * scale,
                    58.0 * scale,
                    58.0 * scale,
                );
                let enabled = match action {
                    MobileButton::ConsoleUp => {
                        self.mobile_ui.console_scroll < self.mobile_ui.console_messages.len()
                    }
                    MobileButton::ConsoleDown => self.mobile_ui.console_scroll > 0,
                    _ => true,
                };
                let mut button = Control::new(action, bounds, icon).enabled(enabled);
                button.style = "cleari";
                layout.buttons.push(button);
            }
            return layout;
        }
        let Some(native) = &self.mobile_input else {
            return layout;
        };
        let mobile = &native.input;
        let player = self.logic.players.player(self.local_player_id);
        if mobile.has_schematic(handler) {
            let can_save = mobile.last_schematic.as_ref().unwrap().file.is_none();
            layout.add_schematic(left, bottom, scale, can_save);
            return layout;
        }
        let cancel = mobile.show_cancel(
            handler,
            player,
            &self.logic.world,
            &self.logic.units,
            self.ui.menu.console_shown,
        );
        if cancel {
            let cell = |column: f32| {
                Bounds::new(
                    left + column * 77.5 * scale,
                    bottom,
                    77.5 * scale,
                    50.0 * scale,
                )
            };
            let mut stop = Control::new(Input(MobileAction::Cancel), cell(0.0), "cancel");
            stop.style = "cleari";
            layout.buttons.push(stop);
            let mut pause = Control::new(
                Input(MobileAction::Pause),
                cell(1.0),
                if handler.is_building { "pause" } else { "play" },
            );
            pause.style = "clearTogglei";
            pause.checked = !handler.is_building;
            layout.buttons.push(pause);
        }
        if !(state.is_editor() && settings.get_bool("editor-blocks-shown")) {
            let row = |index: f32| {
                Bounds::new(
                    left,
                    bottom + ((if cancel { 50.0 } else { 0.0 }) + index * 48.0) * scale,
                    155.0 * scale,
                    48.0 * scale,
                )
            };
            if !handler.logic_hide_hud {
                layout.buttons.push(
                    Control::new(Input(MobileAction::Command), row(0.0), "units")
                        .toggle(handler.command_mode)
                        .label("@command"),
                );
            }
            if handler.command_mode {
                layout.buttons.push(
                    Control::new(Input(MobileAction::Queue), row(1.0), "rightOpen")
                        .toggle(mobile.queue_command_mode)
                        .label("@command.queue"),
                );
            }
            if bottom > 0.0 {
                layout.bottom_inset = Some(Bounds::new(left, 0.0, 155.0 * scale, bottom));
            }
        }
        layout
    }

    fn add_mobile_toolbar(&self, layout: &mut MobileLayout, mobile: &mindustry::input::MobileInput) {
        let handler = &self.desktop_input.handler;
        let button = |index, action, icon| {
            Control::new(MobileButton::Input(action), self.ui.placement.toolbar_bounds(index), icon)
        };
        layout.buttons.push(
            button(0, MobileAction::Break, "hammer").toggle(mobile.mode == PlaceMode::Breaking),
        );
        layout.buttons.push(
            button(1, MobileAction::Diagonal, "diagonal")
                .toggle(self.ui.settings.settings.get_bool("swapdiagonal")),
        );
        let arrow = handler.block.as_ref().is_some_and(|block| self.logic.world.resolve_block(block).rotate);
        let mut rotate = button(
            2,
            MobileAction::RotateOrCopy,
            if arrow { "right" } else { "copy" },
        ).toggle(!arrow && mobile.schematic_mode);
        if arrow {
            rotate.rotation = handler.rotation as f32 * 90.0;
        }
        layout.buttons.push(rotate);
        let repair = mobile.schematic_mode || mobile.rebuild_mode;
        if !handler.select_plans.is_empty() || repair {
            let player = self.logic.players.player(self.local_player_id);
            layout.buttons.push(
                button(3, MobileAction::Confirm, if repair { "wrench" } else { "ok" })
                    .toggle(mobile.rebuild_mode)
                    .enabled(!player.dead(&self.logic.world, &self.logic.units)),
            );
        }
    }

    pub(super) fn mobile_hit(&self, point: [f32; 2]) -> Option<MobileButton> {
        if !self.logic.state.is_game() || self.ui.has_dialog() {
            return None;
        }
        if self.ui.hud.mobile_player_hit(point, &self.logic) {
            return Some(MobileButton::Respawn);
        }
        self.mobile_layout().hit(point).or_else(|| {
            self.ui
                .placement
                .command_at(point)
                .map(MobileButton::Placement)
                .or_else(|| {
                    self.ui
                        .placement
                        .command_panel_contains(point)
                        .then_some(MobileButton::Disabled)
                })
        })
    }

    pub(super) fn draw_native_mobile_ui(&mut self) {
        let layout = self.mobile_layout();
        let native = self.native.as_ref().unwrap();
        let scale = native.window.scale_factor() as f32 * self.ui_scale;
        let size = native.window.inner_size();
        let list = &mut self.draw_list;
        let styles = &self.ui.styles;
        list.z = Layer::MAX + 1.0;
        list.reset();
        if let Some(top) = layout.top {
            let margin = self.ui.menu.platform.margin_top;
            if margin > 0.0 {
                list.nine_patch(
                    "pane-right",
                    [top.x, top.y + top.height, top.width, margin],
                    scale,
                );
            }
            styles.drawables["black6"].draw(list, top, scale, 1.0);
            list.color = Pal::GRAY;
            list.rect(
                top.x + top.width - 4.0 * scale,
                top.y,
                4.0 * scale,
                top.height,
            );
            list.rect(top.x, top.y - 4.0 * scale, top.width, 4.0 * scale);
            let state = &self.logic.state;
            if size.height > size.width
                && state.is_paused()
                && self.ui.hud.shown
                && !self.ui.hud.waiting_for_players
            {
                list.color = WHITE;
                list.text(
                    self.ui
                        .bundle
                        .resolve(if state.game_over && state.is_campaign() {
                            "@sector.curlost"
                        } else {
                            "@paused"
                        }),
                    [top.x + top.width * 0.5, top.y + top.height - 10.0 * scale],
                    scale,
                    0.0,
                    align::CENTER,
                    FontKind::Outline,
                );
            }
        }
        if let Some(bounds) = layout.bottom_inset {
            styles.drawables["black6"].draw(list, bounds, scale, 1.0);
        }
        if let Some(bounds) = layout.schematic {
            list.color = WHITE;
            list.nine_patch("pane", bounds.rect(), scale);
        }
        if self.ui.menu.console_shown {
            Self::draw_console(
                &self.mobile_ui,
                &self.ui,
                list,
                native.renderer.font_metrics(),
                size.width as f32,
                scale,
            );
        }
        let recent = self.mobile_ui.pressed();
        for button in layout.buttons {
            let pressed = recent == Some(button.action)
                || self.mobile_button == Some(button.action)
                    && button
                        .bounds
                        .contains(self.input.pointer[0], self.input.pointer[1]);
            button.draw(
                list,
                styles,
                &self.ui.bundle,
                native.renderer.font_metrics(),
                scale,
                pressed,
            );
        }
        list.reset();
    }

    pub(super) fn activate_mobile_button(
        &mut self,
        button: MobileButton,
    ) -> io::Result<Vec<UiAction>> {
        let mut actions = Vec::new();
        match button {
            MobileButton::Disabled => return Ok(actions),
            MobileButton::Input(action) => self.mobile_action(action)?,
            MobileButton::Placement(command) => self.mobile_command(command)?,
            MobileButton::Respawn => self.clear_mobile_unit()?,
            MobileButton::Menu => actions = self.ui.paused_dialog.show(),
            MobileButton::Flip => {
                if self.ui.settings.settings.get_bool("console") {
                    self.ui.menu.console_shown = !self.ui.menu.console_shown;
                } else {
                    self.ui.hud.toggle_menus();
                }
            }
            MobileButton::Schematics => actions.push(UiAction::Schematics),
            MobileButton::PauseOrPlayers if self.net.active() => self.ui.players.toggle(),
            MobileButton::PauseOrPlayers => actions.push(UiAction::TogglePause),
            MobileButton::ChatOrLibrary if self.net.active() => {
                if self.ui.chat.shown {
                    self.ui.chat.hide();
                } else {
                    self.ui.chat.show();
                }
            }
            MobileButton::ChatOrLibrary if self.logic.state.is_campaign() => {
                self.ui.research_dialog.show(
                    &CampaignView {
                        logic: &self.logic,
                        planets: &self.planets,
                        presets: &self.sector_presets,
                        tree: &self.tech_tree,
                        bundle: &self.ui.bundle,
                    },
                    Some(self.logic.state.get_planet()),
                );
            }
            MobileButton::ChatOrLibrary => actions.push(UiAction::Database),
            MobileButton::SaveSchematic | MobileButton::ConsoleInput => {
                if button == MobileButton::SaveSchematic {
                    self.ui.menus.schematic_name();
                } else {
                    self.ui.menus.console_text_input();
                }
                self.mobile_ui.mobile_text_input = true;
                self.native.as_ref().unwrap().window.set_ime_allowed(true);
            }
            MobileButton::ConsoleUp => {
                self.mobile_ui.console_scroll += 1;
            }
            MobileButton::ConsoleDown => {
                self.mobile_ui.console_scroll -= 1;
            }
            MobileButton::ConsoleFile => {
                let request = mindustry::ui::file_chooser::FileChooser::open(["js"])
                    .submit(&self.ui.bundle)
                    .map_err(io::Error::other)?;
                self.queue_native_ui_file(
                    request,
                    super::ui_actions::NativeUiFileRequest::ConsoleScript,
                )?;
            }
            MobileButton::ConsoleClose => {
                self.ui.menu.console_shown = false;
            }
        }
        if actions.is_empty() {
            if let Some(audio) = &mut self.audio {
                audio.play_ui("uiButton");
            }
        }
        self.sync_native_mobile_ui();
        Ok(actions)
    }

    fn draw_console(
        mobile: &MobileUiState,
        ui: &mindustry::ui::Ui,
        list: &mut DrawList,
        metrics: &impl TextMetrics,
        width: f32,
        scale: f32,
    ) {
        let left = ui.menu.platform.margin_left + 4.0 * scale;
        let text_width = width - left - ui.menu.platform.margin_right - 4.0 * scale;
        let mut y = ui.menu.platform.margin_bottom + 68.0 * scale;
        for message in mobile.console_messages.iter().skip(mobile.console_scroll).take(30) {
            let height = metrics.wrapped_height(message, FontKind::Default, scale, text_width);
            list.color = Color { a: 0.7, ..Color::BLACK };
            list.rect(left, y - 2.0, text_width + 4.0 * scale, height + 10.0 * scale);
            y += height;
            list.color = WHITE;
            list.text_wrapped(
                message,
                [left + 2.0 * scale, y + 4.0 * scale],
                text_width,
                scale,
                align::LEFT | align::TOP,
                FontKind::Default,
            );
            y += 10.0 * scale;
        }
    }

    pub(super) fn run_mobile_console(&mut self, text: &str) -> io::Result<()> {
        if text.replace(' ', "").is_empty() {
            return Ok(());
        }
        if text == "clear" {
            self.mobile_ui.console_messages.clear();
            self.mobile_ui.console_history.clear();
            self.mobile_ui.console_scroll = 0;
            return Ok(());
        }
        self.mobile_ui
            .console_messages
            .insert(0, format!("[lightgray]> {}", text.replace('[', "[[")));
        if self
            .mobile_ui
            .console_history
            .first()
            .is_none_or(|old| old != text)
        {
            self.mobile_ui.console_history.insert(0, text.to_owned());
        }
        self.mobile_ui.console_scroll = 0;
        let mut scripts = match self.scripts.take() {
            Some(scripts) => scripts,
            None => mindustry::modding::scripts::Scripts::new().map_err(io::Error::other)?,
        };
        let output = (|| -> io::Result<String> {
            if !scripts.global_loaded() {
                let assets = self.config.assets.clone();
                let mut host = self.console_host(scripts.event_hub());
                scripts
                    .load_global(&assets, &mut host)
                    .map_err(io::Error::other)?;
            }
            let mut host = self.console_host(scripts.event_hub());
            let code = format!(
                "var unit=Vars.player.unit();var player=Vars.player;var team=Vars.player.team();var core=Vars.player.core();var items=core===null?null:core.items;var build=Vars.world.buildWorld(Core.input.mouseWorldX(),Core.input.mouseWorldY());var cursor=Vars.world.tileWorld(Core.input.mouseWorldX(),Core.input.mouseWorldY());\n{text}"
            );
            Ok(scripts.run_console_with_runtime(&code, &mut host))
        })();
        self.scripts = Some(scripts);
        self.mobile_ui.console_messages.insert(
            0,
            output
                .unwrap_or_else(|error| error.to_string())
                .replace('[', "[["),
        );
        Ok(())
    }

    pub(super) fn sync_mobile_console_focus(&mut self) {
        if self.mobile_ui.mobile_text_input && !self.ui.menus.editing_text() {
            self.native.as_ref().unwrap().window.set_ime_allowed(false);
            self.mobile_ui.mobile_text_input = false;
        }
    }

    fn console_host<'a>(
        &'a mut self,
        hub: mindustry::modding::script_host::HostEventHub,
    ) -> mindustry::modding::script_host::GameHost<'a> {
        let mut host = mindustry::modding::script_host::GameHost::new(
            &mut self.logic,
            &self.content,
            &mut self.ui.settings.settings,
            &self.ui.bundle,
            Some(&mut self.net),
            Some(self.local_player_id),
            false,
            hub,
            &mut self.script_event_cursor,
        );
        let size = self.native.as_ref().unwrap().window.inner_size();
        let mouse = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        host.mouse_world = Some((mouse[0], mouse[1]));
        host
    }

    fn mobile_command(&mut self, command: PlacementCommand) -> io::Result<()> {
        let player = self
            .logic
            .players
            .player(self.local_player_id)
            .reference
            .clone();
        let enable = matches!(command, PlacementCommand::Stance(id) if !self.ui.placement.stance_checked(id));
        self.with_input_simulation(|desktop, _, _, _, _, _, _, logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            match command {
                PlacementCommand::Unit(id) => {
                    desktop
                        .handler
                        .command_units
                        .borrow_mut()
                        .retain(|reference| {
                            logic
                                .units
                                .resolve_ref(&logic.world, reference, None)
                                .type_id
                                == id
                        });
                    frame.fire_trigger(
                        &mut logic.world,
                        &mut logic.units,
                        Trigger::UnitCommandChange,
                    )
                }
                PlacementCommand::Command(id) => desktop.handler.set_unit_command_chunked(
                    id,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &player,
                ),
                PlacementCommand::Stance(id) => desktop.handler.set_unit_stance_chunked(
                    id,
                    enable,
                    &mut logic.world,
                    &mut logic.units,
                    &mut logic.combat,
                    &mut frame,
                    &player,
                ),
            }
        })
    }

    fn clear_mobile_unit(&mut self) -> io::Result<()> {
        let player = self.logic.players.player(self.local_player_id);
        if player.dead(&self.logic.world, &self.logic.units) {
            return Ok(());
        }
        let id = player.id;
        self.with_input_simulation(|desktop, _, _, _, _, _, _, logic, services| {
            let mut frame = UnitFrameContext {
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            mindustry::net::input_calls::call_unit_clear(
                &mut frame,
                &mut logic.world,
                &mut logic.units,
                &mut logic.combat,
                Some(id),
            )?;
            desktop.handler.recent_respawn_timer = 1.0;
            desktop.handler.controlled_type = None;
            desktop.handler.dropping_item = false;
            Ok(())
        })
    }

    // InputHandler.showSchematicSave. Use the library object for both
    // SchematicCreateEvent and showInfo, after the library has sorted it.
    pub(super) fn save_mobile_schematic(
        &mut self,
        name: String,
        confirmed: bool,
    ) -> io::Result<()> {
        let existing = self
            .schematics
            .all()
            .iter()
            .find(|s| s.borrow().name() == name)
            .cloned();
        if existing.is_some() && !confirmed {
            self.ui.menus.confirm_schematic_replace(name);
            return Ok(());
        }
        let last = &mut self.mobile_input.as_mut().unwrap().input.last_schematic;
        let schematic = Rc::new(RefCell::new(last.take().unwrap()));
        let context = SchematicLibraryContext {
            registry: &self.content,
            blocks: &self.logic.world.blocks,
            world: &self.logic.world,
            units: &self.logic.units,
            network_client: self.logic.network_client,
            researched: &self.logic.state.rules.researched,
        };
        let created = existing.is_none();
        let (target, result) = if let Some(target) = existing {
            let renderer = &mut self.native.as_mut().unwrap().renderer;
            let result = self
                .schematics
                .overwrite(&target, &schematic, &context, |old| {
                    renderer.dispose_schematic_preview(old)
                });
            (target, result)
        } else {
            {
                let mut value = schematic.borrow_mut();
                value.tags.insert("name".into(), name);
                value.tags.insert("description".into(), String::new());
            }
            let result = self.schematics.add(Rc::clone(&schematic), &context);
            (Rc::clone(&schematic), result)
        };
        *last = Some(schematic.borrow().clone());
        if let Err(error) = result {
            self.ui.show_error_message(error.to_string());
        }
        let index = self
            .schematics
            .all()
            .iter()
            .position(|value| Rc::ptr_eq(value, &target))
            .unwrap();
        self.ui.show_info_fade("@schematic.saved");
        self.ui.schematics.show_info(index);
        if created {
            self.fire_native_ui_event(&mut SchematicCreateEvent {
                schematic: target.clone(),
            })?;
        }
        Ok(())
    }
}
