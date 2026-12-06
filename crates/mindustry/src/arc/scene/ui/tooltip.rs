// Source: Arc/arc-core/src/arc/scene/ui/Tooltip.java (7445105cd2)
//! A listener identity owned by its target actor, not by the hovered content ID.
use std::{cell::{Cell, Ref, RefCell}, rc::Rc};
use crate::{ui::{element::Bounds, styles::Drawable}, graphics::draw::FontKind};

#[derive(Clone)]
pub struct TooltipStyle {
    pub background: Drawable,
    pub font: FontKind,
    pub margin: f32,
}

pub(super) struct TooltipData {
    pub text: RefCell<String>,
    pub style: Option<TooltipStyle>,
    pub instant: Cell<bool>,
    pub always: Cell<bool>,
    pub allow_mobile: Cell<bool>,
    pub attached: Cell<bool>,
}

#[derive(Clone)]
pub struct Tooltip(pub(super) Rc<TooltipData>);

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self(Rc::new(TooltipData {
            text: RefCell::new(text.into()), style: None, instant: Cell::new(true),
            always: Cell::new(false), allow_mobile: Cell::new(false),
            attached: Cell::new(true),
        }))
    }
    pub fn styled(text: impl Into<String>, style: TooltipStyle) -> Self {
        Self(Rc::new(TooltipData {
            text: RefCell::new(text.into()), style: Some(style), instant: Cell::new(true),
            always: Cell::new(false), allow_mobile: Cell::new(false), attached: Cell::new(true),
        }))
    }
    pub fn set_text(&self, text: impl Into<String>) { *self.0.text.borrow_mut() = text.into(); }
    pub fn set_instant(&self, instant: bool) { self.0.instant.set(instant); }
    pub fn set_always(&self, always: bool) { self.0.always.set(always); }
    pub fn set_allow_mobile(&self, mobile: bool) { self.0.allow_mobile.set(mobile); }
    /// The actor's scene attachment, independent of its visibility and of
    /// external handles retaining this listener after its parent is removed.
    pub fn set_attached(&self, attached: bool) { self.0.attached.set(attached); }
    pub fn text(&self) -> Ref<'_, str> { Ref::map(self.0.text.borrow(), String::as_str) }
    pub fn same_listener(&self, other: &Self) -> bool { Rc::ptr_eq(&self.0, &other.0) }
}

/// Scene-space geometry of the actual listener actor, published by its layout.
/// Children of a Stack share this listener: crossing image/amount descendants
/// therefore does not manufacture an exit/enter pair.
#[derive(Clone)]
pub struct TooltipTarget {
    pub tooltip: Tooltip,
    pub bounds: Bounds,
}
