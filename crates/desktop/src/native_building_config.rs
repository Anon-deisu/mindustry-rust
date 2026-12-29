// Source: reference/Mindustry/core/src/mindustry/entities/comp/BuildingComp.java
// Source: reference/Mindustry/core/src/mindustry/logic/LogicDialog.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/power/LightBlock.java
// Source: core/src/mindustry/ui/dialogs/CanvasEditDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/PausedDialog.java
// Source: reference/Mindustry/core/src/mindustry/ui/dialogs/ContentInfoDialog.java
// Source: reference/Arc/arc-core/src/arc/scene/ui/TextField.java
//! Application-thread configuration callbacks. The tileConfig provider owns
//! lastConfig, authorization, configured(), ConfigEvent and network delivery.

use mindustry::{
    ctype::ContentValue,
    io::type_io::Object,
    ui::{
        UiAction,
        dialogs::{
            canvas_edit_dialog::{CanvasEditAction, CanvasEditDialog, CanvasFileSession},
            logic_dialog::LogicDialogAction,
        },
        fragments::block_config_fragment::BuildingConfigCommand,
    },
    world::blocks::logic::{LogicBlock, canvas_block::CanvasPixmap, runtime::LogicRuntime},
};
use std::{error::Error, io, path::PathBuf};

/// The native chooser captures the original dialog image, not whichever canvas
/// happens to be open when the operating system returns its result.
pub struct CanvasFileRequest {
    pub import: bool,
    pub session: CanvasFileSession,
}

impl super::Application {
    pub(super) fn handle_native_building_config_action(
        &mut self,
        action: UiAction,
    ) -> Result<Option<UiAction>, Box<dyn Error>> {
        match action {
            UiAction::BuildingConfig(command) => match command {
                BuildingConfigCommand::Configure { building, value } => {
                    let reference = self.logic.world.buildings[&building].reference.clone();
                    self.submit_tile_configuration(reference, value.into_object())?;
                }
                BuildingConfigCommand::ConfigureRef { building, value } => {
                    self.submit_tile_configuration(building, value.into_object())?;
                }
                BuildingConfigCommand::ConfigureWithSound {
                    building,
                    value,
                    sound,
                } => {
                    self.submit_tile_configuration(building.clone(), value.into_object())?;
                    let building =
                        self.logic
                            .world
                            .resolve_building_ref(&self.logic.units, &building, None);
                    if let Some(audio) = &mut self.audio {
                        let audio = &mut *audio.borrow_mut();
                        audio.play_at(audio.sound_id(&sound), building.x, building.y, 1.0, 1.0);
                    }
                }
                BuildingConfigCommand::AcceptMessage { building, text } => {
                    self.submit_tile_configuration(building, Object::from_utf16(text))?;
                    self.ui.message_config.hide();
                }
                BuildingConfigCommand::OpenLogic { building } => {
                    self.ui.logic_dialog.canvas.effect_entries =
                        self.logic.effects.logic_fx.clone();
                    self.ui.logic_dialog.in_editor = self.ui.editor.shown;
                    if let Err(error) = self.ui.logic_dialog.show_processor(
                        building,
                        &self.logic.world,
                        &self.logic.units,
                    ) {
                        // LogicDialog.show logs malformed saved code and opens
                        // its empty canvas, retaining the real processor target.
                        crate::native_log::error!("[Logic] {error}");
                    }
                    self.sync_native_modal_pause()?;
                    self.refresh_logic_clipboard()?;
                }
                BuildingConfigCommand::OpenCanvas { building } => {
                    self.ui.canvas.show_world(
                        building,
                        &self.logic.world,
                        &self.logic.units,
                        &self.native.as_ref().unwrap().renderer,
                        self.ui.menu.platform,
                    );
                }
                BuildingConfigCommand::EditMessage { building } => {
                    #[cfg(any(target_os = "android", target_os = "ios"))]
                    self.show_mobile_message_input(building)?;
                    #[cfg(not(any(target_os = "android", target_os = "ios")))]
                    self.ui.message_config.show(
                        building,
                        &self.logic.world,
                        &self.logic.units,
                        self.native.as_ref().unwrap().renderer.font_metrics(),
                    );
                }
                BuildingConfigCommand::PickLightColor { building, color } => {
                    self.ui.show_light_color(building, color);
                }
                BuildingConfigCommand::PlaySound { building, sound } => {
                    let building = &self.logic.world.buildings[&building];
                    if let Some(audio) = &mut self.audio {
                        let audio = &mut *audio.borrow_mut();
                        audio.play_at(audio.sound_id(&sound), building.x, building.y, 1.0, 1.0);
                    }
                }
                BuildingConfigCommand::PlayUiSound { building, sound } => {
                    let building = &self.logic.world.buildings[&building];
                    if let Some(audio) = &mut self.audio {
                        let audio = &mut *audio.borrow_mut();
                        audio.play_at_ui(audio.sound_id(&sound), building.x, building.y, 1.0, 1.0);
                    }
                }
                command @ BuildingConfigCommand::Campaign { .. } => {
                    return Ok(Some(UiAction::BuildingConfig(command)));
                }
            },
            UiAction::LogicDialog(command) => self.handle_native_logic_dialog(command)?,
            UiAction::CanvasCommand(command) => self.handle_native_canvas_command(command)?,
            UiAction::ApplyGameRules => {
                // PausedDialog's hidden callback assigns the edited copy first.
                // A failed transmission must not roll back the local Rules.
                self.logic.state.rules = self.ui.take_game_rules();
                self.logic.state.rules.playtesting = self.logic.state.playtesting_map.is_some();
                mindustry::net::call::set_rules(
                    &mut self.net,
                    &self.logic.state.rules,
                    &self.content,
                    &self.logic.world.blocks,
                )?;
            }
            UiAction::ShowContentInfo(value) => self.show_native_content_info(&value)?,
            UiAction::ShowBlockInfo(reference) => {
                self.show_native_content_info(&ContentValue::Block(reference))?;
                self.fire_native_ui_event(&mut mindustry::game::event_type::BlockInfoEvent)?;
            }
            action => return Ok(Some(action)),
        }
        Ok(None)
    }

