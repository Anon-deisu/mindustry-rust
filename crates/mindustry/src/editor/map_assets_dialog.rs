// Source: core/src/mindustry/editor/data/AssetView.java (rows and controls dispatch by DataAssetType)
// Source: core/src/mindustry/editor/data/MapAssetsDialog.java
// Source: core/src/mindustry/editor/data/MapPatchesView.java
// Source: core/src/mindustry/editor/data/MapContentView.java
// Source: core/src/mindustry/editor/data/MapBundlesView.java
// Source: core/src/mindustry/editor/data/MapImagesView.java
// Source: core/src/mindustry/editor/data/MapAudioView.java
use crate::{
    arc::scene::ui::{
        scroll_pane::ScrollPane,
        text_field::{TextField, TextFieldCommand, TextFieldFilter, TextFieldStyle},
        tooltip::TooltipTarget,
    },
    ctype::{ContentKey, ContentType},
    graphics::{
        Pal,
        draw::{DrawList, FontKind, TextureRegion, align},
    },
    io::json_reader::Jval,
    modding::{
        data::{Asset, ContentAsset, DataAssetType},
        data_asset_cache::DataAssetCache,
        data_manager::DataManagerHandle,
    },
    ui::{
        Bundle, Styles, UiInput,
        dialogs::network_widgets::{ContentTooltips, DialogFrame},
        element::{Bounds, TextMetrics, WHITE, ellipsis, rgba},
        fonts::icon_code,
        menu_builder::MenuAssetSource,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    rc::Rc,
};

mod layout;

/// An editor row refers to the original list entry. Duplicate content paths
/// can occur in this list, e.g. when fixing a failed second declaration.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MapAssetKey {
    pub index: usize,
    pub kind: DataAssetType,
    pub path: String,
}
impl MapAssetKey {
    pub fn at(index: usize, asset: &Asset) -> Self {
        Self {
            index,
            kind: asset.base().asset_type,
            path: asset.base().path.clone(),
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
    ImportFiles(MapAssetImport),
    ImportClipboard(MapAssetImport),
    Copy(MapAssetKey),
    Export(MapAssetKey),
    Remove(MapAssetKey),
    RequestRenameImage(MapAssetKey),
    RenameImage { asset: MapAssetKey, path: String },
    ImportZip { images_only: bool },
    ExportZip { images_only: bool },
    Clear { images_only: bool },
    PlayAudio(MapAssetKey),
    SeekAudio { asset: MapAssetKey, seconds: f32 },
    StopAudio,
    Guide,
    Info(&'static str),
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
    ConfirmRemove(MapAssetKey),
    ConfirmClear(bool),
    Text {
        title: String,
        panels: Vec<String>,
        warnings: bool,
    },
    Imports(String),
    Image {
        asset: MapAssetKey,
        text: String,
    },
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
    pub mobile: bool,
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
    scroll: ScrollPane,
    table: Bounds,
    details: ScrollPane,
    detail_table: Bounds,
    tooltips: ContentTooltips,
    slider: layout::SliderGeometry,
}
impl Default for MapAssetsDialog {
    fn default() -> Self {
        Self {
            shown: false,
            mobile: false,
            clipboard_available: false,
            current_type: DataAssetType::Patch,
            data: None,
            frame: DialogFrame::default(),
            page: Page::Main,
            search: TextField::default(),
            name: TextField::default(),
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
            scroll: ScrollPane::default(),
            table: Bounds::default(),
            details: ScrollPane::default(),
            detail_table: Bounds::default(),
            tooltips: ContentTooltips::default(),
            slider: layout::SliderGeometry::default(),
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
        self.search.mobile = self.mobile;
        self.name.mobile = self.mobile;
        self.search_text.clear();
        self.scroll = ScrollPane::default();
        self.dragging_audio = None;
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
        for (index, asset) in data.assets.iter_mut().enumerate() {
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
            let bundle_lines = if let Asset::Bundle(bundle) = asset {
                if visible_bundle {
                    bundle.try_load_cache(cache);
                }
                bundle.cached_bundle.as_ref().map(|b| b.entries().len())
            } else {
                None
            };
            self.cache_views.insert(
                MapAssetKey::at(index, asset),
                CacheView {
                    present,
                    bytes,
                    bundle_lines,
                },
            );
        }
        Ok(())
    }
    pub fn show_text(&mut self, title: impl Into<String>, text: impl Into<String>) {
        self.page = Page::Text {
            title: title.into(),
            panels: vec![text.into().replace('\t', "  ")],
            warnings: false,
        };
        self.focus_field(None);
        self.details = ScrollPane::default();
    }
    pub fn show_imports(&mut self, text: String) {
        self.page = Page::Imports(text);
        self.focus_field(None);
        self.details = ScrollPane::default();
    }
    pub fn show_image_info(&mut self, asset: MapAssetKey, text: impl Into<String>) {
        self.page = Page::Image {
            asset,
            text: text.into(),
        };
        self.focus_field(None);
        self.details = ScrollPane::default();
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
            Page::AddContent => vec![(Field::Name, self.content_name_bounds())],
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
        let pane = self.table;
        let columns = (((self.frame.width - 20.0 * s) * 0.9 / (214.0 * s)) as usize).max(1);
        let mut rows = Vec::new();
        let mut y = pane.y + pane.height + 4.0 * s;
        let mut last_content = None;
        for (index, asset) in data.assets.iter().enumerate() {
            if asset.base().asset_type != self.current_type {
                continue;
            }
            if matches!(asset, Asset::Image(image) if image.is_generated()) {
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
            let content = if let Asset::Content(content) = asset {
                Some((
                    content.content_type,
                    content.content.as_ref().map(|target| target.key().id),
                ))
            } else {
                None
            };
            if let Some((kind, _)) = content {
                if last_content != Some(kind) {
                    y -= 38.0 * s;
                    last_content = Some(kind);
                }
            }
            let key = MapAssetKey::at(index, asset);
            let warning = match asset {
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
                    pane.y + pane.height - ((index / columns) as f32 + 1.0) * 286.0 * s,
                    200.0 * s,
                    278.0 * s,
                )
            } else {
                y -= 58.0 * s;
                let width = self.row_width();
                Bounds::new(pane.x + (pane.width - width) / 2.0, y, width, 50.0 * s)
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
                let widths: &[f32] = if self.current_type == DataAssetType::Image {
                    &[210.0, 190.0, 210.0]
                } else {
                    &[210.0, 190.0]
                };
                push(
                    Hit::Back,
                    self.footer(0, widths),
                    "@back",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::Add,
                    self.footer(1, widths),
                    "@add",
                    None,
                    true,
                    false,
                    false,
                );
                if widths.len() == 3 {
                    push(
                        Hit::Menu(true),
                        self.footer(2, widths),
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
                            Bounds::new(name_x, b.y, self.asset_width() * s, 50.0 * s),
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
                            self.music_slider(b),
                            "",
                            None,
                            true,
                            false,
                            true,
                        );
                    }
                    let mut x = name_x + (self.asset_width() + 8.0) * s;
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
                        self.content_type_button(i),
                        "",
                        Some(content_icon(kind)),
                        true,
                        self.selected_content == kind,
                        false,
                    );
                }
                push(
                    Hit::Back,
                    self.footer(0, &[170.0, 200.0, 200.0]),
                    "@cancel",
                    None,
                    true,
                    false,
                    false,
                );
                push(
                    Hit::ImportFiles,
                    self.footer(1, &[170.0, 200.0, 200.0]),
                    "@asset.content.import.file",
                    None,
                    self.name_valid(),
                    false,
                    false,
                );
                push(
                    Hit::ImportClipboard,
                    self.footer(2, &[170.0, 200.0, 200.0]),
                    "@asset.content.import.clipboard",
                    None,
                    self.name_valid() && self.clipboard_available,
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
            Page::Imports(_) => push(
                Hit::Back,
                self.footer(0, &[200.0]),
                "@ok",
                None,
                true,
                false,
                false,
            ),
            Page::Text { .. } | Page::Image { .. } => push(
                Hit::Back,
                self.frame.close_button(),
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
        if self.page == Page::Main {
            self.shown = false;
            out.push(MapAssetsCommand::StopAudio);
            out.push(MapAssetsCommand::Closed);
        } else {
            self.page = Page::Main;
        }
        self.focus_field(None);
        self.details.cancel();
        self.dragging_audio = None;
    }
    fn seek_at_pointer(&self, key: &MapAssetKey) -> MapAssetsCommand {
        let row = self.rows().into_iter().find(|row| row.key == *key).unwrap();
        MapAssetsCommand::SeekAudio {
            asset: key.clone(),
            seconds: self.slider.seek(
                self.music_slider(row.bounds),
                self.frame.pointer[0],
                self.audio(key).unwrap().length,
            ),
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
            } else if self
                .active_scroll()
                .is_some_and(|scroll| scroll.drag([*x, *y]))
            {
                self.pressed = None;
                return Ok(out);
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
                        out.push(MapAssetsCommand::StopAudio);
                        out.push(MapAssetsCommand::Rebuild);
                    }
                    Field::Name => self.name_text = text,
                }
            }
        }
        let point = self.frame.pointer;
        match event {
            UiInput::KeyEscape => self.back(&mut out),
            UiInput::Scroll { amount } => {
                if let Some(scroll) = self.active_scroll() {
                    scroll.wheel(0.0, amount);
                }
            }
            UiInput::PointerDown => {
                self.pressed = self.hit();
                if let Some(Hit::Seek(key)) = self.pressed.clone() {
                    out.push(self.seek_at_pointer(&key));
                    self.dragging_audio = Some(key);
                } else if !matches!(self.pressed, Some(Hit::Back | Hit::Add | Hit::Menu(_)))
                    && self
                        .active_scroll()
                        .is_some_and(|scroll| scroll.press(point, true))
                {
                    self.pressed = None;
                }
            }
            UiInput::PointerUp => {
                if let Some(key) = self.dragging_audio.take() {
                    out.push(self.seek_at_pointer(&key));
                } else if self
                    .active_scroll()
                    .is_some_and(|scroll| scroll.release(point))
                {
                    self.pressed = None;
                    return Ok(out);
                }
                let hit = self.hit();
                if self.pressed.take() == hit {
                    if let Some(hit) = hit {
                        self.activate(hit, metrics, &mut out)?;
                    }
                }
            }
            _ => {}
        }
        Ok(out)
    }
    fn activate(
        &mut self,
        hit: Hit,
        metrics: &impl TextMetrics,
        out: &mut Vec<MapAssetsCommand>,
    ) -> io::Result<()> {
        let previous_page = self.page.clone();
        match hit {
            Hit::Back => self.back(out),
            Hit::Menu(images) => {
                self.page = Page::Menu(images);
                self.focus_field(None);
            }
            Hit::Type(kind) => {
                self.current_type = kind;
                self.scroll.cancel();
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
                self.page = Page::Main;
                self.focus_field(None);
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
            Hit::Warnings(key) => {
                let data = self.data.as_ref().unwrap().borrow();
                let (title, warnings, critical) = match &data.assets[key.index] {
                    Asset::Patch(patch) => ("@patch.errors", &patch.warnings, false),
                    Asset::Content(content) => {
                        ("@asset.content.errors", &content.warnings, content.errored)
                    }
                    _ => {
                        out.push(MapAssetsCommand::Info(if self.cached(&key) {
                            "@asset.audio.invalid"
                        } else {
                            "@asset.broken"
                        }));
                        return Ok(());
                    }
                };
                let mut panels = Vec::new();
                if critical {
                    panels.push(format!("{} This content has critical errors, and cannot be used until the errors are fixed.", icon_code("warning").unwrap()));
                }
                panels.extend(warnings.iter().map(|message| message.replace('\t', "  ")));
                self.page = Page::Text {
                    title: title.into(),
                    panels,
                    warnings: true,
                };
                self.details = ScrollPane::default();
            }
            Hit::Remove(key) => self.page = Page::ConfirmRemove(key),
            Hit::Rename(key) => out.push(MapAssetsCommand::RequestRenameImage(key)),
            Hit::Clear(images) => self.page = Page::ConfirmClear(images),
            Hit::Confirm => {
                out.push(match &self.page {
                    Page::ConfirmRemove(key) => MapAssetsCommand::Remove(key.clone()),
                    Page::ConfirmClear(images) => MapAssetsCommand::Clear {
                        images_only: *images,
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
            self.scroll.cancel();
            if !matches!(self.page, Page::AddContent) {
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
        delta: f32,
    ) {
        self.layout(styles, metrics, assets, delta);
        self.tooltips.targets.clear();
        let s = self.frame.scale;
        let title = match &self.page {
            Page::Main => "",
            Page::Menu(_) => "@edit.menu",
            Page::Import(_) => "@editor.import",
            Page::Export(_) => "@editor.export",
            Page::AddContent => "@asset.content.add",
            Page::ConfirmRemove(_) | Page::ConfirmClear(_) => "@confirm",
            Page::Text { title, .. } => title,
            Page::Imports(_) => "@asset.image.imports",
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
            let label = self
                .current_type
                .localized(|key| bundle.get(key).unwrap().to_owned());
            let width = metrics.width(&label, FontKind::Default, s);
            let panel = Bounds::new(
                430.0 * s,
                self.frame.height - 64.0 * s,
                width + 16.0 * s,
                50.0 * s,
            );
            styles.drawables["grayPanel"].draw(list, panel, s, 1.0);
            list.color = WHITE;
            list.text(
                label,
                [panel.x + 8.0 * s, panel.y + panel.height / 2.0],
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
        } else if self.page == Page::AddContent {
            let popup = self.content_popup();
            let dialog = styles.get("defaultDialog");
            dialog.drawable("stageBackground").unwrap().draw(
                list,
                Bounds::new(0.0, 0.0, self.frame.width, self.frame.height),
                s,
                1.0,
            );
            dialog
                .drawable("background")
                .unwrap()
                .draw(list, popup, s, 1.0);
            list.color = Pal::ACCENT;
            list.text(
                bundle.resolve(title),
                [
                    popup.x + popup.width / 2.0,
                    popup.y + popup.height - 30.0 * s,
                ],
                s,
                0.0,
                align::CENTER,
                FontKind::Default,
            );
            list.rect(
                popup.x + 12.0 * s,
                popup.y + popup.height - 54.0 * s,
                popup.width - 24.0 * s,
                3.0 * s,
            );
        } else {
            self.frame.background(list, bundle, styles, title);
        }
        let controls = self.controls();
        // The image view draws its four transparent icon buttons over a
        // shared panel. Text rows draw their labels on the button instead.
        let images = self.current_type == DataAssetType::Image;
        if self.page == Page::Main {
            if images {
                self.draw_rows(list, bundle, styles, metrics, assets);
            }
            for (i, control) in controls.iter().enumerate().filter(|(_, c)| c.clipped) {
                self.draw_control(list, bundle, styles, i, control);
            }
            if !images {
                self.draw_rows(list, bundle, styles, metrics, assets);
            }
            self.scroll
                .draw_bars(list, styles.get("defaultPane"), s, WHITE);
        }
        for (i, control) in controls
            .iter()
            .enumerate()
            .filter(|(_, control)| !control.clipped)
        {
            self.draw_control(list, bundle, styles, i, control);
        }
        self.frame.pressed = None;
        self.draw_page(list, bundle, styles, metrics, assets);
    }

    fn draw_control(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        i: usize,
        control: &Control,
    ) {
        let s = self.frame.scale;
        let screen = Bounds::new(0.0, 0.0, self.frame.width, self.frame.height);
        match control.hit {
            Hit::Type(kind) => self.tooltips.add(
                screen,
                kind as usize,
                control.bounds,
                &kind.localized(|key| bundle.get(key).unwrap().to_owned()),
                false,
            ),
            Hit::ContentType(kind) => self.tooltips.add(
                screen,
                DataAssetType::ALL.len() + kind as usize,
                control.bounds,
                bundle.resolve(&format!("@content.{}", kind.name())),
                false,
            ),
            _ => {}
        }
        if control.clipped {
            list.push_clip(self.pane().rect());
        }
        self.frame.pressed = if self.pressed.as_ref() == Some(&control.hit) {
            Some(i)
        } else {
            None
        };
        if control.clipped && self.current_type == DataAssetType::Image && control.icon.is_none() {
            list.cursor_hit(control.bounds.rect(), crate::ui::fonts::Cursor::Hand);
        } else if let Some(icon) = control.icon {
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
            let icon = match control.hit {
                Hit::Back if control.label == "@cancel" => Some("cancel"),
                Hit::Back if control.label == "@ok" => Some("ok"),
                Hit::Back => Some("left"),
                Hit::Add => Some("add"),
                Hit::Menu(_) => Some("menu"),
                Hit::Guide => Some("link"),
                Hit::ImportFiles if self.page == Page::AddContent => Some("fileText"),
                Hit::ImportFiles | Hit::ImportZip(_) => Some("download"),
                Hit::ImportClipboard | Hit::Copy => Some("copy"),
                Hit::ExportFile => Some("export"),
                Hit::ExportZip(_) => Some("upload"),
                Hit::Clear(_) => Some("trash"),
                Hit::Confirm => Some("ok"),
                _ => None,
            };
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
                if let Some(icon) = icon {
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code(icon).unwrap(),
                        crate::ui::fonts::icon_font(icon),
                        [
                            control.bounds.x + 28.0 * s,
                            control.bounds.y + control.bounds.height / 2.0,
                        ],
                    );
                }
                if !control.label.is_empty() {
                    list.text(
                        bundle.resolve(&control.label),
                        [
                            control.bounds.x + (control.bounds.width + 32.0 * s) / 2.0,
                            control.bounds.y + control.bounds.height / 2.0,
                        ],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
            } else {
                self.frame.text_button(
                    list,
                    bundle,
                    styles,
                    i,
                    control.bounds,
                    &control.label,
                    icon,
                    control.enabled,
                );
            }
        }
        if control.clipped {
            list.pop_clip();
        }
    }

    fn draw_page(
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
        assets: &impl MenuAssetSource,
    ) {
        let s = self.frame.scale;
        match &self.page {
            Page::AddContent => {
                let name = self.content_name_bounds();
                let label = self.content_type_label();
                for (label_key, y) in [("@name", name.y), ("@asset.content.type", label.y)] {
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(label_key),
                        [label.x - 10.0 * s, y + 25.0 * s],
                        s,
                        0.0,
                        align::RIGHT,
                        FontKind::Default,
                    );
                }
                styles.drawables["grayPanel"].draw(list, label, s, 1.0);
                list.color = WHITE;
                list.text(
                    bundle.resolve(&format!("@content.{}", self.selected_content.name())),
                    [label.x + label.width / 2.0, label.y + label.height / 2.0],
                    s,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
                list.color = Pal::ACCENT;
                list.rect(
                    label.x + label.width + 8.0 * s,
                    label.y,
                    4.0 * s,
                    label.height,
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
                        [self.frame.width / 2.0, label.y - 24.0 * s],
                        s,
                        0.0,
                        align::CENTER,
                        FontKind::Default,
                    );
                }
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
            Page::Text {
                panels, warnings, ..
            } => {
                let table = self.detail_table;
                let pad = if *warnings { 3.0 } else { 5.0 } * s;
                let margin = 6.0 * s;
                let mut y = table.y + table.height;
                list.push_clip(self.pane().rect());
                for text in panels {
                    let width = table.width - (pad + margin) * 2.0;
                    let height = metrics.wrapped_height(text, FontKind::Monospace, s, width);
                    let panel = Bounds::new(
                        table.x + pad,
                        y - pad - 2.0 * margin - height,
                        table.width - 2.0 * pad,
                        height + 2.0 * margin,
                    );
                    styles.drawables["grayPanel"].draw(list, panel, s, 1.0);
                    list.color = WHITE;
                    list.text_wrapped(
                        text,
                        [panel.x + margin, y - pad - margin],
                        width,
                        s,
                        align::TOP | align::LEFT,
                        FontKind::Monospace,
                    );
                    y = panel.y - pad;
                }
                list.pop_clip();
            }
            Page::Imports(text) => {
                let b = self.detail_table;
                list.push_clip(self.pane().rect());
                list.color = WHITE;
                list.text_wrapped(
                    text,
                    [b.x + 12.0 * s, b.y + b.height - 12.0 * s],
                    b.width - 24.0 * s,
                    s,
                    align::TOP | align::LEFT,
                    FontKind::Default,
                );
                list.pop_clip();
            }
            Page::Image { asset, text } => {
                let pane = self.pane();
                list.push_clip(pane.rect());
                let image_size = (self.frame.height * 0.8 - 124.0 * s).min(pane.height - 120.0 * s);
                let image = Bounds::new(
                    self.frame.width / 2.0 - image_size / 2.0,
                    self.detail_table.y + self.detail_table.height - image_size,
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
        if matches!(
            self.page,
            Page::Image { .. } | Page::Text { .. } | Page::Imports(_)
        ) {
            self.details
                .draw_bars(list, styles.get("defaultPane"), s, WHITE);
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
        &mut self,
        list: &mut DrawList,
        bundle: &Bundle,
        styles: &Styles,
        metrics: &impl TextMetrics,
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
            let asset = &data.assets[row.key.index];
            let listener = DataAssetType::ALL.len() + ContentType::ALL.len() + row.key.index * 2;
            if row.key.kind == DataAssetType::Image {
                styles.drawables["grayPanel"].draw(list, b, s, 1.0);
                self.tooltips.add(
                    pane,
                    listener,
                    Bounds::new(b.x + 5.0 * s, b.y + 70.0 * s, 190.0 * s, 13.0 * s),
                    &format!("dp-{}\n[lightgray]{}", row.name, row.key.path),
                    false,
                );
                let bytes = self.cache_views[&row.key].bytes;
                self.tooltips.add(
                    pane,
                    listener + 1,
                    Bounds::new(b.x + 5.0 * s, b.y + 52.5 * s, 190.0 * s, 17.5 * s),
                    &crate::arc::util::strings::format_byte_count(bytes as i64),
                    false,
                );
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
                    ellipsis(
                        &format!(
                            "{}{}",
                            if found { "" } else { "[red]\u{26a0}[] " },
                            row.name
                        ),
                        190.0 * s,
                        FontKind::Default,
                        metrics,
                        s,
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
                    crate::ui::icon_draw::centered_font(
                        list,
                        icon_code(content_icon(kind)).unwrap(),
                        crate::ui::fonts::icon_font(content_icon(kind)),
                        [b.x + 20.0 * s, b.y + 76.0 * s],
                    );
                    let title = format!("@content.{}", kind.name());
                    let title = bundle.resolve(&title);
                    list.text(
                        title,
                        [b.x + 50.0 * s, b.y + 76.0 * s],
                        s,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    let line_x = 54.0 * s + metrics.width(title, FontKind::Default, s);
                    list.rect(b.x + line_x, b.y + 74.0 * s, b.width - line_x, 4.0 * s);
                    last_type = Some(kind);
                }
                let icon_bounds = Bounds::new(b.x + 58.0 * s, b.y, 50.0 * s, 50.0 * s);
                if let Some(region) = id.and_then(|id| {
                    self.content_icons.get(&ContentKey {
                        content_type: kind,
                        id,
                    })
                }) {
                    styles.get("graySquarei").drawable("up").unwrap().draw(
                        list,
                        icon_bounds,
                        s,
                        1.0,
                    );
                    list.color = WHITE;
                    let scale = (36.0 * s / region.width).min(36.0 * s / region.height);
                    list.sprite(
                        region.name.clone(),
                        icon_bounds.x + 25.0 * s,
                        icon_bounds.y + 25.0 * s,
                        region.width * scale,
                        region.height * scale,
                        0.0,
                    );
                } else {
                    self.frame.icon_button(
                        list,
                        styles,
                        usize::MAX,
                        icon_bounds,
                        content_icon(kind),
                        "graySquarei",
                        true,
                        false,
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
            let width = self.asset_width() * s;
            if audio {
                let panel = Bounds::new(x - 10.0 * s, b.y, width, 50.0 * s);
                styles.drawables["grayPanel"].draw(list, panel, s, 1.0);
                self.tooltips.add(
                    pane,
                    listener,
                    Bounds::new(x, b.y, width / 2.0, 50.0 * s),
                    &format!("dp-{}", row.name.replace(' ', "_")),
                    false,
                );
            }
            let label_width = match row.key.kind {
                DataAssetType::Music => width / 2.0,
                DataAssetType::Sound => width * 0.8,
                _ => width - 20.0 * s,
            };
            list.push_clip(Bounds::new(x, b.y, label_width, 50.0 * s).rect());
            let unnamed = row.key.kind == DataAssetType::Patch && row.name.is_empty();
            list.color = if unnamed { WHITE } else { Pal::ACCENT };
            let name = if unnamed {
                "<unnamed>".to_owned()
            } else if audio {
                ellipsis(&row.name, label_width, FontKind::Default, metrics, s)
            } else {
                row.name.clone()
            };
            list.text(
                name,
                [x, b.y + 35.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            let subtitle = match asset {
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
                [x, b.y + 14.0 * s],
                s,
                0.0,
                align::LEFT,
                FontKind::Default,
            );
            list.pop_clip();
            if row.key.kind == DataAssetType::Music
                && let Some(audio) = self.audio(&row.key).filter(|a| a.playing)
            {
                self.draw_music_slider(list, styles, assets, audio, b);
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
        let image = &data.assets[key.index];
        let name = format!("dp-{}", image.base().name);
        let region = assets.region(if assets.has_region(&name) {
            &name
        } else {
            "nomap"
        });
        let alpha_bg = assets.region("alpha-bg");
        crate::ui::border_image::BorderImage {
            alpha_bg: Some(&alpha_bg),
            force_nearest,
            ..Default::default()
        }
        .draw_fitted(list, &region, bounds, self.frame.scale, 1.0);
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
fn content_icon(kind: ContentType) -> &'static str {
    match kind {
        ContentType::Item => "box",
        ContentType::Liquid => "liquid",
        ContentType::Unit => "units",
        ContentType::Block => "distribution",
        ContentType::Planet => "planet",
        ContentType::Weather => "drizzle",
        ContentType::Status => "power",
        _ => "warning",
    }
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
