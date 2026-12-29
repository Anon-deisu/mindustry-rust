// Source: core/src/mindustry/Vars.java (loadSettings)
// Source: Arc/arc-core/src/arc/util/I18NBundle.java
use mindustry::{
    arc::util::strings::strip_colors,
    entities::simulation_timers::SimulationTask,
    ui::{Bundle, fonts::ContentIcons},
};
use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
};

/// Arc keeps each existing locale file as a separate layer for Mods.loadBundles.
fn read_bundle(
    directory: &Path,
    locale: &str,
    default_locale: &str,
) -> Result<Option<Bundle>, Box<dyn Error>> {
    let root = directory.join("bundle.properties");
    let mut bundle = if root.is_file() {
        Some(Bundle::parse(&fs::read_to_string(root)?)?)
    } else {
        None
    };
    for target in [locale, default_locale] {
        let mut parts = target.splitn(3, '_');
        let language = parts.next().unwrap().to_ascii_lowercase();
        let country = parts.next().unwrap_or("").to_ascii_uppercase();
        let variant = parts.next().unwrap_or("");
        for code in [
            (!language.is_empty()).then(|| language.clone()),
            (!country.is_empty()).then(|| format!("{language}_{country}")),
            (!variant.is_empty()).then(|| format!("{language}_{country}_{variant}")),
        ]
        .into_iter()
        .flatten()
        {
            let suffix = code.replacen(&language, &language.replace("in", "id"), 1);
            let path = directory.join(format!("bundle_{suffix}.properties"));
            if path.is_file() {
                let source = fs::read_to_string(path)?;
                bundle = Some(match bundle {
                    Some(parent) => {
                        let mut layer = Bundle::with_parent(code, parent);
                        layer.overlay(&source)?;
                        layer
                    }
                    None => Bundle::parse_locale(&source, &code)?,
                });
            }
        }
        // Only the external English bundle can continue with the device locale.
        if target == default_locale
            || target.is_empty()
            || bundle
                .as_ref()
                .is_some_and(|found| !found.locale().is_empty())
        {
            break;
        }
    }
    if let Some(bundle) = &mut bundle {
        bundle.set_default_locale(default_locale);
    }
    Ok(bundle)
}

fn router(bundle: &mut Bundle, assets: &Path) -> Result<(), Box<dyn Error>> {
    let icons =
        ContentIcons::load_headless(&fs::read_to_string(assets.join("icons/icons.properties"))?)?;
    let glyph = icons.unicode("router").unwrap();
    // Locale.setDefault(router) also selects this layer for the unmodified bundle.
    let entries = bundle
        .entries()
        .iter()
        .map(|(key, value)| {
            let text = strip_colors(value)
                .chars()
                .map(|c| match c {
                    ' ' | '\t'..='\r' => c,
                    _ => glyph,
                })
                .collect();
            (key.clone(), text)
        })
        .collect();
    bundle.restore_entries(entries);
    Ok(())
}

pub(super) fn load(
    assets: &Path,
    local: &Path,
    locale: &str,
    system_locale: &str,
) -> Result<(Bundle, Option<PathBuf>), Box<dyn Error>> {
    let internal = assets.join("bundles");
    let (mut bundle, external) = if let Ok(Some(bundle)) = read_bundle(local, "en", system_locale) {
        crate::native_log::info!("NOTE: external translation bundle has been loaded.");
        (bundle, Some(local.join("bundle")))
    } else {
        let mut bundle = read_bundle(&internal, locale, locale)?
            .ok_or_else(|| format!("Can't find bundle in {} for {locale}", internal.display()))?;
        if locale == "router" {
            router(&mut bundle, assets)?;
        }
        (bundle, None)
    };
    bundle.overlay(&fs::read_to_string(internal.join("global.properties"))?)?;
    Ok((bundle, external))
}

pub(super) fn announce_external(app: &mut super::Application, path: PathBuf) {
    app.logic.world.timers.run(
        10.0,
        SimulationTask::Post(app.native_app_tasks.repeating(move |app| {
            let message = app
                .ui
                .bundle
                .format("bundle.external", &[&path.to_string_lossy()]);
            app.ui.show_info(message);
            Ok(())
        })),
    );
}