    fn show_native_content_info(&mut self, value: &ContentValue) -> Result<(), Box<dyn Error>> {
        let key = value.key();
        if key.content_type == mindustry::ctype::ContentType::Team {
            let entry = self.content.team_entry_ref(key.id);
            let unlocked = entry.unlocked_rules(
                self.logic.network_client,
                &self.logic.state.rules.researched,
            );
            let patched = self.logic.state.is_game() && self.logic.state.data.borrow().is_patched(value);
            self.ui.show_team_info(&entry, unlocked, patched);
        } else {
            self.ui.show_content_info(
                &mut self.logic,
                &self.planets,
                &self.sector_presets,
                value,
                self.native.as_ref().unwrap().renderer.content_icons(),
            )?;
        }
        Ok(())
    }

    pub(super) fn refresh_logic_clipboard(&mut self) -> Result<(), Box<dyn Error>> {
        self.ui.logic_dialog.clipboard_available = self.clipboard_text()?.is_some();
        Ok(())
    }

    pub(super) fn handle_native_logic_dialog(
        &mut self,
        command: LogicDialogAction,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            LogicDialogAction::Apply => {
                // BaseDialog's hidden listener resumes the game before the
                // LogicDialog hidden consumer compresses/configures its code.
                self.ui.logic_dialog.begin_hidden();
                self.sync_native_modal_pause()?;
                for dialog in [&mut self.ui.editor.generate, &mut self.ui.editor.info_generate] {
                    if dialog.editing_logic() {
                        self.ui.logic_dialog.canvas.validate_text()?;
                        dialog.finish_logic(self.ui.logic_dialog.edited_code());
                        self.ui.logic_dialog.applied();
                        return Ok(());
                    }
                }
                if self.ui.editor.objectives.editing_logic() {
                    self.ui.logic_dialog.canvas.validate_text()?;
                    let code = self.ui.logic_dialog.edited_code();
                    self.ui.editor.objectives.finish_logic(code);
                    self.ui.logic_dialog.applied();
                    return Ok(());
                }
                let previous_editor = self.logic.state.rules.editor;
                if self.ui.logic_dialog.force_editor_submission
                    && self.ui.logic_dialog.edited_code().is_some()
                {
                    self.logic.state.rules.editor = true;
                }
                if let Some((building, configuration)) = self
                    .ui
                    .logic_dialog
                    .pending_configuration_ref(&self.logic.world, &self.logic.units)?
                {
                    let Object::Bytes(bytes) = &configuration else {
                        unreachable!("Logic editor submits compressed processor code")
                    };
                    if bytes.len() > LogicBlock::MAX_COMPRESSED_LEN {
                        self.ui.show_error_message(self.ui.bundle.format(
                            "logic.error.toolong",
                            &[
                                &LogicBlock::MAX_COMPRESSED_LEN.to_string(),
                                &bytes.len().to_string(),
                            ],
                        ));
                    } else {
                        self.submit_tile_configuration(building, configuration)?;
                        // LogicBuild.showEditDialog restores only after successful configure.
                        self.logic.state.rules.editor = previous_editor;
                    }
                }
                self.ui.logic_dialog.applied();
            }
            LogicDialogAction::Sound(action) => {
                use mindustry::ui::logic::l_canvas::SoundAction;
                if let Some(audio) = &mut self.audio {
                    let audio = &mut *audio.borrow_mut();
                    let canvas = &mut self.ui.logic_dialog.canvas;
                    match action {
                        SoundAction::Open(id) => canvas.show_sounds(id, audio.logic_sound_choices()),
                        SoundAction::Preview(id) => {
                            canvas.preview_sound(|previous| audio.preview_logic_sound(previous, id));
                        }
                        SoundAction::Stop(id) => audio.stop_logic_sound(id),
                    }
                }
            }
            LogicDialogAction::SelectEffect(statement) => {
                self.ui.effects_statement = Some(statement);
                let entries = self
                    .logic
                    .effects
                    .logic_fx
                    .borrow()
                    .entries()
                    .cloned()
                    .collect();
                let native = self.native.as_ref().unwrap();
                let size = native.window.inner_size();
                let lighting = mindustry::graphics::light_renderer::Lighting {
                    lighting: self.logic.state.is_game() && self.logic.state.rules.lighting,
                    ambient_light: self.logic.state.rules.ambient_light,
                    draw_light: self.ui.settings.settings.get_bool("drawlight"),
                    enable_light: self.logic.state.is_game() && self.logic.state.rules.lighting,
                    screen_width: size.width,
                    screen_height: size.height,
                };
                self.ui.effects.localized = self.ui.settings.settings.get_bool("logiclocalization");
                self.ui.effects.paused = self.logic.state.is_paused();
                self.ui.effects.animate_shields =
                    self.ui.settings.settings.get_bool("animatedwater");
                self.ui.effects.show(
                    entries,
                    true,
                    &mut self.logic.effects,
                    &self.logic.world,
                    &self.logic.units,
                    &native.renderer,
                    &native.renderer,
                    &mut self.lights,
                    &lighting,
                )?;
            }
            LogicDialogAction::CopyClipboard(text) => self.copy_text(&text)?,
            LogicDialogAction::LoadClipboard => {
                let text = self.clipboard_text()?.ok_or_else(|| {
                    io::Error::new(io::ErrorKind::NotFound, "Clipboard does not contain text")
                })?;
                self.ui.logic_dialog.clipboard_loaded(&text)?;
            }
            LogicDialogAction::RequestTag => {
                let reference = self.ui.logic_dialog.processor_reference().unwrap().clone();
                let info = mindustry::editor::map_processors_context::processor_info(
                    &self.logic.world,
                    &self.logic.units,
                    &reference,
                );
                self.ui.menus.rename_logic_processor(reference, info.tag);
            }
            LogicDialogAction::SetTag(reference, tag) => {
                if !self.ui.logic_dialog.canvas.privileged
                    || self.ui.logic_dialog.processor_reference() != Some(&reference)
                {
                    return Ok(());
                }
                self.submit_tile_configuration(reference.clone(), Object::String(tag.clone()))?;
                // The source deliberately assigns tag again after configure(),
                // including when privilege checks ignored the configuration.
                LogicRuntime::set_tag_for_reference(
                    &reference,
                    &mut self.logic.world,
                    &mut self.logic.units,
                    tag,
                );
            }
            LogicDialogAction::VariablesShown(_) => {
                self.sync_native_modal_pause()?;
            }
            LogicDialogAction::TextField(commands) => {
                for command in commands {
                    match self.handle_native_text_command(command)? {
                        super::native_text::NativeTextDispatch::Input(event) => {
                            let action = self.ui.logic_dialog.input(
                                event,
                                &self.ui.bundle,
                                self.native.as_ref().unwrap().renderer.font_metrics(),
                            );
                            if let Some(action) = action {
                                self.handle_native_logic_dialog(action)?;
                            }
                        }
                        super::native_text::NativeTextDispatch::Consumed => {}
                        super::native_text::NativeTextDispatch::TraverseFocus { .. }
                        | super::native_text::NativeTextDispatch::Typed(_) => {
                            unreachable!("LogicDialog consumes field listeners and traversal")
                        }
                    }
                }
            }
            LogicDialogAction::TextError(error) => return Err(error.into()),
        }
        Ok(())
    }

    fn handle_native_canvas_command(
        &mut self,
        command: CanvasEditAction,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            CanvasEditAction::Save { close } => {
                if close {
                    self.ui.canvas.begin_hidden();
                }
                // CanvasEditDialog.save explicitly checks canvas.isValid().
                // Logic and light callbacks do not share this restriction.
                if self.ui.canvas.valid(&self.logic.world, &self.logic.units) {
                    if let Some(configuration) = self
                        .ui
                        .canvas
                        .pending_configuration_ref(&self.logic.world, &self.logic.units)
                    {
                        self.submit_tile_configuration(
                            self.ui.canvas.target().clone(),
                            configuration,
                        )?;
                    }
                }
                // hidden(save; dispose) only disposes after save returns.
                self.ui.canvas.saved(close);
            }
            CanvasEditAction::Import | CanvasEditAction::Export => {
                let import = command == CanvasEditAction::Import;
                let request = if import {
                    CanvasEditDialog::import_request(&self.ui.bundle)?
                } else {
                    CanvasEditDialog::export_request(&self.ui.bundle)?
                };
                self.queue_native_canvas_file(
                    request,
                    CanvasFileRequest {
                        import,
                        session: self.ui.canvas.file_session(),
                    },
                )?;
            }
        }
        Ok(())
    }

    pub(super) fn complete_native_canvas_file(
        &mut self,
        purpose: CanvasFileRequest,
        files: Vec<PathBuf>,
    ) -> Result<(), Box<dyn Error>> {
        if purpose.import {
            let result = (|| -> Result<(), Box<dyn Error>> {
                let image = image::open(&files[0])?.into_rgba8();
                purpose.session.import_pixmap(CanvasPixmap {
                    width: image.width() as i32,
                    height: image.height() as i32,
                    rgba: image.into_raw(),
                })?;
                Ok(())
            })();
            if let Err(error) = result {
                return Err(format!(
                    "{}\n{error}",
                    self.ui.bundle.get("editor.errorload").unwrap()
                )
                .into());
            }
        } else {
            let pixmap = purpose.session.pixmap()?;
            image::save_buffer_with_format(
                &files[0],
                &pixmap.rgba,
                pixmap.width as u32,
                pixmap.height as u32,
                image::ColorType::Rgba8,
                image::ImageFormat::Png,
            )?;
        }
        Ok(())
    }
}
