// Source: core/src/mindustry/game/Rules.java
// Source: arc-core/src/arc/struct/{ObjectSet,ObjectMap}.java
//! Shared bodies and short-borrow source iterator cursors.
pub use super::rules_map::{RuleMap, RuleMapBody, RuleMapCursor, RuleMapCursorRef};
pub use super::rules_set::{RuleSet, RuleSetBody};
use std::{cell::RefCell, rc::Rc};

#[derive(Debug)]
pub struct RuleCursor {
    pub current_index: isize,
    pub next_index: isize,
    pub has_next: bool,
    pub valid: bool,
}
impl Default for RuleCursor {
    fn default() -> Self {
        Self { current_index: -1, next_index: -1, has_next: false, valid: true }
    }
}
pub type RuleCursorRef = Rc<RefCell<RuleCursor>>;

impl crate::arc::structs::object_set::JavaHash for str {
    fn java_hash_code(&self) -> i32 {
        self.encode_utf16().fold(0_i32, |hash, code| hash.wrapping_mul(31).wrapping_add(code as i32))
    }
}
impl crate::arc::structs::object_set::JavaHash for String {
    fn java_hash_code(&self) -> i32 {
        crate::arc::structs::object_set::JavaHash::java_hash_code(self.as_str())
    }
}
