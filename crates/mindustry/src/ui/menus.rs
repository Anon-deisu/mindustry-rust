// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/builder/UiHotReload.java
// Source: core/src/mindustry/core/UI.java (showTextInput)
use super::{
    Bundle, Styles, UiInput,
    dialogs::load_dialog::{SaveDialogCommand, SaveDialogKind},
    dialogs::network_widgets::DialogFrame,
    element::{Bounds, TextMetrics, WHITE, rgba},
    fonts::icon_code,
    fragments::menu_fragment::MenuPlatform,
    menu_builder::{
        MenuAssetSource, MenuBuilder, MenuResult, NodeBuilder, StreamImages, UiTree, label, table,
    },
};
use crate::{
    arc::{
        events::EventListener,
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFilter, TextFieldInput, TextFieldKey,
            TextFieldStyle,
        },
    },
    core::simulation_events::SimulationEvents,
    entities::comp::player_comp::Player,
    game::event_type::TextureStreamEvent,
    graphics::draw::{DrawList, FontKind, align},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    rc::Rc,
    time::{Instant, SystemTime},
};

#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    SaveDialog(SaveDialogKind, SaveDialogCommand),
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
    PingLocation {
        map_position: Option<[f32; 2]>,
        text: String,
    },
    RunConsole(String),
    Pause(super::dialogs::paused_dialog::PauseConfirmation),
    Planet(super::dialogs::planet_dialog::PlanetCommand),
    PreviewResult(MenuResult),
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
    SaveName(SaveDialogKind, Option<i32>),
    SaveSchematic,
    RenameSector(crate::type_::SectorId),
    PingLocation(Option<[f32; 2]>),
    Console,
}

struct InputField {
    field: TextField,
    // Dialog construction can precede the first frame with a loaded font.
    initial: Option<(String, i32, bool)>,
}
impl InputField {
    fn new(default: String, max_length: i32, numeric: bool) -> Self {
        let mut field = TextField::default();
        field.set_focused(true);
        Self {
            field,
            initial: Some((default, max_length, numeric)),
        }
    }
    fn prepare(&mut self, metrics: &impl TextMetrics) {
        if let Some((default, max_length, numeric)) = self.initial.take() {
            // UI.showTextInput sets the default *before* installing the filter and limit.
            self.field.set_text(&default, metrics);
            self.field.max_length = max_length as usize;
            self.field.filter = numeric.then_some(TextFieldFilter::DigitsOnly);
            self.field
                .set_cursor_position(default.encode_utf16().count());
        }
    }
}

struct UiHotReload {
    file: PathBuf,
    last_update: Option<SystemTime>,
    changed: Option<Instant>,
}
impl UiHotReload {
    fn new(file: PathBuf) -> Self {
        let last_update = fs::metadata(&file).and_then(|m| m.modified()).ok();
        Self {
            file,
            last_update,
            changed: None,
        }
    }
    fn modified(&mut self) -> bool {
        let update = fs::metadata(&self.file).and_then(|m| m.modified()).ok();
        if update != self.last_update {
            self.last_update = update;
            self.changed = Some(Instant::now());
        }
        if self
            .changed
            .is_some_and(|time| time.elapsed().as_millis() > 100)
        {
            self.changed = None;
            true
        } else {
            false
        }
    }
    fn reload(&self, frame: &DialogFrame) -> UiTree {
        let build = |ui: &NodeBuilder| UiTree::new(ui, [frame.width, frame.height], frame.scale);
        let load = || -> io::Result<UiTree> {
            let text = fs::read_to_string(&self.file)?;
            match NodeBuilder::parse(&text) {
                Ok(ui) => build(&ui),
                Err(error) => {
                    // Java String.split drops trailing empty lines; the last line uses the full error.
                    let lines: Vec<_> = text.trim_end_matches('\n').split('\n').collect();
                    if error.line > 0 && error.line < lines.len() {
                        let line = lines[error.line - 1].trim_matches(|ch| ch <= ' ');
                        build(
                            &table()
                                .add(label(format!("[red]Error:[] {error}\n\nLine: [red]{line}"))),
                        )
                    } else {
                        Err(io::Error::new(io::ErrorKind::InvalidData, error))
                    }
                }
            }
        };
        load().unwrap_or_else(|error| {
            build(
                &table().add(
                    label(format!("[red]Error reading file![] \n{error}")).label_align("center"),
                ),
            )
            .expect("a label has no slider arguments")
        })
    }
}

