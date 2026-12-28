// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/core/UI.java (showTextInput)
use super::{
    Bundle, Styles, UiInput,
    dialogs::network_widgets::DialogFrame,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::{
        MenuAssetSource, MenuBuilder, MenuResult, NodeBuilder, StreamImages, UiTree, edit_text,
    },
};
use crate::{
    arc::events::EventListener,
    core::simulation_events::SimulationEvents,
    entities::comp::player_comp::Player,
    game::event_type::TextureStreamEvent,
    graphics::draw::{DrawList, FontKind, align},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    MenuChoose {
        menu_id: i32,
        option: i32,
    },
    TextInputResult {
        text_input_id: i32,
        text: Option<String>,
    },
    SaveSchematic {
        name: String,
        confirmed: bool,
    },
    RunConsole(String),
    MenuBuilderChoose {
        menu_id: i32,
        result: MenuResult,
    },
    OpenUri(String),
    CopyToClipboard(String),
}
type MenuListener = Rc<dyn Fn(&mut Player, i32)>;
type TextInputListener = Rc<dyn Fn(&mut Player, Option<&str>)>;
type MenuBuilderListener = Rc<dyn Fn(&mut Player, &mut MenuResult)>;

#[derive(Clone, Copy)]
enum TextInputTarget {
    Remote(i32),
    SaveSchematic,
    Console,
}

enum RemoteDialogKind {
    Menu {
        menu_id: i32,
        title: String,
        message: String,
        options: Vec<Vec<Option<String>>>,
        follow_up: bool,
    },
    Builder {
        builder: MenuBuilder,
        tree: UiTree,
    },
    TextInput {
        target: TextInputTarget,
        title: String,
        message: String,
        text: String,
        max_length: i32,
        numeric: bool,
        allow_empty: bool,
        cursor: usize,
        selected: bool,
    },
    Confirm {
        message: String,
        command: MenuCommand,
    },
}
struct RemoteDialog {
    identity: u64,
    kind: RemoteDialogKind,
    scroll: f32,
    pane: Bounds,
    buttons: Vec<(usize, Bounds, bool)>,
    content_height: f32,
}

