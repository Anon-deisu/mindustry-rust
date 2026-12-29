// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/ui/builder/UiHotReload.java
// Source: core/src/mindustry/core/UI.java (showTextInput)
use super::{
    Bundle, Styles, UiInput,
    dialogs::base_dialog::{BaseDialogLayout, DialogFade, draw_dialog_button},
    dialogs::editor_maps_dialog::EditorMapsCommand,
    dialogs::load_dialog::{SaveDialogCommand, SaveDialogKind},
    dialogs::loadout_dialog::{LoadoutCommand, LoadoutOwner},
    dialogs::logic_dialog::LogicDialogAction,
    dialogs::mods_dialog::ModsCommand,
    dialogs::network_widgets::DialogFrame,
    dialogs::{schematic_tags::SchematicTagCommand, schematics_dialog::SchematicCommand},
    element::{Bounds, TextMetrics, WHITE, ellipsis, rgba},
    fragments::menu_fragment::MenuPlatform,
    fragments::player_list_fragment::PlayerListCommand,
    menu_builder::{
        MenuAssetSource, MenuBuilder, MenuResult, NodeBuilder, StreamImages, UiTree, label, table,
    },
};
use crate::{
    arc::{
        events::EventListener,
        input::TextInput,
        scene::ui::scroll_pane::ScrollPane,
        scene::ui::text_field::{
            TextField, TextFieldCommand, TextFieldFilter, TextFieldInput, TextFieldKey,
            TextFieldStyle,
        },
    },
    core::simulation_events::SimulationEvents,
    editor::{
        map_assets_dialog::{MapAssetKey, MapAssetsCommand},
        map_processors_dialog::MapProcessorsCommand,
    },
    entities::{comp::player_comp::Player, entity_pool::EntityHandle},
    game::{SchematicHandle, event_type::TextureStreamEvent},
    graphics::draw::{DrawList, FontKind, align},
    world::{BuildingRef, blocks::logic::LogicBlock},
};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    fs, io,
    path::PathBuf,
    rc::Rc,
    time::{Instant, SystemTime},
};

