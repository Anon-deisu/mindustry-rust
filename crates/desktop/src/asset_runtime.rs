// Source: core/src/mindustry/mod/DataImagePacker.java
// Source: core/src/mindustry/mod/DataAudioLoader.java
// Source: core/src/mindustry/mod/DataBundleLoader.java
// Source: Arc/arc-core/src/arc/graphics/g2d/PixmapPacker.java
use crate::{
    audio_backend::OutputlessPatchAudio,
    renderer::{PatchAtlasPage, PatchAtlasRegion, PatchAtlasSnapshot, Renderer},
};
use mindustry::{
    arc::math::Mathf,
    core::{FileTree, World},
    game::event_type::TextureStreamEvent,
    graphics::unit_icons::RgbaImage,
    modding::{
        data::{BundleAsset, ImageAsset, MusicAsset, SoundAsset},
        data_asset_cache::DataAssetCache,
        data_bundle_loader::DataBundleLoader,
        data_manager::{DataAssetRuntime, DataManagerHandle},
        data_patcher::{MAX_IMAGE_SIZE, PatchContext, PatchTarget},
    },
    ui::Bundle,
};
use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io::{self, Read},
    path::Path,
    rc::Rc,
    sync::mpsc::{self, Receiver, Sender, TryRecvError},
    thread,
};

/// Persistent resource snapshots belong to the app, not to a transient borrow
/// adapter. They survive from DataManager.load to its matching unload.
pub struct NativeAssetState {
    files: Rc<FileTree>,
    managers: HashMap<usize, NativeManagerAssets>,
    completed_sender: Sender<(usize, TextureStreamUpdate)>,
    completed: Receiver<(usize, TextureStreamUpdate)>,
}

struct NativeManagerAssets {
    owner: DataManagerHandle,
    bundles: DataBundleLoader,
    bundles_loaded: bool,
    images: Option<PatchAtlasSnapshot>,
    texture_streamer: Option<TextureStreamer>,
    pending_textures: usize,
    audio_loaded: bool,
    outputless_audio: OutputlessPatchAudio,
}

impl NativeAssetState {
    pub fn new(files: Rc<FileTree>) -> Self {
        let (completed_sender, completed) = mpsc::channel();
        Self {
            files,
            managers: HashMap::new(),
            completed_sender,
            completed,
        }
    }
}

enum TextureStreamTask {
    Add { name: String, png: Vec<u8> },
    Remove { name: String },
}

enum TextureStreamUpdate {
    Add { name: String, image: RgbaImage },
    Remove { name: String },
    Rejected,
}

struct TextureStreamer {
    tasks: Sender<TextureStreamTask>,
}

impl TextureStreamer {
    fn start(owner: usize, outgoing: Sender<(usize, TextureStreamUpdate)>) -> Result<Self, String> {
        let (tasks, incoming) = mpsc::channel();
        thread::Builder::new()
            .name("Server Texture Streamer".into())
            .spawn(move || {
                for task in incoming {
                    let update = match task {
                        TextureStreamTask::Add { name, png } => {
                            match image::load_from_memory(&png) {
                                Ok(image) => {
                                    let image = image.to_rgba8();
                                    if image.width() > MAX_IMAGE_SIZE as u32
                                        || image.height() > MAX_IMAGE_SIZE as u32
                                    {
                                        eprintln!("Server-provided image '{name}' exceeds max size of {MAX_IMAGE_SIZE}");
                                        TextureStreamUpdate::Rejected
                                    } else {
                                        TextureStreamUpdate::Add {
                                            name,
                                            image: RgbaImage {
                                                width: image.width(),
                                                height: image.height(),
                                                pixels: image.into_raw(),
                                            },
                                        }
                                    }
                                }
                                Err(error) => {
                                    eprintln!("Invalid server-provided image data for '{name}': {error}");
                                    TextureStreamUpdate::Rejected
                                }
                            }
                        }
                        TextureStreamTask::Remove { name } => TextureStreamUpdate::Remove { name },
                    };
                    if outgoing.send((owner, update)).is_err() {
                        // The application owner has dropped its GL publication
                        // queue; this worker cannot outlive that context.
                        break;
                    }
                }
            })
            .map_err(|error| error.to_string())?;
        Ok(Self { tasks })
    }
}

impl NativeAssetState {
    fn owner_key(owner: &DataManagerHandle) -> usize {
        Rc::as_ptr(owner) as usize
    }

    fn manager(&mut self, owner: &DataManagerHandle) -> &mut NativeManagerAssets {
        self.managers
            .entry(Self::owner_key(owner))
            .or_insert_with(|| NativeManagerAssets {
                owner: owner.clone(),
                bundles: DataBundleLoader::default(),
                bundles_loaded: false,
                images: None,
                texture_streamer: None,
                pending_textures: 0,
                audio_loaded: false,
                outputless_audio: OutputlessPatchAudio::default(),
            })
    }

