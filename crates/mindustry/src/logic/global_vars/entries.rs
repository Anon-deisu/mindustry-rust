// Source: core/src/mindustry/logic/GlobalVars.java
use std::{cell::RefCell, rc::Rc};

#[derive(Clone, Debug, Default)]
pub struct VarEntry {
    pub name: Option<String>,
    pub description: Option<String>,
    pub icon: Option<String>,
    pub privileged: bool,
}

pub type VarEntryRef = Rc<RefCell<VarEntry>>;
pub type VarEntriesRef = Rc<RefCell<Vec<Option<VarEntryRef>>>>;

impl super::GlobalVars {
    pub fn get_entries(&self) -> VarEntriesRef {
        self.var_entries.clone()
    }

    pub fn put_entry_only(&mut self, name: &str) {
        self.var_entries
            .borrow_mut()
            .push(Some(Rc::new(RefCell::new(VarEntry {
                name: Some(name.to_owned()),
                description: Some(String::new()),
                icon: Some(String::new()),
                privileged: false,
            }))));
    }
}
