// Source: Arc/arc-core/src/arc/Application.java

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum ApplicationType {
    Android,
    Desktop,
    Headless,
    Web,
    Ios,
}

impl ApplicationType {
    /// This is the application backend, not Vars.mobile or a UI input mode.
    pub const fn current(headless: bool) -> Self {
        if headless {
            Self::Headless
        } else if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else if cfg!(all(target_arch = "wasm32", target_os = "unknown")) {
            Self::Web
        } else {
            Self::Desktop
        }
    }
}