    pub fn outputless_audio(&mut self, owner: &DataManagerHandle) -> &mut OutputlessPatchAudio {
        &mut self.manager(owner).outputless_audio
    }

    fn enqueue_texture_task(
        &mut self,
        owner: &DataManagerHandle,
        task: TextureStreamTask,
    ) -> Result<(), String> {
        let outgoing = self.completed_sender.clone();
        let state = self.manager(owner);
        if state.texture_streamer.is_none() {
            state.texture_streamer =
                Some(TextureStreamer::start(Self::owner_key(owner), outgoing)?);
        }
        state
            .texture_streamer
            .as_ref()
            .unwrap()
            .tasks
            .send(task)
            .map_err(|error| format!("Server texture executor stopped: {error}"))?;
        // This manager's strong canonical handle remains held until every
        // queued decode / main-thread publication has completed.
        state.pending_textures += 1;
        Ok(())
    }

    fn release_inactive_managers(&mut self, renderer: &Renderer) {
        self.managers.retain(|&key, state| {
            if Rc::strong_count(&state.owner) != 1 || state.pending_textures != 0 {
                return true;
            }
            // No external handle can enqueue onto this executor any longer.
            state.texture_streamer = None;
            state.audio_loaded
                || state.bundles_loaded
                || state.images.is_some()
                || renderer.has_stream_textures(key)
        });
    }

    /// Execute posted GL work on the render thread. Return immediately after
    /// one Add so the application fires its real TextureStreamEvent before
    /// publishing the next queued texture. Event listeners may enqueue again.
    pub fn pump_texture_stream(
        &mut self,
        renderer: &mut Renderer,
    ) -> Result<Option<TextureStreamEvent>, String> {
        loop {
            let (owner, update) = match self.completed.try_recv() {
                Ok(update) => update,
                Err(TryRecvError::Empty) => {
                    self.release_inactive_managers(renderer);
                    return Ok(None);
                }
                Err(TryRecvError::Disconnected) => {
                    unreachable!("NativeAssetState retains its completed sender")
                }
            };
            self.managers.get_mut(&owner).unwrap().pending_textures -= 1;
            match update {
                TextureStreamUpdate::Add { name, image } => {
                    let name = renderer
                        .install_stream_texture(owner, &name, image)
                        .map_err(|error| error.to_string())?;
                    return Ok(Some(TextureStreamEvent::new(name)));
                }
                TextureStreamUpdate::Remove { name } => {
                    renderer.remove_stream_texture(owner, &name)
                }
                TextureStreamUpdate::Rejected => {}
            }
        }
    }
}

pub struct NativeAssetRuntime<'audio, 'a> {
    pub system_language: &'a str,
    pub mobile: bool,
    pub owner: DataManagerHandle,
    pub renderer: &'a mut Renderer,
    pub audio: crate::native_audio_host::NativeAudioAccess<'audio>,
    pub bundle: &'a mut Bundle,
    pub state: &'a mut NativeAssetState,
    pub linear: bool,
}

impl DataAssetRuntime for NativeAssetRuntime<'_, '_> {
    fn load_content_regions(
        &mut self,
        context: &mut PatchContext<'_>,
        target: &PatchTarget,
    ) -> Result<(), String> {
        crate::map_assets_icons::load_content_regions(
            self.renderer, &self.state.files, self.linear, context, target,
        )
    }

