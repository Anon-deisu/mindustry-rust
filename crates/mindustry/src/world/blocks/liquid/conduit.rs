// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
use super::LiquidWorldView;

use crate::ContentId;

pub const ROTATE_PAD: f32 = 6.0;
// Block.timerDump is allocated first; Conduit.timerFlow is final and does not
// move when a mod subsequently changes the public timers capacity.
pub const TIMER_FLOW: usize = 1;
pub const ROTATE_OFFSETS: [[f32; 2]; 4] =
    [[0.75, 0.75], [-0.75, 0.75], [-0.75, -0.75], [0.75, -0.75]];

#[derive(Debug, Clone, Copy)]
pub struct Conduit {
    pub pad_corners: bool,
    pub leaks: bool,
    pub bottom_color: crate::arc::graphics::Color,
    pub junction_replacement: Option<ContentId>,
    pub bridge_replacement: Option<ContentId>,
    pub rot_bridge_replacement: Option<ContentId>,
}
impl Default for Conduit {
    fn default() -> Self {
        Self {
            pad_corners: true,
            leaks: true,
            bottom_color: crate::arc::graphics::Color::rgba8888(0x565656ff),
            junction_replacement: None,
            bridge_replacement: None,
            rot_bridge_replacement: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ConduitBuild {
    pub smooth_liquid: f32,
    pub blend_bits: i32,
    pub x_scale: i32,
    pub y_scale: i32,
    pub blending: i32,
    pub capped: bool,
    pub back_capped: bool,
}
impl Default for ConduitBuild {
    fn default() -> Self {
        Self {
            smooth_liquid: 0.0,
            blend_bits: 0,
            x_scale: 1,
            y_scale: 1,
            blending: 0,
            capped: false,
            back_capped: false,
        }
    }
}

impl ConduitBuild {
    pub fn accept_liquid<K: Copy + Eq>(
        &self,
        world: &impl LiquidWorldView<K>,
        position: K,
        source: K,
        liquid: ContentId,
    ) -> bool {
        let b = world.building(position);
        let liquids = b.liquids.as_ref().unwrap();
        (liquids.current() == liquid || liquids.current_amount() < 0.2)
            && (source == position
                || (world.relative_direction(source, position) + 2) % 4 != b.rotation)
    }

    pub fn apply_proximity(
        &mut self,
        bits: [i32; 5],
        front_connected: bool,
        back_connected: bool,
    ) {
        self.blend_bits = bits[0];
        self.x_scale = bits[1];
        self.y_scale = bits[2];
        self.blending = bits[4];
        self.capped = !front_connected;
        self.back_capped = self.blend_bits == 0 && !back_connected;
    }

    pub fn corner_offset(&self, rotation: i32, pad_corners: bool) -> [f32; 2] {
        if self.blend_bits == 1 && pad_corners {
            ROTATE_OFFSETS[((rotation + if self.y_scale == -1 { 3 } else { 0 }) % 4) as usize]
        } else {
            [0.0, 0.0]
        }
    }
}