/// The application's one menu registry, including server/plugin callbacks.
/// It owns widget state, not a Net, PlayerWorld, renderer or secondary event bus.
pub struct Menus {
    frame: DialogFrame,
    dialogs: Vec<RemoteDialog>,
    next_identity: u64,
    follow_up_menus: BTreeMap<i32, u64>,
    menu_dialogs: BTreeMap<i32, u64>,
    current_images: Rc<RefCell<BTreeMap<i32, StreamImages>>>,
    menu_listeners: Vec<MenuListener>,
    builder_listeners: Vec<MenuBuilderListener>,
    text_listeners: Vec<TextInputListener>,
    client: bool,
    in_game: bool,
}
impl Default for Menus {
    fn default() -> Self {
        Self {
            frame: DialogFrame::default(),
            dialogs: Vec::new(),
            next_identity: 0,
            follow_up_menus: BTreeMap::new(),
            menu_dialogs: BTreeMap::new(),
            current_images: Rc::new(RefCell::new(BTreeMap::new())),
            menu_listeners: Vec::new(),
            builder_listeners: Vec::new(),
            text_listeners: Vec::new(),
            client: false,
            in_game: false,
        }
    }
}
impl Menus {
    pub fn register_menu(&mut self, listener: impl Fn(&mut Player, i32) + 'static) -> i32 {
        let id = self.menu_listeners.len() as i32;
        self.menu_listeners.push(Rc::new(listener));
        id
    }
    pub fn register_menu_builder(
        &mut self,
        listener: impl Fn(&mut Player, &mut MenuResult) + 'static,
    ) -> i32 {
        let id = self.builder_listeners.len() as i32;
        self.builder_listeners.push(Rc::new(listener));
        id
    }
    pub fn register_text_input(
        &mut self,
        listener: impl Fn(&mut Player, Option<&str>) + 'static,
    ) -> i32 {
        let id = self.text_listeners.len() as i32;
        self.text_listeners.push(Rc::new(listener));
        id
    }
    /// Call after the original MenuOptionChooseEvent has fired on the real bus.
    pub fn menu_choose(&self, player: &mut Player, id: i32, option: i32) {
        if id >= 0 {
            if let Some(listener) = self.menu_listeners.get(id as usize) {
                listener(player, option);
            }
        }
    }
    /// The same result object flows through event listeners, this callback, then wire serialization.
    pub fn menu_builder_choose(&self, player: &mut Player, id: i32, result: &mut MenuResult) {
        if id >= 0 {
            if let Some(listener) = self.builder_listeners.get(id as usize) {
                listener(player, result);
            }
        }
    }
    pub fn text_input_result(&self, player: &mut Player, id: i32, text: Option<&str>) {
        if id >= 0 {
            if let Some(listener) = self.text_listeners.get(id as usize) {
                listener(player, text);
            }
        }
    }
    pub fn texture_listener(&self) -> EventListener<SimulationEvents, TextureStreamEvent> {
        let images = self.current_images.clone();
        EventListener::new(move |_, _, event: &mut TextureStreamEvent| {
            for dialog in images.borrow().values() {
                dialog.texture_streamed(&event.name);
            }
            Ok(())
        })
    }
    pub fn shown(&self) -> bool {
        !self.dialogs.is_empty()
    }
    pub fn cancel_pointer(&mut self) {
        self.frame.pressed = None;
    }
    pub fn editing_text(&self) -> bool {
        matches!(self.dialogs.last().map(|dialog| &dialog.kind),
            Some(RemoteDialogKind::TextInput { .. }))
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        for dialog in &mut self.dialogs {
            if let RemoteDialogKind::Builder { tree, .. } = &mut dialog.kind {
                tree.resize(width, height, scale);
            }
        }
    }
    fn push(&mut self, kind: RemoteDialogKind) -> u64 {
        let identity = self.next_identity;
        self.next_identity += 1;
        self.dialogs.push(RemoteDialog {
            identity,
            kind,
            scroll: 0.0,
            pane: Bounds::default(),
            buttons: Vec::new(),
            content_height: 0.0,
        });
        identity
    }
    pub fn menu(
        &mut self,
        menu_id: i32,
        title: Option<String>,
        message: Option<String>,
        options: Option<Vec<Vec<Option<String>>>>,
    ) {
        self.push(RemoteDialogKind::Menu {
            menu_id,
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            options: options.unwrap_or_default(),
            follow_up: false,
        });
    }
    pub fn follow_up_menu(
        &mut self,
        menu_id: i32,
        title: Option<String>,
        message: Option<String>,
        options: Option<Vec<Vec<Option<String>>>>,
    ) {
        self.hide_follow_up_menu(menu_id);
        let identity = self.push(RemoteDialogKind::Menu {
            menu_id,
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            options: options.unwrap_or_default(),
            follow_up: true,
        });
        self.follow_up_menus.insert(menu_id, identity);
    }
    pub fn hide_follow_up_menu(&mut self, menu_id: i32) {
        if let Some(identity) = self.follow_up_menus.remove(&menu_id) {
            self.dialogs.retain(|dialog| dialog.identity != identity);
        }
    }
    pub fn menu_builder(&mut self, builder: MenuBuilder) -> Vec<MenuCommand> {
        let mut commands = Vec::new();
        if let Some(identity) = self.menu_dialogs.remove(&builder.id) {
            if builder.hide_existing {
                commands.extend(self.close_builder(identity, false));
            }
        }
        let tree = UiTree::new(
            &builder.ui,
            [self.frame.width, self.frame.height],
            self.frame.scale,
        );
        self.current_images
            .borrow_mut()
            .insert(builder.id, tree.streamed_images.clone());
        let id = builder.id;
        let identity = self.push(RemoteDialogKind::Builder { builder, tree });
        self.menu_dialogs.insert(id, identity);
        commands
    }
    pub fn menu_builder_update(&mut self, id: i32, table_id: &str, builder: &NodeBuilder) -> bool {
        let Some(identity) = self.menu_dialogs.get(&id).copied() else {
            return false;
        };
        let dialog = self
            .dialogs
            .iter_mut()
            .find(|dialog| dialog.identity == identity)
            .unwrap();
        let RemoteDialogKind::Builder { tree, .. } = &mut dialog.kind else {
            unreachable!()
        };
        tree.update_table(table_id, builder)
    }
    fn close_builder(&mut self, identity: u64, chosen: bool) -> Vec<MenuCommand> {
        let index = self
            .dialogs
            .iter()
            .position(|dialog| dialog.identity == identity)
            .unwrap();
        let dialog = self.dialogs.remove(index);
        let RemoteDialogKind::Builder { builder, .. } = dialog.kind else {
            unreachable!()
        };
        self.menu_dialogs.remove(&builder.id);
        self.current_images.borrow_mut().remove(&builder.id);
        if !chosen && self.client {
            vec![MenuCommand::MenuBuilderChoose {
                menu_id: builder.id,
                result: MenuResult {
                    token: builder.token,
                    ..MenuResult::default()
                },
            }]
        } else {
            Vec::new()
        }
    }
    pub fn hide_menu_builder(&mut self, menu_id: i32) -> Vec<MenuCommand> {
        match self.menu_dialogs.remove(&menu_id) {
            Some(identity) => self.close_builder(identity, false),
            None => Vec::new(),
        }
    }
    pub fn text_input(
        &mut self,
        text_input_id: i32,
        title: Option<String>,
        message: Option<String>,
        max_length: i32,
        default: Option<String>,
        numeric: bool,
        allow_empty: bool,
    ) {
        let text = default.unwrap_or_default();
        let cursor = text.len();
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::Remote(text_input_id),
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            text,
            max_length,
            numeric,
            allow_empty,
            cursor,
            selected: false,
        });
    }
    // InputHandler.showSchematicSave uses UI.showTextInput, not Call.textInputResult.
    pub fn schematic_name(&mut self) {
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::SaveSchematic,
            title: "@schematic.add".into(),
            message: "@name".into(),
            text: String::new(),
            max_length: 1000,
            numeric: false,
            allow_empty: false,
            cursor: 0,
            selected: false,
        });
    }
    pub fn confirm_schematic_replace(&mut self, name: String) {
        self.push(RemoteDialogKind::Confirm {
            message: "@schematic.replace".into(),
            command: MenuCommand::SaveSchematic {
                name,
                confirmed: true,
            },
        });
    }
    pub fn console_text_input(&mut self) {
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::Console,
            title: "@keybind.console.name".into(),
            message: String::new(),
            text: String::new(),
            max_length: 1000,
            numeric: false,
            allow_empty: false,
            cursor: 0,
            selected: false,
        });
    }
    pub fn open_uri(&mut self, uri: Option<String>, bundle: &Bundle) {
        if let Some(uri) = uri.filter(|uri| is_web_link(uri)) {
            self.push(RemoteDialogKind::Confirm {
                message: bundle.format("linkopen", &[&uri]),
                command: MenuCommand::OpenUri(uri),
            });
        }
    }
    pub fn copy_to_clipboard(&mut self, text: Option<String>, bundle: &Bundle) {
        if let Some(text) = text {
            self.push(RemoteDialogKind::Confirm {
                message: bundle.format("clipboardcopy", &[&text]),
                command: MenuCommand::CopyToClipboard(text),
            });
        }
    }
    pub fn update(
        &mut self,
        network_active: bool,
        client: bool,
        in_game: bool,
    ) -> Vec<MenuCommand> {
        self.client = client;
        self.in_game = in_game;
        let mut commands = Vec::new();
        if !network_active {
            let ids: Vec<_> = self
                .dialogs
                .iter()
                .filter(|dialog| matches!(dialog.kind, RemoteDialogKind::Builder { .. }))
                .map(|dialog| dialog.identity)
                .collect();
            for identity in ids {
                commands.extend(self.close_builder(identity, false));
            }
        }
        commands
    }
    pub fn texture_streamed(&mut self, name: &str) {
        for dialog in self.current_images.borrow().values() {
            dialog.texture_streamed(name);
        }
    }
    fn cancel(&mut self) -> Vec<MenuCommand> {
        let dialog = self.dialogs.last().unwrap();
        if matches!(dialog.kind, RemoteDialogKind::Builder { .. }) {
            return self.close_builder(dialog.identity, false);
        }
        let dialog = self.dialogs.pop().unwrap();
        match dialog.kind {
            RemoteDialogKind::Menu {
                menu_id, follow_up, ..
            } => {
                if follow_up {
                    self.follow_up_menus.remove(&menu_id);
                }
                vec![MenuCommand::MenuChoose {
                    menu_id,
                    option: -1,
                }]
            }
            RemoteDialogKind::TextInput {
                target: TextInputTarget::Remote(text_input_id),
                ..
            } => {
                vec![MenuCommand::TextInputResult {
                    text_input_id,
                    text: None,
                }]
            }
            RemoteDialogKind::TextInput {
                target: TextInputTarget::SaveSchematic,
                ..
            }
            | RemoteDialogKind::TextInput {
                target: TextInputTarget::Console,
                ..
            }
            | RemoteDialogKind::Confirm { .. } => Vec::new(),
            RemoteDialogKind::Builder { .. } => unreachable!(),
        }
    }
    fn activate(&mut self, id: usize) -> Vec<MenuCommand> {
        let dialog = self.dialogs.last_mut().unwrap();
        match &mut dialog.kind {
            RemoteDialogKind::Menu {
                menu_id, follow_up, ..
            } => {
                let command = MenuCommand::MenuChoose {
                    menu_id: *menu_id,
                    option: id as i32,
                };
                if !*follow_up || !self.in_game {
                    self.dialogs.pop();
                }
                vec![command]
            }
            RemoteDialogKind::Builder { .. } => self.cancel(),
            RemoteDialogKind::TextInput { target, text, .. } => {
                if id == 0 {
                    return self.cancel();
                }
                let command = match *target {
                    TextInputTarget::Remote(text_input_id) => MenuCommand::TextInputResult {
                        text_input_id,
                        text: Some(std::mem::take(text)),
                    },
                    TextInputTarget::SaveSchematic => MenuCommand::SaveSchematic {
                        name: std::mem::take(text),
                        confirmed: false,
                    },
                    TextInputTarget::Console => MenuCommand::RunConsole(std::mem::take(text)),
                };
                self.dialogs.pop();
                vec![command]
            }
            RemoteDialogKind::Confirm { command, .. } => {
                let result = if id == 1 {
                    vec![command.clone()]
                } else {
                    Vec::new()
                };
                self.dialogs.pop();
                result
            }
        }
    }
    pub fn input(&mut self, event: UiInput, _bundle: &Bundle) -> Vec<MenuCommand> {
        if self.dialogs.is_empty() {
            return Vec::new();
        }
        if event == UiInput::KeyEscape {
            return self.cancel();
        }
        match &event {
            UiInput::PointerMoved { x, y } => self.frame.pointer = [*x, *y],
            UiInput::PointerDown => {
                self.frame.pressed = self
                    .frame
                    .hits(self.dialogs.last().unwrap().buttons.iter().copied())
            }
            UiInput::PointerUp => {
                let pressed = self.frame.pressed.take();
                let hit = self
                    .frame
                    .hits(self.dialogs.last().unwrap().buttons.iter().copied());
                if let Some(id) = hit.filter(|id| Some(*id) == pressed) {
                    return self.activate(id);
                }
            }
            _ => {}
        }
        let dialog = self.dialogs.last_mut().unwrap();
        if let RemoteDialogKind::Builder { builder, tree } = &mut dialog.kind {
            if let Some(mut result) = tree.input(event) {
                result.token = builder.token;
                let id = builder.id;
                let hide = builder.hide_on_click;
                let identity = dialog.identity;
                let mut commands = if self.client {
                    vec![MenuCommand::MenuBuilderChoose {
                        menu_id: id,
                        result,
                    }]
                } else {
                    Vec::new()
                };
                if hide {
                    commands.extend(self.close_builder(identity, true));
                }
                return commands;
            }
            return Vec::new();
        }
        match &mut dialog.kind {
            RemoteDialogKind::TextInput {
                text,
                max_length,
                numeric,
                allow_empty,
                cursor,
                selected,
                ..
            } => {
                if event == UiInput::KeyEnter && (*allow_empty || !text.is_empty()) {
                    return self.activate(1);
                }
                edit_text(text, cursor, selected, event, *max_length, *numeric);
            }
            RemoteDialogKind::Confirm { .. } if event == UiInput::KeyEnter => {
                return self.activate(1);
            }
            RemoteDialogKind::Menu { .. } => {
                if let UiInput::Scroll { amount } = event {
                    dialog.scroll = (dialog.scroll + amount * 40.0 * self.frame.scale)
                        .clamp(0.0, (dialog.content_height - dialog.pane.height).max(0.0));
                }
            }
            _ => {}
        }
        Vec::new()
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
    ) {
        let s = self.frame.scale;
        let frame = &self.frame;
        for dialog in &mut self.dialogs {
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(0.0, 0.0, frame.width, frame.height),
                    s,
                    1.0,
                );
            dialog.buttons.clear();
            match &mut dialog.kind {
                RemoteDialogKind::Builder { builder, tree } => {
                    let preferred =
                        tree.preferred_size(bundle, styles, atlas, metrics, frame.width - 48.0 * s);
                    let title_height = if builder.title.is_some() {
                        58.0 * s
                    } else {
                        0.0
                    };
                    let footer = 76.0 * s;
                    let panel = if builder.fill_screen {
                        Bounds::new(
                            12.0 * s,
                            8.0 * s,
                            frame.width - 24.0 * s,
                            frame.height - 16.0 * s,
                        )
                    } else {
                        let w = (preferred[0] + 32.0 * s)
                            .max(230.0 * s)
                            .min(frame.width - 24.0 * s);
                        let h = (preferred[1] + title_height + footer + 24.0 * s)
                            .min(frame.height - 16.0 * s);
                        Bounds::new((frame.width - w) / 2.0, (frame.height - h) / 2.0, w, h)
                    };
                    if let Some(background) = styles.get("defaultDialog").drawable("background") {
                        background.draw(list, panel, s, 1.0);
                    }
                    if let Some(title) = &builder.title {
                        list.color = rgba(0xffd37fff);
                        list.text(
                            bundle.resolve(title),
                            [
                                panel.x + panel.width / 2.0,
                                panel.y + panel.height - 24.0 * s,
                            ],
                            s,
                            0.0,
                            align::CENTER,
                            FontKind::Default,
                        );
                        list.rect(
                            panel.x + 8.0 * s,
                            panel.y + panel.height - 50.0 * s,
                            panel.width - 16.0 * s,
                            3.0 * s,
                        );
                    }
                    let area = Bounds::new(
                        panel.x + 16.0 * s,
                        panel.y + footer,
                        panel.width - 32.0 * s,
                        panel.height - title_height - footer - 12.0 * s,
                    );
                    tree.layout(area, bundle, styles, atlas, metrics);
                    tree.draw(list, bundle, styles, metrics);
                    let close = Bounds::new(
                        panel.x + (panel.width - 210.0 * s) / 2.0,
                        panel.y + 8.0 * s,
                        210.0 * s,
                        60.0 * s,
                    );
                    dialog.buttons.push((0, close, true));
                    frame.button(list, bundle, styles, 0, close, "@back", true);
                }
                RemoteDialogKind::Menu {
                    title,
                    message,
                    options,
                    ..
                } => {
                    let width = 400.0 * s;
                    let message_height = metrics.wrapped_height(
                        bundle.resolve(message),
                        FontKind::Default,
                        s,
                        width,
                    );
                    let rows = options.iter().filter(|row| !row.is_empty()).count();
                    let content = message_height + rows as f32 * 58.0 * s;
                    let height = content.min(frame.height - 150.0 * s);
                    let pane = Bounds::new(
                        (frame.width - width) / 2.0,
                        (frame.height - height - 58.0 * s) / 2.0,
                        width,
                        height,
                    );
                    dialog.pane = pane;
                    dialog.content_height = content;
                    list.color = rgba(0xffd37fff);
                    list.text(
                        bundle.resolve(title),
                        [frame.width / 2.0, pane.y + pane.height + 34.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    list.rect(pane.x, pane.y + pane.height + 10.0 * s, width, 4.0 * s);
                    list.push_clip(pane.rect());
                    list.color = WHITE;
                    list.text_wrapped(
                        bundle.resolve(message),
                        [frame.width / 2.0, pane.y + pane.height + dialog.scroll],
                        width,
                        s,
                        align::CENTER | align::TOP,
                        FontKind::Default,
                    );
                    let mut y = pane.y + pane.height + dialog.scroll - message_height;
                    let mut option = 0;
                    for row in options.iter().filter(|row| !row.is_empty()) {
                        y -= 58.0 * s;
                        let full = 400 - (row.len() as i32 - 1) * 8;
                        let ordinary = full / row.len() as i32;
                        let last = full - ordinary * (row.len() as i32 - 1);
                        let actual: f32 = row
                            .iter()
                            .enumerate()
                            .filter(|(_, value)| value.is_some())
                            .map(|(i, _)| {
                                (if i + 1 == row.len() { last } else { ordinary }) as f32 + 8.0
                            })
                            .sum::<f32>()
                            * s;
                        let mut x = frame.width / 2.0 - actual / 2.0;
                        for (i, value) in row.iter().enumerate() {
                            if let Some(value) = value {
                                let w =
                                    (if i + 1 == row.len() { last } else { ordinary }) as f32 * s;
                                let b = Bounds::new(x + 4.0 * s, y + 4.0 * s, w, 50.0 * s);
                                frame.button(list, bundle, styles, option, b, value, true);
                                let visible = intersection_menu(b, pane);
                                dialog.buttons.push((option, visible, true));
                                option += 1;
                                x += w + 8.0 * s;
                            }
                        }
                    }
                    list.pop_clip();
                }
                RemoteDialogKind::TextInput {
                    title,
                    message,
                    text,
                    allow_empty,
                    cursor,
                    selected,
                    ..
                } => {
                    let panel = frame.center(432.0, 260.0);
                    let field = Bounds::new(
                        panel.x + 16.0 * s,
                        panel.y + 90.0 * s,
                        panel.width - 32.0 * s,
                        50.0 * s,
                    );
                    list.color = rgba(0xffd37fff);
                    list.text(
                        bundle.resolve(title),
                        [frame.width / 2.0, panel.y + panel.height],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                    list.rect(
                        field.x,
                        panel.y + panel.height - 28.0 * s,
                        field.width,
                        4.0 * s,
                    );
                    list.color = WHITE;
                    list.text_wrapped(
                        bundle.resolve(message),
                        [frame.width / 2.0, panel.y + panel.height - 44.0 * s],
                        field.width,
                        s,
                        align::CENTER | align::TOP,
                        FontKind::Default,
                    );
                    frame.field(list, field, text, true, true);
                    let offset = metrics.width(&text[..*cursor], FontKind::Default, s);
                    list.color = rgba(0xffd37fff);
                    if *selected {
                        list.color = rgba(0xffd37f55);
                        list.rect(
                            field.x + 8.0 * s,
                            field.y + 6.0 * s,
                            metrics.width(text, FontKind::Default, s),
                            field.height - 12.0 * s,
                        );
                    } else {
                        list.rect(
                            field.x + 8.0 * s + offset,
                            field.y + 6.0 * s,
                            2.0 * s,
                            field.height - 12.0 * s,
                        );
                    }
                    for (id, label) in [(0, "@cancel"), (1, "@ok")] {
                        let b = Bounds::new(
                            frame.width / 2.0 - 124.0 * s + id as f32 * 128.0 * s,
                            panel.y + 12.0 * s,
                            120.0 * s,
                            54.0 * s,
                        );
                        let enabled = id == 0 || *allow_empty || !text.is_empty();
                        dialog.buttons.push((id, b, enabled));
                        frame.button(list, bundle, styles, id, b, label, enabled);
                    }
                }
                RemoteDialogKind::Confirm { message, .. } => {
                    let panel = frame.center(500.0, 230.0);
                    frame.label(list, bundle, message, panel);
                    for (id, label) in [(0, "@cancel"), (1, "@ok")] {
                        let b = frame.footer(id, 2);
                        dialog.buttons.push((id, b, true));
                        frame.button(list, bundle, styles, id, b, label, true);
                    }
                }
            }
        }
        list.reset();
    }
}

/// Matches Menus.openURI's source contract: only HTTP(S) URIs with a host
/// reach the confirmation dialog.
fn is_web_link(uri: &str) -> bool {
    let Some((scheme, rest)) = uri.split_once("://") else {
        return false;
    };
    if !(scheme.eq_ignore_ascii_case("http") || scheme.eq_ignore_ascii_case("https")) {
        return false;
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if authority.is_empty() || authority.chars().any(char::is_whitespace) {
        return false;
    }
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if host.starts_with('[') {
        host.strip_prefix('[')
            .and_then(|value| value.split_once(']'))
            .is_some_and(|(value, suffix)| {
                !value.is_empty()
                    && (suffix.is_empty()
                        || suffix.strip_prefix(':').is_some_and(|port| {
                            !port.is_empty() && port.chars().all(|c| c.is_ascii_digit())
                        }))
            })
    } else {
        let mut parts = host.split(':');
        let host = parts.next().unwrap_or_default();
        let port = parts.next();
        let valid_port = match port {
            None => true,
            Some(port) => !port.is_empty() && port.chars().all(|c| c.is_ascii_digit()),
        };
        !host.is_empty() && parts.next().is_none() && valid_port
    }
}
fn intersection_menu(a: Bounds, b: Bounds) -> Bounds {
    let x = a.x.max(b.x);
    let y = a.y.max(b.y);
    Bounds::new(
        x,
        y,
        (a.x + a.width).min(b.x + b.width) - x,
        (a.y + a.height).min(b.y + b.height) - y,
    )
}

#[cfg(test)]
mod mobile_tests {
    use super::*;

    #[test]
    fn local_prompts_do_not_dispatch_a_network_text_result() {
        let mut menus = Menus::default();
        let bundle = Bundle::default();
        menus.schematic_name();
        assert!(menus.editing_text());
        assert!(menus.input(UiInput::KeyEnter, &bundle).is_empty());
        menus.input(UiInput::Text("first".into()), &bundle);
        menus.input(UiInput::SelectAll, &bundle);
        menus.input(UiInput::Text("铜线".into()), &bundle);
        assert_eq!(
            menus.input(UiInput::KeyEnter, &bundle),
            [MenuCommand::SaveSchematic { name: "铜线".into(), confirmed: false }]
        );
        assert!(!menus.editing_text());
        menus.confirm_schematic_replace("铜线".into());
        assert_eq!(
            menus.input(UiInput::KeyEnter, &bundle),
            [MenuCommand::SaveSchematic { name: "铜线".into(), confirmed: true }]
        );
        menus.console_text_input();
        menus.input(UiInput::Text("42*2".into()), &bundle);
        assert_eq!(menus.input(UiInput::KeyEnter, &bundle), [MenuCommand::RunConsole("42*2".into())]);
        menus.console_text_input();
        assert!(menus.input(UiInput::KeyEscape, &bundle).is_empty());
        assert!(!menus.shown());
        menus.text_input(27, None, None, 3, None, false, false);
        menus.input(UiInput::Text("abcd".into()), &bundle);
        assert_eq!(
            menus.input(UiInput::KeyEnter, &bundle),
            [MenuCommand::TextInputResult { text_input_id: 27, text: Some("abc".into()) }]
        );
    }

    #[test]
    fn a_cancelled_press_cannot_overwrite_on_release() {
        let mut menus = Menus::default();
        let bundle = Bundle::default();
        menus.confirm_schematic_replace("existing".into());
        menus.dialogs[0].buttons.push((1, Bounds::new(5.0, 5.0, 10.0, 10.0), true));
        menus.input(UiInput::PointerMoved { x: 10.0, y: 10.0 }, &bundle);
        menus.input(UiInput::PointerDown, &bundle);
        assert_eq!(menus.frame.pressed, Some(1));
        menus.cancel_pointer();
        assert!(menus.input(UiInput::PointerUp, &bundle).is_empty());
        assert!(menus.shown());
        assert!(menus.input(UiInput::KeyEscape, &bundle).is_empty());
    }
}
