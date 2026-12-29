// Source: core/src/mindustry/editor/MapProcessorsDialog.java
//! Native callbacks over the dialog's original processor references.
use mindustry::{
    content::Blocks,
    core::runtime_context::UnitFrameContext,
    ctype::RuntimeUnlockContext,
    editor::{
        map_processors_context as context,
        map_processors_dialog::{MapProcessorRow, MapProcessorsCommand},
    },
    entities::UnitCombatAccess,
    ui::{
        UiInput,
        dialogs::{database_context::DatabaseContext, icon_select_dialog::IconSelectDialog},
        fonts::icon_name,
        fragments::block_config_fragment::BuildingConfigContext,
    },
    world::{BuildingRef, blocks::logic::runtime::LogicRuntime},
};
use std::{cell::RefCell, error::Error, io, rc::Rc};

#[derive(Default)]
pub(super) struct MapProcessorsNative {
    pub icon_select: IconSelectDialog,
    selected_icon: Rc<RefCell<Option<(BuildingRef, u16)>>>,
    size: Option<(u32, u32, f32)>,
}

impl MapProcessorsNative {
    pub(super) fn resize(&mut self, width: u32, height: u32, scale: f32) {
        if self.size != Some((width, height, scale)) {
            self.icon_select.resize(width as f32, height as f32, scale);
            self.size = Some((width, height, scale));
        }
    }
}

impl super::Application {
    pub(super) fn show_map_processors(&mut self) -> io::Result<()> {
        let references = context::processors(&self.logic.world, &self.logic.units);
        let rows = self.map_processor_rows(&references)?;
        self.ui.editor.processors.show(
            rows,
            self.logic.state.is_game() && self.logic.state.is_editor(),
            self.ui.menu.platform.mobile,
        );
        Ok(())
    }

    fn setup_map_processors(&mut self) -> io::Result<()> {
        let references = context::processors(&self.logic.world, &self.logic.units);
        let rows = self.map_processor_rows(&references)?;
        self.ui.editor.processors.setup(rows);
        Ok(())
    }

    fn rebuild_map_processors(&mut self, references: &[BuildingRef]) -> io::Result<()> {
        let rows = self.map_processor_rows(references)?;
        self.ui.editor.processors.setup(rows);
        Ok(())
    }

    fn map_processor_rows(
        &mut self,
        references: &[BuildingRef],
    ) -> io::Result<Vec<MapProcessorRow>> {
        let infos: Vec<_> = references
            .iter()
            .map(|reference| {
                context::processor_info(&self.logic.world, &self.logic.units, reference)
            })
            .collect();
        let renderer = &mut self.native.as_mut().unwrap().renderer;
        let names: Vec<_> = infos
            .iter()
            .map(|info| {
                if info.icon_tag == 0 {
                    None
                } else {
                    let code = char::from_u32(info.icon_tag as u32).unwrap();
                    Some(
                        renderer
                            .content_icons()
                            .unicode_to_name(code)
                            .or_else(|| icon_name(code))
                            .unwrap()
                            .to_owned(),
                    )
                }
            })
            .collect();
        let names_to_prepare: Vec<_> = names.iter().filter_map(|name| name.as_deref()).collect();
        renderer
            .prepare_large_icons(&names_to_prepare)
            .map_err(|error| io::Error::other(error.to_string()))?;
        Ok(infos
            .into_iter()
            .zip(names)
            .map(|(info, name)| MapProcessorRow {
                building: info.building,
                tag: info.tag,
                x: info.x,
                y: info.y,
                icon: name.map(|name| renderer.large_icon_region(&name)),
            })
            .collect())
    }

