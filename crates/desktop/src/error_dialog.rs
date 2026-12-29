// Source: desktop/src/mindustry/desktop/ErrorDialog.java
// Source: desktop/src/mindustry/desktop/DesktopLauncher.java (check32Bit, handleCrash, message)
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

pub(super) fn crash(visible: bool, error: &str) -> ExitCode {
    let message = if error.contains("Couldn't create window") {
        format!("A graphics initialization error has occured! Try to update your graphics drivers:\n{error}")
    } else if error.contains("OpenGL 2.0 or higher")
        || error.to_ascii_lowercase().contains("pixel format")
        || error.contains("GLEW")
        || error.contains("unsupported combination of formats")
    {
        format!("Your graphics card does not support the right OpenGL features.\nTry to update your graphics drivers. If this doesn't work, your computer may not support Mindustry.\n\nFull message: {error}")
    } else {
        format!("Mindustry has crashed.\n{error}")
    };
    show(visible, "oh no", &message)
}
