// Source: core/src/mindustry/ui/dialogs/SaveDialog.java
use super::load_dialog::{LoadDialog, SaveDialogKind};

/// SaveDialog overrides the original LoadDialog's main-slot action and bottom new-save button.
pub struct SaveDialog {
    pub dialog: LoadDialog,
}
impl Default for SaveDialog {
    fn default() -> Self {
        Self {
            dialog: LoadDialog::new(SaveDialogKind::Save),
        }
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
