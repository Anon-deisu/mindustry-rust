// Source: Arc/backends/backend-android/src/arc/backend/android/AndroidInput.java
use super::MobileClientHost;
use mindustry::input::Key;

impl MobileClientHost {
    /// Finger and primary-button gestures use mobile_touch. Hover and other
    /// buttons instead feed Arc's mouse listeners, including UI key capture.
    pub fn android_mouse_motion(&mut self, position: [f32; 2]) {
        let app = self.application_mut();
        let window = app.native.as_ref().unwrap().window.clone();
        app.pointer_motion_at(position, window.as_ref());
    }

    pub fn android_mouse_button(&mut self, position: [f32; 2], button: Key, down: bool) {
        let app = self.application_mut();
        let window = app.native.as_ref().unwrap().window.clone();
        if app.input.pointer != position {
            app.pointer_motion_at(position, window.as_ref());
        }
        app.pointer_button_key(button, down, window.as_ref());
    }

    pub fn android_mouse_scroll(&mut self, horizontal: f32, vertical: f32) {
        let app = self.application_mut();
        let window = app.native.as_ref().unwrap().window.clone();
        app.pointer_scroll_amount(horizontal, vertical, window.as_ref());
    }
}
