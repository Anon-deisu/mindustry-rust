// Source: Arc/arc-core/src/arc/scene/actions/TemporalAction.java
// Original author: Nathan Sweet.
use crate::arc::math::Interp;

#[derive(Clone, Debug)]
pub struct TemporalAction {
    pub duration: f32,
    pub time: f32,
    pub interpolation: Interp,
    pub reverse: bool,
    complete: bool,
}

impl TemporalAction {
    pub fn new(duration: f32, interpolation: Interp) -> Self {
        Self {
            duration,
            time: 0.0,
            interpolation,
            reverse: false,
            complete: false,
        }
    }

    pub fn act(&mut self, delta: f32, update: impl FnOnce(f32)) -> bool {
        if self.complete {
            return true;
        }
        self.time += delta;
        self.complete = self.time >= self.duration;
        let percent = if self.complete {
            1.0
        } else {
            self.interpolation.apply(self.time / self.duration)
        };
        update(if self.reverse { 1.0 - percent } else { percent });
        self.complete
    }

    pub fn finish(&mut self) {
        self.time = self.duration;
    }

    pub fn restart(&mut self) {
        self.time = 0.0;
        self.complete = false;
    }

    pub fn reset(&mut self) {
        self.restart();
        self.interpolation = Interp::LINEAR;
        self.reverse = false;
    }
}
