// Source: core/src/mindustry/net/CrashHandler.java
// Source: server/src/mindustry/server/ServerLauncher.java (uncaught failure handler)
use mindustry::net::crash_handler::{self, CrashHandler, Runtime};

pub fn launch(args: Vec<String>) {
    let mut handler = CrashHandler::new("config".into(), true);
    let mut control = None;
    if let Err(crash) = crash_handler::run(|| {
        crate::server_launcher::ServerLauncher::run(args, &mut control, &mut handler)
    }) {
        let runtime = control.as_mut().map(|control| {
            let server = &mut control.runtime;
            Runtime {
                mods: &server.mods,
                settings: &mut server.settings,
                state: &server.logic.state,
                net: &mut server.network,
            }
        });
        handler.handle(&crash, runtime, |_, _| {});
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use mindustry::{core::Version, net::crash_handler::version_line};

    #[test]
    fn version_line_matches_the_headless_crash_report_format() {
        let version = Version::from_properties(
            "type=official\nmodifier=release\nnumber=8\nbuild=42.3\ncommitHash=abc\nbuildDate=January 2, 2026",
        )
        .unwrap();
        assert_eq!(
            version_line(&version, true),
            "Version: release build 42.3 (abc) (Built January 2, 2026) (Server)"
        );
    }

    #[test]
    fn uninitialized_report_uses_custom_build_without_built_date() {
        assert_eq!(
            version_line(&Version::custom(), true),
            "Version: custom build (Server)"
        );
    }
}
