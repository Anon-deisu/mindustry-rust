// Source: Arc/arc-core/src/arc/{Application,Graphics,Input}.java
// Source: Arc/backends/{backend-android,backend-robovm}

/// UI callbacks request an exit on the event loop that owns their surface.
pub(crate) trait ApplicationEventLoop {
    fn exit(&self);
}

#[cfg(not(any(target_os = "android", target_os = "ios")))]
impl ApplicationEventLoop for winit::event_loop::ActiveEventLoop {
    fn exit(&self) {
        winit::event_loop::ActiveEventLoop::exit(self);
    }
}

#[cfg(any(target_os = "android", target_os = "ios"))]
pub(crate) use mobile::{MobileWindow, PhysicalSize};

#[cfg(any(target_os = "android", target_os = "ios"))]
mod mobile {
    use super::ApplicationEventLoop;
    use crate::platform::{PlatformRequest, PlatformServices};
    use std::cell::Cell;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct PhysicalSize<T> {
        pub width: T,
        pub height: T,
    }

    impl<T> PhysicalSize<T> {
        pub(crate) fn new(width: T, height: T) -> Self {
            Self { width, height }
        }
    }

    /// The platform owns the GL surface. Window dimensions and Arc safe insets
    /// change together on the render thread, including after a device rotation.
    pub(crate) struct MobileWindow {
        size: Cell<PhysicalSize<u32>>,
        scale: Cell<f64>,
        insets: Cell<[i32; 4]>,
        platform: PlatformServices,
        exit_requested: Cell<bool>,
    }

    impl MobileWindow {
        pub(crate) fn new(
            width: u32,
            height: u32,
            scale_factor: f64,
            safe_insets: [i32; 4],
            platform: PlatformServices,
        ) -> Self {
            Self {
                size: Cell::new(PhysicalSize::new(width, height)),
                scale: Cell::new(scale_factor),
                insets: Cell::new(safe_insets),
                platform,
                exit_requested: Cell::new(false),
            }
        }

        pub(crate) fn resize(
            &self,
            width: u32,
            height: u32,
            scale_factor: f64,
            safe_insets: [i32; 4],
        ) {
            self.size.set(PhysicalSize::new(width, height));
            self.scale.set(scale_factor);
            self.insets.set(safe_insets);
        }

        pub(crate) fn inner_size(&self) -> PhysicalSize<u32> {
            self.size.get()
        }

        pub(crate) fn scale_factor(&self) -> f64 {
            self.scale.get()
        }

        /// Left, right, top, bottom in drawable pixels.
        pub(crate) fn safe_insets(&self) -> [i32; 4] {
            self.insets.get()
        }

        pub(crate) fn set_ime_allowed(&self, allowed: bool) {
            self.platform
                .request(PlatformRequest::ShowKeyboard(allowed));
        }

        pub(crate) fn take_exit_requested(&self) -> bool {
            self.exit_requested.replace(false)
        }
    }

    impl ApplicationEventLoop for MobileWindow {
        fn exit(&self) {
            self.exit_requested.set(true);
        }
    }
}
