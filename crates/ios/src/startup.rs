// Source: core/src/mindustry/Vars.java
// Source: core/src/mindustry/core/UI.java
// Source: ios/src/mindustry/ios/IOSLauncher.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSDevice.java
// Source: Arc/backends/backend-robovm/src/arc/backend/robovm/IOSApplication.java
// Source: Arc/arc-core/src/arc/scene/ui/layout/Scl.java
use crate::{DeviceIdiom, Drawable, IosHost};
use mindustry::{
    arc::settings::SettingValue,
    core::Version,
    input::KeyBindings,
    ui::{
        Bundle, Ui,
        dialogs::{
            palette_dialog::PLAYER_COLORS,
            settings_menu_dialog::{SettingsMenuDialog, SettingsPlatform},
        },
    },
};
use std::{fs, io, path::PathBuf};

/// These are the settings, bindings and bundle for the client to move into
/// its UI and input handler, not a second store maintained by the launcher.
pub struct IosConfiguration {
    pub assets: PathBuf,
    pub documents: PathBuf,
    pub temporary: PathBuf,
    pub version: Version,
    pub failed_to_launch: bool,
    pub settings: SettingsMenuDialog,
    pub bindings: KeyBindings,
    pub bundle: Bundle,
    pub ui_scale: f32,
    pub use_gl30: bool,
    pub script_optimization_level: i32,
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

    fn base_scale(self, machine: &str, native_scale: f32) -> f32 {
        let addition = match self {
            Self::Phone => -0.5,
            Self::Pad => 0.5,
        };
        let half_steps = (self.density(machine, native_scale) / 1.5 + addition) * 2.0;
        (half_steps.round() * 0.5).max(1.0)
    }
}

pub(crate) struct Launch {
    pub marker: Option<PathBuf>,
    pub version: Version,
    pub system_locale: String,
    pub locales: Vec<String>,
    pub base_scale: f32,
    pub contributors: String,
}

impl Launch {
    pub fn prepare(
        host: &impl IosHost,
        drawable: Drawable,
    ) -> io::Result<(Self, IosConfiguration)> {
        let assets = host.assets_directory();
        let documents = host.documents_directory();
        let local = host.local_storage_directory();
        let temporary = local.join("tmp");
        fs::create_dir_all(&documents)?;
        fs::create_dir_all(&temporary)?;
        let marker = local.join("launchid.dat");
        let failed_to_launch = marker.exists();
        if !failed_to_launch {
            fs::write(&marker, "go away")?;
        }
        let version = Version::load(&assets)?;
        let bundles = assets.join("bundles");
        let mut bundle = Bundle::parse(&fs::read_to_string(bundles.join("bundle.properties"))?)
            .map_err(io::Error::other)?;
        let mut settings = SettingsMenuDialog::new(&bundle);
        settings.configure_platform(SettingsPlatform {
            mobile: true,
            ios: true,
            steam: false,
        });
        let prefs = &mut settings.settings;
        prefs.set_app_name("Mindustry");
        prefs.set_data_directory(&local);
        prefs.set_autosave(false);
        prefs.defaults("locale", SettingValue::String("default".into()));
        prefs.defaults("blocksync", SettingValue::Bool(true));
        prefs.defaults("name", SettingValue::String(String::new()));
        prefs.defaults("ip", SettingValue::String("localhost".into()));
        prefs.defaults("color-0", SettingValue::Int(PLAYER_COLORS[8].rgba() as i32));
        prefs.defaults("lastBuild", SettingValue::Int(0));
        prefs.load()?;
        let mut bindings = KeyBindings::new(false);
        bindings.load(prefs)?;
        if prefs.get_int("uiscale") == 5 {
            prefs.put("uiscale", SettingValue::Int(100));
        }
        let system_locale = host.system_locale();
        let locale = match prefs.get_string("locale").unwrap() {
            "default" => system_locale.as_str(),
            locale => locale,
        };
        let external = local.join("bundle.properties");
        let mut locales = vec!["en".to_owned()];
        for entry in fs::read_dir(&bundles)? {
            let name = entry?.file_name();
            if let Some(code) = name
                .to_str()
                .unwrap()
                .strip_prefix("bundle_")
                .and_then(|name| name.strip_suffix(".properties"))
            {
                locales.push(code.to_owned());
            }
        }
        if external.is_file() {
            bundle = Bundle::parse(&fs::read_to_string(external)?).map_err(io::Error::other)?;
        } else {
            let language = locale.split_once('_').map(|(language, _)| language);
            for variant in language.into_iter().chain([locale]) {
                if variant != "en" && locales.iter().any(|code| code == variant) {
                    bundle = Bundle::with_parent(variant, bundle);
                    bundle
                        .overlay(&fs::read_to_string(
                            bundles.join(format!("bundle_{variant}.properties")),
                        )?)
                        .map_err(io::Error::other)?;
                }
            }
        }
        bundle
            .overlay(&fs::read_to_string(bundles.join("global.properties"))?)
            .map_err(io::Error::other)?;
        settings.loaded();
        let base_scale = host
            .device_idiom()
            .base_scale(&host.machine(), host.native_scale());
        let ui_scale = base_scale * settings.settings.get_int("uiscale") as f32 / 100.0;
        let contributors = fs::read_to_string(assets.join("contributors"))?;
        Ok((
            Self {
                marker: Some(marker),
                version: version.clone(),
                system_locale,
                locales,
                base_scale,
                contributors,
            },
            IosConfiguration {
                assets,
                documents,
                temporary,
                version,
                failed_to_launch,
                settings,
                bindings,
                bundle,
                ui_scale,
                use_gl30: drawable.gl30,
                script_optimization_level: -1,
            },
        ))
    }