enum BuilderSource {
    Remote(MenuBuilder),
    Preview(UiHotReload),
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
        source: BuilderSource,
        tree: UiTree,
    },
    TextInput {
        target: TextInputTarget,
        title: String,
        message: String,
        input: InputField,
        allow_empty: bool,
    },
    Confirm {
        title: String,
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
        matches!(
            self.dialogs.last().map(|dialog| &dialog.kind),
            Some(RemoteDialogKind::TextInput { .. })
        )
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        match &self.dialogs.last()?.kind {
            RemoteDialogKind::Builder { tree, .. } => tree.focused_text_field_id(),
            RemoteDialogKind::TextInput { input, .. } if input.field.focused() => {
                Some(input.field.instance_id())
            }
            _ => None,
        }
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        for dialog in &mut self.dialogs {
            match &mut dialog.kind {
                RemoteDialogKind::Builder { tree, .. } => tree.cancel_native_repeat(id),
                RemoteDialogKind::TextInput { input, .. } => input.field.cancel_native_repeat(id),
                _ => {}
            }
        }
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
        self.frame.pressed = None;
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
    pub fn open_preview(&mut self, file: PathBuf) {
        let preview = UiHotReload::new(file);
        let tree = preview.reload(&self.frame);
        self.push(RemoteDialogKind::Builder {
            source: BuilderSource::Preview(preview),
            tree,
        });
    }
    pub fn menu_builder(&mut self, builder: MenuBuilder) -> io::Result<Vec<MenuCommand>> {
        let tree = UiTree::new(
            &builder.ui,
            [self.frame.width, self.frame.height],
            self.frame.scale,
        )?;
        let mut commands = Vec::new();
        if let Some(identity) = self.menu_dialogs.remove(&builder.id) {
            if builder.hide_existing {
                commands.extend(self.close_builder(identity, false));
            }
        }
        self.current_images
            .borrow_mut()
            .insert(builder.id, tree.streamed_images.clone());
        let id = builder.id;
        let identity = self.push(RemoteDialogKind::Builder {
            source: BuilderSource::Remote(builder),
            tree,
        });
        self.menu_dialogs.insert(id, identity);
        Ok(commands)
    }
    pub fn menu_builder_update(
        &mut self,
        id: i32,
        table_id: &str,
        builder: &NodeBuilder,
    ) -> io::Result<bool> {
        let Some(identity) = self.menu_dialogs.get(&id).copied() else {
            return Ok(false);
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
        let RemoteDialogKind::Builder { source, .. } = dialog.kind else {
            unreachable!()
        };
        let BuilderSource::Remote(builder) = source else {
            return Vec::new();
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
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::Remote(text_input_id),
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            input: InputField::new(default.unwrap_or_default(), max_length, numeric),
            allow_empty,
        });
    }
    pub fn save_name(&mut self, kind: SaveDialogKind, slot: Option<i32>, name: String) {
        let (title, message, length) = if slot.is_some() {
            ("@save.rename", "@save.rename.text", 32)
        } else {
            ("@save", "@save.newslot", 30)
        };
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::SaveName(kind, slot),
            title: title.into(),
            message: message.into(),
            input: InputField::new(name, length, false),
            allow_empty: false,
        });
    }
    // InputHandler.showSchematicSave uses UI.showTextInput, not Call.textInputResult.
    pub fn schematic_name(&mut self) {
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::SaveSchematic,
            title: "@schematic.add".into(),
            message: "@name".into(),
            input: InputField::new(String::new(), 1000, false),
            allow_empty: false,
        });
    }
    pub fn confirm(
        &mut self,
        title: impl Into<String>,
        message: impl Into<String>,
        command: MenuCommand,
    ) {
        self.push(RemoteDialogKind::Confirm {
            title: title.into(),
            message: message.into(),
            command,
        });
    }
    pub fn confirm_schematic_replace(&mut self, name: String) {
        self.confirm(
            "@confirm",
            "@schematic.replace",
            MenuCommand::SaveSchematic {
                name,
                confirmed: true,
            },
        );
    }
    pub fn rename_sector(&mut self, sector: crate::type_::SectorId, name: String) {
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::RenameSector(sector),
            title: "@sectors.rename".into(),
            message: "@name".into(),
            input: InputField::new(name, 32, false),
            allow_empty: false,
        });
    }
    pub fn confirm_sector_abandon(&mut self, sector: crate::type_::SectorId) {
        self.confirm(
            "@confirm",
            "@sector.abandon.confirm",
            MenuCommand::Planet(
                super::dialogs::planet_dialog::PlanetCommand::AbandonSector(sector),
            ),
        );
    }
    // MinimapFragment copies its converted point; DesktopInput reads the
    // current world cursor only when the text dialog is confirmed.
    pub fn ping_text_input(&mut self, map_position: Option<[f32; 2]>) {
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::PingLocation(map_position),
            title: String::new(),
            message: "@ping.text".into(),
            input: InputField::new(String::new(), 40, false),
            allow_empty: false,
        });
    }
    pub fn console_text_input(&mut self) {
        // ConsoleFragment uses a fresh Arc Input.TextInput with its default
        // title, empty input allowed, and no length limit.
        self.push(RemoteDialogKind::TextInput {
            target: TextInputTarget::Console,
            title: String::new(),
            message: String::new(),
            input: InputField::new(String::new(), 0, false),
            allow_empty: true,
        });
    }
    pub fn open_uri(&mut self, uri: Option<String>, bundle: &Bundle) {
        if let Some(uri) = uri.filter(|uri| is_web_link(uri)) {
            self.confirm("@confirm", bundle.format("linkopen", &[&uri]), MenuCommand::OpenUri(uri));
        }
    }
    pub fn copy_to_clipboard(&mut self, text: Option<String>, bundle: &Bundle) {
        if let Some(text) = text {
            self.confirm(
                "@confirm",
                bundle.format("clipboardcopy", &[&text]),
                MenuCommand::CopyToClipboard(text),
            );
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
        let mut closing = Vec::new();
        for dialog in &mut self.dialogs {
            if let RemoteDialogKind::Builder { source, tree } = &mut dialog.kind {
                match source {
                    BuilderSource::Remote(_) if !network_active => closing.push(dialog.identity),
                    BuilderSource::Preview(preview) => {
                        if preview.modified() {
                            *tree = preview.reload(&self.frame);
                        }
                    }
                    _ => {}
                }
            }
        }
        for identity in closing {
            commands.extend(self.close_builder(identity, false));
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
                target:
                    TextInputTarget::SaveSchematic
                    | TextInputTarget::SaveName(_, _)
                    | TextInputTarget::RenameSector(_)
                    | TextInputTarget::PingLocation(_)
                    | TextInputTarget::Console,
                ..
            }
            | RemoteDialogKind::Confirm { .. } => Vec::new(),
            RemoteDialogKind::Builder { .. } => unreachable!(),
        }
    }
    fn activate(&mut self, id: usize) -> io::Result<Vec<MenuCommand>> {
        let dialog = self.dialogs.last_mut().unwrap();
        Ok(match &mut dialog.kind {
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
            RemoteDialogKind::TextInput {
                target,
                input,
                allow_empty,
                ..
            } => {
                if id == 0 {
                    return Ok(self.cancel());
                }
                let text = input.field.text().map_err(io::Error::other)?;
                if text.is_empty() && !*allow_empty {
                    return Ok(Vec::new());
                }
                let command = match *target {
                    TextInputTarget::Remote(text_input_id) => MenuCommand::TextInputResult {
                        text_input_id,
                        text: Some(text),
                    },
                    TextInputTarget::SaveName(kind, slot) => MenuCommand::SaveDialog(
                        kind,
                        match slot {
                            Some(id) => SaveDialogCommand::Rename(id, text),
                            None => SaveDialogCommand::Add(text),
                        },
                    ),
                    TextInputTarget::SaveSchematic => MenuCommand::SaveSchematic {
                        name: text,
                        confirmed: false,
                    },
                    TextInputTarget::PingLocation(map_position) => {
                        MenuCommand::PingLocation { map_position, text }
                    }
                    TextInputTarget::Console => MenuCommand::RunConsole(text),
                    TextInputTarget::RenameSector(sector) => MenuCommand::Planet(
                        super::dialogs::planet_dialog::PlanetCommand::RenameSector {
                            sector,
                            name: text,
                        },
                    ),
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
        })
    }
    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
        text_commands: &mut Vec<TextFieldCommand>,
    ) -> io::Result<Vec<MenuCommand>> {
        if self.dialogs.is_empty() {
            return Ok(Vec::new());
        }
        if event == UiInput::KeyEscape {
            return Ok(self.cancel());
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
        if let RemoteDialogKind::Builder { source, tree } = &mut dialog.kind {
            if let Some(mut result) = tree.input(event, metrics, text_commands)? {
                let BuilderSource::Remote(builder) = source else {
                    return Ok(vec![MenuCommand::PreviewResult(result)]);
                };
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
                return Ok(commands);
            }
            return Ok(Vec::new());
        }
        match &mut dialog.kind {
            RemoteDialogKind::TextInput { input, .. } => {
                input.prepare(metrics);
                let field = &mut input.field;
                if matches!(
                    event,
                    UiInput::KeyEnter
                        | UiInput::KeyShiftEnter
                        | UiInput::TextField(TextFieldInput::KeyDown {
                            key: TextFieldKey::Enter,
                            ..
                        })
                ) && field.composition.is_none()
                {
                    return self.activate(1);
                }
                let [x, y] = self.frame.pointer;
                if event == UiInput::PointerDown && !field.bounds.contains(x, y) {
                    field.set_focused(false);
                }
                for command in field.input(&event, metrics).commands {
                    match command {
                        TextFieldCommand::Typed(_) => {}
                        TextFieldCommand::TraverseFocus { .. } => {
                            text_commands.push(TextFieldCommand::OnscreenKeyboard(false));
                        }
                        command => text_commands.push(command),
                    }
                }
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
        Ok(Vec::new())
    }
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        atlas: &impl MenuAssetSource,
        metrics: &impl TextMetrics,
        platform: MenuPlatform,
    ) {
        let s = self.frame.scale;
        let frame = &self.frame;
        let scene = Bounds::new(
            platform.margin_left,
            platform.margin_bottom,
            frame.width - platform.margin_left - platform.margin_right,
            frame.height - platform.margin_top - platform.margin_bottom,
        );
        let panel = |list: &mut DrawList, width: f32, height: f32| {
            let [left, right, top, bottom] = atlas.drawable_padding("window-empty").map(|p| p * s);
            let x = scene.x + ((scene.width - width - left - right) / 2.0).round();
            let y = scene.y + ((scene.height - height - top - bottom) / 2.0).round();
            styles
                .get("defaultDialog")
                .drawable("background")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(x, y, width + left + right, height + top + bottom),
                    s,
                    1.0,
                );
            Bounds::new(x + left, y + bottom, width, height)
        };
        let icon_button = |list: &mut DrawList, id, button: Bounds, label: &str, icon: &str| {
            frame.button(list, bundle, styles, id, button, "", true);
            let font = FontKind::Default;
            let label = bundle.resolve(label);
            let icon = icon_code(icon).unwrap();
            let icon_width = atlas.glyph_min_size(icon, FontKind::Icon);
            let x = button.x + button.width / 2.0;
            let y = button.y + button.height / 2.0;
            super::icon_draw::centered(
                list,
                icon,
                [x - metrics.width(label, font, s) / 2.0 - 2.0 * s, y],
            );
            list.text(
                label,
                [x + icon_width / 2.0 + 2.0 * s, y],
                s,
                0.0,
                align::CENTER,
                font,
            );
        };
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
                RemoteDialogKind::Builder { source, tree } => {
                    let (title, fill_screen) = match source {
                        BuilderSource::Remote(builder) => {
                            (builder.title.as_deref(), builder.fill_screen)
                        }
                        BuilderSource::Preview(_) => (Some("Mindustry DSL Preview"), true),
                    };
                    let font = FontKind::Default;
                    let title = title.map(|text| bundle.resolve(text));
                    let line = metrics.line_height(font, s);
                    let title_height = if title.is_some() {
                        line + 11.0 * s
                    } else {
                        0.0
                    };
                    // Dialog.pad(3) around cont and buttons, plus buttons.defaults().pad(3).
                    let footer = 76.0 * s;
                    let [left, right, top, bottom] =
                        atlas.drawable_padding("window-empty").map(|p| p * s);
                    let max_w = scene.width - left - right;
                    let max_h = scene.height - top - bottom;
                    let content = if fill_screen {
                        panel(list, max_w, max_h)
                    } else {
                        let preferred =
                            tree.preferred_size(bundle, styles, atlas, metrics, max_w - 6.0 * s);
                        let title_width = title.map_or(0.0, |text| metrics.width(text, font, s));
                        let width = (preferred[0] + 6.0 * s).max(222.0 * s).max(title_width);
                        let height = preferred[1] + title_height + footer + 6.0 * s;
                        panel(list, width.min(max_w), height.min(max_h))
                    };
                    let cx = content.x + content.width / 2.0;
                    let top = content.y + content.height;
                    list.push_clip(content.rect());
                    if let Some(title) = title {
                        list.color = rgba(0xffd37fff);
                        list.text(title, [cx, top - line / 2.0], s, 0.0, align::CENTER, font);
                        list.rect(
                            content.x + 4.0 * s,
                            top - line - 7.0 * s,
                            content.width - 8.0 * s,
                            3.0 * s,
                        );
                    }
                    let area = Bounds::new(
                        content.x + 3.0 * s,
                        content.y + footer + 3.0 * s,
                        content.width - 6.0 * s,
                        content.height - title_height - footer - 6.0 * s,
                    );
                    tree.layout(area, bundle, styles, atlas, metrics);
                    tree.draw(list, bundle, styles, metrics);
                    let close =
                        Bounds::new(cx - 105.0 * s, content.y + 6.0 * s, 210.0 * s, 64.0 * s);
                    dialog.buttons.push((0, close, true));
                    icon_button(list, 0, close, "@back", "left");
                    list.pop_clip();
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
                    input,
                    allow_empty,
                    ..
                } => {
                    let font = FontKind::Default;
                    let title = bundle.resolve(title);
                    let message = bundle.resolve(message);
                    let title_height = metrics.wrapped_height(title, font, s, f32::INFINITY);
                    let message_height = metrics.wrapped_height(message, font, s, f32::INFINITY);
                    let message_width = metrics.width(message, font, s);
                    let width = (400.0 * s).max(message_width) + 12.0 * s;
                    let content = panel(
                        list,
                        width.max(metrics.width(title, font, s)),
                        title_height + message_height + 144.0 * s,
                    );
                    let cx = content.x + content.width / 2.0;
                    let top = content.y + content.height;
                    list.color = rgba(0xffd37fff);
                    list.text(
                        title,
                        [content.x, top - title_height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        font,
                    );
                    list.rect(
                        cx - 200.0 * s,
                        top - title_height - 9.0 * s,
                        400.0 * s,
                        4.0 * s,
                    );
                    list.color = WHITE;
                    list.text(
                        message,
                        [
                            cx - message_width / 2.0,
                            content.y + 130.0 * s + message_height / 2.0,
                        ],
                        s,
                        0.0,
                        align::LEFT,
                        font,
                    );
                    input.prepare(metrics);
                    let field = &mut input.field;
                    field.scale = s;
                    field.mobile = platform.mobile;
                    field.style = TextFieldStyle::from_style(styles.get("defaultField"), atlas, s);
                    field.set_bounds(
                        Bounds::new(cx - 200.0 * s, content.y + 74.0 * s, 400.0 * s, 50.0 * s),
                        metrics,
                    );
                    field.draw(list, metrics, 1.0);
                    for (id, label) in [(0, "@cancel"), (1, "@ok")] {
                        let b = Bounds::new(
                            cx - 124.0 * s + id as f32 * 128.0 * s,
                            content.y + 7.0 * s,
                            120.0 * s,
                            54.0 * s,
                        );
                        let enabled = id == 0 || *allow_empty || !field.text_utf16().is_empty();
                        dialog.buttons.push((id, b, enabled));
                        frame.button(list, bundle, styles, id, b, label, enabled);
                    }
                }
                RemoteDialogKind::Confirm { title, message, .. } => {
                    let font = FontKind::Default;
                    let message = bundle.resolve(message);
                    let title = bundle.resolve(title);
                    let title_height = metrics.line_height(font, s);
                    let width = if platform.mobile { 400.0 } else { 500.0 } * s;
                    let height = metrics.wrapped_height(message, font, s, width);
                    let content = panel(
                        list,
                        (width + 14.0 * s).max(metrics.width(title, font, s)),
                        title_height + height + 89.0 * s,
                    );
                    let cx = content.x + content.width / 2.0;
                    let top = content.y + content.height;
                    list.color = rgba(0xffd37fff);
                    list.text(
                        title,
                        [cx, top - title_height / 2.0],
                        s,
                        0.0,
                        align::CENTER,
                        font,
                    );
                    list.rect(
                        content.x + 4.0 * s,
                        top - title_height - 7.0 * s,
                        content.width - 8.0 * s,
                        3.0 * s,
                    );
                    list.color = WHITE;
                    list.text_wrapped(
                        message,
                        [cx, content.y + 71.0 * s + height / 2.0],
                        width,
                        s,
                        align::CENTER,
                        font,
                    );
                    for (id, icon, label) in [(0, "cancel", "@cancel"), (1, "ok", "@ok")] {
                        let button = Bounds::new(
                            cx - 202.0 * s + id as f32 * 204.0 * s,
                            content.y + 5.0 * s,
                            200.0 * s,
                            54.0 * s,
                        );
                        dialog.buttons.push((id, button, true));
                        icon_button(list, id, button, label, icon);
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
    use crate::ui::element::TextFieldLayout;

    struct Font;
    impl TextMetrics for Font {
        fn width(&self, text: &str, _: FontKind, scale: f32) -> f32 {
            text.encode_utf16().count() as f32 * scale
        }
        fn line_height(&self, _: FontKind, scale: f32) -> f32 {
            scale
        }
        fn wrapped_height(&self, _: &str, _: FontKind, scale: f32, _: f32) -> f32 {
            scale
        }
        fn has_glyph(&self, character: u16, _: FontKind) -> bool {
            character >= 32
        }
        fn text_field_layout(&self, text: &[u16], _: FontKind, scale: f32) -> TextFieldLayout {
            TextFieldLayout {
                positions: (0..=text.len()).map(|i| i as f32 * scale).collect(),
                font_offset: 0.0,
                cursor_x: 0.0,
                cap_height: scale,
                descent: 0.0,
                line_height: scale,
            }
        }
    }
    fn input(menus: &mut Menus, event: UiInput) -> Vec<MenuCommand> {
        menus.input(event, &Font, &mut Vec::new()).unwrap()
    }

    #[test]
    fn local_prompts_do_not_dispatch_a_network_text_result() {
        let mut menus = Menus::default();
        menus.schematic_name();
        assert!(menus.editing_text());
        assert!(input(&mut menus, UiInput::KeyEnter).is_empty());
        input(&mut menus, UiInput::Text("first".into()));
        input(&mut menus, UiInput::SelectAll);
        input(&mut menus, UiInput::Text("铜线".into()));
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::SaveSchematic {
                name: "铜线".into(),
                confirmed: false
            }]
        );
        assert!(!menus.editing_text());
        menus.confirm_schematic_replace("铜线".into());
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::SaveSchematic {
                name: "铜线".into(),
                confirmed: true
            }]
        );
        menus.console_text_input();
        input(&mut menus, UiInput::Text("42*2".into()));
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::RunConsole("42*2".into())]
        );
        menus.console_text_input();
        assert!(input(&mut menus, UiInput::KeyEscape).is_empty());
        assert!(!menus.shown());
        menus.text_input(27, None, None, 3, None, false, false);
        input(&mut menus, UiInput::Text("abcd".into()));
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::TextInputResult {
                text_input_id: 27,
                text: Some("abc".into())
            }]
        );
    }

    #[test]
    fn a_cancelled_press_cannot_overwrite_on_release() {
        let mut menus = Menus::default();
        menus.confirm_schematic_replace("existing".into());
        menus.dialogs[0]
            .buttons
            .push((1, Bounds::new(5.0, 5.0, 10.0, 10.0), true));
        input(&mut menus, UiInput::PointerMoved { x: 10.0, y: 10.0 });
        input(&mut menus, UiInput::PointerDown);
        assert_eq!(menus.frame.pressed, Some(1));
        menus.cancel_pointer();
        assert!(input(&mut menus, UiInput::PointerUp).is_empty());
        assert!(menus.shown());
        assert!(input(&mut menus, UiInput::KeyEscape).is_empty());
    }
}
