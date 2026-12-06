// Source: core/src/mindustry/ui/fragments/FadeInFragment.java
use crate::{
    arc::graphics::Color,
    graphics::{Layer, draw::DrawList},
};

/// The one startup root element. Its source Touchable.disabled means this
/// fragment never participates in pointer capture or keyboard focus.
#[derive(Default)]
pub struct FadeInFragment {
    time: f32,
    removed: bool,
}

impl FadeInFragment {
    /// Scene.act runs this once per UI frame, including while the game is
    /// paused. Source progress is frame-counted, not scaled by elapsed delta.
    pub fn act(&mut self) {
        if !self.removed {
            self.time += 1.0 / 40.0;
            if self.time > 1.0 {
                self.removed = true;
            }
        }
    }

    pub fn draw(&self, list: &mut DrawList, viewport: [f32; 2]) {
        if self.removed {
            return;
        }
        let mut overlay = DrawList::default();
        overlay.z = Layer::MAX + 99.5;
        overlay.color = Color::new(0.0, 0.0, 0.0, (1.0 - self.time).clamp(0.0, 1.0));
        overlay.rect(0.0, 0.0, viewport[0], viewport[1]);
        list.commands.append(&mut overlay.commands);
    }
}
