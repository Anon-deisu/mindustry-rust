// Source: core/src/mindustry/world/blocks/production/BeamDrill.java
use super::{BuildingLease, ProductionBlock, ProductionContext, lerp_delta, read_f32};
use crate::{
    arc::math::Mathf,
    type_::ItemRef,
    core::World,
    world::{
        Block, Building, Definition, Tile, TileRef,
        meta::{BlockFlag, env},
    },
};
use std::{
    io::{Read, Write},
};

pub struct BeamDrill {
    pub drill_time: f32,
    pub range: i32,
    pub(crate) pre_init_clip: Option<(f32, f32)>,
    pub tier: i32,
    pub laser_width: f32,
    pub optional_boost_intensity: f32,
    pub drill_multipliers: crate::type_::item::ItemMultiplierMap,
    pub blocked_item: Option<ItemRef>,
    pub blocked_items: Vec<ItemRef>,
    // An explicitly empty Seq still takes precedence over blockedItem.
    pub(crate) blocked_items_declared: bool,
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
    pub fn new(block: &mut Block) -> Self {
        block.has_items = true;
        block.rotate = true;
        block.update = true;
        block.solid = true;
        block.draw_arrow = false;
        block.region_rotated1 = 1;
        block.ignore_line_rotation = true;
        block.ambient_sound = "loopMineBeam".into();
        block.ambient_sound_volume = 0.05;
        block.env_enabled |= env::SPACE;
        block.flags = vec![BlockFlag::Drill];
        Self {
            drill_time: 200.0,
            range: 5,
            pre_init_clip: None,
            tier: 1,
            laser_width: 0.65,
            optional_boost_intensity: 2.5,
            drill_multipliers: Default::default(),
            blocked_item: None,
            blocked_items: Vec::new(),
            blocked_items_declared: false,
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
    pub(crate) fn update_clip(&mut self, block: &mut Block) {
        use crate::world::TILE_SIZE;
        self.pre_init_clip = Some((block.clip_size, block.light_clip_size));
        let radius = (self.range + 2) as f32 * TILE_SIZE;
        block.clip_size = block.clip_size.max(block.size as f32 * TILE_SIZE + radius * 2.0);
    }
    pub fn get_drill_time(&self, item: Option<&ItemRef>) -> f32 {
        let multipliers = self.drill_multipliers.borrow();
        let multiplier = match item.and_then(|item| multipliers.get(item)) {
            Some(multiplier) => *multiplier,
            None => 1.0,
        };
        self.drill_time / multiplier
    }
    pub fn nearby_side(&self, block: &Block, x: i32, y: i32, rotation: i32, index: i32) -> (i32, i32) {
        let corner_x = x - (block.size - 1) / 2;
        let corner_y = y - (block.size - 1) / 2;
        match rotation {
            0 => (corner_x + block.size, corner_y + index),
            1 => (corner_x + index, corner_y + block.size),
            2 => (corner_x - 1, corner_y + index),
            3 => (corner_x + index, corner_y - 1),
            _ => unreachable!(),
        }
    }
    pub fn scan(&self, block: &Block, world: &World, x: i32, y: i32, rotation: i32) -> BeamFacing {
        let lasers = (0..block.size)
            .map(|index| self.nearby_side(block, x, y, rotation, index))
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
                            if world.items.resolve(&item).hardness <= self.tier
                                && !self.blocked_items.contains(&item)
                            {
                                scan.facing_amount += 1;
                                if scan.last_item.is_some() && scan.last_item.as_ref() != Some(&item) {
                                    multiple = true;
                                }
                                scan.last_item = Some(item);
                                target = Some(BeamTarget {
                                    tile: tile.object_ref(),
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
pub fn wall_drop(world: &World, tile: &Tile) -> Option<ItemRef> {
    let block = world.resolve_block(&tile.block);
    if !block.solid {
        return None;
    }
    block.item_drop.clone().or_else(|| {
        let overlay = world.floor(&tile.overlay).unwrap();
        if overlay.wall_ore && !block.synthetic() {
            world.resolve_block(&tile.overlay).item_drop.clone()
        } else {
            None
        }
    })
}
#[derive(Clone)]
pub struct BeamTarget {
    pub tile: TileRef,
}
#[derive(Clone, Default)]
pub struct BeamFacing {
    pub lasers: Vec<(i32, i32)>,
    pub facing: Vec<Option<BeamTarget>>,
    pub last_item: Option<ItemRef>,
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
    pub fn should_consume(&self, block: &Block) -> bool {
        self.base.items.as_ref().unwrap().total() < block.item_capacity
            && self.state.facing.facing_amount > 0
            && self.base.enabled
    }
    pub fn update_tile(
        &mut self,
        definition: &Definition<ProductionBlock>,
        delta: f32,
        facing: BeamFacing,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        self.state.warmup = Mathf::approach_delta(
            self.state.warmup,
            if self.base.efficiency > 0.0 { 1.0 } else { 0.0 },
            1.0 / 60.0,
            delta,
        );
        self.state.facing = facing;
        let (multiplier, drill_time) = {
            let config = definition.borrow();
            let ProductionBlock::BeamDrill(block) = &*config else { unreachable!() };
            (
                1.0 + (block.optional_boost_intensity - 1.0) * self.base.optional_efficiency,
                block.get_drill_time(self.state.facing.last_item.as_ref()),
            )
        };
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
                let drop = context.wall_drop(&target.tile);
                if self.base.items.as_ref().unwrap().total()
                    < context.block(definition.content_ref()).item_capacity
                {
                    if let Some(item) = drop {
                        self.base.items.as_mut().unwrap().add(&item, 1);
                        context.produced(&mut self.base, &item, 1)?;
                    }
                }
            }
            self.state.time %= drill_time;
        }
        let dump_interval = context.block(definition.content_ref()).dump_time as f32
            / self.base.time_scale;
        if context.dump_timer_building(&mut self.base, dump_interval) {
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
