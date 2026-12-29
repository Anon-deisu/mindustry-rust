// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
// Source: core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: core/src/mindustry/world/blocks/logic/MessageBlock.java
use super::Application;
use mindustry::{
    ctype::RuntimeUnlockContext,
    graphics::{Layer, building_selection, draw::RegionSource},
    ui::fragments::placement_fragment::PlacementContext,
    world::{TILE_SIZE, blocks::logic::selection::LogicSelection},
};

impl Application {
    /// Mouse ownership of the actual native scene actors. This is shared with
    /// the building hover display; a configuration panel is not a world target.
    pub(super) fn native_world_mouse_captured(&mut self) -> bool {
        if self.performance_overlay.captures_pointer(self.input.pointer)
            || self.native_hints.has_mouse(self.input.pointer)
            || self.ui.has_dialog()
            || (self.ui.menu.platform.mobile && self.mobile_hit(self.input.pointer).is_some())
            || self.ui.config.has_config_mouse(self.input.pointer)
            || self.ui.inventory.has_mouse(self.input.pointer)
            || self.ui.hud.has_mouse(self.input.pointer, &self.logic)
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
        let core = player
            .core(&self.logic.state, &self.logic.world, &self.logic.units)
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
        self.ui.placement.has_mouse(
            self.input.pointer,
            self.desktop_input.handler.block.as_ref(),
            &context,
        )
    }

    pub(super) fn append_native_power_configuration(&mut self, pixelate: bool) {
        if !self.ui.config.is_shown() {
            return;
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        let reference = self.ui.config.selected_reference().unwrap();
        if building_selection::draw_power_configure(
            &self.logic.world,
            &self.logic.units,
            reference,
            &mut self.draw_list,
        ) {
            return;
        }
        let native = self.native.as_ref().unwrap();
        let scale = 0.25 / (native.window.scale_factor() as f32 * self.ui_scale);
        LogicSelection {
            logic: &self.logic,
            bundle: &self.ui.bundle,
            icons: native.renderer.content_icons(),
            pixelate,
            measure: &|text, width| {
                super::native_draw_group::measure_player_text(&native.renderer, text, scale, width)
            },
        }
        .draw_configure(reference, &mut self.draw_list);
    }

    pub(super) fn append_native_item_selection(
        &mut self,
        pixelate: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let player = self.logic.players.player(self.local_player_id);
        if !player.dead(&self.logic.world, &self.logic.units) {
            let active = self.desktop_input.handler.is_placing()
                || !self.desktop_input.handler.select_plans.is_empty();
            self.desktop_input.build_fade = mindustry::arc::math::Mathf::lerp_delta(
                self.desktop_input.build_fade,
                if active { 1.0 } else { 0.0 },
                0.06,
                self.logic.time.delta,
            );
            if self.desktop_input.build_fade > 0.005 {
                self.draw_list.reset();
                self.draw_list.z = Layer::OVERLAY_UI;
                building_selection::draw_protected_core_edges(
                    &self.logic.world,
                    &self.logic.units,
                    &self.logic.state.rules,
                    &self.logic.state.teams,
                    player.team,
                    self.logic.world.time,
                    self.desktop_input.build_fade,
                    &mut self.draw_list,
                );
            }
        }
        self.draw_list.stroke = 2.0;
        if self.desktop_input.handler.block.is_some() || self.native_world_mouse_captured() {
            return Ok(());
        }
        let player = self.logic.players.player(self.local_player_id);
        if player.dead(&self.logic.world, &self.logic.units) {
            return Ok(());
        }
        let native = self.native.as_mut().unwrap();
        let size = native.window.inner_size();
        let point = self
            .camera
            .world_point(self.input.pointer, size.width, size.height);
        let Some(reference) = self
            .logic
            .world
            .tile_world(point[0], point[1])
            .and_then(|tile| tile.build.as_ref())
            .cloned()
        else {
            return Ok(());
        };
        let building = self
            .logic
            .world
            .resolve_building_ref(&self.logic.units, &reference, None);
        if building.team != player.team {
            return Ok(());
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        if mindustry::world::blocks::storage::draw_select(
            &self.logic.world,
            &self.logic.units,
            &self.logic.state.teams,
            building,
            || native.renderer.region("block-select"),
            &mut self.draw_list,
        ) {
            return Ok(());
        }
        if building_selection::draw_item_select(
            &self.logic.world,
            &self.logic.units,
            &self.logic.combat.bullet_types,
            &native.renderer,
            &reference,
            &mut self.draw_list,
        ) {
            return Ok(());
        }
        let scale = 0.25 / (native.window.scale_factor() as f32 * self.ui_scale);
        let icon = LogicSelection {
            logic: &self.logic,
            bundle: &self.ui.bundle,
            icons: native.renderer.content_icons(),
            pixelate,
            measure: &|text, width| {
                super::native_draw_group::measure_player_text(&native.renderer, text, scale, width)
            },
        }
        .draw_select(building, &mut self.draw_list);
        if let Some(icon) = icon {
            native.renderer.prepare_large_icons(&[&icon])?;
            let icon = native.renderer.large_icon_region(&icon);
            if native.renderer.is_found(&icon) {
                self.draw_list.color.a = 0.5;
                self.draw_list.sprite(
                    icon.name,
                    building.x,
                    building.y,
                    TILE_SIZE,
                    TILE_SIZE * icon.height / icon.width,
                    0.0,
                );
                self.draw_list.reset();
            }
        }
        Ok(())
    }
}
