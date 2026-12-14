// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/core/UI.java (showTextInput)
use super::{
    Bundle, Styles, UiInput,
    dialogs::network_widgets::DialogFrame,
    element::{Bounds, TextMetrics, WHITE, rgba},
    menu_builder::{
        MenuAssetSource, MenuBuilder, MenuResult, NodeBuilder, PaneTouchPhase, StreamImages, UiTree,
        edit_text, label,
    },
};
use crate::{
    arc::events::EventListener,
    core::simulation_events::SimulationEvents,
    entities::comp::player_comp::Player,
    game::event_type::TextureStreamEvent,
    graphics::draw::{DrawList, FontKind, align},
};
use std::{cell::RefCell, collections::BTreeMap, path::PathBuf, rc::Rc};

#[path = "ui_hot_reload.rs"]
mod ui_hot_reload;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PingTarget {
    Minimap([f32; 2]),
    WorldCursor,
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    Ping { target: PingTarget, text: String },
    MenuChoose {
        menu_id: i32,
        option: i32,
    },
    TextInputResult {
        text_input_id: i32,
        text: Option<String>,
    },
    MenuBuilderChoose {
        menu_id: i32,
        result: MenuResult,
    },
    PreviewInfo(String),
    OpenUri(String),
    CopyToClipboard(String),
}
#[derive(Clone)]
pub enum MenuListener {
    Native(Rc<dyn Fn(&mut Player, i32)>),
    Script(crate::modding::console_menu_host::ScriptMenuListener),
}
#[derive(Clone)]
pub enum TextInputListener {
    Native(Rc<dyn Fn(&mut Player, Option<&str>)>),
    Script(crate::modding::console_menu_host::ScriptMenuListener),
}
#[derive(Clone)]
pub enum MenuBuilderListener {
    Native(Rc<dyn Fn(&mut Player, &MenuResult)>),
    Script(crate::modding::console_menu_host::ScriptMenuListener),
}

#[derive(Default)]
struct ListenerStore {
    menu: Vec<MenuListener>,
    builder: Vec<MenuBuilderListener>,
    text: Vec<TextInputListener>,
}

/// The one application listener store, shared by native and script registration.
/// Returned callbacks own their leases and do not retain a borrow of the store.
#[derive(Clone, Default)]
pub struct MenuListeners(Rc<RefCell<ListenerStore>>);
impl MenuListeners {
    pub fn register_menu(&self, listener: impl Fn(&mut Player, i32) + 'static) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.menu.len() as i32;
        store.menu.push(MenuListener::Native(Rc::new(listener)));
        id
    }
    pub fn register_menu_builder(
        &self,
        listener: impl Fn(&mut Player, &MenuResult) + 'static,
    ) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.builder.len() as i32;
        store.builder.push(MenuBuilderListener::Native(Rc::new(listener)));
        id
    }
    pub fn register_text_input(
        &self,
        listener: impl Fn(&mut Player, Option<&str>) + 'static,
    ) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.text.len() as i32;
        store.text.push(TextInputListener::Native(Rc::new(listener)));
        id
    }
    pub fn register_script_menu(
        &self,
        listener: crate::modding::console_menu_host::ScriptMenuListener,
    ) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.menu.len() as i32;
        store.menu.push(MenuListener::Script(listener));
        id
    }
    pub fn register_script_builder(
        &self,
        listener: crate::modding::console_menu_host::ScriptMenuListener,
    ) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.builder.len() as i32;
        store.builder.push(MenuBuilderListener::Script(listener));
        id
    }
    pub fn register_script_text(
        &self,
        listener: crate::modding::console_menu_host::ScriptMenuListener,
    ) -> i32 {
        let mut store = self.0.borrow_mut();
        let id = store.text.len() as i32;
        store.text.push(TextInputListener::Script(listener));
        id
    }
    /// Query only after firing MenuOptionChooseEvent, as in Menus.menuChoose.
    pub fn menu_listener(&self, id: i32) -> Option<MenuListener> {
        if id < 0 { return None; }
        self.0.borrow().menu.get(id as usize).cloned()
    }
    /// Query only after firing MenuBuilderOptionChooseEvent.
    pub fn builder_listener(&self, id: i32) -> Option<MenuBuilderListener> {
        if id < 0 { return None; }
        self.0.borrow().builder.get(id as usize).cloned()
    }
    /// Query only after firing TextInputEvent.
    pub fn text_listener(&self, id: i32) -> Option<TextInputListener> {
        if id < 0 { return None; }
        self.0.borrow().text.get(id as usize).cloned()
    }
}

