// Source: core/src/mindustry/world/blocks/production/BeamDrill.java
use super::{BuildingLease, ProductionContext, approach, lerp_delta, read_f32};
use crate::{
    ContentId, TilePosition,
    core::World,
    world::{
        Block, Building, Tile,
        meta::{BlockFlag, env},
    },
};
use std::{
    collections::BTreeMap,
    io::{Read, Write},
};

#[derive(Clone)]
pub struct BeamDrill {
    pub block: Block,
    pub drill_time: f32,
    pub range: i32,
    pub tier: i32,
    pub laser_width: f32,
    pub optional_boost_intensity: f32,
    pub drill_multipliers: BTreeMap<ContentId, f32>,
    pub blocked_items: Vec<ContentId>,
    pub glow_intensity: f32,
    pub pulse_intensity: f32,
    pub glow_scl: f32,
    pub sparks: i32,
    pub spark_range: f32,
    pub spark_life: f32,
    pub spark_recurrence: f32,
    pub spark_spread: f32,
    pub spark_size: f32,
    pub heat_pulse: f32,
    pub heat_pulse_scl: f32,
    pub spark_color: crate::arc::graphics::Color,
    pub glow_color: crate::arc::graphics::Color,
    pub boost_heat_color: crate::arc::graphics::Color,
    pub heat_color: crate::arc::graphics::Color,
}
impl BeamDrill {
    pub fn new(id: ContentId, name: impl Into<String>) -> Self {
        let mut block = Block::new(id, name);
        block.has_items = true;
        block.rotate = true;
        block.update = true;
        block.solid = true;
        block.draw_arrow = false;
        block.region_rotated1 = 1;
        block.ignore_line_rotation = true;
        block.ambient_sound_volume = 0.05;
        block.env_enabled |= env::SPACE;
        block.flags = vec![BlockFlag::Drill];
        Self {
            block,
            drill_time: 200.0,
            range: 5,
            tier: 1,
            laser_width: 0.65,
            optional_boost_intensity: 2.5,
            drill_multipliers: BTreeMap::new(),
            blocked_items: Vec::new(),
            glow_intensity: 0.2,
            pulse_intensity: 0.07,
            glow_scl: 3.0,
            sparks: 7,
            spark_range: 10.0,
            spark_life: 27.0,
            spark_recurrence: 4.0,
            spark_spread: 45.0,
            spark_size: 3.5,
            heat_pulse: 0.3,
            heat_pulse_scl: 7.0,
            spark_color: crate::arc::graphics::Color::rgba8888(0xfd9e81ff),
            glow_color: crate::arc::graphics::Color::WHITE,
            boost_heat_color: crate::arc::graphics::Color::new(
                135.0 / 255.0 * 0.87,
                206.0 / 255.0 * 0.87,
                235.0 / 255.0 * 0.87,
                1.0,
            ),
            heat_color: crate::arc::graphics::Color::new(1.0, 0.35, 0.35, 0.9),
        }
    }
    pub fn get_drill_time(&self, item: Option<ContentId>) -> f32 {
        let multiplier = match item.and_then(|item| self.drill_multipliers.get(&item)) {
            Some(multiplier) => *multiplier,
            None => 1.0,
        };
        self.drill_time / multiplier
    }
    pub fn nearby_side(&self, x: i32, y: i32, rotation: i32, index: i32) -> (i32, i32) {
        let corner_x = x - (self.block.size - 1) / 2;
        let corner_y = y - (self.block.size - 1) / 2;
        match rotation {
            0 => (corner_x + self.block.size, corner_y + index),
            1 => (corner_x + index, corner_y + self.block.size),
            2 => (corner_x - 1, corner_y + index),
            3 => (corner_x + index, corner_y - 1),
            _ => unreachable!(),
        }
    }
    pub fn scan(&self, world: &World, x: i32, y: i32, rotation: i32) -> BeamFacing {
        let lasers = (0..self.block.size)
            .map(|index| self.nearby_side(x, y, rotation, index))
            .collect::<Vec<_>>();
        self.scan_lasers(world, &lasers, rotation)
    }
    pub fn scan_lasers(&self, world: &World, lasers: &[(i32, i32)], rotation: i32) -> BeamFacing {
        let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][rotation as usize];
        let mut scan = BeamFacing {
            lasers: Vec::new(),
            facing: Vec::new(),
            last_item: None,
            facing_amount: 0,
        };
        let mut multiple = false;
        for &start in lasers {
            scan.lasers.push(start);
            let mut target = None;
            for distance in 0..self.range {
                if let Some(tile) = world.tile(start.0 + dx * distance, start.1 + dy * distance) {
                    if world.solid(tile.x as i32, tile.y as i32) {
                        if let Some(item) = wall_drop(world, tile) {
                            if world.items[item as usize].hardness <= self.tier
                                && !self.blocked_items.contains(&item)
                            {
                                scan.facing_amount += 1;
                                if scan.last_item.is_some() && scan.last_item != Some(item) {
                                    multiple = true;
                                }
                                scan.last_item = Some(item);
                                target = Some(BeamTarget {
                                    position: tile.pos(),
                                    item,
                                });
                            }
                        }
                        break;
                    }
                }
            }
            scan.facing.push(target);
        }
        if multiple {
            scan.last_item = None;
        }
        scan
    }
}
pub fn wall_drop(world: &World, tile: &Tile) -> Option<ContentId> {
    let block = world.block(tile.block);
    if !block.solid {
        return None;
    }
    block.item_drop.or_else(|| {
        let overlay = &world.floors[&tile.overlay];
        if overlay.wall_ore && !block.synthetic() {
            overlay.block.item_drop
        } else {
            None
        }
    })
}
#[derive(Clone, Copy)]
pub struct BeamTarget {
    pub position: TilePosition,
    pub item: ContentId,
}
#[derive(Clone, Default)]
pub struct BeamFacing {
    pub lasers: Vec<(i32, i32)>,
    pub facing: Vec<Option<BeamTarget>>,
    pub last_item: Option<ContentId>,
    pub facing_amount: i32,
}
#[derive(Default)]
pub struct BeamDrillState {
    pub facing: BeamFacing,
    pub time: f32,
    pub warmup: f32,
    pub boost_warmup: f32,
    pub last_drill_speed: f32,
}
pub struct BeamDrillBuild {
    pub base: BuildingLease,
    pub state: BeamDrillState,
}
impl BeamDrillBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            state: BeamDrillState::default(),
        }
    }
    pub fn should_consume(&self, block: &BeamDrill) -> bool {
        self.base.items.as_ref().unwrap().total() < block.block.item_capacity
            && self.state.facing.facing_amount > 0
            && self.base.enabled
    }
    pub fn update_tile(
        &mut self,
        block: &BeamDrill,
        delta: f32,
        facing: BeamFacing,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.state.warmup = approach(
            self.state.warmup,
            if self.base.efficiency > 0.0 { 1.0 } else { 0.0 },
            delta / 60.0,
        );
        self.state.facing = facing;
        let multiplier =
            1.0 + (block.optional_boost_intensity - 1.0) * self.base.optional_efficiency;
        let drill_time = block.get_drill_time(self.state.facing.last_item);
        self.state.boost_warmup = lerp_delta(
            self.state.boost_warmup,
            self.base.optional_efficiency,
            0.1,
            delta,
        );
        self.state.last_drill_speed =
            (self.state.facing.facing_amount as f32 * multiplier * self.base.time_scale)
                / drill_time
                * self.base.efficiency;
        self.state.time += self.base.edelta(delta) * multiplier;
        if self.state.time >= drill_time {
            for target in self.state.facing.facing.iter().flatten() {
                if self.base.items.as_ref().unwrap().total() < block.block.item_capacity {
                    self.base.items.as_mut().unwrap().add(target.item, 1);
                    context.produced(&mut self.base, target.item, 1)?;
                }
            }
            self.state.time %= drill_time;
        }
        if context.dump_timer(
            &self.base,
            block.block.dump_time as f32 / self.base.time_scale,
        ) {
            context.dump(&mut self.base, None)?;
        }
        Ok(())
    }
    pub fn write_state(&self, write: &mut impl Write) -> std::io::Result<()> {
        write.write_all(&self.state.time.to_be_bytes())?;
        write.write_all(&self.state.warmup.to_be_bytes())
    }
    pub fn read_state(&mut self, read: &mut impl Read, revision: i8) -> std::io::Result<()> {
        if revision >= 1 {
            self.state.time = read_f32(read)?;
            self.state.warmup = read_f32(read)?;
        }
        Ok(())
    }
}
