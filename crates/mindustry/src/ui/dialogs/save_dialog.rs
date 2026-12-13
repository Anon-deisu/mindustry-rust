// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
use super::load_dialog::{LoadDialog, SaveDialogCommand, SaveDialogKind};

/// SaveDialog overrides the original LoadDialog's main-slot action and bottom new-save button.
pub struct SaveDialog {
    pub dialog: LoadDialog,
    setup_posts: u8,
}
impl Default for SaveDialog {
    fn default() -> Self {
        Self {
            dialog: LoadDialog::new(SaveDialogKind::Save),
            setup_posts: 0,
        }
    }
}
impl SaveDialog {
    pub fn completed(&mut self, command: &SaveDialogCommand) {
        self.dialog.completed(command);
        if matches!(command, SaveDialogCommand::Add(_)) {
            // SaveDialog.addSetup posts setup through two application queues.
            self.setup_posts = 2;
        }
    }
    pub fn update(&mut self, is_menu: bool) -> Vec<SaveDialogCommand> {
        if is_menu && self.shown {
            self.shown = false;
        }
        if self.setup_posts != 0 {
            self.setup_posts -= 1;
            if self.setup_posts == 0 {
                self.dialog.setup();
            }
        }
        self.dialog.update(is_menu)
    }
}
impl std::ops::Deref for SaveDialog {
    type Target = LoadDialog;
    fn deref(&self) -> &LoadDialog {
        &self.dialog
    }
}
impl std::ops::DerefMut for SaveDialog {
    fn deref_mut(&mut self) -> &mut LoadDialog {
        &mut self.dialog
    }
}
