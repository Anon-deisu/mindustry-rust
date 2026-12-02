// Source: core/src/mindustry/graphics/Lod.java
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lod {
    pub disable: bool,
    pub l1: bool,
    pub alpha1: f32,
    pub l2: bool,
    pub alpha2: f32,
}

impl Default for Lod {
    fn default() -> Self {
        Self {
            disable: false,
            l1: true,
            alpha1: 1.0,
            l2: true,
            alpha2: 1.0,
        }
    }
}

impl Lod {
    pub const THRESHOLD1: f32 = 1.4;
    pub const THRESHOLD2: f32 = 0.8;
    pub const FADE: f32 = 0.2;
    pub fn update(&mut self, screen_width: f32, camera_width: f32) {
        if self.disable {
            self.l1 = true;
            self.l2 = true;
            self.alpha1 = 1.0;
            self.alpha2 = 1.0;
            return;
        }
        let scale = screen_width / camera_width;
        self.alpha1 = ((scale - Self::THRESHOLD1) / Self::FADE).clamp(0.0, 1.0);
        self.alpha2 = ((scale - Self::THRESHOLD2) / Self::FADE).clamp(0.0, 1.0);
        self.l1 = self.alpha1 >= 1.0 / 255.0;
        self.l2 = self.alpha2 >= 1.0 / 255.0;
    }
}
