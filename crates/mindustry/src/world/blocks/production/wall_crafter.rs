// Source: core/src/mindustry/world/blocks/production/WallCrafter.java
use super::{BuildingLease, ProductionContext, approach};
use crate::{
    ContentId, TilePosition,
    core::World,
    world::{
        Block, Building, TILE_SIZE,
        consumers::Consumer,
        meta::{Attribute, BlockFlag, env},
    },
};

#[derive(Clone)]
pub struct WallCrafter {
    pub block: Block,
    pub drill_time: f32,
    pub liquid_boost_intensity: f32,
    pub update_effect_chance: f32,
    pub update_effect: String,
    pub rotate_speed: f32,
    pub attribute: usize,
    pub output: ContentId,
    pub boost_item_use_time: f32,
    pub item_boost_intensity: f32,
    pub item_consumer: Option<Consumer>,
    pub has_liquid_booster: bool,
    pub timer_use: usize,
}
impl WallCrafter {
    pub fn new(id: ContentId, name: impl Into<String>, sand: ContentId) -> Self {
        let mut block = Block::new(id, name);
        let timer_use = block.timers as usize;
        block.timers += 1;
        block.has_items = true;
        block.rotate = true;
        block.update = true;
        block.solid = true;
        block.ignore_line_rotation = true;
        block.region_rotated1 = 1;
        block.env_enabled |= env::SPACE;
        block.flags = vec![BlockFlag::Drill];
        Self {
            block,
            drill_time: 150.0,
            liquid_boost_intensity: 1.6,
            update_effect_chance: 0.02,
            update_effect: "mineWallSmall".into(),
            rotate_speed: 2.0,
            attribute: Attribute::SAND,
            output: sand,
            boost_item_use_time: 120.0,
            item_boost_intensity: 1.6,
            item_consumer: None,
            has_liquid_booster: false,
            timer_use,
        }
    }
    pub fn init(&mut self) {
        self.has_liquid_booster = self.block.consumers.iter().any(|consumer| {
            matches!(consumer, Consumer::Liquid(_) | Consumer::Liquids(_))
                && consumer.base().booster
        });
    }
    pub fn scan(&self, world: &World, x: i32, y: i32, rotation: i32) -> WallFacing {
        let corner_x = x - (self.block.size - 1) / 2;
        let corner_y = y - (self.block.size - 1) / 2;
        let mut result = WallFacing {
            efficiency: 0.0,
            contacts: Vec::new(),
            positions: Vec::new(),
        };
        for index in 0..self.block.size {
            let (x, y) = match rotation {
                0 => (corner_x + self.block.size, corner_y + index),
                1 => (corner_x + index, corner_y + self.block.size),
                2 => (corner_x - 1, corner_y + index),
                3 => (corner_x + index, corner_y - 1),
                _ => unreachable!(),
            };
            result.positions.push((x, y));
            if let Some(tile) = world.tile(x, y) {
                if world.solid(x, y) {
                    let attribute = world.block(tile.block).attributes.get(self.attribute);
                    result.efficiency += attribute;
                    if attribute > 0.0 {
                        result.contacts.push((
                            tile.pos(),
                            x as f32 * TILE_SIZE,
                            y as f32 * TILE_SIZE,
                        ));
                    }
                }
            }
        }
        result
    }
}
pub struct WallFacing {
    pub efficiency: f32,
    pub contacts: Vec<(TilePosition, f32, f32)>,
    pub positions: Vec<(i32, i32)>,
}
#[derive(Default)]
pub struct WallCrafterState {
    pub time: f32,
    pub warmup: f32,
    pub total_time: f32,
    pub last_efficiency: f32,
}
pub struct WallCrafterBuild {
    pub base: BuildingLease,
    pub state: WallCrafterState,
}
impl WallCrafterBuild {
    pub fn new(base: Building) -> Self {
        Self {
            base: BuildingLease::new(base),
            state: WallCrafterState::default(),
        }
    }
    pub fn should_consume(&self, block: &WallCrafter) -> bool {
        self.base.items.as_ref().unwrap().get(block.output) < block.block.item_capacity
    }
    pub fn update_tile(
        &mut self,
        block: &WallCrafter,
        delta: f32,
        facing: WallFacing,
        item_valid: bool,
        context: &mut impl ProductionContext,
    ) -> std::io::Result<()> {
        let consume = self.should_consume(block);
        self.state.warmup = approach(
            self.state.warmup,
            if self.base.efficiency > 0.0 { 1.0 } else { 0.0 },
            delta / 40.0,
        );
        let (dx, dy) =
            [(0.5, 0.0), (0.0, 0.5), (-0.5, 0.0), (0.0, -0.5)][self.base.rotation as usize];
        for &(tile, x, y) in &facing.contacts {
            if context.was_visible(&self.base)
                && consume
                && context.chance_delta(
                    (block.update_effect_chance * self.state.warmup) as f64,
                    delta,
                )
            {
                context.wall_drill_effect(
                    &self.base,
                    tile,
                    x - dx * TILE_SIZE,
                    y - dy * TILE_SIZE,
                    3.0,
                );
            }
        }
        let optional = if block.has_liquid_booster {
            self.base.optional_efficiency
        } else {
            0.0
        };
        let efficiency = facing.efficiency
            * (1.0 + (block.liquid_boost_intensity - 1.0) * optional)
            * if item_valid {
                block.item_boost_intensity
            } else {
                1.0
            };
        if item_valid && efficiency * self.base.efficiency > 0.0 {
            let interval = block.boost_item_use_time / self.base.time_scale;
            if context.timer(&mut self.base, block.timer_use, interval) {
                context.consume(&mut self.base);
            }
        }
        self.state.last_efficiency = efficiency * self.base.time_scale * self.base.efficiency;
        if consume {
            self.state.time += self.base.edelta(delta) * efficiency;
            if self.state.time >= block.drill_time {
                context.offload(&mut self.base, block.output)?;
                self.state.time %= block.drill_time;
            }
        }
        self.state.total_time +=
            self.base.edelta(delta) * self.state.warmup * if efficiency <= 0.0 { 0.0 } else { 1.0 };
        if context.dump_timer(
            &self.base,
            block.block.dump_time as f32 / self.base.time_scale,
        ) {
            context.dump(&mut self.base, Some(block.output))?;
        }
        Ok(())
    }
}
