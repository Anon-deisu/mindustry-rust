// Source: core/src/mindustry/editor/OperationStack.java
use super::{DrawOperation, EditorOperationTarget};

/// Bounded undo history. `index` is the negative count of undone entries.
#[derive(Debug, Default)]
pub struct OperationStack {
    stack: Vec<DrawOperation>,
    index: isize,
}

impl OperationStack {
    pub const MAX_SIZE: usize = 30;

    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&mut self) {
        self.stack.clear();
        self.index = 0;
    }

    pub fn add(&mut self, action: DrawOperation) {
        self.stack
            .truncate((self.stack.len() as isize + self.index) as usize);
        self.index = 0;
        self.stack.push(action);
        if self.stack.len() > Self::MAX_SIZE {
            self.stack.remove(0);
        }
    }

    pub fn can_undo(&self) -> bool {
        self.stack.len() as isize - 1 + self.index >= 0
    }
    pub fn can_redo(&self) -> bool {
        !(self.index > -1 || self.stack.len() as isize + self.index < 0)
    }

    pub fn undo(&mut self, target: &mut impl EditorOperationTarget) -> std::io::Result<()> {
        if !self.can_undo() {
            return Ok(());
        }
        let position = (self.stack.len() as isize - 1 + self.index) as usize;
        self.stack[position].undo(target)?;
        self.index -= 1;
        Ok(())
    }

    pub fn redo(&mut self, target: &mut impl EditorOperationTarget) -> std::io::Result<()> {
        if !self.can_redo() {
            return Ok(());
        }
        self.index += 1;
        let position = (self.stack.len() as isize - 1 + self.index) as usize;
        self.stack[position].redo(target)?;
        Ok(())
    }
}
