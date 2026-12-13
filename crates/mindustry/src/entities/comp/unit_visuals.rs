// Source: core/src/mindustry/entities/comp/UnitComp.java (inFogTo)
// Source: core/src/mindustry/entities/Effect.java (shake)
use crate::{
    arc::math::{Vec2, geom::Geometry},
    core::runtime_context::{RuntimeServices, UnitFrameContext},
    entities::{Unit, effect::Effect},
};

impl Unit {
    /// The caller is in the original non-headless visual branch.
    pub(crate) fn in_fog_to_player(&self, frame: &UnitFrameContext<'_, '_>) -> bool {
        let viewer = frame.players.player(frame.services.local_player_id.unwrap()).team;
        if self.team == viewer || !frame.state.rules.borrow().fog {
            return false;
        }
        let visible = |x, y| {
            frame.fog.is_visible(
                Some(viewer), x, y, &frame.state.rules.borrow(), frame.state.is_campaign(),
            )
        };
        if self.hit_size <= 16.0 {
            !visible(self.x, self.y)
        } else {
            let distance = self.hit_size / 2.0;
            !Geometry::D8.into_iter().any(|offset| {
                visible(
                    self.x + offset.x as f32 * distance,
                    self.y + offset.y as f32 * distance,
                )
            })
        }
    }
}

impl RuntimeServices<'_> {
    /// Effect.shake acts on the same renderer allocation as Renderer.update.
    pub fn shake_at(&self, intensity: f32, duration: f32, x: f32, y: f32) {
        let Some(camera) = self.effect_viewport else {
            return;
        };
        let shake = Effect::shake(intensity, duration, x, y, Vec2::new(camera.x, camera.y));
        if !self.headless {
            self.cutscene.as_ref().unwrap().shake(shake.intensity, shake.duration);
        }
    }
}
