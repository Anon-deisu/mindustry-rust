// Source: core/src/mindustry/graphics/OverlayRenderer.java (selected block)
use super::Application;
use mindustry::{
    arc::{graphics::Color, math::Mathf},
    core::runtime_context::UnitFrameContext,
    ctype::RuntimeUnlockContext,
    entities::UnitCombatAccess,
    game::Teams,
    graphics::{Drawf, Layer, Pal, building_selection, drawf::line_poly},
    input::{Binding, InputHandler},
    ui::fragments::placement_fragment::PlacementContext,
    world::{TILE_SIZE, blocks::distribution::stack_refs},
};

impl Application {
    /// Mouse ownership of the actual native scene actors. This is shared with
    /// the building hover display; a configuration panel is not a world target.
    pub(super) fn native_world_mouse_captured(&mut self) -> bool {
        self.native_non_hint_mouse_captured()
            || self.ui.hints.has_mouse(self.input.pointer)
            || self.native_desktop_hint_has_mouse()
    }

    // InputHandler sends its group to the back of hudGroup. Its labels cover
    // world tiles but never occlude the HintsFragment skip button or block grid.
    pub(super) fn native_desktop_hint_has_mouse(&self) -> bool {
        self.input_controller.as_desktop().is_some_and(|desktop| {
            desktop.build_hint_has_mouse(self.input.pointer)
                || desktop.schematic_controls_has_mouse(
                    self.input.pointer,
                    self.native.as_ref().unwrap().surface.inner_size().width as f32,
                    self.ui_scale,
                    self.ui.hud.shown(),
                    self.ui.settings.settings.get_bool("hints"),
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                )
        })
    }

    /// The existing scene actors above the hints also determine its ClickListener hit.
    pub(super) fn native_non_hint_mouse_captured(&mut self) -> bool {
        if self
            .performance_overlay
            .captures_pointer(self.input.pointer)
            || self.native_minimap_has_mouse()
            || self.ui.has_dialog()
            || self
                .input_controller
                .handler()
                .plan_config
                .borrow()
                .has_config_mouse(self.input.pointer)
            || self.ui.config.has_config_mouse(self.input.pointer)
            || self.ui.inventory.has_mouse(self.input.pointer)
            || self.ui.hud.has_mouse(self.input.pointer, &self.logic)
            || self.ui.hud_unit_info.has_mouse(self.input.pointer)
            || self.ui.console.captures_pointer(self.input.pointer)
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
        self.ui.hud.shown()
            && self.ui.placement.has_mouse(
                self.input.pointer,
                self.input_controller.handler().block.as_ref(),
                &context,
            )
    }

