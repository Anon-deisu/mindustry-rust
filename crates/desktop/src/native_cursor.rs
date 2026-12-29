// Source: core/src/mindustry/ui/Fonts.java
// Source: core/src/mindustry/core/UI.java
// Source: core/src/mindustry/input/DesktopInput.java
// Source: Arc/arc-core/src/arc/Graphics.java
use super::{Application, NativeWindow};
use mindustry::{
    ui::fonts::{CURSOR_SCALE, Cursor},
    world::{build::BuildContext, meta::VisibilityContext},
};
use std::{cell::Cell, collections::HashMap, error::Error, path::Path};
use winit::{event_loop::ActiveEventLoop, window::CustomCursor};

pub(super) struct NativeCursors {
    images: HashMap<Cursor, CustomCursor>,
    current: Cell<Cursor>,
    world: Cell<Cursor>,
}

impl NativeCursors {
    pub(super) fn load(
        assets: &Path,
        event_loop: &ActiveEventLoop,
    ) -> Result<Self, Box<dyn Error>> {
        let mut images = HashMap::new();
        for (cursor, name) in Cursor::ASSETS {
            let mut image =
                image::open(assets.join("cursors").join(format!("{name}.png")))?.into_rgba8();
            if CURSOR_SCALE != 1 {
                image = image::imageops::resize(
                    &image,
                    image.width() * CURSOR_SCALE,
                    image.height() * CURSOR_SCALE,
                    image::imageops::FilterType::Nearest,
                );
            }
            let (w, h) = (
                u16::try_from(image.width())?,
                u16::try_from(image.height())?,
            );
            let source = CustomCursor::from_rgba(image.into_raw(), w, h, w / 2, h / 2)?;
            images.insert(cursor, event_loop.create_custom_cursor(source));
        }
        Ok(Self {
            images,
            current: Cell::new(Cursor::Arrow),
            world: Cell::new(Cursor::Arrow),
        })
    }

    pub(super) fn arrow(&self) -> CustomCursor {
        self.images[&Cursor::Arrow].clone()
    }
}

impl NativeWindow {
    pub(super) fn set_cursor(&self, cursor: Cursor) {
        if self.cursors.current.replace(cursor) != cursor {
            self.window.set_cursor(self.cursors.images[&cursor].clone());
        }
    }
}

impl Application {
    pub(super) fn update_world_cursor(
        &self,
        captured: bool,
        visibility: &VisibilityContext,
        advanced_launch_pad_unlocked: bool,
    ) {
        let cursor = if captured || !self.ui.tooltips.mouse_over_scene() {
            Cursor::Arrow
        } else {
            self.desktop_input.world_cursor(
                self.logic.players.player(self.local_player_id),
                &BuildContext {
                    world: &self.logic.world,
                    units: &self.logic.units,
                    state: &self.logic.state,
                    fog: &self.logic.fog,
                    visibility,
                    advanced_launch_pad_unlocked,
                    sun_id: mindustry::content::Planets::SUN,
                },
                self.logic.network_client,
            )
        };
        self.native.as_ref().unwrap().cursors.world.set(cursor);
    }

    /// Resolve once after layout, including when actors disappeared or moved
    /// under a stationary mouse. Touch pointers do not enter cursor listeners.
    pub(super) fn sync_native_cursor(&mut self) {
        let scene = self.draw_list.cursor.finish();
        let ui = &self.ui;
        let native = self.native.as_ref().unwrap();
        let cursor = if !ui.tooltips.mouse_over_scene() {
            Cursor::Arrow
        } else if scene == Some(Cursor::Ibeam) || self.console_field_contains(self.input.pointer) {
            Cursor::Ibeam
        } else if scene == Some(Cursor::Hand) {
            Cursor::Hand
        } else if ui.loading.captures_input()
            || ui.error_message.shown()
            || ui.menus.shown()
            || ui.settings.confirming_scale()
        {
            Cursor::Arrow
        } else if ui.effects.hand_cursor()
            || ui.hand_cursor.active()
            || (!ui.content_info.shown
                && (ui.database.shown || ui.mod_content.shown)
                && self.native_content_hand_cursor())
        {
            Cursor::Hand
        } else if ui.has_dialog()
            || ui.minimapfrag.shown()
            || !self.logic.state.is_game()
            || self.mobile_input.is_some()
        {
            Cursor::Arrow
        } else {
            scene.unwrap_or_else(|| native.cursors.world.get())
        };
        native.set_cursor(cursor);
    }
}