    pub fn configure(&mut self, ui: &mut Ui) {
        ui.system_locale = std::mem::take(&mut self.system_locale);
        ui.language.set_locales(std::mem::take(&mut self.locales));
        ui.set_contributors(&self.contributors);
        ui.load_persistent_ui();
        ui.chat.mobile = true;
        ui.players.mobile = true;
        ui.paused_dialog.mobile = true;
        ui.join.mobile = true;
        ui.database.mobile = true;
        ui.game_data.mobile = true;
        ui.mods.mobile = true;
        ui.mod_browser.mobile = true;
        ui.mod_browser.ios = true;
        ui.about.ios = true;
        ui.difficulty_guide.mobile = true;
        ui.research_dialog.mobile = true;
        ui.planet_dialog.loadouts.mobile = true;
        ui.canvas.mobile = true;
        ui.editor.mobile = true;
    }
}

impl Drawable {
    pub(crate) fn resize_ui(self, ui: &mut Ui, base_scale: f32) {
        let scale = base_scale * ui.settings.settings.get_int("uiscale").max(25) as f32 / 100.0;
        ui.menu.platform.mobile = true;
        ui.menu.platform.ios = true;
        ui.safe_insets = self.safe_insets;
        ui.resize(self.width as f32, self.height as f32, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ios_density_and_scaled_edge_padding_follow_the_current_orientation() {
        assert_eq!(DeviceIdiom::Pad.base_scale("iPad11,1", 2.0), 2.0);
        assert_eq!(DeviceIdiom::Phone.base_scale("iPhone10,3", 3.0), 1.5);
        assert_eq!(DeviceIdiom::Phone.base_scale("iPhone16,2", 3.0), 1.5);
        let portrait = Drawable {
            width: 1170,
            height: 2532,
            safe_insets: [0, 0, 141, 102],
            gl30: true,
        };
        let bundle = Bundle::default();
        let mut settings = SettingsMenuDialog::new(&bundle);
        settings.settings.put("uiEdgePadding", SettingValue::Int(7));
        let stone = mindustry::ctype::Content::new(
            mindustry::content::Blocks::STONE,
            mindustry::ctype::ContentType::Block,
        );
        let mut ui = Ui::new(bundle, String::new(), stone.reference(), settings);
        portrait.resize_ui(&mut ui, 1.5);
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
        landscape.resize_ui(&mut ui, 1.5);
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
