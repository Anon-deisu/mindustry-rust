// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSDevice.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSGraphics.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Scl.java
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceIdiom {
    Phone,
    Pad,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawable {
    pub width: i32,
    pub height: i32,
    /// Arc's order is left, right, top, bottom, in backbuffer pixels.
    pub safe_insets: [i32; 4],
    pub framebuffer: u32,
}

impl DeviceIdiom {
    fn density(self, machine: &str, native_scale: f32) -> f32 {
        // Arc's explicit device table and its native-scale estimate for
        // hardware released after that table. The simulator reports the CPU.
        let ppi = match machine {
            "iPhone1,1" | "iPhone1,2" | "iPhone2,1" | "iPod1,1" | "iPod2,1" | "iPod3,1" => 163,
            "iPhone7,1" | "iPhone8,2" | "iPhone9,2" | "iPhone9,4" | "iPhone10,2" | "iPhone10,5" => {
                401
            }
            "iPhone10,3" | "iPhone10,6" | "iPhone11,2" | "iPhone11,4" | "iPhone11,6"
            | "iPhone12,3" | "iPhone12,5" => 458,
            "iPhone3,1" | "iPhone3,2" | "iPhone3,3" | "iPhone4,1" | "iPhone5,1" | "iPhone5,2"
            | "iPhone5,3" | "iPhone5,4" | "iPhone6,1" | "iPhone6,2" | "iPhone7,2" | "iPhone8,1"
            | "iPhone8,4" | "iPhone9,1" | "iPhone9,3" | "iPhone10,1" | "iPhone10,4"
            | "iPhone11,8" | "iPhone12,1" | "iPhone12,8" | "iPod4,1" | "iPod5,1" | "iPod7,1"
            | "iPod9,1" | "iPad4,4" | "iPad4,5" | "iPad4,6" | "iPad4,7" | "iPad4,8" | "iPad4,9"
            | "iPad5,1" | "iPad5,2" | "iPad11,1" | "iPad11,2" => 326,
            "iPad1,1" | "iPad1,2" | "iPad2,1" | "iPad2,2" | "iPad2,3" | "iPad2,4" => 132,
            "iPad2,5" | "iPad2,6" | "iPad2,7" => 164,
            "i386" | "x86_64" | "arm64" | "iPad3,1" | "iPad3,2" | "iPad3,3" | "iPad3,4"
            | "iPad3,5" | "iPad3,6" | "iPad4,1" | "iPad4,2" | "iPad4,3" | "iPad5,3" | "iPad5,4"
            | "iPad6,3" | "iPad6,4" | "iPad6,7" | "iPad6,8" | "iPad6,11" | "iPad6,12"
            | "iPad7,1" | "iPad7,2" | "iPad7,3" | "iPad7,4" | "iPad7,5" | "iPad7,6" | "iPad8,1"
            | "iPad8,2" | "iPad8,3" | "iPad8,4" | "iPad8,5" | "iPad8,6" | "iPad8,7" | "iPad8,8"
            | "iPad8,9" | "iPad8,10" | "iPad8,11" | "iPad8,12" | "iPad11,3" | "iPad11,4" => 264,
            _ => match self {
                Self::Pad => 132 * native_scale as i32,
                Self::Phone => 164 * native_scale as i32,
            },
        };
        ppi as f32 / 160.0
    }

    pub fn base_scale(self, machine: &str, native_scale: f32) -> f32 {
        let addition = match self {
            Self::Phone => -0.5,
            Self::Pad => 0.5,
        };
        let half_steps = (self.density(machine, native_scale) / 1.5 + addition) * 2.0;
        (half_steps.round() * 0.5).max(1.0)
    }
}

#[derive(PartialEq, Eq)]
pub enum Scene {
    Active(Option<u64>),
    Paused,
    Disposed,
}

impl Scene {
    pub fn frame_delta(&mut self, now_ns: u64) -> Option<f32> {
        let Self::Active(last) = self else {
            return None;
        };
        Some(match last.replace(now_ns) {
            Some(previous) if previous != now_ns => (now_ns - previous) as f32 / 1e9,
            // IOSGraphics resumes without simulating time spent in the background.
            _ => 1.0 / 60.0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mindustry::{
        arc::settings::SettingValue,
        ui::{Bundle, Ui, dialogs::settings_menu_dialog::SettingsMenuDialog},
    };
    #[test]
    fn resumed_display_link_excludes_suspension_time() {
        let mut scene = Scene::Active(None);
        assert_eq!(scene.frame_delta(100_000_000), Some(1.0 / 60.0));
        assert_eq!(scene.frame_delta(125_000_000), Some(0.025));
        scene = Scene::Paused;
        assert_eq!(scene.frame_delta(3_000_000_000), None);
        scene = Scene::Active(None);
        assert_eq!(scene.frame_delta(8_000_000_000), Some(1.0 / 60.0));
    }

    #[test]
    fn nanoseconds_near_the_device_uptime_limit_keep_single_tick_delta() {
        let mut scene = Scene::Active(None);
        let first = 8_640_000.0_f64.mul_add(1_000_000_000.0, 0.0) as u64;
        assert_eq!(scene.frame_delta(first), Some(1.0 / 60.0));
        assert_eq!(scene.frame_delta(first + 16_666_667), Some(0.016666668));
    }

    #[test]
    fn ios_density_and_scaled_edge_padding_follow_the_current_orientation() {
        assert_eq!(DeviceIdiom::Pad.base_scale("iPad11,1", 2.0), 2.0);
        assert_eq!(DeviceIdiom::Phone.base_scale("iPhone10,3", 3.0), 1.5);
        assert_eq!(DeviceIdiom::Phone.base_scale("iPhone16,2", 3.0), 1.5);
        let portrait = Drawable {
            width: 1170,
            height: 2532,
            safe_insets: [0, 0, 141, 102],
            framebuffer: 1,
        };
        let bundle = Bundle::default();
        let mut settings = SettingsMenuDialog::new(&bundle);
        settings.settings.put("uiEdgePadding", SettingValue::Int(7));
        let stone = mindustry::ctype::Content::new(
            mindustry::content::Blocks::STONE,
            mindustry::ctype::ContentType::Block,
        );
        let mut ui = Ui::new(bundle, String::new(), stone.reference(), settings);
        ui.menu.platform.mobile = true;
        ui.menu.platform.ios = true;
        ui.safe_insets = portrait.safe_insets;
        ui.resize(portrait.width as f32, portrait.height as f32, 1.5);
        let menu = ui.menu.platform;
        assert!(menu.mobile && menu.ios);
        assert_eq!(ui.placement.frame().y, 112.0);
        assert_eq!(ui.hud.mobile_bar().y, 2532.0 - 151.0 - 65.0 * 1.5);
        assert_eq!(
            (menu.margin_top, menu.margin_bottom, menu.margin_left),
            (151.0, 112.0, 0.0)
        );
        let landscape = Drawable {
            width: portrait.height,
            height: portrait.width,
            safe_insets: [141, 141, 0, 63],
            ..portrait
        };
        ui.safe_insets = landscape.safe_insets;
        ui.resize(landscape.width as f32, landscape.height as f32, 1.5);
        let menu = ui.menu.platform;
        assert_eq!(ui.hud.mobile_bar().x, 151.0);
        assert_eq!(ui.placement.frame().y, 63.0);
        assert_eq!(
            (menu.margin_left, menu.margin_right, menu.margin_bottom),
            (151.0, 151.0, 63.0)
        );
        ui.settings.change("uiEdgePadding", SettingValue::Int(0));
        ui.update_margins();
        assert_eq!(ui.hud.mobile_bar().x, 141.0);
        assert_eq!(ui.placement.frame().y, 63.0);
    }
}