/// InputHandler.showSchematicSave captures both the selected schematic and,
/// once a duplicate name was found, the particular library entry to overwrite.
#[derive(Clone, Debug)]
pub struct SchematicSave {
    pub schematic: SchematicHandle,
    pub name: String,
    pub replacement: Option<SchematicHandle>,
}
impl PartialEq for SchematicSave {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name
            && Rc::ptr_eq(&self.schematic, &other.schematic)
            && match (&self.replacement, &other.replacement) {
                (Some(a), Some(b)) => Rc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum MenuCommand {
    CheckBeUpdate,
    DownloadBeBuild(crate::net::be_control::Build),
    #[cfg(any(target_os = "android", target_os = "ios"))]
    ConnectServer { host: String, port: i32 },
    SaveDialog(SaveDialogKind, SaveDialogCommand),
    Loadout(LoadoutCommand),
    PlayerList(PlayerListCommand),
    Mods(ModsCommand),
    EditorMaps(EditorMapsCommand),
    MapAssets(MapAssetsCommand),
    MapProcessors(MapProcessorsCommand),
    Logic(LogicDialogAction),
    MenuChoose {
        menu_id: i32,
        option: i32,
    },
    TextInputResult {
        text_input_id: i32,
        text: Option<String>,
    },
    SaveSchematic(SchematicSave),
    Schematic(SchematicCommand),
    PingLocation {
        map_position: Option<[f32; 2]>,
        text: String,
    },
    RunConsole(String),
    Chat(Option<String>),
    Join(super::dialogs::join_dialog::JoinConfirmation),
    Administration(super::dialogs::admins_dialog::AdministrationCommand),
    GameData(super::dialogs::game_data_dialog::GameDataCommand),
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

pub enum TextInputTarget {
    Remote(i32),
    SaveName(SaveDialogKind, Option<i32>),
    LoadoutAmount(LoadoutOwner, usize),
    VoteKick(EntityHandle),
    ImportGithub,
    NewMap,
    RenameImage(MapAssetKey),
    MapProcessorTag(BuildingRef),
    LogicTag(BuildingRef),
    SaveSchematic(SchematicHandle),
    NewSchematicTag(Option<usize>),
    RenameSchematicTag(String),
    RenameSector(crate::type_::SectorId),
    PingLocation(Option<[f32; 2]>),
    Console,
    Chat,
}

impl TextInputTarget {
    /// UI.showTextInput uses the same confirmed/closed callbacks for the
    /// desktop Scene dialog and the mobile platform's native text prompt.
    pub fn result(&self, text: Option<String>) -> Option<MenuCommand> {
        Some(match *self {
            Self::Remote(text_input_id) => MenuCommand::TextInputResult { text_input_id, text },
            Self::Chat => MenuCommand::Chat(text),
            Self::LoadoutAmount(owner, index) => MenuCommand::Loadout(
                LoadoutCommand::SetAmount { owner, index, text: text? },
            ),
            Self::VoteKick(ref player) => MenuCommand::PlayerList(PlayerListCommand::VoteKick {
                player: player.clone(),
                reason: text?,
            }),
            Self::ImportGithub => MenuCommand::Mods(ModsCommand::ImportGithub(text?)),
            Self::NewMap => MenuCommand::EditorMaps(EditorMapsCommand::NewMap(text?)),
            Self::RenameImage(ref asset) => MenuCommand::MapAssets(MapAssetsCommand::RenameImage {
                asset: asset.clone(),
                path: text?,
            }),
            Self::MapProcessorTag(ref building) => MenuCommand::MapProcessors(
                MapProcessorsCommand::SetTag(building.clone(), text?),
            ),
            Self::LogicTag(ref building) => {
                MenuCommand::Logic(LogicDialogAction::SetTag(building.clone(), text?))
            }
            Self::SaveName(kind, slot) => MenuCommand::SaveDialog(
                kind,
                match slot {
                    Some(id) => SaveDialogCommand::Rename(id, text?),
                    None => SaveDialogCommand::Add(text?),
                },
            ),
            Self::SaveSchematic(ref schematic) => MenuCommand::SaveSchematic(SchematicSave {
                schematic: Rc::clone(schematic),
                name: text?,
                replacement: None,
            }),
            Self::NewSchematicTag(schematic) => {
                MenuCommand::Schematic(SchematicCommand::Tags(SchematicTagCommand::Create {
                    tag: text?,
                    schematic,
                }))
            }
            Self::RenameSchematicTag(ref from) => {
                MenuCommand::Schematic(SchematicCommand::Tags(SchematicTagCommand::Rename {
                    from: from.clone(),
                    to: text?,
                }))
            }
            Self::PingLocation(map_position) => MenuCommand::PingLocation {
                map_position,
                text: text?,
            },
            Self::Console => MenuCommand::RunConsole(text?),
            Self::RenameSector(sector) => MenuCommand::Planet(
                super::dialogs::planet_dialog::PlanetCommand::RenameSector {
                    sector,
                    name: text?,
                },
            ),
        })
    }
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
            self.field.max_length = max_length.max(0) as usize;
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
        pane: Box<ScrollPane>,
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
        denied: Option<MenuCommand>,
        labels: Option<[String; 2]>,
    },
    BeDownload {
        transfer: std::sync::Arc<crate::net::be_control::Download>,
        bar: super::bar::Bar,
        ticks: f32,
    },
}
struct RemoteDialog {
    identity: u64,
    kind: RemoteDialogKind,
    fade: DialogFade,
    buttons: Vec<(usize, Bounds, bool)>,
}

/// The application's one menu registry, including server/plugin callbacks.
/// It owns widget state, not a Net, PlayerWorld, renderer or secondary event bus.
pub struct Menus {
    frame: DialogFrame,
    dialogs: Vec<RemoteDialog>,
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pending_text_inputs: std::collections::VecDeque<(TextInputTarget, TextInput)>,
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
            #[cfg(any(target_os = "android", target_os = "ios"))]
            pending_text_inputs: std::collections::VecDeque::new(),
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
        self.dialogs.iter().any(|dialog| dialog.fade.active())
    }
    pub fn visible(&self) -> bool {
        !self.dialogs.is_empty()
    }
    pub fn cancel_pointer(&mut self) {
        self.frame.pressed = None;
        for dialog in &mut self.dialogs {
            match &mut dialog.kind {
                RemoteDialogKind::Menu { pane, .. } => pane.cancel(),
                RemoteDialogKind::Builder { tree, .. } => tree.cancel_pointer(),
                _ => {}
            }
        }
    }
    pub fn act(&mut self, delta_seconds: f32) {
        self.dialogs.retain_mut(|dialog| {
            dialog.fade.act(delta_seconds);
            match &mut dialog.kind {
                RemoteDialogKind::Menu { pane, .. } => pane.act(delta_seconds),
                RemoteDialogKind::Builder { tree, .. } => tree.act(delta_seconds),
                RemoteDialogKind::BeDownload { ticks, .. } => *ticks = delta_seconds * 60.0,
                _ => {}
            }
            dialog.fade.visible()
        });
    }
    pub fn editing_text(&self) -> bool {
        matches!(
            self.dialogs.iter().rfind(|dialog| dialog.fade.active()).map(|dialog| &dialog.kind),
            Some(RemoteDialogKind::TextInput { .. })
        )
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        match &self.dialogs.iter().rfind(|dialog| dialog.fade.active())?.kind {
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
        self.cancel_pointer();
        let identity = self.next_identity;
        self.next_identity += 1;
        self.dialogs.push(RemoteDialog {
            identity,
            kind,
            fade: DialogFade::Queued,
            buttons: Vec::new(),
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
            pane: Box::default(),
        });
    }
    pub fn follow_up_menu(
        &mut self,
        menu_id: i32,
        title: Option<String>,
        message: Option<String>,
        options: Option<Vec<Vec<Option<String>>>>,
    ) {
        let previous = self.follow_up_menus.remove(&menu_id);
        let identity = self.push(RemoteDialogKind::Menu {
            menu_id,
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            options: options.unwrap_or_default(),
            follow_up: true,
            pane: Box::default(),
        });
        if let Some(old) = previous {
            self.dialogs.last_mut().unwrap().fade = DialogFade::Shown;
            self.dialogs.retain(|dialog| dialog.identity != old);
        }
        self.follow_up_menus.insert(menu_id, identity);
    }
    pub fn hide_follow_up_menu(&mut self, menu_id: i32) {
        if let Some(identity) = self.follow_up_menus.remove(&menu_id) {
            if let Some(dialog) = self.dialogs.iter_mut().find(|dialog| dialog.identity == identity) {
                dialog.fade.hide();
            }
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
        let previous = self.menu_dialogs.remove(&builder.id).filter(|_| builder.hide_existing);
        if let Some(identity) = previous {
            commands.extend(self.close_builder(identity, false));
            self.dialogs.retain(|dialog| dialog.identity != identity);
        }
        self.current_images
            .borrow_mut()
            .insert(builder.id, tree.streamed_images.clone());
        let id = builder.id;
        let identity = self.push(RemoteDialogKind::Builder {
            source: BuilderSource::Remote(builder),
            tree,
        });
        if previous.is_some() {
            self.dialogs.last_mut().unwrap().fade = DialogFade::Shown;
        }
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
        let dialog = self
            .dialogs
            .iter_mut()
            .find(|dialog| dialog.identity == identity)
            .unwrap();
        dialog.fade.hide();
        let RemoteDialogKind::Builder { source, .. } = &dialog.kind else {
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
    fn show_text_input(&mut self, target: TextInputTarget, input: TextInput) {
        #[cfg(any(target_os = "android", target_os = "ios"))]
        self.pending_text_inputs.push_back((target, input));
        #[cfg(not(any(target_os = "android", target_os = "ios")))]
        self.push(RemoteDialogKind::TextInput {
            target,
            title: input.title,
            message: input.message,
            input: InputField::new(input.text, input.max_length, input.numeric),
            allow_empty: input.allow_empty,
        });
    }
    #[cfg(any(target_os = "android", target_os = "ios"))]
    pub fn take_mobile_text_input(&mut self, bundle: &Bundle) -> Option<(TextInputTarget, TextInput)> {
        let (target, mut input) = self.pending_text_inputs.pop_front()?;
        for label in [&mut input.title, &mut input.message] {
            if let Some(key) = label.strip_prefix('@') {
                *label = match bundle.get(key) {
                    Some(localized) => localized.to_owned(),
                    None => format!("???{key}???"),
                };
            }
        }
        Some((target, input))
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
        self.show_text_input(TextInputTarget::Remote(text_input_id), TextInput {
            title: title.unwrap_or_default(),
            message: message.unwrap_or_default(),
            text: default.unwrap_or_default(),
            max_length,
            numeric,
            allow_empty,
            ..Default::default()
        });
    }
    pub fn vote_kick_reason(&mut self, player: EntityHandle, message: String) {
        self.show_text_input(TextInputTarget::VoteKick(player), TextInput {
            title: "@votekick.reason".into(),
            message,
            max_length: 32,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn import_github(&mut self, last_repo: String) {
        self.show_text_input(TextInputTarget::ImportGithub, TextInput {
            title: "@mod.import.github".into(),
            text: last_repo,
            max_length: 64,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn new_map(&mut self) {
        self.show_text_input(TextInputTarget::NewMap, TextInput {
            title: "@editor.newmap".into(),
            message: "@editor.mapname".into(),
            max_length: 32,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn rename_image(&mut self, asset: MapAssetKey) {
        let text = asset.path.clone();
        self.show_text_input(TextInputTarget::RenameImage(asset), TextInput {
            title: "@save.rename".into(),
            message: "@patch.path".into(),
            text,
            max_length: 1000,
            allow_empty: false,
            ..Default::default()
        });
    }
    fn processor_tag(&mut self, target: TextInputTarget, tag: Option<String>) {
        self.show_text_input(target, TextInput {
            message: "@editor.name".into(),
            text: tag.unwrap_or_default(),
            max_length: LogicBlock::MAX_NAME_LENGTH as i32,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn rename_map_processor(&mut self, building: BuildingRef, tag: Option<String>) {
        self.processor_tag(TextInputTarget::MapProcessorTag(building), tag);
    }
    pub fn rename_logic_processor(&mut self, building: BuildingRef, tag: Option<String>) {
        self.processor_tag(TextInputTarget::LogicTag(building), tag);
    }
    pub fn loadout_amount(
        &mut self,
        owner: LoadoutOwner,
        index: usize,
        label: String,
        amount: i32,
    ) {
        self.show_text_input(TextInputTarget::LoadoutAmount(owner, index), TextInput {
            title: "@configure".into(),
            message: label,
            text: amount.to_string(),
            max_length: 10,
            numeric: true,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn save_name(&mut self, kind: SaveDialogKind, slot: Option<i32>, name: String) {
        let (title, message, length) = if slot.is_some() {
            ("@save.rename", "@save.rename.text", 32)
        } else {
            ("@save", "@save.newslot", 30)
        };
        self.show_text_input(TextInputTarget::SaveName(kind, slot), TextInput {
            title: title.into(),
            message: message.into(),
            text: name,
            max_length: length,
            allow_empty: false,
            ..Default::default()
        });
    }
    // InputHandler.showSchematicSave uses UI.showTextInput, not Call.textInputResult.
    pub fn schematic_name(&mut self, schematic: &SchematicHandle) {
        self.show_text_input(TextInputTarget::SaveSchematic(Rc::clone(schematic)), TextInput {
            title: "@schematic.add".into(),
            message: "@name".into(),
            max_length: 1000,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn schematic_tag(&mut self, schematic: Option<usize>) {
        self.show_text_input(TextInputTarget::NewSchematicTag(schematic), TextInput {
            title: "@schematic.addtag".into(),
            max_length: 32,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn rename_schematic_tag(&mut self, tag: String) {
        self.show_text_input(TextInputTarget::RenameSchematicTag(tag.clone()), TextInput {
            title: "@schematic.renametag".into(),
            message: "@name".into(),
            text: tag,
            max_length: 32,
            allow_empty: false,
            ..Default::default()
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
            denied: None,
            labels: None,
        });
    }

    // UI.showCustomConfirm uses two text-only buttons and no Enter shortcut.
    pub fn custom_confirm(
        &mut self,
        title: String,
        message: String,
        yes: &str,
        no: &str,
        command: MenuCommand,
    ) {
        self.custom_confirm_with_denied(title, message, yes, no, command, None);
    }

    pub fn custom_confirm_with_denied(
        &mut self,
        title: String,
        message: String,
        yes: &str,
        no: &str,
        command: MenuCommand,
        denied: Option<MenuCommand>,
    ) {
        self.push(RemoteDialogKind::Confirm {
            title,
            message,
            labels: Some([no.into(), yes.into()]),
            command,
            denied,
        });
    }

    pub fn show_be_download(&mut self, transfer: std::sync::Arc<crate::net::be_control::Download>) {
        self.push(RemoteDialogKind::BeDownload {
            transfer,
            bar: super::bar::Bar::dynamic("", crate::graphics::Pal::ACCENT, 0.0),
            ticks: 0.0,
        });
    }

    pub fn hide_be_download(&mut self) {
        if let Some(dialog) = self.dialogs.iter_mut().rfind(|dialog| {
            dialog.fade.active() && matches!(dialog.kind, RemoteDialogKind::BeDownload { .. })
        }) {
            dialog.fade.hide();
        }
    }

    pub(crate) fn be_dialog_shown(&self) -> bool {
        self.dialogs.iter().any(|dialog| dialog.fade.active()
            && matches!(dialog.kind, RemoteDialogKind::BeDownload { .. }
                | RemoteDialogKind::Confirm { command: MenuCommand::DownloadBeBuild(_), .. }))
    }
    pub fn confirm_schematic_replace(&mut self, save: SchematicSave, target: &SchematicHandle) {
        self.confirm(
            "@confirm",
            "@schematic.replace",
            MenuCommand::SaveSchematic(SchematicSave {
                replacement: Some(Rc::clone(target)),
                ..save
            }),
        );
    }
    pub fn rename_sector(&mut self, sector: crate::type_::SectorId, name: String) {
        self.show_text_input(TextInputTarget::RenameSector(sector), TextInput {
            title: "@sectors.rename".into(),
            message: "@name".into(),
            text: name,
            max_length: 32,
            allow_empty: false,
            ..Default::default()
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
        self.show_text_input(TextInputTarget::PingLocation(map_position), TextInput {
            message: "@ping.text".into(),
            max_length: 40,
            allow_empty: false,
            ..Default::default()
        });
    }
    pub fn console_text_input(&mut self) {
        // ConsoleFragment uses a fresh Arc Input.TextInput with its default
        // title, empty input allowed, and no length limit.
        self.show_text_input(TextInputTarget::Console, TextInput::default());
    }
    pub fn chat_text_input(&mut self) {
        self.show_text_input(TextInputTarget::Chat, TextInput {
            max_length: super::fragments::chat_fragment::MAX_TEXT_LENGTH as i32,
            ..Default::default()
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
        for dialog in self.dialogs.iter_mut().filter(|dialog| dialog.fade.active()) {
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
        let dialog = self.dialogs.iter_mut().rfind(|dialog| dialog.fade.active()).unwrap();
        if matches!(dialog.kind, RemoteDialogKind::Builder { .. }) {
            let id = dialog.identity;
            return self.close_builder(id, false);
        }
        // The progress dialog only closes via its explicit cancel button.
        if matches!(dialog.kind, RemoteDialogKind::BeDownload { .. }) {
            return Vec::new();
        }
        dialog.fade.hide();
        match &dialog.kind {
            RemoteDialogKind::Menu {
                menu_id, follow_up, ..
            } => {
                if *follow_up {
                    self.follow_up_menus.remove(menu_id);
                }
                vec![MenuCommand::MenuChoose {
                    menu_id: *menu_id,
                    option: -1,
                }]
            }
            RemoteDialogKind::TextInput { target, .. } => target.result(None).into_iter().collect(),
            RemoteDialogKind::Confirm { .. } => Vec::new(),
            RemoteDialogKind::Builder { .. } | RemoteDialogKind::BeDownload { .. } => unreachable!(),
        }
    }
    fn activate(&mut self, id: usize) -> io::Result<Vec<MenuCommand>> {
        let dialog = self.dialogs.iter_mut().rfind(|dialog| dialog.fade.active()).unwrap();
        Ok(match &mut dialog.kind {
            RemoteDialogKind::Menu {
                menu_id, follow_up, ..
            } => {
                let command = MenuCommand::MenuChoose {
                    menu_id: *menu_id,
                    option: id as i32,
                };
                if !*follow_up || !self.in_game {
                    dialog.fade.hide();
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
                dialog.fade.hide();
                target.result(Some(text)).into_iter().collect()
            }
            RemoteDialogKind::BeDownload { transfer, .. } => {
                transfer.cancel();
                dialog.fade.hide();
                Vec::new()
            }
            RemoteDialogKind::Confirm { command, denied, .. } => {
                let result = if id == 1 {
                    vec![command.clone()]
                } else {
                    denied.take().into_iter().collect()
                };
                dialog.fade.hide();
                result
            }
        })
    }
    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
        text_commands: &mut Vec<TextFieldCommand>,
        scroll_x: f32,
    ) -> io::Result<Vec<MenuCommand>> {
        if !self.shown() {
            return Ok(Vec::new());
        }
        if !self.dialogs.last().unwrap().fade.active()
            && matches!(event, UiInput::PointerDown | UiInput::PointerUp)
        {
            return Ok(Vec::new());
        }
        if event == UiInput::KeyEscape {
            return Ok(self.cancel());
        }
        let dialog = self.dialogs.iter_mut().rfind(|dialog| dialog.fade.active()).unwrap();
        match &event {
            UiInput::PointerMoved { x, y } => {
                self.frame.pointer = [*x, *y];
                if let RemoteDialogKind::Menu { pane, .. } = &mut dialog.kind {
                    if pane.drag(self.frame.pointer) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerDown => {
                self.frame.pressed = self.frame.hits(dialog.buttons.iter().copied());
                if let RemoteDialogKind::Menu { pane, .. } = &mut dialog.kind {
                    if pane.press(self.frame.pointer, true) {
                        self.frame.pressed = None;
                    }
                }
            }
            UiInput::PointerUp => {
                if let RemoteDialogKind::Menu { pane, .. } = &mut dialog.kind {
                    if pane.release(self.frame.pointer) {
                        self.frame.pressed = None;
                    }
                }
                let pressed = self.frame.pressed.take();
                let hit = self.frame.hits(dialog.buttons.iter().copied());
                if let Some(id) = hit.filter(|id| Some(*id) == pressed) {
                    return self.activate(id);
                }
            }
            _ => {}
        }
        if let RemoteDialogKind::Builder { source, tree } = &mut dialog.kind {
            if let Some(mut result) = tree.input(event, metrics, text_commands, scroll_x)? {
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
            RemoteDialogKind::Confirm { labels: None, .. } if event == UiInput::KeyEnter => {
                return self.activate(1);
            }
            RemoteDialogKind::Menu { pane, .. } => {
                if let UiInput::Scroll { amount } = event {
                    pane.wheel(scroll_x, amount);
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
            draw_dialog_button(frame, list, styles, bundle, metrics, atlas, id, button, label, Some(icon));
        };
        for dialog in &mut self.dialogs {
            let start = list.commands.len();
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
                    let line = title.map(|text| metrics.wrapped_height(text, font, s, f32::INFINITY));
                    let title_height = line.map_or(0.0, |h| h + 11.0 * s);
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
                    let layout = BaseDialogLayout::new(content, line, s);
                    if let Some(title) = title {
                        layout.draw_title(list, styles, title, metrics);
                    }
                    tree.layout(layout.cont, bundle, styles, atlas, metrics);
                    tree.draw(list, bundle, styles, metrics);
                    dialog.buttons.push((0, layout.close, true));
                    icon_button(list, 0, layout.close, "@back", "left");
                }
                RemoteDialogKind::Menu {
                    title,
                    message,
                    options,
                    pane,
                    ..
                } => {
                    let [left, right, top, bottom] =
                        atlas.drawable_padding("window-empty").map(|p| p * s);
                    let panel = panel(list, scene.width - left - right, scene.height - top - bottom);
                    let cx = panel.x + panel.width / 2.0;
                    let font = FontKind::Default;
                    let width = 400.0 * s;
                    let title = bundle.resolve(title);
                    let message = bundle.resolve(message);
                    let title_height = metrics.wrapped_height(title, font, s, f32::INFINITY);
                    let message_height = metrics.wrapped_height(message, font, s, width);
                    let rows = options.iter().filter(|row| row.iter().any(Option::is_some));
                    let row_width = |row: &[Option<String>]| {
                        menu_buttons(row)
                            .map(|(_, width)| (width + 8.0) * s)
                            .sum::<f32>()
                    };
                    let mut size = [width, message_height];
                    for row in rows.clone() {
                        size[0] = size[0].max(row_width(row));
                        size[1] += 58.0 * s;
                    }
                    let style = styles.get("defaultPane");
                    pane.set_style(style, atlas, s);
                    // Dialog.cont has 3px padding and an empty buttons row beneath it.
                    // The pane grows in X only; title and line keep their 400px widths.
                    let cont = Bounds::new(
                        panel.x + 3.0 * s,
                        panel.y + 9.0 * s,
                        panel.width - 6.0 * s,
                        panel.height - 12.0 * s,
                    );
                    let header = title_height + 14.0 * s;
                    let height = pane.preferred_size(size)[1]
                        .min((cont.height - header - 6.0 * s).max(0.0));
                    let pane_width = (cont.width - 6.0 * s).max(width);
                    let bounds = Bounds::new(
                        cx - pane_width / 2.0,
                        cont.y + (cont.height - header - height) / 2.0,
                        pane_width,
                        height,
                    );
                    let widget = pane.layout(bounds, size);
                    let viewport = intersection_menu(pane.area, panel);
                    list.push_clip(panel.rect());
                    list.color = rgba(0xffd37fff);
                    let start_x = cx - width / 2.0;
                    let line_y = bounds.y + height + 5.0 * s;
                    list.rect(start_x, line_y, width, 4.0 * s);
                    list.text(
                        ellipsis(title, width, font, metrics, s),
                        [start_x, line_y + 9.0 * s + title_height / 2.0],
                        s,
                        0.0,
                        align::LEFT,
                        font,
                    );
                    let center = widget.x + widget.width / 2.0;
                    let top = widget.y + (widget.height + size[1]) / 2.0;
                    list.push_clip(viewport.rect());
                    list.color = WHITE;
                    list.text_wrapped(
                        message,
                        [center, top],
                        width,
                        s,
                        align::CENTER | align::TOP,
                        font,
                    );
                    let mut y = top - message_height;
                    let mut option = 0;
                    for row in rows {
                        y -= 58.0 * s;
                        let mut x = center - row_width(row) / 2.0;
                        for (value, width) in menu_buttons(row) {
                            let w = width * s;
                            let b = Bounds::new(x + 4.0 * s, y + 4.0 * s, w, 50.0 * s);
                            draw_dialog_button(
                                frame, list, styles, bundle, metrics, atlas, option, b, value, None,
                            );
                            let visible = intersection_menu(b, viewport);
                            dialog.buttons.push((option, visible, true));
                            option += 1;
                            x += w + 8.0 * s;
                        }
                    }
                    list.pop_clip();
                    pane.draw_bars(list, style, s, WHITE);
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
                RemoteDialogKind::BeDownload { transfer, bar, ticks } => {
                    let title = bundle.resolve("@be.updating");
                    let title_font = styles.get("defaultDialog").font("titleFont").unwrap();
                    let line = metrics.line_height(title_font, s);
                    let content = panel(list, (406.0 * s).max(metrics.width(title, title_font, s)), line + 163.0 * s);
                    let layout = BaseDialogLayout::new(content, Some(line), s);
                    layout.draw_title(list, styles, title, metrics);
                    let (copied, length, fraction) = transfer.progress();
                    bar.name = if length == 0 {
                        title.to_owned()
                    } else {
                        format!("{}/{} MB", copied / 1024 / 1024, length / 1024 / 1024)
                    };
                    let bounds = Bounds::new(
                        content.x + content.width / 2.0 - 200.0 * s,
                        layout.cont.y,
                        400.0 * s,
                        70.0 * s,
                    );
                    bar.draw(list, bounds, fraction, *ticks, 1.0, s, atlas.region("bar-top").width);
                    dialog.buttons.push((0, layout.close, true));
                    icon_button(list, 0, layout.close, "@cancel", "cancel");
                }
                RemoteDialogKind::Confirm { title, message, labels, .. } => {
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
                        if let Some(labels) = labels.as_ref() {
                            draw_dialog_button(frame, list, styles, bundle, metrics, atlas, id, button, &labels[id], None);
                        } else {
                            icon_button(list, id, button, label, icon);
                        }
                    }
                }
            }
            dialog.fade.apply(list, start);
        }
        list.reset();
    }
}

// Null entries count toward the integer width split but do not take a cell or an option ID.
fn menu_buttons(row: &[Option<String>]) -> impl Iterator<Item = (&str, f32)> {
    let count = row.len() as i32;
    let full = 400 - (count - 1) * 8;
    let width = full / count;
    let last = full - width * (count - 1);
    row.iter().enumerate().filter_map(move |(i, label)| {
        let w = if i + 1 == row.len() { last } else { width };
        Some((label.as_deref()?, w as f32))
    })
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
        menus.input(event, &Font, &mut Vec::new(), 0.0).unwrap()
    }

    fn schematic() -> SchematicHandle {
        Rc::new(RefCell::new(crate::game::Schematic::new(
            Vec::new(), Default::default(), 1, 1,
        )))
    }

    #[test]
    fn local_prompts_do_not_dispatch_a_network_text_result() {
        let mut menus = Menus::default();
        let selected = schematic();
        menus.schematic_name(&selected);
        assert!(menus.editing_text());
        assert!(input(&mut menus, UiInput::KeyEnter).is_empty());
        input(&mut menus, UiInput::Text("first".into()));
        input(&mut menus, UiInput::SelectAll);
        input(&mut menus, UiInput::Text("铜线".into()));
        let save = SchematicSave {
            schematic: selected,
            name: "铜线".into(),
            replacement: None,
        };
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::SaveSchematic(save.clone())]
        );
        assert!(!menus.editing_text());
        let target = schematic();
        menus.confirm_schematic_replace(save.clone(), &target);
        assert_eq!(
            input(&mut menus, UiInput::KeyEnter),
            [MenuCommand::SaveSchematic(SchematicSave {
                replacement: Some(target),
                ..save
            })]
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
        menus.confirm_schematic_replace(
            SchematicSave {
                schematic: schematic(),
                name: "existing".into(),
                replacement: None,
            },
            &schematic(),
        );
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
