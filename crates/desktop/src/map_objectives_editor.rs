// Source: core/src/mindustry/editor/MapInfoDialog.java
// Source: core/src/mindustry/editor/MapObjectivesDialog.java
use super::Application;
use mindustry::editor::map_objectives_dialog::MapObjectivesCommand;
use std::{error::Error, io};

impl Application {
    pub(super) fn show_map_objectives(&mut self) -> io::Result<()> {
        self.ui
            .editor
            .objectives
            .set_mobile(self.ui.menu.platform.mobile);
        self.ui
            .editor
            .objectives
            .show(&self.logic.state.rules.objectives);
        self.ui.editor.objectives.fields.logic_localization =
            self.ui.settings.settings.get_bool("logiclocalization");
        Ok(())
    }
    pub(super) fn handle_map_objectives(
        &mut self,
        command: MapObjectivesCommand,
    ) -> Result<(), Box<dyn Error>> {
        match command {
            MapObjectivesCommand::Closed => {
                self.ui.editor.objectives.commit_hidden();
                self.ui.editor.saved = false;
            }
            MapObjectivesCommand::Copy(text) => {
                self.copy_text(&text)?;
                self.ui.show_info_fade("@copied");
            }
            MapObjectivesCommand::PasteAll => {
                let text = self.clipboard_text()?;
                let result = match text {
                    Some(text) => self
                        .ui
                        .editor
                        .objectives
                        .receive_clipboard_all(&text, &self.content, &self.logic.world),
                    None => Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "Clipboard is empty",
                    )),
                };
                if let Err(error) = result {
                    crate::native_log::error!("[MapObjectives] {error}");
                    self.ui
                        .show_error_message(self.ui.bundle.resolve("@waves.invalid").to_owned());
                }
            }
            MapObjectivesCommand::PasteOne => {
                if let Some(text) = self.clipboard_text()? {
                    self.ui
                        .editor
                        .objectives
                        .receive_clipboard_one(&text, &self.content, &self.logic.world)?;
                }
            }
            MapObjectivesCommand::EditLogic(code) => {
                if let Err(error) = self.ui.logic_dialog.show_script(
                    &code,
                    true,
                    &self.logic.world.processors.globals,
                ) {
                    // LogicDialog.show already runs the original parse-error/empty-canvas branch.
                    crate::native_log::error!("[LogicDialog] {error}");
                }
                self.ui.logic_dialog.in_editor = true;
                self.refresh_logic_clipboard()?;
            }
            MapObjectivesCommand::Text(_) => {
                unreachable!("native text commands route through the field dispatcher")
            }
        }
        mindustry::game::map_objectives::collect_map_objectives();
        Ok(())
    }
}
