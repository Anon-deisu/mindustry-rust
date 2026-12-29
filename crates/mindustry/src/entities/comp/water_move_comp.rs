// Source: core/src/mindustry/entities/comp/WaterMoveComp.java
// Source: core/src/mindustry/entities/comp/WaterCrawlComp.java
use super::{underwater_move_comp::UnderwaterMoveComp, unit_comp::Unit};
use crate::{
    arc::{
        graphics::Color,
        math::{Angles, Mathf},
    },
    content::Blocks,
    core::World,
    graphics::{DrawList, Layer, Trail},
    type_::UnitType,
};

#[derive(Debug)]
pub struct WaterMoveComp {
    pub underwater: Option<UnderwaterMoveComp>,
    pub tleft: Trail,
    pub tright: Trail,
    pub trail_color: Color,
}

impl WaterMoveComp {
    pub fn new(mut water_map_color: Color) -> Self {
        water_map_color.mul(1.5);
        Self {
            underwater: None,
            tleft: Trail::new(1),
            tright: Trail::new(1),
            trail_color: water_map_color,
        }
    }

    pub fn add(&mut self) {
        self.tleft.clear();
        self.tright.clear();
    }

    pub fn update(&mut self, unit: &Unit, def: &UnitType, world: &World, delta: f32) {
        let flying = unit.is_flying();
        for (trail, sign) in [(&mut self.tleft, -1.0), (&mut self.tright, 1.0)] {
            trail.length = def.trail_length;
            let x = Angles::trnsx_xy(
                unit.rotation - 90.0,
                def.wave_trail_x * sign,
                def.wave_trail_y,
            ) + unit.x;
            let y = Angles::trnsy_xy(
                unit.rotation - 90.0,
                def.wave_trail_x * sign,
                def.wave_trail_y,
            ) + unit.y;
            let floor_ref = world.floor_world(x, y);
            let width = if world.floor(&floor_ref).unwrap().is_liquid && !flying {
                1.0
            } else {
                0.0
            };
            trail.update_width(x, y, width, delta);
        }
    }

    pub fn draw(
        &mut self,
        unit: &Unit,
        def: &UnitType,
        world: &World,
        draw: &mut DrawList,
        delta: f32,
    ) {
        let z = draw.z;
        draw.z = Layer::DEBRIS;
        let floor_ref = world.floor_world(unit.x, unit.y);
        let floor_color = world.resolve_block(&floor_ref).map_color;
        let mut color = if floor_color == Color::BLACK {
            world.block(Blocks::WATER).map_color
        } else {
            floor_color
        };
        color.mul(1.5);
        self.trail_color.lerp(color, Mathf::clamp(delta * 0.04));
        self.tleft.draw(draw, self.trail_color, def.trail_scl);
        self.tright.draw(draw, self.trail_color, def.trail_scl);
        draw.z = z;
    }

    pub fn floor_speed_multiplier(unit: &Unit, world: &World) -> f32 {
        let floor = if unit.is_flying() {
            world.block_ref(Blocks::AIR)
        } else {
            unit.floor_on(world)
        };
        (if world.floor(&floor).unwrap().shallow {
            1.0
        } else {
            1.3
        }) * unit.speed_multiplier
    }
}

impl Unit {
    pub fn on_liquid(&self, world: &World) -> bool {
        self.tile_on(world)
            .is_some_and(|tile| world.floor(&tile.floor).unwrap().is_liquid)
    }
}
