// Source: core/src/mindustry/net/BeControl.java
// Source: core/src/mindustry/Vars.java (bebuildDirectory)
use crate::{core::Version, io::json_reader};
use std::{
    error::Error,
    fs,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
};

pub const UPDATE_INTERVAL: f32 = 60.0;
const LATEST: &str = "https://api.github.com/repos/Anuken/MindustryBuilds/releases/latest";

#[derive(Clone, Debug, PartialEq)]
pub struct Build {
    pub number: i32,
    url: String,
}

impl Build {
    fn newer(text: &str, current: i32, headless: bool) -> Option<Self> {
        let release = json_reader::parse_hjson(text).ok()?;
        let number = release["tag_name"].as_str()?.parse::<i32>().ok()?;
        if number <= current {
            return None;
        }
        let prefix = if headless {
            "Mindustry-BE-Server"
        } else {
            "Mindustry-BE-Desktop"
        };
        let asset = release["assets"].as_array()?.iter().find(|asset| {
            asset["name"]
                .as_str()
                .is_some_and(|name| name.starts_with(prefix))
        })?;
        Some(Self {
            number,
            url: asset["browser_download_url"].as_str()?.to_owned(),
        })
    }
}

#[derive(Default)]
pub struct Download {
    cancelled: AtomicBool,
    length: AtomicU64,
    copied: AtomicU64,
}

impl Download {
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
    pub fn progress(&self) -> (u64, u64, f32) {
        let length = self.length.load(Ordering::Relaxed);
        let copied = self.copied.load(Ordering::Relaxed);
        let fraction = if length == 0 {
            0.0
        } else {
            copied as f32 / length as f32
        };
        (copied, length, fraction)
    }
}

pub enum Event {
    Checked { manual: bool, update: Option<Build> },
    Size(u64),
    Saved(Result<PathBuf, String>),
}

/// A native distribution can retrieve the upstream Java artifact, not run it as itself.
pub struct BeControl {
    build: i32,
    headless: bool,
    check_updates: bool,
    sender: mpsc::Sender<Event>,
    receiver: mpsc::Receiver<Event>,
}

impl BeControl {
    pub fn active(version: &Version, steam: bool) -> bool {
        version.kind == "bleeding-edge" && !steam
    }

    pub fn new(version: &Version, headless: bool) -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            build: version.build,
            headless,
            check_updates: true,
            sender,
            receiver,
        }
    }

    pub fn check_update<E>(
        &self,
        manual: bool,
        get: impl FnOnce(&str) -> Result<String, E> + Send + 'static,
    ) -> io::Result<()> {
        if !manual && !self.check_updates {
            return Ok(());
        }
        let sender = self.sender.clone();
        let current = self.build;
        let headless = self.headless;
        thread::Builder::new()
            .name("BeControl".into())
            .spawn(move || {
                let update = get(LATEST)
                    .ok()
                    .and_then(|text| Build::newer(&text, current, headless));
                let _ = sender.send(Event::Checked { manual, update });
            })?;
        Ok(())
    }

    pub fn poll(&mut self) -> Option<Event> {
        let event = self.receiver.try_recv().ok()?;
        if matches!(
            event,
            Event::Checked {
                update: Some(_),
                ..
            }
        ) {
            self.check_updates = false;
        }
        Some(event)
    }

    pub fn download<R: Read>(
        &self,
        build: Build,
        directory: &Path,
        request: impl FnOnce(&str) -> Result<(u64, R), Box<dyn Error>> + Send + 'static,
    ) -> io::Result<Arc<Download>> {
        let side = if self.headless { "server" } else { "client" };
        let name = format!("{side}-be-{}.jar", build.number);
        let directory = directory.join("be_builds");
        let transfer = Arc::new(Download::default());
        let progress = transfer.clone();
        let sender = self.sender.clone();
        thread::Builder::new()
            .name("BE download".into())
            .spawn(move || {
                let result = (|| -> Result<PathBuf, Box<dyn Error>> {
                    let (length, mut input) = request(&build.url)?;
                    progress.length.store(length, Ordering::Relaxed);
                    let _ = sender.send(Event::Size(length));
                    fs::create_dir_all(&directory)?;
                    let path = directory.join(name);
                    let mut output = BufWriter::with_capacity(4096, fs::File::create(&path)?);
                    let mut bytes = [0; 4096];
                    loop {
                        let count = input.read(&mut bytes)?;
                        if count == 0 || progress.cancelled.load(Ordering::Relaxed) {
                            break;
                        }
                        output.write_all(&bytes[..count])?;
                        progress.copied.fetch_add(count as u64, Ordering::Relaxed);
                    }
                    output.flush()?;
                    Ok(path)
                })();
                if !progress.cancelled.load(Ordering::Relaxed) {
                    let _ = sender.send(Event::Saved(result.map_err(|error| error.to_string())));
                }
            })?;
        Ok(transfer)
    }
}
