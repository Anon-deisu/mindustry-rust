// Source: Arc/arc-core/src/arc/scene/ui/Tooltip.java (7445105cd2)
//! A listener identity owned by its target actor, not by the hovered content ID.
use crate::{
    graphics::draw::FontKind,
    ui::{element::Bounds, styles::Drawable},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

pub(super) struct LabelStyle {
    pub font: FontKind,
    pub background: Option<Drawable>,
    pub margin: f32,
}

pub(super) struct TooltipData {
    pub text: RefCell<String>,
    pub label: Option<LabelStyle>,
    pub instant: Cell<bool>,
    pub always: Cell<bool>,
    pub allow_mobile: Cell<bool>,
    pub attached: Cell<bool>,
    /// A custom setContainerPosition override can anchor the tooltip's top
    /// left to the actor's stage-space bottom left, independently of hit clipping.
    pub below_actor: Cell<Option<Bounds>>,
}

#[derive(Clone)]
pub struct Tooltip(pub(super) Rc<TooltipData>);

impl Tooltip {
    pub fn new(text: impl Into<String>) -> Self {
        Self::create(text.into(), None)
    }
    /// A listener constructed with a table builder instead of Tooltip.textProvider.
    pub fn label(
        text: impl Into<String>,
        font: FontKind,
        background: Option<Drawable>,
        margin: f32,
    ) -> Self {
        Self::create(text.into(), Some(LabelStyle { font, background, margin }))
    }
    fn create(text: String, label: Option<LabelStyle>) -> Self {
        Self(Rc::new(TooltipData {
            text: RefCell::new(text),
            label,
            instant: Cell::new(true),
            always: Cell::new(false),
            allow_mobile: Cell::new(false),
            attached: Cell::new(true),
            below_actor: Cell::new(None),
        }))
    }
    pub fn set_instant(&self, instant: bool) {
        self.0.instant.set(instant);
    }
    pub fn set_always(&self, always: bool) {
        self.0.always.set(always);
    }
    pub fn set_allow_mobile(&self, mobile: bool) {
        self.0.allow_mobile.set(mobile);
    }
    pub fn set_below_actor(&self, actor: Bounds) {
        self.0.below_actor.set(Some(actor));
    }
    /// The actor's scene attachment, independent of its visibility and of
    /// external handles retaining this listener after its parent is removed.
    pub fn set_attached(&self, attached: bool) {
        self.0.attached.set(attached);
    }
    pub fn text(&self) -> String {
        self.0.text.borrow().clone()
    }
    /// Update a provider-backed label without replacing its actor/listener.
    pub fn set_text(&self, text: impl Into<String>) {
        *self.0.text.borrow_mut() = text.into();
    }
    pub fn same_listener(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// Scene-space geometry of the actual listener actor, published by its layout.
/// Children of a Stack share this listener: crossing image/amount descendants
/// therefore does not manufacture an exit/enter pair.
#[derive(Clone)]
pub struct TooltipTarget {
    pub tooltip: Tooltip,
    pub bounds: Bounds,
}
