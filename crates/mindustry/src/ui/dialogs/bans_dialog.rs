// Source: core/src/mindustry/ui/dialogs/BansDialog.java
use super::admins_dialog::{AdministrationCommand, AdminsDialog};
use crate::{
    graphics::draw::DrawList,
    net::administration::Administration,
    ui::{Bundle, Styles, UiInput},
};

pub struct BansDialog {
    pub shown: bool,
    list: AdminsDialog,
}
impl Default for BansDialog {
    fn default() -> Self {
        let mut list = AdminsDialog::default();
        list.banned = true;
        Self { shown: false, list }
    }
}
impl BansDialog {
    pub fn show(&mut self) {
        self.list.show();
        self.shown = true;
    }
    pub fn sync(&mut self, admins: &Administration) {
        self.list.sync(admins);
    }
    pub fn operation_completed(&mut self, admins: &Administration) {
        self.list.operation_completed(admins);
    }
    pub fn operation_failed(&mut self, message: String) {
        self.list.operation_failed(message);
    }
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.list.resize(width, height, scale);
    }
    pub fn input(&mut self, event: UiInput, bundle: &Bundle) -> Vec<AdministrationCommand> {
        let commands = self.list.input(event, bundle);
        self.shown = self.list.shown;
        commands
    }
    pub fn draw(&self, list: &mut DrawList, bundle: &Bundle, styles: &Styles) {
        self.list.draw(list, bundle, styles);
    }
}
