// Source: Arc/arc-core/src/arc/scene/actions/ColorAction.java
// Source: Arc/arc-core/src/arc/scene/actions/Actions.java (color)
// Original author: Nathan Sweet.
use super::TemporalAction;
use crate::arc::{graphics::Color, math::Interp};

#[derive(Clone, Debug)]
pub struct ColorAction {
    pub timing: TemporalAction,
    start: Option<Color>,
    pub end: Color,
}

impl ColorAction {
    pub fn new(end: Color, duration: f32, interpolation: Interp) -> Self {
        Self {
            timing: TemporalAction::new(duration, interpolation),
            start: None,
            end,
        }
    }

    /// Capture the target's current color when the action first runs, not
    /// when it is queued behind another action.
    pub fn act(&mut self, delta: f32, target: &mut Color) -> bool {
        self.timing.act(delta, |percent| {
            let start = *self.start.get_or_insert(*target);
            *target = start;
            target.lerp(self.end, percent);
        })
    }

    pub fn restart(&mut self) {
        self.timing.restart();
        self.start = None;
    }

    pub fn reset(&mut self) {
        self.timing.reset();
        self.start = None;
    }
}