    pub(super) fn append_native_building_configuration(&mut self) {
        if !self.ui.config.is_shown() {
            return;
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        let native = self.native.as_ref().unwrap();
        building_selection::draw_configure(
            &self.logic.world,
            &self.logic.units,
            self.ui.config.selected_reference().unwrap(),
            &self.logic.state.rules.borrow(),
            self.ui.settings.settings.get_bool("pixelate"),
            self.ui_scale,
            &mut self.draw_list,
            |font, text, scale| {
                native
                    .renderer
                    .font_metrics()
                    .glyph_layout_metrics(font, text, scale)
            },
        );
    }

    pub(super) fn append_native_item_selection(&mut self) {
        if self.input_controller.handler().block.is_some() || self.native_world_mouse_captured() {
            return;
        }
        let player = self.logic.players.player(self.local_player_id);
        if player.dead(&self.logic.world, &self.logic.units) {
            return;
        }
        let size = self.native.as_ref().unwrap().surface.inner_size();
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
            return;
        };
        let building = self
            .logic
            .world
            .resolve_building_ref(&self.logic.units, &reference, None);
        if building.team != player.team {
            return;
        }
        let logic_icon_name = self
            .logic
            .world
            .processors
            .states
            .get(&building.id)
            .and_then(|state| {
                let mindustry::world::blocks::logic::runtime::LogicState::Processor(processor) =
                    state
                else {
                    return None;
                };
                if processor.icon_tag == 0 {
                    return None;
                }
                let code = char::from_u32(processor.icon_tag as u32).unwrap();
                Some(
                    self.native
                        .as_ref()
                        .unwrap()
                        .renderer
                        .content_icons()
                        .unicode_to_name(code)
                        .or_else(|| mindustry::ui::fonts::icon_name(code))
                        .unwrap()
                        .to_owned(),
                )
            });
        if let Some(name) = &logic_icon_name {
            self.native
                .as_mut()
                .unwrap()
                .renderer
                .prepare_large_icons(&[name.as_str()])
                .unwrap();
        }
        self.draw_list.reset();
        self.draw_list.z = Layer::OVERLAY_UI;
        let native = self.native.as_ref().unwrap();
        if let Some(mindustry::world::blocks::logic::runtime::LogicState::Message(message)) =
            self.logic.world.processors.states.get(&building.id)
        {
            message.draw_select(
                building,
                &self.ui.bundle,
                native.renderer.content_icons(),
                self.ui.settings.settings.get_bool("pixelate"),
                self.ui_scale,
                &mut self.draw_list,
                |text, scale, width| {
                    super::native_draw_group::measure_player_text(
                        &native.renderer,
                        text,
                        scale,
                        Some(width),
                    )
                },
            );
        } else {
            mindustry::graphics::building_select_base::draw_select(
                &self.logic.world,
                &self.logic.units,
                &self.logic.state,
                &reference,
                &self.ui.bundle,
                self.ui.settings.settings.get_bool("pixelate"),
                self.ui_scale,
                &mut self.draw_list,
                |font, text, scale| {
                    native
                        .renderer
                        .font_metrics()
                        .glyph_layout_metrics(font, text, scale)
                },
            );
            if !mindustry::world::blocks::distribution::runtime::LogisticsRuntime::draw_bridge_selection(
                &self.logic.world, &self.logic.units, building, &native.renderer, &mut self.draw_list,
            ) {
                super::native_placement::draw_support_selection(
                    &self.logic.world, &self.logic.units, building, &native.renderer, &mut self.draw_list,
                );
                let logic_icon = logic_icon_name.as_ref()
                    .map(|name| native.renderer.large_icon_region(name));
                building_selection::draw_item_select(
                    &self.logic.world, &self.logic.units, &self.logic.combat, &self.logic.state, &reference,
                    &self.ui.bundle, self.ui.settings.settings.get_bool("pixelate"), self.ui_scale,
                    &native.renderer,
                    logic_icon.as_ref(),
                    &mut self.draw_list,
                    |font, text, scale| native.renderer.font_metrics().glyph_layout_metrics(font, text, scale),
                );
            }
        }

        // OverlayRenderer.drawTop applies these after the selected subclass draws.
        let block = self.logic.world.resolve_block(&building.block);
        if !building.enabled && block.draw_disabled {
            let cancel = native.renderer.icon_region("cancel");
            self.draw_list.color = Color {
                a: 0.8,
                ..Color::SCARLET
            };
            self.draw_list
                .sprite(&cancel.name, building.x, building.y, 6.0, 6.0, 0.0);
            self.draw_list.reset();
        }
        if self.input.down(&self.bindings, Binding::RotatePlaced)
            && block.rotate
            && block.quick_rotate
            && Teams::can_interact(player.team, building.team)
        {
            super::native_builder_plan::draw_arrow(
                block,
                building.tile_x(),
                building.tile_y(),
                building.rotation,
                &native.renderer,
                true,
                &mut self.draw_list,
            );
            let side = block.size as f32 * TILE_SIZE;
            self.draw_list.color = Color {
                a: 0.3 + Mathf::absin(self.logic.world.time, 4.0, 0.2),
                ..Pal::ACCENT
            };
            self.draw_list
                .rect(building.x - side / 2.0, building.y - side / 2.0, side, side);
            self.draw_list.color = Color::WHITE;
        }
    }

