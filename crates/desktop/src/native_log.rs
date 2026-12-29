// Source: core/src/mindustry/Vars.java (loadLogger, loadFileLogger)
// Source: core/src/mindustry/ClientLauncher.java
use crate::gl_profiler as glow;
use mindustry::arc::util::log as arc_log;
use mindustry::arc::util::log::Level;
pub(crate) use mindustry::arc::util::log::{error, info, warn};
use mindustry::ui::fragments::console_fragment::ConsoleRef;
use std::{fs::File, io::Write, path::Path, sync::Mutex};

struct ClientLog {
    file: Option<File>,
    pending: Vec<String>,
}

// As in Vars.loadLogger, asset tasks can log before the scene exists. The
// render thread owns the fragment; workers only append to the ordered buffer.
static LOG: Mutex<ClientLog> = Mutex::new(ClientLog {
    file: None,
    pending: Vec::new(),
});

fn client_logger(level: Level, message: &str) {
    let (letter, tag, terminal_tag) = match level {
        Level::Debug => ('D', "[green][D][]", "&lc&fb[D]"),
        Level::Info => ('I', "[royal][I][]", "&lb&fb[I]"),
        Level::Warn => ('W', "[yellow][W][]", "&ly&fb[W]"),
        Level::Error => ('E', "[scarlet][E][]", "&lr&fb[E]"),
        Level::None => ('N', "", ""),
    };
    let terminal = arc_log::format(&format!("{terminal_tag}&fr {message}"));
    let plain = arc_log::strip_ansi(&arc_log::remove_colors(message));
    let mut log = LOG.lock().unwrap();
    println!("{terminal}");
    log.pending.push(format!("{tag} {plain}"));
    if let Some(file) = &mut log.file {
        if let Err(error) = writeln!(file, "[{letter}] {plain}").and_then(|_| file.flush()) {
            eprintln!("{error}");
        }
    }
}

pub(super) fn load_file_logger(directory: &Path) {
    arc_log::set_logger(client_logger);
    let path = directory.join("last_log.txt");
    match File::create(&path) {
        Ok(file) => LOG.lock().unwrap().file = Some(file),
        Err(error) => error!("{}: {error}", path.display()),
    }
}

pub(super) fn flush_console(console: &ConsoleRef) {
    let pending = std::mem::take(&mut LOG.lock().unwrap().pending);
    let mut console = console.borrow_mut();
    for message in pending {
        console.add_message(message);
    }
}

pub(super) fn gl_info(gl: &glow::Context, vendor: &str, intel: bool) -> String {
    let version = gl.version();
    let version_string = unsafe { gl.get_parameter_string(glow::VERSION) };
    let renderer = unsafe { gl.get_parameter_string(glow::RENDERER) };
    let max_texture = unsafe { gl.get_parameter_i32(glow::MAX_TEXTURE_SIZE) };
    let kind = if version.is_embedded {
        "GLES"
    } else {
        "OpenGL"
    };
    let description = format!(
        "{kind} {}.{}.{} / {vendor} / {renderer} / {version_string}",
        version.major,
        version.minor,
        version.revision.unwrap_or(0)
    );
    info!("[GL] Version: {description}");
    info!("[GL] Max texture size: {max_texture}");
    info!(
        "[GL] Using OpenGL {} API.",
        if gl.gl30() { 3 } else { 2 }
    );
    if !gl.gl30() {
        if intel {
            warn!(
                "[GL] Intel GPU detected on previous launch. Due to memory corruption issues, OpenGL 3 support has been disabled for Intel GPUs. See issue #11041."
            );
        } else {
            warn!(
                "[GL] Your device or video drivers do not support OpenGL 3. This will cause performance issues."
            );
        }
    }
    if max_texture < 4096 {
        warn!(
            "[GL] Your maximum texture size is below the recommended minimum of 4096. This will cause severe performance issues."
        );
    }
    description
}
