// Source: core/src/mindustry/editor/data/MapAssetsDialog.java
// Source: core/src/mindustry/editor/data/MapPatchesView.java
// Source: core/src/mindustry/editor/data/MapContentView.java
// Source: core/src/mindustry/editor/data/MapBundlesView.java
// Source: core/src/mindustry/editor/data/MapImagesView.java
// Source: core/src/mindustry/editor/data/MapAudioView.java
use crate::{
    arc::scene::ui::text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
    ctype::{ContentKey, ContentType},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align, glyph_drawable_rect},
    },
    io::json_reader::Jval,
    modding::{
        data::{Asset, AssetRef, ContentAsset, DataAssetType},
        data_asset_cache::DataAssetCache,
        data_manager::DataManagerHandle,
    },
    ui::{
        Bundle, Styles, UiInput,
        border_image::BorderImage,
        dialogs::network_widgets::DialogFrame,
        element::{Bounds, TextMetrics, WHITE, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    rc::Rc,
};

/// Address of an asset in the original DataManager. No asset body is copied into the dialog.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MapAssetKey {
    pub kind: DataAssetType,
    pub path: String,
    pub content_type: Option<ContentType>,
}
impl MapAssetKey {
    pub fn of(reference: &AssetRef) -> Self {
        let asset = reference.borrow();
        Self {
            kind: asset.base().asset_type,
            path: asset.base().path.clone(),
            content_type: match &*asset {
                Asset::Content(content) => Some(content.content_type),
                _ => None,
            },
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct MapAssetImport {
    pub kind: DataAssetType,
    pub replace: Option<MapAssetKey>,
    pub content_type: Option<ContentType>,
    pub content_name: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum MapAssetsCommand {
    Closed,
    SelectType(DataAssetType),
    Rebuild,
    BrokenBundle,
    ImportFiles(MapAssetImport),
    ImportClipboard(MapAssetImport),
    Copy(MapAssetKey),
    Export(MapAssetKey),
    Remove(MapAssetKey),
    RenameImage { asset: MapAssetKey, path: String },
    ImportZip { images_only: bool },
    ExportZip { images_only: bool },
    Clear { images_only: bool },
    PlayAudio(MapAssetKey),
    SeekAudio { asset: MapAssetKey, seconds: f32 },
    StopAudio,
    Guide,
    Inspect(MapAssetKey),
    Text(TextFieldCommand),
}
/// A read-only presentation of the actual registered audio source, in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct MapAudioView {
    pub asset: MapAssetKey,
    pub valid: bool,
    pub is_lazy: bool,
    /// True only for this view's lastPlaying source while it is playing.
    pub playing: bool,
    pub active: bool,
    pub length: f32,
    pub position: f32,
    pub cache_present: bool,
}
#[derive(Clone)]
struct CacheView {
    present: bool,
    bytes: u64,
    bundle_lines: Option<usize>,
}
#[derive(Clone, PartialEq)]
enum Page {
    Main,
    Menu(bool),
    Import(MapAssetImport),
    Export(MapAssetKey),
    AddContent,
    Rename(MapAssetKey),
    ConfirmRemove(MapAssetKey),
    ConfirmClear(bool),
    Text { title: String, text: String, list_scroll: f32 },
    Image { asset: MapAssetKey, text: String, list_scroll: f32 },
}
#[derive(Clone, PartialEq)]
enum Hit {
    Back,
    Add,
    Menu(bool),
    Type(DataAssetType),
    Guide,
    ImportFiles,
    ImportClipboard,
    ExportFile,
    Copy,
    ImportZip(bool),
    ExportZip(bool),
    Clear(bool),
    Confirm,
    Details(MapAssetKey),
    Warnings(MapAssetKey),
    Replace(MapAssetKey),
    Export(MapAssetKey),
    CopyPatch(MapAssetKey),
    Remove(MapAssetKey),
    Rename(MapAssetKey),
    Play(MapAssetKey),
    Seek(MapAssetKey),
    ContentType(ContentType),
}
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Search,
    Name,
}
struct Control {
    hit: Hit,
    bounds: Bounds,
    label: String,
    icon: Option<&'static str>,
    enabled: bool,
    checked: bool,
    clipped: bool,
}
struct Row {
    key: MapAssetKey,
    name: String,
    warning: bool,
    content: Option<(ContentType, Option<crate::ContentId>)>,
    bounds: Bounds,
}

pub struct MapAssetsDialog {
    pub shown: bool,
    pub clipboard_available: bool,
    pub current_type: DataAssetType,
    data: Option<DataManagerHandle>,
    frame: DialogFrame,
    page: Page,
    search: TextField,
    name: TextField,
    search_text: String,
    name_text: String,
    selected_content: ContentType,
    content_names: BTreeSet<String>,
    content_icons: BTreeMap<ContentKey, TextureRegion>,
    cache_views: BTreeMap<MapAssetKey, CacheView>,
    audio_views: Vec<MapAudioView>,
    focus: Option<Field>,
    pressed: Option<Hit>,
    dragging_audio: Option<MapAssetKey>,
    scroll: f32,
}
impl Default for MapAssetsDialog {
    fn default() -> Self {
        let mut name = TextField::default();
        name.max_length = 1000;
        Self {
            shown: false,
            clipboard_available: false,
            current_type: DataAssetType::Patch,
            data: None,
            frame: DialogFrame::default(),
            page: Page::Main,
            search: TextField::default(),
            name,
            search_text: String::new(),
            name_text: String::new(),
            selected_content: ContentType::Item,
            content_names: BTreeSet::new(),
            content_icons: BTreeMap::new(),
            cache_views: BTreeMap::new(),
            audio_views: Vec::new(),
            focus: None,
            pressed: None,
            dragging_audio: None,
            scroll: 0.0,
        }
    }
}
impl MapAssetsDialog {
    pub fn show(&mut self, data: DataManagerHandle) {
        self.data = Some(data);
        self.shown = true;
        self.page = Page::Main;
        self.current_type = DataAssetType::Patch;
        self.search = TextField::default();
        self.search_text.clear();
        self.scroll = 0.0;
        self.focus = None;
        self.pressed = None;
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.frame.resize(width, height, scale);
    }
    pub fn set_content_names(&mut self, names: Vec<String>) {
        self.content_names = names.into_iter().collect();
    }
    pub fn set_content_icons(&mut self, icons: Vec<(ContentKey, TextureRegion)>) {
        self.content_icons = icons.into_iter().collect();
    }
    pub fn asset_matches_search(&self, name: &str) -> bool {
        name.to_lowercase().contains(&self.search_text)
    }
    pub fn set_audio_views(&mut self, views: Vec<MapAudioView>) {
        self.audio_views = views;
    }
    pub fn refresh_cache_views(&mut self, cache: &DataAssetCache) -> io::Result<()> {
        let mut data = self.data.as_ref().unwrap().borrow_mut();
        self.cache_views.clear();
        for reference in &data.assets {
            let key = MapAssetKey::of(reference);
            let mut asset = reference.borrow_mut();
            if asset.base().is_always_embedded() {
                continue;
            }
            let visible_image = self.current_type == DataAssetType::Image
                && matches!(&*asset, Asset::Image(image) if !image.is_generated())
                && asset.base().path.to_lowercase().contains(&self.search_text);
            let file = asset.base().cache_file(cache);
            let present = file.is_some();
            let bytes = if visible_image {
                match file {
                    Some(path) => match std::fs::metadata(path) {
                        Ok(metadata) => metadata.len(),
                        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
                        Err(error) => return Err(error),
                    },
                    None => 0,
                }
            } else {
                0
            };
            let visible_bundle = self.current_type == DataAssetType::Bundle
                && asset.base().name.to_lowercase().contains(&self.search_text);
            let bundle_lines = if let Asset::Bundle(bundle) = &mut *asset {
                if visible_bundle {
                    // BundleAsset.tryLoadCache logs errors and keeps entries read
                    // before a malformed property. Finish building every row.
                    if let Err(error) = bundle.try_load_cache(cache) {
                        eprintln!("[MapBundlesView] {}: {error}", bundle.base.path);
                    }
                }
                bundle.cached_bundle.as_ref().map(|b| b.entries().len())
            } else {
                None
            };
            self.cache_views.insert(
                key,
                CacheView {
                    present,
                    bytes,
                    bundle_lines,
                },
            );
        }
        Ok(())
    }
    pub fn hide_text_import(&mut self, request: &MapAssetImport) {
        // A native chooser can finish after the user has opened another page.
        let active = match &self.page {
            Page::Import(current) => current == request,
            Page::AddContent => {
                request.content_type == Some(self.selected_content)
                    && request.content_name.as_ref() == Some(&self.name_text)
            }
            _ => false,
        };
        if active {
            self.page = Page::Main;
            self.focus_field(None);
            self.scroll = 0.0;
        }
    }
    pub fn show_text(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.page = Page::Text {
            title: title.into(),
            text: text.into().replace('\t', "  "),
            list_scroll: self.scroll,
        };
        self.focus_field(None);
        self.scroll = 0.0;
    }
    pub fn show_image_info(&mut self, asset: MapAssetKey, text: impl Into<String>) {
        self.page = Page::Image {
            asset,
            text: text.into(),
            list_scroll: self.scroll,
        };
        self.focus_field(None);
        self.scroll = 0.0;
    }
    pub fn focused_text_field_id(&self) -> Option<u64> {
        if !self.shown {
            return None;
        }
        self.focus
            .filter(|f| self.field(*f).focused())
            .map(|f| self.field(f).instance_id())
    }
    pub fn cancel_native_repeat(&mut self, id: u64) {
        self.search.cancel_native_repeat(id);
        self.name.cancel_native_repeat(id);
    }
    fn field(&self, field: Field) -> &TextField {
        match field {
            Field::Search => &self.search,
            Field::Name => &self.name,
        }
    }
    fn field_mut(&mut self, field: Field) -> &mut TextField {
        match field {
            Field::Search => &mut self.search,
            Field::Name => &mut self.name,
        }
    }
    fn focus_field(&mut self, focus: Option<Field>) {
        if let Some(old) = self.focus.take() {
            self.field_mut(old).set_focused(false);
        }
        if let Some(next) = focus {
            self.field_mut(next).set_focused(true);
        }
        self.focus = focus;
    }
    fn pane(&self) -> Bounds {
        let s = self.frame.scale;
        Bounds::new(
            10.0 * s,
            82.0 * s,
            self.frame.width - 20.0 * s,
            self.frame.height - 218.0 * s,
        )
    }
    fn image_info_size(&self) -> f32 {
        // MapImagesView computes maxSize in UI units, then Arc Cell.size applies Scl.
        let s = self.frame.scale;
        (self.frame.height / s * 0.8 - (64.0 + 60.0) * s) * s
    }
    fn fields(&self) -> Vec<(Field, Bounds)> {
        let s = self.frame.scale;
        match self.page {
            Page::Main => vec![(
                Field::Search,
                Bounds::new(
                    52.0 * s,
                    self.frame.height - 124.0 * s,
                    self.frame.width - 68.0 * s,
                    44.0 * s,
                ),
            )],
            Page::AddContent | Page::Rename(_) => vec![(
                Field::Name,
                Bounds::new(
                    self.frame.width / 2.0 - 200.0 * s,
                    self.frame.height / 2.0 + 50.0 * s,
                    400.0 * s,
                    50.0 * s,
                ),
            )],
            _ => Vec::new(),
        }
    }
    fn audio(&self, key: &MapAssetKey) -> Option<&MapAudioView> {
        self.audio_views.iter().find(|view| &view.asset == key)
    }
    fn cached(&self, key: &MapAssetKey) -> bool {
        self.cache_views[key].present
    }
    fn name_valid(&self) -> bool {
        !self.name_text.is_empty()
            && is_safe_content_name(&self.name_text)
            && !self.content_names.contains(&self.name_text)
    }
}

impl MapAssetsDialog {
    fn rows(&self) -> Vec<Row> {
        let data = self.data.as_ref().unwrap().borrow();
        let s = self.frame.scale;
        let pane = self.pane();
        let columns = (((self.frame.width - 20.0 * s) * 0.9 / (214.0 * s)) as usize).max(1);
        let mut rows = Vec::new();
        let mut y = pane.y + pane.height + self.scroll;
        let mut last_content = None;
        for reference in &data.assets {
            let key = MapAssetKey::of(reference);
            let asset = reference.borrow();
            if asset.base().asset_type != self.current_type {
                continue;
            }
            if matches!(&*asset, Asset::Image(image) if image.is_generated()) {
                continue;
            }
            let search = if self.current_type == DataAssetType::Image {
                &asset.base().path
            } else {
                &asset.base().name
            };
            if !search.to_lowercase().contains(&self.search_text) {
                continue;
            }
            let content = if let Asset::Content(content) = &*asset {
                Some((content.content_type, content.content.as_ref().map(|target| target.key().id)))
            } else {
                None
            };
            if let Some((kind, _)) = content {
                if last_content != Some(kind) {
                    y -= 38.0 * s;
                    last_content = Some(kind);
                }
            }
            let warning = match &*asset {
                Asset::Patch(patch) => !patch.warnings.is_empty(),
                Asset::Content(content) => !content.warnings.is_empty(),
                Asset::Bundle(_) => !self.cached(&key),
                Asset::Sound(_) | Asset::Music(_) => {
                    !self.cached(&key)
                        || self
                            .audio(&key)
                            .is_none_or(|audio| !audio.valid && !audio.is_lazy)
                }
                Asset::Image(_) => false,
            };
            let bounds = if self.current_type == DataAssetType::Image {
                let index = rows.len();
                Bounds::new(
                    pane.x + (index % columns) as f32 * 214.0 * s,
                    pane.y + pane.height + self.scroll
                        - ((index / columns) as f32 + 1.0) * 286.0 * s,
                    200.0 * s,
                    278.0 * s,
                )
            } else {
                y -= 58.0 * s;
                let width = if content.is_some() { 748.0 } else { 690.0 } * s;
                Bounds::new((self.frame.width - width) / 2.0, y, width, 50.0 * s)
            };
            rows.push(Row {
                key,
                name: asset.base().name.clone(),
                warning,
                content,
                bounds,
            });
        }
        rows
    }
    fn controls(&self) -> Vec<Control> {
        let s = self.frame.scale;
        let mut controls = Vec::new();
        let mut push = |hit, bounds, label: &str, icon, enabled, checked, clipped| {
            controls.push(Control {
                hit,
                bounds,
                label: label.into(),
                icon,
                enabled,
                checked,
                clipped,
            })
        };
        match &self.page {
            Page::Main => {
                let count = if self.current_type == DataAssetType::Image {
                    3
                } else {
                    2
                };
                push(
                    Hit::Back,
                    self.frame.footer(0, count),
                    "@back",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Add,
                    self.frame.footer(1, count),
                    "@add",
                    None,
                    true,
                    false,
                    false,
                );
                if count == 3 {
                    push(
                        Hit::Menu(true),
                        self.frame.footer(2, 3),
                        "@edit",
                        None,
                        true,
                        false,
                        false,
                    );
                }
                push(
                    Hit::Menu(false),
                    Bounds::new(6.0 * s, self.frame.height - 64.0 * s, 50.0 * s, 50.0 * s),
                    "",
                    Some("menu"),
                    true,
                    false,
                    false,
                );
                for (i, kind) in DataAssetType::ALL.into_iter().enumerate() {
                    push(
                        Hit::Type(kind),
                        Bounds::new(
                            (70.0 + i as f32 * 58.0) * s,
                            self.frame.height - 64.0 * s,
                            50.0 * s,
                            50.0 * s,
                        ),
                        "",
                        Some(type_icon(kind)),
                        true,
                        self.current_type == kind,
                        false,
                    );
                }
                push(
                    Hit::Guide,
                    Bounds::new(
                        self.frame.width - 208.0 * s,
                        self.frame.height - 64.0 * s,
                        200.0 * s,
                        50.0 * s,
                    ),
                    "@asset.guide",
                    None,
                    true,
                    false,
                    false,
                );
                for row in self.rows() {
                    let b = row.bounds;
                    if row.key.kind == DataAssetType::Image {
                        push(
                            Hit::Details(row.key.clone()),
                            Bounds::new(b.x + 5.0 * s, b.y + 83.0 * s, 190.0 * s, 190.0 * s),
                            "",
                            None,
                            true,
                            false,
                            true,
                        );
                        for (i, (hit, icon)) in [
                            (Hit::Rename(row.key.clone()), "pencil"),
                            (Hit::Details(row.key.clone()), "info"),
                            (Hit::Export(row.key.clone()), "export"),
                            (Hit::Remove(row.key), "trash"),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            push(
                                hit,
                                Bounds::new(
                                    b.x + (5.0 + i as f32 * 47.5) * s,
                                    b.y + 5.0 * s,
                                    47.5 * s,
                                    47.5 * s,
                                ),
                                "",
                                Some(icon),
                                true,
                                false,
                                true,
                            );
                        }
                        continue;
                    }
                    if row.warning {
                        push(
                            Hit::Warnings(row.key.clone()),
                            Bounds::new(b.x, b.y, 50.0 * s, 50.0 * s),
                            "",
                            Some("warning"),
                            true,
                            false,
                            true,
                        );
                    } else if matches!(row.key.kind, DataAssetType::Sound | DataAssetType::Music) {
                        let active = self.audio(&row.key).is_some_and(|a| a.active);
                        push(
                            Hit::Play(row.key.clone()),
                            Bounds::new(b.x, b.y, 50.0 * s, 50.0 * s),
                            "",
                            Some(if active { "pause" } else { "play" }),
                            true,
                            false,
                            true,
                        );
                    }
                    let name_x = b.x
                        + if row.content.is_some() {
                            116.0 * s
                        } else {
                            58.0 * s
                        };
                    if !matches!(row.key.kind, DataAssetType::Sound | DataAssetType::Music) {
                        push(
                            Hit::Details(row.key.clone()),
                            Bounds::new(name_x, b.y, 450.0 * s, 50.0 * s),
                            "",
                            None,
                            row.key.kind != DataAssetType::Bundle || self.cached(&row.key),
                            false,
                            true,
                        );
                    } else if row.key.kind == DataAssetType::Music
                        && self.audio(&row.key).is_some_and(|audio| audio.playing)
                    {
                        push(
                            Hit::Seek(row.key.clone()),
                            Bounds::new(name_x + 225.0 * s, b.y + 4.0 * s, 215.0 * s, 42.0 * s),
                            "",
                            None,
                            true,
                            false,
                            true,
                        );
                    }
                    let mut x = name_x + 458.0 * s;
                    if row.key.kind == DataAssetType::Patch {
                        push(
                            Hit::CopyPatch(row.key.clone()),
                            Bounds::new(x, b.y, 50.0 * s, 50.0 * s),
                            "",
                            Some("copy"),
                            true,
                            false,
                            true,
                        );
                        x += 58.0 * s;
                    }
                    if matches!(
                        row.key.kind,
                        DataAssetType::Patch | DataAssetType::Content | DataAssetType::Bundle
                    ) {
                        push(
                            Hit::Replace(row.key.clone()),
                            Bounds::new(x, b.y, 50.0 * s, 50.0 * s),
                            "",
                            Some("refresh"),
                            true,
                            false,
                            true,
                        );
                        x += 58.0 * s;
                    }
                    if row.key.kind != DataAssetType::Patch {
                        push(
                            Hit::Export(row.key.clone()),
                            Bounds::new(x, b.y, 50.0 * s, 50.0 * s),
                            "",
                            Some("export"),
                            row.key.kind == DataAssetType::Content || self.cached(&row.key),
                            false,
                            true,
                        );
                        x += 58.0 * s;
                    }
                    push(
                        Hit::Remove(row.key),
                        Bounds::new(x, b.y, 50.0 * s, 50.0 * s),
                        "",
                        Some("trash"),
                        true,
                        false,
                        true,
                    );
                }
            }
            Page::Menu(images_only) => {
                for (i, (hit, label)) in [
                    (
                        Hit::ImportZip(*images_only),
                        if *images_only {
                            "@asset.image.importzip"
                        } else {
                            "@asset.importzip"
                        },
                    ),
                    (
                        Hit::ExportZip(*images_only),
                        if *images_only {
                            "@asset.image.exportzip"
                        } else {
                            "@asset.exportzip"
                        },
                    ),
                    (Hit::Clear(*images_only), "@asset.clearall"),
                ]
                .into_iter()
                .enumerate()
                {
                    push(
                        hit,
                        Bounds::new(
                            self.frame.width / 2.0 - 140.0 * s,
                            self.frame.height / 2.0 + (60.0 - i as f32 * 64.0) * s,
                            280.0 * s,
                            60.0 * s,
                        ),
                        label,
                        None,
                        true,
                        false,
                        false,
                    );
                }
                push(
                    Hit::Back,
                    self.frame.footer(0, 1),
                    "@back",
                    None,
                    true,
                    false,
                    false,
                );
            }
            Page::Import(_) => {
                push(
                    Hit::ImportClipboard,
                    Bounds::new(
                        self.frame.width / 2.0 - 140.0 * s,
                        self.frame.height / 2.0,
                        280.0 * s,
                        60.0 * s,
                    ),
                    "@load.clipboard",
                    None,
                    self.clipboard_available,
                    false,
                    false,
                );
                push(
                    Hit::ImportFiles,
                    Bounds::new(
                        self.frame.width / 2.0 - 140.0 * s,
                        self.frame.height / 2.0 - 64.0 * s,
                        280.0 * s,
                        60.0 * s,
                    ),
                    "@import.file",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Back,
                    self.frame.footer(0, 1),
                    "@back",
                    None,
                    true,
                    false,
                    false,
                );
            }
            Page::Export(_) => {
                push(
                    Hit::Copy,
                    Bounds::new(
                        self.frame.width / 2.0 - 140.0 * s,
                        self.frame.height / 2.0,
                        280.0 * s,
                        60.0 * s,
                    ),
                    "@copy.clipboard",
                    None,
                    self.clipboard_available,
                    false,
                    false,
                );
                push(
                    Hit::ExportFile,
                    Bounds::new(
                        self.frame.width / 2.0 - 140.0 * s,
                        self.frame.height / 2.0 - 64.0 * s,
                        280.0 * s,
                        60.0 * s,
                    ),
                    "@export.file",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Back,
                    self.frame.footer(0, 1),
                    "@back",
                    None,
                    true,
                    false,
                    false,
                );
            }
            Page::AddContent => {
                for (i, kind) in ContentAsset::LOADABLE_CONTENT.into_iter().enumerate() {
                    push(
                        Hit::ContentType(kind),
                        Bounds::new(
                            self.frame.width / 2.0 - 174.0 * s + i as f32 * 58.0 * s,
                            self.frame.height / 2.0 - 20.0 * s,
                            50.0 * s,
                            50.0 * s,
                        ),
                        "",
                        content_icon(kind),
                        true,
                        self.selected_content == kind,
                        false,
                    );
                }
                push(
                    Hit::Back,
                    self.frame.footer(0, 3),
                    "@cancel",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::ImportFiles,
                    self.frame.footer(1, 3),
                    "@asset.content.import.file",
                    None,
                    self.name_valid(),
                    false,
                    false,
                );
                push(
                    Hit::ImportClipboard,
                    self.frame.footer(2, 3),
                    "@asset.content.import.clipboard",
                    None,
                    self.name_valid() && self.clipboard_available,
                    false,
                    false,
                );
            }
            Page::Rename(_) => {
                push(
                    Hit::Back,
                    self.frame.footer(0, 2),
                    "@cancel",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Confirm,
                    self.frame.footer(1, 2),
                    "@ok",
                    None,
                    true,
                    false,
                    false,
                );
            }
            Page::ConfirmRemove(_) | Page::ConfirmClear(_) => {
                push(
                    Hit::Back,
                    self.frame.footer(0, 2),
                    "@cancel",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Confirm,
                    self.frame.footer(1, 2),
                    "@ok",
                    None,
                    true,
                    false,
                    false,
                );
            }
            Page::Text { .. } | Page::Image { .. } => push(
                Hit::Back,
                self.frame.footer(0, 1),
                "@back",
                None,
                true,
                false,
                false,
            ),
        }
        controls
    }
    fn hit(&self) -> Option<Hit> {
        self.controls()
            .into_iter()
            .find(|c| {
                c.enabled
                    && c.bounds
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                    && (!c.clipped
                        || self
                            .pane()
                            .contains(self.frame.pointer[0], self.frame.pointer[1]))
            })
            .map(|c| c.hit)
    }
    fn back(&mut self, out: &mut Vec<MapAssetsCommand>) {
        self.scroll = match (&self.page, self.current_type) {
            (Page::Text { list_scroll, .. }, DataAssetType::Patch | DataAssetType::Content) => {
                *list_scroll
            }
            (Page::Image { list_scroll, .. }, _) => *list_scroll,
            _ => 0.0,
        };
        if self.page == Page::Main {
            self.shown = false;
            out.push(MapAssetsCommand::StopAudio);
            out.push(MapAssetsCommand::Closed);
        } else {
            self.page = Page::Main;
        }
        self.focus_field(None);
        self.dragging_audio = None;
    }
    fn seek_at_pointer(&self, key: &MapAssetKey) -> MapAssetsCommand {
        let row = self.rows().into_iter().find(|row| row.key == *key).unwrap();
        let s = self.frame.scale;
        let bounds = Bounds::new(
            row.bounds.x + 283.0 * s,
            row.bounds.y + 4.0 * s,
            215.0 * s,
            42.0 * s,
        );
        let fraction = ((self.frame.pointer[0] - bounds.x) / bounds.width).clamp(0.0, 1.0);
        MapAssetsCommand::SeekAudio {
            asset: key.clone(),
            seconds: (fraction * self.audio(key).unwrap().length * 10.0).round() / 10.0,
        }
    }
    pub fn input(
        &mut self,
        event: UiInput,
        metrics: &impl TextMetrics,
    ) -> io::Result<Vec<MapAssetsCommand>> {
        let mut out = Vec::new();
        let fields = self.fields();
        for (field, bounds) in &fields {
            self.field_mut(*field).set_bounds(*bounds, metrics);
        }
        if let UiInput::PointerMoved { x, y } = &event {
            self.frame.pointer = [*x, *y];
            for (field, _) in &fields {
                self.field_mut(*field).input(&event, metrics);
            }
            if let Some(key) = self.dragging_audio.as_ref() {
                out.push(self.seek_at_pointer(key));
            }
        }
        if matches!(event, UiInput::PointerDown) {
            let focus = fields
                .iter()
                .find(|(_, b)| b.contains(self.frame.pointer[0], self.frame.pointer[1]))
                .map(|(f, _)| *f);
            self.focus_field(focus);
        }
        if let Some(field) = self.focus {
            let response = self.field_mut(field).input(&event, metrics);
            for command in response.commands {
                match command {
                    TextFieldCommand::Typed(_) => {}
                    TextFieldCommand::TraverseFocus { .. } => out.push(MapAssetsCommand::Text(
                        TextFieldCommand::OnscreenKeyboard(false),
                    )),
                    command => out.push(MapAssetsCommand::Text(command)),
                }
            }
            if response.changed {
                let text = self.field(field).text().map_err(io::Error::other)?;
                match field {
                    Field::Search => {
                        self.search_text = text.to_lowercase();
                        self.scroll = 0.0;
                        out.push(MapAssetsCommand::StopAudio);
                        out.push(MapAssetsCommand::Rebuild);
                    }
                    Field::Name => self.name_text = text,
                }
            }
        }
        match event {
            UiInput::KeyEscape => self.back(&mut out),
            UiInput::Scroll { amount } => {
                self.scroll = (self.scroll + amount * 40.0 * self.frame.scale).max(0.0)
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if let Some(Hit::Seek(key)) = self.pressed.clone() {
                    out.push(self.seek_at_pointer(&key));
                    self.dragging_audio = Some(key);
                }
            }
            UiInput::PointerUp => {
                self.dragging_audio = None;
                let hit = self.hit();
                if self.pressed.take() == hit {
                    if let Some(hit) = hit {
                        self.activate(hit, metrics, &mut out)?;
                    }
                }
            }
            _ => {}
        }
        self.clamp_scroll(metrics);
        Ok(out)
    }
    fn clamp_scroll(&mut self, metrics: &impl TextMetrics) {
        let pane = self.pane();
        let content_height = match &self.page {
            Page::Main => self
                .rows()
                .last()
                .map(|row| {
                    pane.y + pane.height + self.scroll - row.bounds.y + 8.0 * self.frame.scale
                })
                .unwrap_or(0.0),
            Page::Text { text, .. } => {
                metrics.wrapped_height(
                    text,
                    FontKind::Monospace,
                    self.frame.scale,
                    pane.width - 24.0 * self.frame.scale,
                ) + 24.0 * self.frame.scale
            }
            Page::Image { text, .. } => {
                self.image_info_size() + metrics.wrapped_height(
                    text,
                    FontKind::Default,
                    self.frame.scale,
                    pane.width - 24.0 * self.frame.scale,
                ) + 24.0 * self.frame.scale
            }
            _ => pane.height,
        };
        self.scroll = self
            .scroll
            .clamp(0.0, (content_height - pane.height).max(0.0));
    }
    fn activate(
        &mut self,
        hit: Hit,
        metrics: &impl TextMetrics,
        out: &mut Vec<MapAssetsCommand>,
    ) -> io::Result<()> {
        let previous_page = self.page.clone();
        match hit {
            Hit::Back => {
                self.back(out);
                return Ok(());
            }
            Hit::Menu(images) => {
                self.page = Page::Menu(images);
                self.focus_field(None);
            }
            Hit::Type(kind) => {
                self.current_type = kind;
                self.scroll = 0.0;
                self.focus_field(None);
                out.push(MapAssetsCommand::StopAudio);
                out.push(MapAssetsCommand::SelectType(kind));
            }
            Hit::Guide => out.push(MapAssetsCommand::Guide),
            Hit::Add => match self.current_type {
                DataAssetType::Patch => {
                    self.page = Page::Import(MapAssetImport {
                        kind: self.current_type,
                        replace: None,
                        content_type: None,
                        content_name: None,
                    })
                }
                DataAssetType::Content => {
                    self.page = Page::AddContent;
                    self.selected_content = ContentType::Item;
                    self.name_text.clear();
                    self.name.max_length = 0;
                    self.name.set_validator(Some(Rc::new(|text| {
                        is_safe_content_name(&String::from_utf16_lossy(text))
                    })));
                    self.name.set_text("", metrics);
                    self.name.filter =
                        Some(TextFieldFilter::Custom(Rc::new(|_, c| !java_whitespace(c))));
                    self.focus_field(Some(Field::Name));
                }
                kind => out.push(MapAssetsCommand::ImportFiles(MapAssetImport {
                    kind,
                    replace: None,
                    content_type: None,
                    content_name: None,
                })),
            },
            Hit::Replace(key) => {
                self.page = Page::Import(MapAssetImport {
                    kind: key.kind,
                    replace: Some(key),
                    content_type: None,
                    content_name: None,
                })
            }
            Hit::ImportClipboard | Hit::ImportFiles => {
                let request = match &self.page {
                    Page::Import(request) => request.clone(),
                    Page::AddContent => MapAssetImport {
                        kind: DataAssetType::Content,
                        replace: None,
                        content_type: Some(self.selected_content),
                        content_name: Some(self.name_text.clone()),
                    },
                    _ => unreachable!(),
                };
                out.push(if hit == Hit::ImportFiles {
                    MapAssetsCommand::ImportFiles(request)
                } else {
                    MapAssetsCommand::ImportClipboard(request)
                });
            }
            Hit::Export(key) => {
                if matches!(key.kind, DataAssetType::Content | DataAssetType::Bundle) {
                    self.page = Page::Export(key);
                } else {
                    out.push(MapAssetsCommand::Export(key));
                }
            }
            Hit::ExportFile | Hit::Copy => {
                let Page::Export(key) = &self.page else {
                    unreachable!()
                };
                out.push(if hit == Hit::Copy {
                    MapAssetsCommand::Copy(key.clone())
                } else {
                    MapAssetsCommand::Export(key.clone())
                });
                self.page = Page::Main;
            }
            Hit::CopyPatch(key) => out.push(MapAssetsCommand::Copy(key)),
            Hit::Details(key) => out.push(MapAssetsCommand::Inspect(key)),
            Hit::Warnings(key) if key.kind == DataAssetType::Bundle => {
                out.push(MapAssetsCommand::BrokenBundle);
            }
            Hit::Warnings(key) => {
                let (title, text) = {
                    let data = self.data.as_ref().unwrap().borrow();
                    let asset = data
                        .assets
                        .iter()
                        .find(|a| MapAssetKey::of(a) == key)
                        .unwrap();
                    let asset = asset.borrow();
                    match &*asset {
                        Asset::Patch(patch) => {
                            ("@patch.errors".into(), patch.warnings.join("\n\n"))
                        }
                        Asset::Content(content) => {
                            let mut text = String::new();
                            if content.errored {
                                text.push_str("\u{26a0} This content has critical errors, and cannot be used until the errors are fixed.\n\n");
                            }
                            text.push_str(&content.warnings.join("\n\n"));
                            ("@asset.content.errors".into(), text)
                        }
                        Asset::Sound(_) | Asset::Music(_) => (
                            String::new(),
                            if self.cached(&key) {
                                "@asset.audio.invalid"
                            } else {
                                "@asset.broken"
                            }
                            .into(),
                        ),
                        _ => (String::new(), "@asset.broken".into()),
                    }
                };
                self.show_text(title, text);
            }
            Hit::Remove(key) => self.page = Page::ConfirmRemove(key),
            Hit::Rename(key) => {
                self.name_text = key.path.clone();
                self.name.max_length = 1000;
                self.name.set_validator(None);
                self.name.filter = None;
                self.name.set_text(&key.path, metrics);
                self.page = Page::Rename(key);
                self.focus_field(Some(Field::Name));
            }
            Hit::Clear(images) => self.page = Page::ConfirmClear(images),
            Hit::Confirm => {
                out.push(match &self.page {
                    Page::ConfirmRemove(key) => MapAssetsCommand::Remove(key.clone()),
                    Page::ConfirmClear(images) => MapAssetsCommand::Clear {
                        images_only: *images,
                    },
                    Page::Rename(key) => MapAssetsCommand::RenameImage {
                        asset: key.clone(),
                        path: self.name_text.clone(),
                    },
                    _ => unreachable!(),
                });
                self.page = Page::Main;
                self.focus_field(None);
                out.push(MapAssetsCommand::StopAudio);
            }
            Hit::ImportZip(images) => {
                out.push(MapAssetsCommand::ImportZip {
                    images_only: images,
                });
                self.page = Page::Main;
            }
            Hit::ExportZip(images) => {
                out.push(MapAssetsCommand::ExportZip {
                    images_only: images,
                });
                self.page = Page::Main;
            }
            Hit::Play(key) => out.push(MapAssetsCommand::PlayAudio(key)),
            Hit::Seek(_) => {}
            Hit::ContentType(kind) => self.selected_content = kind,
        }
        if self.page != previous_page {
            self.scroll = 0.0;
            if !matches!(self.page, Page::AddContent | Page::Rename(_)) {
                self.focus_field(None);
            }
        }
        Ok(())
    }
}

impl MapAssetsDialog {
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        let title = match &self.page {
            Page::Main => "",
            Page::Menu(_) => "@edit.menu",
            Page::Import(_) => "@editor.import",
            Page::Export(_) => "@editor.export",
            Page::AddContent => "@asset.content.add",
            Page::Rename(_) => "@save.rename",
            Page::ConfirmRemove(_) | Page::ConfirmClear(_) => "@confirm",
            Page::Text { title, .. } => title,
            Page::Image { .. } => "@asset.image.info",
        };
        if self.page == Page::Main {
            styles
                .get("defaultDialog")
                .drawable("stageBackground")
                .unwrap()
                .draw(
                    list,
                    Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                    s,
                    1.0,
                );
            list.color = Pal::ACCENT;
            for x in [60.0, 422.0] {
                list.rect(x * s, self.frame.height - 64.0 * s, 4.0 * s, 50.0 * s);
            }
            list.color = WHITE;
            list.text(
                bundle.resolve(&format!("@asset.{}", self.current_type.name())),
                [438.0 * s, self.frame.height - 39.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            crate::ui::icon_draw::centered_font(
                list,
                icon_code("zoom").unwrap(),
                crate::ui::fonts::icon_font("zoom"),
                [28.0 * s, self.frame.height - 102.0 * s],
            );
        } else if matches!(self.page, Page::Text { .. }) {
            self.frame.background(list, bundle, styles, "");
            list.color = Pal::ACCENT;
            list.text(
                localized_label(title, bundle),
                [self.frame.width / 2.0, self.frame.height - 30.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
        } else {
            self.frame.background(list, bundle, styles, title);
        }
        let controls = self.controls();
        for (i, control) in controls.iter().enumerate() {
            if control.clipped {
                list.push_clip(self.pane().rect());
            }
            self.frame.pressed = if self.pressed.as_ref() == Some(&control.hit) {
                Some(i)
            } else {
                None
            };
            if let Some(icon) = control.icon {
                if control.checked && matches!(control.hit, Hit::Type(_) | Hit::ContentType(_)) {
                    let state = if self.pressed.as_ref() == Some(&control.hit) {
                        "down"
                    } else {
                        "checked"
                    };
                    styles.get("grayTogglei").drawable(state).unwrap().draw(
                        list,
                        control.bounds,
                        s,
                        1.0,
                    );
                    list.color = WHITE;
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code(icon).unwrap(),
                        crate::ui::fonts::icon_font(icon),
                        [
                            control.bounds.x + control.bounds.width / 2.0,
                            control.bounds.y + control.bounds.height / 2.0,
                        ],
                    );
                } else {
                    self.frame.icon_button(
                        list,
                        styles,
                        i,
                        control.bounds,
                        icon,
                        if matches!(control.hit, Hit::Type(_) | Hit::ContentType(_)) {
                            "grayTogglei"
                        } else if self.current_type == DataAssetType::Image && control.clipped {
                            "emptyi"
                        } else {
                            "graySquarei"
                        },
                        control.enabled,
                        control.checked,
                    );
                }
            } else if !matches!(control.hit, Hit::Seek(_)) {
                let style = if control.clipped || matches!(control.hit, Hit::Guide) {
                    Some("grayt")
                } else if matches!(self.page, Page::Menu(_) | Page::Import(_) | Page::Export(_))
                    && control.hit != Hit::Back
                {
                    Some("flatt")
                } else {
                    None
                };
                if let Some(style) = style {
                    let state = if !control.enabled {
                        "disabled"
                    } else if self.pressed.as_ref() == Some(&control.hit) {
                        "down"
                    } else if control
                        .bounds
                        .contains(self.frame.pointer[0], self.frame.pointer[1])
                    {
                        "over"
                    } else {
                        "up"
                    };
                    styles
                        .get(style)
                        .drawable(if style == "flatt" && state == "disabled" {
                            "up"
                        } else {
                            state
                        })
                        .unwrap()
                        .draw(list, control.bounds, s, 1.0);
                    list.color = if control.enabled {
                        WHITE
                    } else {
                        rgba(0x808080ff)
                    };
                    list.text(
                        bundle.resolve(&control.label),
                        [
                            control.bounds.x + control.bounds.width / 2.0,
                            control.bounds.y + control.bounds.height / 2.0,
                        ],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                } else {
                    self.frame.button(
                        list,
                        bundle,
                        styles,
                        i,
                        control.bounds,
                        &control.label,
                        control.enabled,
                    );
                }
            }
            if control.clipped {
                list.pop_clip();
            }
        }
        self.frame.pressed = None;
        if self.page == Page::Main {
            self.draw_rows(list, bundle, styles, assets);
        }
        match &self.page {
            Page::AddContent => {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@name"),
                    [
                        self.frame.width / 2.0 - 212.0 * s,
                        self.frame.height / 2.0 + 75.0 * s,
                    ],
                    s,
                    0.0,
                    align::RIGHT,
                    FontKind::Default,
                );
                list.text(
                    bundle.resolve(&format!("@content.{}", self.selected_content.name())),
                    [self.frame.width / 2.0, self.frame.height / 2.0 - 44.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
                if !is_safe_content_name(&self.name_text)
                    || self.content_names.contains(&self.name_text)
                {
                    list.color = Pal::REMOVE;
                    list.text(
                        bundle.resolve(if !is_safe_content_name(&self.name_text) {
                            "@asset.content.badname"
                        } else {
                            "@asset.content.exists"
                        }),
                        [self.frame.width / 2.0, self.frame.height / 2.0 - 95.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            }
            Page::Rename(_) => {
                list.color = WHITE;
                list.text(
                    bundle.resolve("@patch.path"),
                    [self.frame.width / 2.0, self.frame.height / 2.0 + 130.0 * s],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            Page::ConfirmRemove(key) => {
                let message = match key.kind {
                    DataAssetType::Patch => "@patch.delete.confirm",
                    DataAssetType::Image => "@asset.image.delete.confirm",
                    _ => "@asset.delete.confirm",
                };
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve(message),
                    [self.frame.width / 2.0, self.frame.height / 2.0],
                    self.frame.width - 60.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            Page::ConfirmClear(images) => {
                list.color = WHITE;
                list.text_wrapped(
                    bundle.resolve(if *images {
                        "@asset.image.clearall.confirm"
                    } else {
                        "@asset.clearall.confirm"
                    }),
                    [self.frame.width / 2.0, self.frame.height / 2.0],
                    self.frame.width - 60.0 * s,
                    s,
                    align::CENTER,
                    FontKind::Default,
                );
            }
            Page::Text { text, .. } => {
                let pane = self.pane();
                list.push_clip(pane.rect());
                list.color = rgba(0x454545ff);
                list.rect(pane.x, pane.y, pane.width, pane.height);
                list.color = WHITE;
                list.text_wrapped(
                    localized_label(text, bundle),
                    [
                        pane.x + 12.0 * s,
                        pane.y + pane.height - 12.0 * s + self.scroll,
                    ],
                    pane.width - 24.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Monospace,
                );
                list.pop_clip();
            }
            Page::Image { asset, text, .. } => {
                let pane = self.pane();
                list.push_clip(pane.rect());
                let image_size = self.image_info_size();
                let image = Bounds::new(
                    self.frame.width / 2.0 - image_size / 2.0,
                    pane.y + pane.height - image_size + self.scroll,
                    image_size,
                    image_size,
                );
                self.draw_image(list, assets, asset, image, true);
                list.color = WHITE;
                list.text_wrapped(
                    text,
                    [pane.x + 12.0 * s, image.y - 12.0 * s],
                    pane.width - 24.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                list.pop_clip();
            }
            _ => {}
        }
        for (field, bounds) in self.fields() {
            let search = field == Field::Search;
            let field = self.field_mut(field);
            field.scale = s;
            field.style = TextFieldStyle::from_style(styles.get("defaultField"), assets, s);
            field.message_text = if search {
                Some(bundle.resolve("@search").into())
            } else {
                None
            };
            field.set_bounds(bounds, metrics);
            field.prepare(metrics);
            field.draw(list, metrics, 1.0);
        }
        list.reset();
    }
    fn draw_rows(
        &self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        let pane = self.pane();
        let rows = self.rows();
        if rows.is_empty() {
            list.color = WHITE;
            list.text(
                bundle.resolve(
                    if matches!(
                        self.current_type,
                        DataAssetType::Patch | DataAssetType::Bundle
                    ) {
                        "@patch.none"
                    } else {
                        "@none.found"
                    },
                ),
                [self.frame.width / 2.0, pane.y + pane.height - 35.0 * s],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            return;
        }
        let data = self.data.as_ref().unwrap().borrow();
        list.push_clip(pane.rect());
        let mut last_type = None;
        for row in rows {
            let b = row.bounds;
            let asset = data
                .assets
                .iter()
                .find(|asset| MapAssetKey::of(asset) == row.key)
                .unwrap();
            let asset = asset.borrow();
            if row.key.kind == DataAssetType::Image {
                // BorderImage draws the alpha checker under the original atlas region.
                list.color = rgba(0x454545ff);
                list.rect(b.x, b.y + 52.5 * s, b.width, b.height - 52.5 * s);
                let image = Bounds::new(b.x + 5.0 * s, b.y + 83.0 * s, 190.0 * s, 190.0 * s);
                self.draw_image(list, assets, &row.key, image, false);
                let region_name = format!("dp-{}", row.name);
                let found = assets.has_region(&region_name);
                let region = assets.region(if found { &region_name } else { "nomap" });
                let (width, height) = if found {
                    (region.width as i32, region.height as i32)
                } else {
                    (1, 1)
                };
                list.color = WHITE;
                list.push_clip(
                    Bounds::new(b.x + 5.0 * s, b.y + 55.0 * s, 190.0 * s, 30.0 * s).rect(),
                );
                list.text(
                    format!(
                        "{}{}",
                        if found { "" } else { "[red]\u{26a0}[] " },
                        row.name
                    ),
                    [b.x + 5.0 * s, b.y + 75.0 * s],
                    s,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                list.color = Pal::LIGHTISH_GRAY;
                list.text(
                    format!("{width}x{height}"),
                    [b.x + 5.0 * s, b.y + 56.0 * s],
                    s * 0.8,
                    0.0,
                    align::LEFT,
                    FontKind::Default,
                );
                list.pop_clip();
                continue;
            }
            if let Some((kind, id)) = row.content {
                if last_type != Some(kind) {
                    list.color = Pal::LIGHTISH_GRAY;
                    if let Some(icon) = content_icon(kind) {
                        crate::ui::icon_draw::centered_font(
                            list,
                            icon_code(icon).unwrap(),
                            crate::ui::fonts::icon_font(icon),
                            [b.x + 20.0 * s, b.y + 76.0 * s],
                        );
                    }
                    list.text(
                        bundle.resolve(&format!("@content.{}", kind.name())),
                        [b.x + 50.0 * s, b.y + 76.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    list.rect(
                        b.x + 190.0 * s,
                        b.y + 74.0 * s,
                        b.width - 190.0 * s,
                        2.0 * s,
                    );
                    last_type = Some(kind);
                }
                let icon_bounds = Bounds::new(b.x + 58.0 * s, b.y, 50.0 * s, 50.0 * s);
                // MapContentView disables touch on the icon button, including hover.
                styles.get("graySquarei").drawable("up").unwrap().draw(
                    list,
                    icon_bounds,
                    s,
                    1.0,
                );
                list.color = WHITE;
                if let Some(region) = id.and_then(|id| {
                    self.content_icons.get(&ContentKey {
                        content_type: kind,
                        id,
                    })
                }) {
                    // ImageButton.resizeImage(iconMed) uses Scaling.fit in a 32x32 cell.
                    let [x, y, w, h] = glyph_drawable_rect(
                        [icon_bounds.x + 9.0 * s, icon_bounds.y + 9.0 * s, 32.0 * s, 32.0 * s],
                        [region.width, region.height],
                        true,
                    );
                    list.sprite(&region.name, x + w / 2.0, y + h / 2.0, w, h, 0.0);
                } else {
                    let icon = content_icon(kind).unwrap_or("warning");
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code(icon).unwrap(),
                        crate::ui::fonts::icon_font(icon),
                        [icon_bounds.x + 25.0 * s, icon_bounds.y + 25.0 * s],
                    );
                }
            }
            let x = b.x
                + if row.content.is_some() {
                    126.0 * s
                } else {
                    68.0 * s
                };
            let audio = matches!(row.key.kind, DataAssetType::Sound | DataAssetType::Music);
            if audio {
                list.color = rgba(0x454545ff);
                list.rect(x - 10.0 * s, b.y, 450.0 * s, 50.0 * s);
            }
            list.push_clip(
                Bounds::new(
                    x,
                    b.y,
                    if row.key.kind == DataAssetType::Music {
                        215.0 * s
                    } else {
                        430.0 * s
                    },
                    50.0 * s,
                )
                .rect(),
            );
            list.color = Pal::ACCENT;
            list.text(
                if row.name.is_empty() {
                    "<unnamed>"
                } else {
                    &row.name
                },
                [x, b.y + 34.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            let subtitle = match &*asset {
                Asset::Patch(patch) => format!(
                    "[[{}]",
                    bundle.format("patch.fields", &[&count_fields(&patch.json).to_string()])
                ),
                Asset::Content(content) => bundle
                    .resolve(&format!("@content.{}", content.content_type.name()))
                    .into(),
                Asset::Bundle(_) => {
                    let lines = self.cache_views[&row.key]
                        .bundle_lines
                        .map(|n| n.to_string())
                        .unwrap_or("null".into());
                    format!("[[{}]", bundle.format("bundle.lines", &[&lines]))
                }
                Asset::Sound(_) | Asset::Music(_) => self
                    .audio(&row.key)
                    .filter(|a| a.valid)
                    .map(|a| format!("[[{}]", crate::ui::format::format_time(a.length * 60.0)))
                    .unwrap_or_default(),
                Asset::Image(_) => unreachable!(),
            };
            list.color = Pal::LIGHTISH_GRAY;
            list.text(
                subtitle,
                [x, b.y + 13.0 * s],
                s * 0.85,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
            if row.key.kind == DataAssetType::Music {
                if let Some(audio) = self.audio(&row.key).filter(|a| a.playing) {
                    let left = x + 215.0 * s;
                    let width = 215.0 * s;
                    list.color = rgba(0x777777ff);
                    list.rect(left, b.y + 23.0 * s, width, 4.0 * s);
                    list.color = Pal::ACCENT;
                    let fraction = if audio.length == 0.0 {
                        0.0
                    } else {
                        audio.position / audio.length
                    };
                    list.rect(
                        left + fraction * width - 4.0 * s,
                        b.y + 17.0 * s,
                        8.0 * s,
                        16.0 * s,
                    );
                    list.color = WHITE;
                    list.text(
                        crate::ui::format::format_time(audio.position * 60.0),
                        [left + width / 2.0, b.y + 25.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Outline,
                    );
                }
            }
        }
        list.pop_clip();
    }
    fn draw_image(
        &self,
        list: &mut DrawList,
        assets: &impl MenuAssetSource,
        key: &MapAssetKey,
        bounds: Bounds,
        force_nearest: bool,
    ) {
        let data = self.data.as_ref().unwrap().borrow();
        let image = data
            .assets
            .iter()
            .find(|asset| MapAssetKey::of(asset) == *key)
            .unwrap();
        let name = format!("dp-{}", image.base().name);
        let region = assets.region(if assets.has_region(&name) {
            &name
        } else {
            "nomap"
        });
        let image = BorderImage::fit(bounds, region.width, region.height, 4.0 * self.frame.scale);
        let b = image.bounds;
        // BorderImage.drawAlpha crops the atlas pattern to the fitted part of the cell.
        let alpha = assets.region("alpha-bg");
        list.color = crate::arc::graphics::Color::GRAY;
        list.sprite_slice(
            alpha.name,
            [
                0.0,
                0.0,
                alpha.width * b.width / bounds.width,
                alpha.height * b.height / bounds.height,
            ],
            [b.x + b.width / 2.0, b.y + b.height / 2.0],
            [b.width, b.height],
            0.0,
        );
        if force_nearest {
            list.color = WHITE;
            list.sprite_nearest(
                region.name,
                b.x + b.width / 2.0,
                b.y + b.height / 2.0,
                b.width,
                b.height,
                0.0,
            );
            image.draw_border(list);
        } else {
            image.draw(list, &region.name);
        }
    }
}
fn type_icon(kind: DataAssetType) -> &'static str {
    match kind {
        DataAssetType::Patch => "fileCode",
        DataAssetType::Content => "box",
        DataAssetType::Bundle => "fileText",
        DataAssetType::Image => "image",
        DataAssetType::Sound => "volumeUp",
        DataAssetType::Music => "music",
    }
}
fn content_icon(kind: ContentType) -> Option<&'static str> {
    Some(match kind {
        ContentType::Item => "box",
        ContentType::Liquid => "liquid",
        ContentType::Unit => "units",
        ContentType::Block => "distribution",
        ContentType::Planet => "planet",
        ContentType::Weather => "drizzle",
        ContentType::Status => "power",
        _ => return None,
    })
}
fn count_fields(value: &Jval) -> usize {
    match value {
        Jval::Object(values) => values
            .iter()
            .map(|(_, v)| count_fields(v))
            .sum::<usize>()
            .max(1),
        Jval::Array(values) => values.iter().map(count_fields).sum::<usize>().max(1),
        _ => 1,
    }
}
fn java_whitespace(character: u16) -> bool {
    matches!(character,0x0009..=0x000d|0x001c..=0x0020|0x1680|0x2000..=0x2006|0x2008..=0x200a|0x2028..=0x2029|0x205f|0x3000)
}
pub fn is_safe_content_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap().to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "AUX" | "PRN" | "NUL")
        || ((stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.len() == 4
            && stem.as_bytes()[3].is_ascii_digit());
    name != "."
        && name != ".."
        && !reserved
        && !name
            .chars()
            .any(|ch| "\0/\"'<>|:*!?\\[]{}`!@#$%^&*();:,".contains(ch))
}

fn localized_label<'a>(text: &'a str, bundle: &'a Bundle) -> &'a str {
    match text.strip_prefix('@').or_else(|| text.strip_prefix('$')) {
        Some(key) => bundle.get(key).unwrap_or(text),
        None => text,
    }
}
