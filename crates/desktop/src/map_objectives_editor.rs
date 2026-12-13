// Source: core/src/mindustry/editor/MapInfoDialog.java
// Source: core/src/mindustry/editor/MapObjectivesDialog.java
use super::Application;
use mindustry::editor::map_objectives_dialog::MapObjectivesCommand;
use std::{error::Error, io};

impl Application {
    pub(super) fn show_map_objectives(&mut self)->io::Result<()> {
        self.ui.editor.objectives.show(&self.logic.state.rules.borrow().objectives);
        self.ui.editor.objectives.sync_pointer(self.input.pointer);
        self.ui.editor.objectives.set_mobile(self.ui.menu.platform.mobile);
        self.ui.editor.objectives.fields.logic_localization=self.ui.settings.settings.get_bool("logiclocalization");
        Ok(())
    }
    pub(super) fn handle_map_objectives(&mut self,command:MapObjectivesCommand)->Result<Option<mindustry::ui::UiAction>,Box<dyn Error>> {
        match command {
            MapObjectivesCommand::Closed=>{
                self.ui.editor.objectives.commit_hidden();
                self.ui.editor.sync_view_pointer(self.input.pointer, &self.logic.world);
                self.ui.editor.saved=false;
            }
            MapObjectivesCommand::ReadMenuClipboard => {
                let text = self.clipboard_text()?;
                self.ui.editor.objectives.set_clipboard_available(text.as_deref());
            }
            MapObjectivesCommand::Copy(text)=>{self.ui.show_info_fade("@copied");self.copy_text(&text)?;}
            MapObjectivesCommand::CopyOne(text)=>{self.copy_text(&text)?;}
            MapObjectivesCommand::PasteAll=>{
                let text=self.clipboard_text()?;
                let result=match text {
                    Some(text)=>self.ui.editor.objectives.receive_clipboard_all(&text,&self.content, &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal }),
                    None=>Err(io::Error::new(io::ErrorKind::InvalidData,"Clipboard is empty")),
                };
                if let Err(error)=result {
                    eprintln!("[MapObjectives] {error}");
                    self.ui.show_error_message(self.ui.bundle.resolve("@waves.invalid").to_owned());
                }
            }
            MapObjectivesCommand::PasteOne=>{
                if let Some(text)=self.clipboard_text()? {
                    // MapObjectivesDialog.doInput ignores single-object serialization failures.
                    // Clipboard access remains outside that original exception boundary.
                    let _ = self.ui.editor.objectives.receive_clipboard_one(&text,&self.content, &mindustry::io::json_io::JsonReadContext { building: &|position| self.logic.world.current_build_ref(position), marker_textures: mindustry::graphics::objective_marker_renderer::MarkerReadTextures::Client(&self.native.as_ref().unwrap().renderer), unit_internal: &|reference| self.logic.units.resolve_unit_type(reference).internal });
                }
            }
            MapObjectivesCommand::EditLogic(code)=>{
                if let Err(error)=self.ui.logic_dialog.show(&code,true) {
                    // LogicDialog.show already runs the original parse-error/empty-canvas branch.
                    eprintln!("[LogicDialog] {error}");
                }
                self.ui.logic_dialog.in_editor=true;
                self.ui.logic_dialog.set_pointer(self.input.pointer);
            }
            MapObjectivesCommand::Text(command)=>{return Ok(Some(mindustry::ui::UiAction::TextFieldCommand(command)));}
        }
        mindustry::game::map_objectives::collect_map_objectives();
        Ok(None)
    }
}
