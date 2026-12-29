// Source: android/src/mindustry/android/AndroidLauncher.java (onCreate)
// Source: ios/src/mindustry/ios/IOSLauncher.java (main)
use mindustry::net::crash_handler::{Crash, CrashHandler};
use std::{
    panic,
    sync::{Mutex, Once},
};

// A Java worker or an exception during rendering cannot borrow the GL thread's
// client. Keep just the data directory, version, graphics and loaded mod list.
static REPORT: Mutex<Option<CrashHandler>> = Mutex::new(None);

pub(super) fn install(handler: CrashHandler) {
    *REPORT.lock().unwrap() = Some(handler);
    static HOOK: Once = Once::new();
    HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            report(Crash::capture(info.to_string()));
            previous(info);
        }));
    });
}

fn report(crash: Crash) {
    let handler = REPORT.lock().unwrap().clone();
    if let Some(handler) = handler
        && let Err(error) = handler.log(&crash, None)
    {
        eprintln!("Failed to save local crash report: {error}");
    }
}

/// Preserve the OS exception's stack rather than capturing the JNI/UIKit bridge.
pub fn log_native_crash(message: String, trace: String) {
    report(Crash { message, trace });
}
