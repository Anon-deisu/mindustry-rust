// Source: desktop/src/mindustry/desktop/ErrorDialog.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (check32Bit, handleCrash, message)
use mindustry::net::crash_handler::{Crash, CrashHandler, Runtime};
use rfd::{MessageDialog, MessageLevel};
use std::process::ExitCode;

fn show(visible: bool, title: &str, text: &str) -> ExitCode {
    crate::native_log::error!("{text}");
    if visible {
        MessageDialog::new()
            .set_level(MessageLevel::Error)
            .set_title(title)
            .set_description(text)
            .show();
    }
    ExitCode::FAILURE
}

pub(super) fn unsupported_windows(visible: bool, steam: bool) -> ExitCode {
    let warning = if steam {
        "If you are unable to upgrade, consider switching to the legacy v7 branch on Steam, which is the last release that supported 32-bit windows:\n(properties -> betas -> select version-7.0 in the drop-down box)."
    } else {
        "Make sure you have downloaded the 64-bit version of the game, not the 32-bit one."
    };
    show(
        visible,
        "it's over",
        &format!("32-bit windows is no longer supported.\n\n{warning}"),
    )
}

pub(super) fn crash(
    visible: bool,
    crash: &Crash,
    handler: &mut CrashHandler,
    runtime: Option<Runtime<'_>>,
) -> ExitCode {
    let total = &crash.trace;
    let error = &crash.message;
    let gpu_message = if total.contains("Couldn't create window") {
        Some(format!("A graphics initialization error has occured! Try to update your graphics drivers:\n{error}"))
    } else if total.contains("OpenGL 2.0 or higher")
        || total.to_ascii_lowercase().contains("pixel format")
        || total.contains("GLEW")
        || total.contains("unsupported combination of formats")
    {
        Some(format!("Your graphics card does not support the right OpenGL features.\nTry to update your graphics drivers. If this doesn't work, your computer may not support Mindustry.\n\nFull message: {error}"))
    } else {
        None
    };
    if let Some(message) = &gpu_message {
        show(visible, "oh no", message);
    }
    handler.handle(crash, runtime, |path, cause| {
        if gpu_message.is_some() {
            return;
        }
        let cause = if let Some(loaded) = cause {
            format!(
                "'{}' ({}) has caused Mindustry to crash.\nConsider disabling this mod if issues persist.\n",
                loaded.display_name, loaded.name
            )
        } else if total.contains("rhino.gen.") || total.contains("boa_engine::") {
            "A mod or script has caused Mindustry to crash.\nConsider disabling your mods if the issue persists.\n".to_owned()
        } else {
            "Mindustry has crashed.".to_owned()
        };
        let mut message = format!(
            "{cause}\nThe logs have been saved in:\n{}\n{error}",
            path.display()
        );
        for frame in total.lines().filter_map(application_frame).take(3) {
            message.push('\n');
            message.push_str(frame);
        }
        show(visible, "oh no", &message);
    });
    ExitCode::FAILURE
}

fn application_frame(line: &str) -> Option<&str> {
    let line = line.trim();
    if let Some(frame) = line.strip_prefix("at ") {
        if frame.contains('(') && !frame.contains("MethodAccessor") && !frame.contains(".Method.") {
            return Some(frame);
        }
    }
    let (index, frame) = line.split_once(": ")?;
    index.parse::<usize>().ok()?;
    if frame.contains("crash_handler::") || frame.contains("::panicking::") {
        return None;
    }
    (frame.contains("mindustry") || frame.contains("boa_engine::")).then_some(frame)
}
