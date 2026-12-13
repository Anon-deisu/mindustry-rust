// Source: core/src/mindustry/entities/comp/TimedComp.java
#[derive(Clone, Copy, Debug, Default)]
pub struct TimedComp {
    pub time: f32,
    pub lifetime: f32,
}
impl TimedComp {
    /// True schedules removal after all other components have updated (priority 100).
    #[must_use]
    pub fn update(&mut self, delta: f32) -> bool {
        self.time = crate::arc::math::Mathf::min(self.time + delta, self.lifetime);
        self.time >= self.lifetime
    }
    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
}
