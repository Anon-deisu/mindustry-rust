// Source: core/src/mindustry/world/blocks/liquid/Conduit.java
use super::LiquidWorldView;

use super::LiquidWorld;
use crate::{ContentId, TilePosition};

pub const ROTATE_PAD: f32 = 6.0;
pub const ROTATE_OFFSETS: [[f32; 2]; 4] =
    [[0.75, 0.75], [-0.75, 0.75], [-0.75, -0.75], [0.75, -0.75]];

#[derive(Debug, Clone, Copy)]
pub struct Conduit {
    pub pad_corners: bool,
    pub leaks: bool,
    pub bottom_color: crate::arc::graphics::Color,
}
impl Default for Conduit {
    fn default() -> Self {
        Self {
            pad_corners: true,
            leaks: true,
            bottom_color: crate::arc::graphics::Color::rgba8888(0x565656ff),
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

    /// Returns whether the building remains awake after its flow update.
    pub fn update(
        &mut self,
        block: &Conduit,
        world: &mut impl LiquidWorld,
        position: TilePosition,
        delta: f32,
    ) -> bool {
        let b = world.building(position);
        let liquids = b.liquids.as_ref().unwrap();
        let amount = liquids.current_amount();
        let current = liquids.current();
        let fraction = amount / world.block(b.block).liquid_capacity;
        self.smooth_liquid += (fraction - self.smooth_liquid) * (0.05 * delta).clamp(0.0, 1.0);
        if amount > 0.0001 && world.flow_timer(position, 1.0) {
            world.move_liquid_forward(position, block.leaks, current);
            true
        } else {
            false
        }
    }

    pub fn on_proximity_update(
        &mut self,
        world: &impl LiquidWorld,
        position: TilePosition,
        bits: [i32; 5],
    ) {
        self.blend_bits = bits[0];
        self.x_scale = bits[1];
        self.y_scale = bits[2];
        self.blending = bits[4];
        let b = world.building(position);
        let accepts = |id: TilePosition| {
            world.building(id).team == b.team && world.block(world.building(id).block).has_liquids
        };
        self.capped = !world.nearby(position, b.rotation).is_some_and(accepts);
        self.back_capped = self.blend_bits == 0
            && !world
                .nearby(position, (b.rotation + 2) % 4)
                .is_some_and(accepts);
    }

    pub fn corner_offset(&self, rotation: i32, pad_corners: bool) -> [f32; 2] {
        if self.blend_bits == 1 && pad_corners {
            ROTATE_OFFSETS[((rotation + if self.y_scale == -1 { 3 } else { 0 }) % 4) as usize]
        } else {
            [0.0, 0.0]
        }
    }
}