#[derive(Clone, Copy)]
enum TextInputTarget { Remote(i32), Ping(PingTarget) }
impl TextInputTarget {
    fn result(self, text: Option<String>) -> Vec<MenuCommand> {
        match self {
            Self::Remote(text_input_id) => vec![MenuCommand::TextInputResult { text_input_id, text }],
            Self::Ping(target) => text.into_iter().map(|text| MenuCommand::Ping { target, text }).collect(),
        }
    }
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
    Preview {
        hot_reload: ui_hot_reload::UiHotReload,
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

/// A shared handle to the application's actual menu widgets and listeners.
/// Each method releases the state borrow before returned commands are handled.
#[derive(Clone)]
pub struct Menus(Rc<RefCell<MenusState>>);

impl Default for Menus {
    fn default() -> Self {
        Self(Rc::new(RefCell::new(MenusState::default())))
    }
}

impl Menus {
    pub fn listeners(&self) -> MenuListeners {
        self.0.borrow().listeners()
    }
    pub fn register_menu(&mut self, listener: impl Fn(&mut Player, i32) + 'static) -> i32 {
        self.0.borrow_mut().register_menu(listener)
    }
    pub fn register_menu_builder(
        &mut self,
        listener: impl Fn(&mut Player, &MenuResult) + 'static,
    ) -> i32 {
        self.0.borrow_mut().register_menu_builder(listener)
    }
    pub fn register_text_input(
        &mut self,
        listener: impl Fn(&mut Player, Option<&str>) + 'static,
    ) -> i32 {
        self.0.borrow_mut().register_text_input(listener)
    }
    pub fn texture_listener(&self) -> EventListener<SimulationEvents, TextureStreamEvent> {
        self.0.borrow().texture_listener()
    }
    pub fn shown(&self) -> bool {
        self.0.borrow().shown()
    }
    pub(super) fn take_button_click(&self) -> bool {
        std::mem::take(&mut self.0.borrow_mut().button_clicked)
    }
    pub(super) fn take_base_dialog_hides(&self) -> usize {
        std::mem::take(&mut self.0.borrow_mut().base_dialog_hides)
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.0.borrow_mut().resize(width, height, scale);
    }
    pub fn menu(
        &mut self,
        menu_id: i32,
        title: Option<String>,
        message: Option<String>,
        options: Option<Vec<Vec<Option<String>>>>,
    ) {
        self.0.borrow_mut().menu(menu_id, title, message, options);
    }
    pub fn follow_up_menu(
        &mut self,
        menu_id: i32,
        title: Option<String>,
        message: Option<String>,
        options: Option<Vec<Vec<Option<String>>>>,
    ) {
        self.0.borrow_mut().follow_up_menu(menu_id, title, message, options);
    }
    pub fn hide_follow_up_menu(&mut self, menu_id: i32) {
        self.0.borrow_mut().hide_follow_up_menu(menu_id);
    }
    pub fn menu_builder(&mut self, builder: MenuBuilder) -> Vec<MenuCommand> {
        self.0.borrow_mut().menu_builder(builder)
    }
    pub fn menu_builder_update(&mut self, id: i32, table_id: &str, builder: &NodeBuilder) -> bool {
        self.0.borrow_mut().menu_builder_update(id, table_id, builder)
    }
    pub fn hide_menu_builder(&mut self, menu_id: i32) -> Vec<MenuCommand> {
        self.0.borrow_mut().hide_menu_builder(menu_id)
    }
    pub fn request_ui_hot_reload(&mut self) {
        self.0.borrow_mut().request_ui_hot_reload();
    }
    pub fn take_ui_hot_reload_request(&mut self) -> bool {
        self.0.borrow_mut().take_ui_hot_reload_request()
    }
    pub fn show_hot_reload(&mut self, path: PathBuf) {
        self.0.borrow_mut().show_hot_reload(path);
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
        self.0.borrow_mut().text_input(
            text_input_id, title, message, max_length, default, numeric, allow_empty,
        );
    }
    pub fn ping_text(&mut self, target: PingTarget, message: String) {
        self.0.borrow_mut().ping_text(target, message);
    }
    pub fn open_uri(&mut self, uri: Option<String>, bundle: &Bundle) {
        self.0.borrow_mut().open_uri(uri, bundle);
    }
    pub fn copy_to_clipboard(&mut self, text: Option<String>, bundle: &Bundle) {
        self.0.borrow_mut().copy_to_clipboard(text, bundle);
    }
    pub fn update(
        &mut self,
        network_active: bool,
        client: bool,
        in_game: bool,
    ) -> Vec<MenuCommand> {
        self.0.borrow_mut().update(network_active, client, in_game)
    }
    pub fn texture_streamed(&mut self, name: &str) {
        self.0.borrow_mut().texture_streamed(name);
    }
    pub fn act(&mut self, delta: f32) {
        self.0.borrow_mut().act(delta);
    }
    pub fn cancel_pointer(&mut self) {
        self.0.borrow_mut().cancel_pointer();
    }
    pub fn input_scroll(&mut self, amount_x: f32, amount_y: f32, bundle: &Bundle) -> Vec<MenuCommand> {
        self.0.borrow_mut().input_scroll(amount_x, amount_y, bundle)
    }
    pub fn input_touch(&mut self, id: u64, point: [f32; 2], phase: PaneTouchPhase) -> Vec<MenuCommand> {
        self.0.borrow_mut().input_touch(id, point, phase)
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<MenuCommand> {
        self.0.borrow_mut().input(event, bundle)
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
    ) {
        self.0.borrow_mut().draw(list, bundle, styles, atlas, metrics);
    }
}

/// The application's one menu registry, including server/plugin callbacks.
/// It owns widget state, not a Net, PlayerWorld, renderer or secondary event bus.
struct MenusState {
    frame: DialogFrame,
    button_clicked: bool,
    base_dialog_hides: usize,
    footer_touch: Option<(u64, u64)>,
    dialogs: Vec<RemoteDialog>,
    next_identity: u64,
    follow_up_menus: BTreeMap<i32, u64>,
    menu_dialogs: BTreeMap<i32, u64>,
    current_images: Rc<RefCell<BTreeMap<i32, StreamImages>>>,
    preview_images: Rc<RefCell<Option<StreamImages>>>,
    listeners: MenuListeners,
    ui_hot_reload_request: bool,
    client: bool,
    in_game: bool,
}
impl Default for MenusState {
    fn default() -> Self {
        Self {
            frame: DialogFrame::default(),
            button_clicked: false,
            base_dialog_hides: 0,
            footer_touch: None,
            dialogs: Vec::new(),
            next_identity: 0,
            follow_up_menus: BTreeMap::new(),
            menu_dialogs: BTreeMap::new(),
            current_images: Rc::new(RefCell::new(BTreeMap::new())),
            preview_images: Rc::new(RefCell::new(None)),
            listeners: MenuListeners::default(),
            ui_hot_reload_request: false,
            client: false,
            in_game: false,
        }
    }
}
impl MenusState {
    pub fn listeners(&self) -> MenuListeners {
        self.listeners.clone()
    }
    pub fn register_menu(&mut self, listener: impl Fn(&mut Player, i32) + 'static) -> i32 {
        self.listeners.register_menu(listener)
    }
    pub fn register_menu_builder(
        &mut self,
        listener: impl Fn(&mut Player, &MenuResult) + 'static,
    ) -> i32 {
        self.listeners.register_menu_builder(listener)
    }
    pub fn register_text_input(
        &mut self,
        listener: impl Fn(&mut Player, Option<&str>) + 'static,
    ) -> i32 {
        self.listeners.register_text_input(listener)
    }
    pub fn texture_listener(&self) -> EventListener<SimulationEvents, TextureStreamEvent> {
        let images = self.current_images.clone();
        let preview_images = self.preview_images.clone();
        EventListener::new(move |_, _, event: &mut TextureStreamEvent| {
            for dialog in images.borrow().values() {
                dialog.texture_streamed(&event.name());
            }
            if let Some(dialog) = preview_images.borrow().as_ref() {
                dialog.texture_streamed(&event.name());
            }
            Ok(())
        })
    }
    pub fn shown(&self) -> bool {
        !self.dialogs.is_empty()
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
        for dialog in &mut self.dialogs {
            match &mut dialog.kind {
                RemoteDialogKind::Builder { tree, .. }
                | RemoteDialogKind::Preview { tree, .. } => tree.resize(width, height, scale),
                _ => {}
            }
        }
    }

    pub fn request_ui_hot_reload(&mut self) {
        self.ui_hot_reload_request = true;
    }

    pub fn take_ui_hot_reload_request(&mut self) -> bool {
        std::mem::take(&mut self.ui_hot_reload_request)
    }

    pub fn show_hot_reload(&mut self, path: PathBuf) {
        let previews: Vec<_> = self.dialogs.iter().filter_map(|dialog| {
            matches!(dialog.kind, RemoteDialogKind::Preview { .. }).then_some(dialog.identity)
        }).collect();
        for identity in previews {
            self.close_preview(identity);
        }

        let mut hot_reload = ui_hot_reload::UiHotReload::new(path);
        let builder = hot_reload.load().unwrap_or_else(preview_error_builder);
        let tree = UiTree::new(&builder, [self.frame.width, self.frame.height], self.frame.scale);
        *self.preview_images.borrow_mut() = Some(tree.streamed_images.clone());
        self.push(RemoteDialogKind::Preview { hot_reload, tree });
    }

    fn close_preview(&mut self, identity: u64) {
        let index = self.dialogs.iter().position(|dialog| dialog.identity == identity).unwrap();
        let dialog = self.dialogs.remove(index);
        let RemoteDialogKind::Preview { .. } = dialog.kind else { unreachable!() };
        *self.preview_images.borrow_mut() = None;
        self.base_dialog_hides += 1;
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
        // Menus.MenuDialog extends BaseDialog. Replacing it can hide and
        // show the same menu ID between two scene updates.
        self.base_dialog_hides += 1;
        self.menu_dialogs.remove(&builder.id);
        self.current_images.borrow_mut().remove(&builder.id);
        if !chosen && self.client {
            vec![MenuCommand::MenuBuilderChoose {
                menu_id: builder.id,
                result: {
                    let result = MenuResult::default();
                    result.borrow_mut().token = builder.token;
                    result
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
    pub fn ping_text(&mut self, target: PingTarget, message: String) {
        self.push(RemoteDialogKind::TextInput { target: TextInputTarget::Ping(target),
            title: String::new(), message, text: String::new(), max_length: 40,
            numeric: false, allow_empty: false, cursor: 0, selected: false });
    }
    pub fn open_uri(&mut self, uri: Option<String>, bundle: &Bundle) {
        if let Some(uri) = uri {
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
        let mut preview_images = None;
        let viewport = [self.frame.width, self.frame.height];
        let scale = self.frame.scale;
        for dialog in &mut self.dialogs {
            if let RemoteDialogKind::Preview { hot_reload, tree } = &mut dialog.kind {
                if let Some(builder) = hot_reload.reload_if_changed() {
                    let builder = builder.unwrap_or_else(preview_error_builder);
                    *tree = UiTree::new(&builder, viewport, scale);
                    preview_images = Some(tree.streamed_images.clone());
                }
            }
        }
        if preview_images.is_some() {
            *self.preview_images.borrow_mut() = preview_images;
        }
        commands
    }
    pub fn texture_streamed(&mut self, name: &str) {
        for dialog in self.current_images.borrow().values() {
            dialog.texture_streamed(name);
        }
        if let Some(dialog) = self.preview_images.borrow().as_ref() {
            dialog.texture_streamed(name);
        }
    }
    fn cancel(&mut self) -> Vec<MenuCommand> {
        let dialog = self.dialogs.last().unwrap();
        match dialog.kind {
            RemoteDialogKind::Builder { .. } => return self.close_builder(dialog.identity, false),
            RemoteDialogKind::Preview { .. } => {
                self.close_preview(dialog.identity);
                return Vec::new();
            }
            _ => {}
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
            RemoteDialogKind::TextInput { target, .. } => target.result(None),
            RemoteDialogKind::Confirm { .. } => {
                self.base_dialog_hides += 1;
                Vec::new()
            }
            RemoteDialogKind::Builder { .. } | RemoteDialogKind::Preview { .. } => unreachable!(),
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
            RemoteDialogKind::Preview { .. } => self.cancel(),
            RemoteDialogKind::TextInput { target, text, .. } => {
                if id == 0 {
                    return self.cancel();
                }
                let commands = target.result(Some(text.clone()));
                self.dialogs.pop();
                commands
            }
            RemoteDialogKind::Confirm { command, .. } => {
                let result = if id == 1 {
                    vec![command.clone()]
                } else {
                    Vec::new()
                };
                self.dialogs.pop();
                self.base_dialog_hides += 1;
                result
            }
        }
    }
    pub fn act(&mut self, delta: f32) {
        for dialog in &mut self.dialogs {
            match &mut dialog.kind {
                RemoteDialogKind::Builder { tree, .. }
                | RemoteDialogKind::Preview { tree, .. } => tree.act(delta),
                _ => {}
            }
        }
    }
    pub fn cancel_pointer(&mut self) {
        self.frame.pressed = None;
        self.footer_touch = None;
        for dialog in &mut self.dialogs {
            match &mut dialog.kind {
                RemoteDialogKind::Builder { tree, .. }
                | RemoteDialogKind::Preview { tree, .. } => tree.cancel_pointer(),
                _ => {}
            }
        }
    }
    pub fn input_scroll(&mut self, amount_x: f32, amount_y: f32, bundle: &Bundle) -> Vec<MenuCommand> {
        if let Some(RemoteDialog {
            kind: RemoteDialogKind::Builder { tree, .. } | RemoteDialogKind::Preview { tree, .. },
            ..
        }) = self.dialogs.last_mut() {
            tree.scroll_scene(amount_x, amount_y);
            Vec::new()
        } else {
            self.input(UiInput::Scroll { amount: amount_y }, bundle)
        }
    }
    pub fn input_touch(&mut self, id: u64, point: [f32; 2], phase: PaneTouchPhase) -> Vec<MenuCommand> {
        let Some(dialog) = self.dialogs.last() else { return Vec::new(); };
        if !matches!(dialog.kind, RemoteDialogKind::Builder { .. } | RemoteDialogKind::Preview { .. }) {
            return Vec::new();
        }
        let identity = dialog.identity;
        if self.footer_touch.is_some_and(|(_, owner)| owner != identity) {
            self.footer_touch = None;
            self.frame.pressed = None;
        }
        if self.footer_touch.is_some_and(|(touch, _)| touch == id) {
            self.frame.pointer = point;
            match phase {
                PaneTouchPhase::Ended => {
                    self.footer_touch = None;
                    let pressed = self.frame.pressed.take();
                    let hit = self.frame.hits(dialog.buttons.iter().copied());
                    if let Some(button) = hit.filter(|button| Some(*button) == pressed) {
                        self.button_clicked = true;
                        self.cancel_pointer();
                        return self.activate(button);
                    }
                }
                PaneTouchPhase::Cancelled => {
                    self.footer_touch = None;
                    self.frame.pressed = None;
                }
                PaneTouchPhase::Started | PaneTouchPhase::Moved => {}
            }
            return Vec::new();
        }
        if matches!(phase, PaneTouchPhase::Started) && self.footer_touch.is_none() {
            self.frame.pointer = point;
            if let Some(button) = self.frame.hits(dialog.buttons.iter().copied()) {
                self.frame.pressed = Some(button);
                self.footer_touch = Some((id, identity));
                return Vec::new();
            }
        }
        let dialog = self.dialogs.last_mut().unwrap();
        if let RemoteDialogKind::Builder { builder, tree } = &mut dialog.kind {
            let result = tree.input_touch(id, point, phase, &mut self.button_clicked);
            if tree.take_cancel_touch_focus() {
                self.frame.pressed = None;
                self.footer_touch = None;
            }
            if let Some(result) = result {
                let (id, token, hide) = (builder.id, builder.token, builder.hide_on_click);
                return self.builder_result(identity, id, token, hide, result);
            }
        }
        if let RemoteDialogKind::Preview { tree, .. } = &mut dialog.kind {
            let result = tree.input_touch(id, point, phase, &mut self.button_clicked);
            if tree.take_cancel_touch_focus() {
                self.frame.pressed = None;
                self.footer_touch = None;
            }
            if let Some(result) = result {
                return self.preview_result(result);
            }
        }
        Vec::new()
    }
    fn builder_result(
        &mut self, identity: u64, id: i32, token: i64, hide: bool, result: MenuResult,
    ) -> Vec<MenuCommand> {
        result.borrow_mut().token = token;
        let mut commands = if self.client {
            vec![MenuCommand::MenuBuilderChoose { menu_id: id, result }]
        } else {
            Vec::new()
        };
        if hide {
            commands.extend(self.close_builder(identity, true));
        }
        commands
    }

    fn preview_result(&mut self, result: MenuResult) -> Vec<MenuCommand> {
        vec![MenuCommand::PreviewInfo(result.to_string())]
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
                    self.button_clicked = true;
                    return self.activate(id);
                }
            }
            _ => {}
        }
        let dialog = self.dialogs.last_mut().unwrap();
        if let RemoteDialogKind::Builder { builder, tree } = &mut dialog.kind {
            let result = tree.input(event, &mut self.button_clicked);
            if tree.take_cancel_touch_focus() {
                self.frame.pressed = None;
                self.footer_touch = None;
            }
            if let Some(result) = result {
                let (id, token, hide) = (builder.id, builder.token, builder.hide_on_click);
                let identity = dialog.identity;
                return self.builder_result(identity, id, token, hide, result);
            }
            return Vec::new();
        }
        if let RemoteDialogKind::Preview { tree, .. } = &mut dialog.kind {
            let result = tree.input(event, &mut self.button_clicked);
            if tree.take_cancel_touch_focus() {
                self.frame.pressed = None;
                self.footer_touch = None;
            }
            if let Some(result) = result {
                return self.preview_result(result);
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
                RemoteDialogKind::Preview { tree, .. } => {
                    let preferred =
                        tree.preferred_size(bundle, styles, atlas, metrics, frame.width - 48.0 * s);
                    let title_height = 58.0 * s;
                    let footer = 76.0 * s;
                    let width = (preferred[0] + 32.0 * s)
                        .max(230.0 * s)
                        .min(frame.width - 24.0 * s);
                    let height = (preferred[1] + title_height + footer + 24.0 * s)
                        .min(frame.height - 16.0 * s);
                    let panel = Bounds::new(
                        (frame.width - width) / 2.0,
                        (frame.height - height) / 2.0,
                        width,
                        height,
                    );
                    if let Some(background) = styles.get("defaultDialog").drawable("background") {
                        background.draw(list, panel, s, 1.0);
                    }
                    list.color = rgba(0xffd37fff);
                    list.text(
                        "Mindustry DSL Preview",
                        [panel.x + panel.width / 2.0, panel.y + panel.height - 24.0 * s],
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
fn preview_error_builder(error: String) -> NodeBuilder {
    NodeBuilder::table().add(label(format!("[red]Error reading file![]\n{error}")))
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
