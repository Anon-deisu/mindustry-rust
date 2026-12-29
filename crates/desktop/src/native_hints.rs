// Source: core/src/mindustry/ui/fragments/HintsFragment.java
use super::Application;
use mindustry::{
    input::Binding,
    ui::fragments::hints_fragment::{HintContext, HintView},
};

impl Application {
    pub(super) fn update_native_hints(&mut self, delta: f32) {
        let visible = self.logic.state.is_game()
            && self.ui.hud.shown()
            && self.ui.settings.settings.get_bool_or("hints", true);
        self.native_hints.set_visible(visible);
        if !visible {
            return;
        }
        let native = self.native.as_ref().unwrap();
        let size = native.window.inner_size();
        let player = self.logic.players.player(self.local_player_id);
        let context = HintContext {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            unit: player.unit(&self.logic.world, &self.logic.units),
            shooting: player.shooting,
            input: &self.input,
            bindings: &self.bindings,
            handler: &self.desktop_input.handler,
            mouse_world: self
                .camera
                .world_point(self.input.pointer, size.width, size.height),
            rebuild_selecting: match &self.mobile_input {
                Some(mobile) => mobile.input.is_rebuild_selecting(),
                None => self.input.down(&self.bindings, Binding::RebuildSelect),
            },
            swap_diagonal: self.ui.settings.settings.get_bool("swapdiagonal"),
            mobile: self.ui.menu.platform.mobile,
            network_active: self.net.active(),
            planet_shown: self.ui.planet_dialog.shown,
            content_shown: self.ui.content_info.shown,
            cutscene: self.native_launch.renderer.land_time > 0.0,
            playtime: self.saves.get_total_playtime(),
            bundle: &self.ui.bundle,
            icons: native.renderer.content_icons(),
        };
        self.native_hints
            .update(delta, &context, &mut self.ui.settings.settings);
    }

    pub(super) fn draw_native_hints(&mut self) {
        let native = self.native.as_ref().unwrap();
        self.native_hints.draw(
            &mut self.draw_list,
            &HintView {
                metrics: native.renderer.font_metrics(),
                styles: &self.ui.styles,
                bundle: &self.ui.bundle,
                platform: self.ui.menu.platform,
                height: native.window.inner_size().height as f32,
                scale: native.window.scale_factor() as f32 * self.ui_scale,
                pointer: self.input.pointer,
            },
        );
    }
}