    pub(super) fn map_processors_command(
        &mut self,
        command: MapProcessorsCommand,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            MapProcessorsCommand::Add => {
                let Some(tile) = context::first_free_tile(&self.logic.world) else {
                    self.ui
                        .show_error_message("@editor.worldprocessors.nospace");
                    return Ok(());
                };
                self.with_editor_simulation(|editor, logic, services| {
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    let block = logic.world.block_ref(Blocks::WORLD_PROCESSOR);
                    context::set_net_tile(
                        &mut editor.editor,
                        &mut logic.world,
                        &tile,
                        block,
                        context::ADD_TEAM,
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )?;
                    if editor.shown {
                        editor.editor.invalidations.static_tiles.insert(tile.pos());
                    }
                    Ok(())
                })?;
                self.setup_map_processors()?;
            }
            MapProcessorsCommand::Delete(reference) => {
                let (tile, block) =
                    context::deletion_tile(&self.logic.world, &self.logic.units, &reference);
                self.with_editor_simulation(|editor, logic, services| {
                    let mut frame = UnitFrameContext {
                        state: &mut logic.state,
                        paths: &mut logic.pathfinder,
                        fog: &mut logic.fog,
                        players: &mut logic.players,
                        effects: &mut logic.effects,
                        spawner: &mut logic.spawner,
                        unit_physics: &mut logic.physics,
                        services,
                    };
                    let mut access = UnitCombatAccess::new(&mut logic.units);
                    context::set_net_tile(
                        &mut editor.editor,
                        &mut logic.world,
                        &tile,
                        block,
                        context::DELETE_TEAM,
                        &mut logic.combat,
                        &mut access,
                        &mut frame,
                    )
                })?;
                self.ui.editor.processors.remove(&reference);
                let references = self.ui.editor.processors.references();
                self.rebuild_map_processors(&references)?;
            }
            MapProcessorsCommand::Edit(reference) => {
                self.ui.logic_dialog.canvas.effect_entries = self.logic.effects.logic_fx.clone();
                self.ui.logic_dialog.in_editor = self.ui.editor.shown;
                if let Err(error) = self.ui.logic_dialog.show_processor(
                    reference,
                    &self.logic.world,
                    &self.logic.units,
                ) {
                    // The original LogicDialog logs malformed code while opening its actual target.
                    crate::native_log::error!("[Logic] {error}");
                }
                self.ui.logic_dialog.force_editor_submission = true;
                self.sync_native_modal_pause()?;
                self.refresh_logic_clipboard()?;
            }
            MapProcessorsCommand::Rename(reference) => {
                let info =
                    context::processor_info(&self.logic.world, &self.logic.units, &reference);
                self.ui.editor.processors.begin_rename(
                    reference,
                    info.tag.as_deref(),
                    self.native.as_ref().unwrap().renderer.font_metrics(),
                );
            }
            MapProcessorsCommand::SetTag(reference, tag) => {
                LogicRuntime::set_tag_for_reference(
                    &reference,
                    &mut self.logic.world,
                    &mut self.logic.units,
                    tag,
                );
                self.setup_map_processors()?;
            }
            MapProcessorsCommand::Rebuild(references) => {
                self.rebuild_map_processors(&references)?
            }
            MapProcessorsCommand::ChooseIcon(reference) => {
                let visibility = super::visibility(&self.logic);
                let context = DatabaseContext {
                    logic: &self.logic,
                    planets: &self.planets,
                    presets: &self.sector_presets,
                    registry: &self.content,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                };
                let selected = self.ui_actions.map_processors.selected_icon.clone();
                self.ui_actions.map_processors.icon_select.show(
                    move |icon| {
                        *selected.borrow_mut() = Some((reference.clone(), icon as u16));
                    },
                    &context,
                );
            }
            MapProcessorsCommand::View(reference) => {
                self.ui.editor.processors.hide();
                let visibility = super::visibility(&self.logic);
                let unlock = RuntimeUnlockContext {
                    state: &self.logic.state,
                    network_client: self.logic.network_client,
                    settings: &mut self.ui.settings.settings,
                    unlocked_event: |key| self.unlock_events.push(key),
                };
                let config_context = BuildingConfigContext {
                    units: &self.logic.units,
                    game: &self.logic.state,
                    visibility: &visibility,
                    advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
                    planet: self.logic.state.get_planet(),
                    sun: mindustry::content::Planets::SUN,
                };
                self.ui.config.show_config_ref(
                    &self.logic.world,
                    &reference,
                    &unlock,
                    &config_context,
                );
                let build =
                    self.logic
                        .world
                        .resolve_building_ref(&self.logic.units, &reference, None);
                let position = mindustry::arc::math::Vec2::new(build.x, build.y);
                if let Some(position) = self
                    .desktop_input
                    .pan_camera(position, self.native_launch.renderer.is_cutscene())
                {
                    self.camera.x = position.x;
                    self.camera.y = position.y;
                }
            }
            MapProcessorsCommand::TextField(_) => {
                unreachable!("Map processor fields route through the native text dispatcher")
            }
        }
        Ok(())
    }

    pub(super) fn input_map_processor_icon(&mut self, event: UiInput) -> io::Result<()> {
        let visibility = super::visibility(&self.logic);
        let context = DatabaseContext {
            logic: &self.logic,
            planets: &self.planets,
            presets: &self.sector_presets,
            registry: &self.content,
            visibility: &visibility,
            advanced_launch_pad_unlocked: super::advanced_launch_unlocked(&self.logic),
        };
        let native = self.native.as_ref().unwrap();
        let size = native.window.inner_size();
        self.ui_actions.map_processors.resize(
            size.width,
            size.height,
            native.window.scale_factor() as f32 * self.ui_scale,
        );
        self.ui_actions.map_processors.icon_select.input(
            event,
            &context,
            native.renderer.content_icons(),
        );
        let selected = self
            .ui_actions
            .map_processors
            .selected_icon
            .borrow_mut()
            .take();
        if let Some((reference, icon)) = selected {
            context::set_icon(
                &mut self.logic.world,
                &mut self.logic.units,
                &reference,
                icon,
            );
            let references = self.ui.editor.processors.references();
            self.rebuild_map_processors(&references)?;
        }
        Ok(())
    }
}