    /// OverlayRenderer.drawTop: the drag follows the current player unit, even
    /// when the pointer has left its building or is over a scene actor.
    pub(super) fn append_native_held_item(&mut self, [x, y]: [f32; 2]) -> std::io::Result<()> {
        let world = &self.logic.world;
        let player = self.logic.players.player(self.local_player_id);
        if player.dead(world, &self.logic.units) {
            return Ok(());
        }
        let (item, amount) = {
            let stack = player
                .unit(world, &self.logic.units)
                .unwrap()
                .stack
                .borrow();
            (stack.item.as_ref().unwrap().clone(), stack.amount)
        };
        let icon = world.items.resolve(&item).full_icon.as_ref().unwrap();
        let pulse = Mathf::absin(world.time, 5.0, 1.0);
        let radius = 6.0 + pulse;
        self.draw_list.z = Layer::OVERLAY_UI;
        self.draw_list.reset();
        self.draw_list.sprite(&icon.name, x, y, 8.0, 8.0, 0.0);
        self.draw_list.color = Pal::ACCENT;
        line_poly(
            &mut self.draw_list,
            x,
            y,
            11 + (radius * 0.4) as i32,
            radius,
            0.0,
        );
        self.draw_list.reset();

        let input = self.input_controller.handler();
        let Some(build) = world.build_world(x, y) else {
            return Ok(());
        };
        if input.can_tap_player(x, y, player, world, &self.logic.units)
            || !Teams::can_interact(player.team, build.team)
            || !Mathf::within(
                player.x,
                player.y,
                build.x,
                build.y,
                InputHandler::ITEM_TRANSFER_RANGE,
            )
            || !input.can_deposit_item(build, world, &self.logic.state.rules.borrow())
        {
            return Ok(());
        }
        let target = build.object_ref();
        let team = player.team;
        // Use the same Building.acceptStack dispatch as InputHandler.try_drop_items.
        let accepted = self.with_ui_input_maps_simulation(|_, _, _, _, _, logic, services| {
            let frame = UnitFrameContext {
                event_owners: mindustry::core::simulation_events::EventOwners::default(),
                detached_turrets: Vec::new(),
                weather: &mut logic.weather,
                state: &mut logic.state,
                paths: &mut logic.pathfinder,
                fog: &mut logic.fog,
                players: &mut logic.players,
                effects: &mut logic.effects,
                spawner: &mut logic.spawner,
                unit_physics: &mut logic.physics,
                services,
            };
            Ok(stack_refs::accept_stack_ref(
                &logic.world,
                &UnitCombatAccess::new(&mut logic.units),
                &frame,
                &target,
                &item,
                amount,
                Some(team),
                None,
                None,
            ))
        })?;
        if accepted <= 0 {
            return Ok(());
        }
        let build = self
            .logic
            .world
            .resolve_building_ref(&self.logic.units, &target, None);
        let block = self.logic.world.resolve_block(&build.block);
        let invalid =
            !stack_refs::allow_deposit(&self.logic.world, build, &self.logic.state.rules.borrow());
        Drawf::select(
            &mut self.draw_list,
            build.x,
            build.y,
            block.size as f32 * TILE_SIZE / 2.0 + 2.0 + pulse,
            if invalid { Pal::REMOVE } else { Pal::PLACE },
        );
        if invalid {
            let renderer = &self.native.as_ref().unwrap().renderer;
            mindustry::graphics::building_select_base::draw_place_text(
                block,
                build.tile_x(),
                build.tile_y(),
                self.ui.bundle.get("bar.onlycoredeposit").unwrap(),
                false,
                self.ui.settings.settings.get_bool("pixelate"),
                self.ui_scale,
                &mut self.draw_list,
                |font, text, scale| {
                    renderer
                        .font_metrics()
                        .glyph_layout_metrics(font, text, scale)
                },
            );
        }
        Ok(())
    }
}
