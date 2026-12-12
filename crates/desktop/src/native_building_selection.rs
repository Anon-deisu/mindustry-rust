// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
use super::Application;
use mindustry::{
    ctype::RuntimeUnlockContext,
    graphics::{Layer, building_selection},
    ui::fragments::placement_fragment::PlacementContext,
};

impl Application {
    /// Mouse ownership of the actual native scene actors. This is shared with
    /// the building hover display; a configuration panel is not a world target.
    pub(super) fn native_world_mouse_captured(&mut self) -> bool {
        self.native_non_hint_mouse_captured() || self.ui.hints.has_mouse(self.input.pointer)
    }

    /// The existing scene actors above the hints also determine its ClickListener hit.
    pub(super) fn native_non_hint_mouse_captured(&mut self) -> bool {
        if self.performance_overlay.captures_pointer(self.input.pointer)
            || self.native_minimap_has_mouse() || self.ui.has_dialog()
            || self.input_controller.handler().plan_config.borrow().has_config_mouse(self.input.pointer)
            || self.ui.config.has_config_mouse(self.input.pointer)
            || self.ui.inventory.has_mouse(self.input.pointer)
            || self.ui.hud.has_mouse(self.input.pointer, &self.logic)
            || self.ui.hud_unit_info.has_mouse(self.input.pointer)
            || self.ui.console.captures_pointer(self.input.pointer)
            || self.input_controller.as_desktop().is_some_and(|desktop| desktop.schematic_controls_has_mouse(
                self.input.pointer, self.native.as_ref().unwrap().surface.inner_size().width as f32,
                self.ui_scale,
                self.ui.hud.shown(), &self.bindings, &self.ui.bundle,
                self.native.as_ref().unwrap().renderer.font_metrics(),
            ))
        {
            return true;
        }
        let visibility = super::visibility(&self.logic);
        let advanced = super::advanced_launch_unlocked(&self.logic);
        let unlock = RuntimeUnlockContext {
            state: &self.logic.state,
            network_client: self.logic.network_client,
            settings: &mut self.ui.settings.settings,
            unlocked_event: |key| self.unlock_events.push(key),
        };
        let player = self.logic.players.player(self.local_player_id);
        let core = player.core(&self.logic.state, &self.logic.world, &self.logic.units)
            .and_then(|building| building.items.as_ref());
        let context = PlacementContext {
            logic: &self.logic,
            unlock: &unlock,
            visibility: &visibility,
            core,
            player_is_builder: player.is_builder(&self.logic.world, &self.logic.units),
            advanced_launch_pad_unlocked: advanced,
            sun_id: mindustry::content::Planets::SUN,
        };
        self.ui.hud.shown()
            && self.ui.placement.has_mouse(self.input.pointer, self.input_controller.handler().block.as_ref(), &context)
    }

    pub(super) fn append_native_building_configuration(&mut self) {
        if !self.ui.config.is_shown() {
            return;
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        building_selection::draw_configure(
            &self.logic.world,
            &self.logic.units,
            self.ui.config.selected_reference().unwrap(),
            &mut self.draw_list,
        );
    }

    pub(super) fn append_native_item_selection(&mut self) {
        if self.input_controller.handler().block.is_some()
            || self.native_world_mouse_captured()
        {
            return;
        }
        let player = self.logic.players.player(self.local_player_id);
        if player.dead(&self.logic.world, &self.logic.units) {
            return;
        }
        let size = self.native.as_ref().unwrap().surface.inner_size();
        let point = self.camera.world_point(self.input.pointer, size.width, size.height);
        let Some(reference) = self.logic.world.tile_world(point[0], point[1])
            .and_then(|tile| tile.build.as_ref()).cloned()
        else {
            return;
        };
        let building = self.logic.world.resolve_building_ref(&self.logic.units, &reference, None);
        if building.team != player.team {
            return;
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        let native = self.native.as_ref().unwrap();
        mindustry::graphics::building_select_base::draw_select(
            &self.logic.world, &self.logic.units, &self.logic.state, &reference,
            &self.ui.bundle, self.ui.settings.settings.get_bool("pixelate"),
            self.ui_scale, &mut self.draw_list,
            |font, text, scale| native.renderer.font_metrics().glyph_layout_metrics(font, text, scale),
        );
        super::native_placement::draw_support_selection(
            &self.logic.world, &self.logic.units, building, &native.renderer, &mut self.draw_list,
        );
        building_selection::draw_item_select(
            &self.logic.world, &self.logic.units, &reference, &mut self.draw_list,
        );
    }
}