    fn with_map_resources(
        &mut self,
        callback: &mut dyn FnMut(mindustry::io::save_runtime::MapRuntimeResources<'_>) -> std::io::Result<()>,
    ) -> std::io::Result<()> {
        self.renderer.with_marker_resources(|resources| {
            callback(mindustry::io::save_runtime::MapRuntimeResources {
                marker_textures: resources.marker_textures,
                marker_graphics: Some(resources.marker_graphics),
                logic_text: mindustry::logic::message_runtime::LogicText {
                    bundle: self.bundle, icons: resources.icons,
                    system_language: self.system_language, mobile: self.mobile,
                },
                graphics: Some((resources.regions, resources.minimap, mindustry::ui::announcements::AnnouncementText {
                    bundle: self.bundle, icons: resources.icons, layout: resources.layout,
                })),
            })
        })
    }

    fn bind_owner(&mut self, owner: DataManagerHandle) {
        self.owner = owner;
    }
    fn enqueue_texture(&mut self, name: String, png: Vec<u8>) -> Result<(), String> {
        self.state
            .enqueue_texture_task(&self.owner, TextureStreamTask::Add { name, png })
    }
    fn enqueue_texture_removal(&mut self, name: String) -> Result<(), String> {
        self.state
            .enqueue_texture_task(&self.owner, TextureStreamTask::Remove { name })
    }
    fn load_audio(
        &mut self,
        sounds: &[&SoundAsset],
        music: &[&MusicAsset],
        cache: &DataAssetCache,
        world: &mut World,
        headless: bool,
    ) -> Result<(), String> {
        self.state.manager(&self.owner).audio_loaded = true;
        self.audio.with(|audio| match audio.as_mut() {
            Some(audio) => audio.load_patch_audio(
                NativeAssetState::owner_key(&self.owner),
                sounds,
                music,
                cache,
                world,
                headless,
            ),
            None => self
                .state
                .manager(&self.owner)
                .outputless_audio
                .load(sounds, music, cache, headless, &world.declared_sounds),
        })
        .map_err(|error| error.to_string())
    }
    fn unload_audio(&mut self, world: &mut World, headless: bool) -> Result<(), String> {
        self.audio.with(|audio| match audio.as_mut() {
            Some(audio) => {
                audio.unload_patch_audio(NativeAssetState::owner_key(&self.owner), world, headless)
            }
            None => self.state.manager(&self.owner).outputless_audio.unload(&world.declared_sounds),
        });
        self.state.manager(&self.owner).audio_loaded = false;
        Ok(())
    }
    fn load_bundles(
        &mut self,
        assets: &[&BundleAsset],
        cache: &DataAssetCache,
    ) -> Result<(), String> {
        let state = self.state.manager(&self.owner);
        state.bundles_loaded = true;
        state.bundles.load(self.bundle, assets, cache)
    }
    fn unload_bundles(&mut self) -> Result<(), String> {
        let state = self.state.manager(&self.owner);
        state.bundles.unload(self.bundle);
        state.bundles_loaded = false;
        Ok(())
    }
    fn load_images(
        &mut self,
        assets: &[&ImageAsset],
        cache: &DataAssetCache,
    ) -> Result<(), String> {
        if self.state.manager(&self.owner).images.is_some() {
            self.unload_images()?;
        }
        if assets.is_empty() {
            return Ok(());
        }
        let mut total_area = 0_i32;
        let mut max_size = 0_i32;
        for asset in assets {
            if let Some(file) = asset.base.cache_file(cache) {
                // DataImagePacker's sizing pass reads only the PNG IHDR and
                // ignores invalid/missing headers; decoding below reports them.
                if let Ok(Some((width, height))) = png_dimensions(file) {
                    total_area = total_area.wrapping_add(width.wrapping_mul(height));
                    max_size = max_size.max(width).max(height);
                }
            }
        }
        let target_power = Mathf::next_power_of_two((Mathf::sqrt(total_area as f32) * 1.35) as i32);
        let target_size = target_power
            .max(max_size)
            .min(4096.min(self.renderer.maximum_texture_size()))
            .max(128) as u32;
        let mut main = PatchPacker::new(target_size, target_size);
        let mut environment = if assets
            .iter()
            .any(|asset| asset.base.path.contains("blocks/environment/"))
        {
            let [width, height] = self.renderer.patch_environment_size()?;
            Some(PatchPacker::new(width, height))
        } else {
            None
        };
        let generated: HashSet<_> = assets
            .iter()
            .filter(|asset| asset.is_generated())
            .map(|asset| asset.base.name.as_str())
            .collect();
        let ordered = assets
            .iter()
            .copied()
            .filter(|asset| asset.is_generated())
            .chain(assets.iter().copied().filter(|asset| {
                !asset.is_generated() && !generated.contains(asset.base.name.as_str())
            }));
        for asset in ordered {
            // Missing externally referenced cache files remain in DataManager's
            // missing-assets list; DataImagePacker does not fabricate an image.
            let Some(path) = asset.base.cache_file(cache) else {
                continue;
            };
            let mut rgba = match decode_patch_image(path) {
                Ok(image) => image,
                Err(error) => {
                    eprintln!("Invalid patch image '{}': {error}", asset.base.path);
                    continue;
                }
            };
            antialias(&mut rgba);
            if self.linear {
                rgba.bleed();
            }
            let name = if asset.is_generated() && asset.base.name.contains("-dp-") {
                asset.base.name.clone()
            } else {
                format!("dp-{}", asset.base.name)
            };
            let packer = if asset.base.path.contains("blocks/environment/") {
                environment.as_mut().unwrap()
            } else {
                &mut main
            };
            if let Err(error) = packer.pack(name, rgba) {
                eprintln!("Invalid patch image '{}': {error}", asset.base.path);
            }
        }
        self.state.manager(&self.owner).images = Some(self.renderer.begin_patch_atlas());
        let snapshot = self.state.manager(&self.owner).images.as_ref().unwrap();
        for page in main.into_pages() {
            self.renderer
                .install_patch_page(snapshot, &page)
                .map_err(|error| error.to_string())?;
        }
        // At this pinned revision envPacker retains PixmapPacker's default
        // allowMultiplePages=true, but only its first page is installed here.
        // Keep that source behavior rather than inventing a one-page limit.
        if let Some(page) = environment.and_then(|packer| packer.into_pages().into_iter().next()) {
            self.renderer
                .install_patch_environment(snapshot, &page)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }
    fn unload_images(&mut self) -> Result<(), String> {
        if let Some(snapshot) = self.state.manager(&self.owner).images.take() {
            self.renderer
                .restore_patch_atlas(snapshot)
                .map_err(|error| error.to_string())?;
        }
        self.renderer
            .clear_stream_textures(NativeAssetState::owner_key(&self.owner));
        Ok(())
    }
}

fn png_dimensions(path: &Path) -> io::Result<Option<(i32, i32)>> {
    let mut header = [0_u8; 24];
    File::open(path)?.read_exact(&mut header)?;
    if header[..8] != *b"\x89PNG\r\n\x1a\n" || header[12..16] != *b"IHDR" {
        return Ok(None);
    }
    let width = i32::from_be_bytes(header[16..20].try_into().unwrap());
    let height = i32::from_be_bytes(header[20..24].try_into().unwrap());
    Ok((width > 0 && height > 0).then_some((width, height)))
}

pub(crate) use mindustry::arc::graphics::pixmap_packer::{PixmapPacker as PatchPacker, nine_splits, nine_pads};

fn decode_patch_image(path: &Path) -> Result<RgbaImage, Box<dyn std::error::Error>> {
    let image = image::ImageReader::open(path)?
        .with_guessed_format()?
        .decode()?
        .to_rgba8();
    Ok(RgbaImage {
        width: image.width(),
        height: image.height(),
        pixels: image.into_raw(),
    })
}

/// Arc Pixmaps.antialias: the exact nine-sample edge reconstruction and alpha
/// weighted color average, with getClamp addressing at image boundaries.
fn antialias(image: &mut RgbaImage) {
    let original = image.clone();
    let get = |x: i32, y: i32| {
        original.get_raw(
            x.clamp(0, original.width as i32 - 1) as u32,
            y.clamp(0, original.height as i32 - 1) as u32,
        )
    };
    for y in 0..image.height as i32 {
        for x in 0..image.width as i32 {
            let a = get(x - 1, y + 1);
            let b = get(x, y + 1);
            let c = get(x + 1, y + 1);
            let d = get(x - 1, y);
            let e = get(x, y);
            let f = get(x + 1, y);
            let g = get(x - 1, y - 1);
            let h = get(x, y - 1);
            let i = get(x + 1, y - 1);
            let mut p = [e; 9];
            if d == b && d != h && b != f {
                p[0] = d;
            }
            if (d == b && d != h && b != f && e != c) || (b == f && b != d && f != h && e != a) {
                p[1] = b;
            }
            if b == f && b != d && f != h {
                p[2] = f;
            }
            if (h == d && h != f && d != b && e != a) || (d == b && d != h && b != f && e != g) {
                p[3] = d;
            }
            if (b == f && b != d && f != h && e != i) || (f == h && f != b && h != d && e != c) {
                p[5] = f;
            }
            if h == d && h != f && d != b {
                p[6] = d;
            }
            if (f == h && f != b && h != d && e != g) || (h == d && h != f && d != b && e != i) {
                p[7] = h;
            }
            if f == h && f != b && h != d {
                p[8] = f;
            }
            let mut sum = [0.0_f32; 4];
            for pixel in p {
                let alpha = pixel[3] as f32 / 255.0;
                for channel in 0..3 {
                    sum[channel] += (pixel[channel] as f32 / 255.0) * alpha;
                }
                sum[3] += alpha;
            }
            let inverse = if sum[3] <= 0.001 { 0.0 } else { 1.0 / sum[3] };
            for channel in 0..3 {
                sum[channel] *= inverse;
            }
            let mut total = [0.0_f32; 4];
            for pixel in p {
                let alpha = pixel[3] as f32 / 255.0;
                for channel in 0..3 {
                    let color = pixel[channel] as f32 / 255.0;
                    total[channel] += color + (1.0 - alpha) * (sum[channel] - color);
                }
                total[3] += alpha;
            }
            image.set_raw(
                x as u32,
                y as u32,
                total.map(|value| (value * (1.0 / 9.0) * 255.0) as u8),
            );
        }
    }
}
