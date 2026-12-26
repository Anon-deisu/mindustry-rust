// Source: core/src/mindustry/entities/comp/PuddleComp.java
// Source: core/src/mindustry/type/Liquid.java (drawPuddle)
// Source: core/src/mindustry/type/CellLiquid.java (drawPuddle)
use crate::{
    ContentId, EntityId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2, geom::Rect},
    },
    content::Liquids,
    core::World,
    entities::{
        CombatWorld, UnitWorld, entity_group,
        entity_pool::EntityHandle,
        fires::Fires,
        puddles::{CellPuddleWorld, PuddleContext, Puddles, chance},
    },
    graphics::{DrawList, Drawf, Layer},
    type_::Liquid,
};

#[derive(Clone, Debug)]
pub struct Puddle {
    pub id: EntityId,
    pub identity: EntityHandle,
    pub x: f32,
    pub y: f32,
    pub added: bool,
    pub accepting: f32,
    pub update_time: f32,
    pub last_ripple: f32,
    pub effect_time: f32,
    pub last_updated: i64,
    pub update_spacing: i64,
    pub amount: f32,
    pub tile: TilePosition,
    pub liquid: ContentId,
}
impl Puddle {
    pub fn new(
        id: EntityId,
        tile: TilePosition,
        liquid: ContentId,
        amount: f32,
        x: f32,
        y: f32,
        time: f32,
        random: &mut Rand,
    ) -> Self {
        // BaseProcessor.write sorts generated fields by name before emitting
        // their Java initializers, so effectTime consumes randomness first.
        let effect_time = random.random_max(50.0);
        let last_ripple = time + random.random_max(40.0);
        Self {
            id,
            identity: EntityHandle::new(id),
            x,
            y,
            added: false,
            accepting: 0.0,
            update_time: 0.0,
            last_ripple,
            effect_time,
            last_updated: 0,
            update_spacing: 0,
            amount,
            tile,
            liquid,
        }
    }

    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }

    /// EntityProcess resets fields alphabetically when Groups.updatePooling
    /// releases the allocation, not when a later deposit obtains it.
    pub fn reset_generated(&mut self, time: f32, random: &mut Rand) {
        self.accepting = 0.0;
        self.added = false;
        self.amount = 0.0;
        self.effect_time = random.random_max(50.0);
        self.set_id(entity_group::next_id());
        self.last_ripple = time + random.random_max(40.0);
        self.last_updated = 0;
        self.liquid = -1;
        self.tile = -1;
        self.update_spacing = 0;
        self.update_time = 0.0;
        self.x = 0.0;
        self.y = 0.0;
    }

    pub fn get_flammability(&self, liquid: &Liquid) -> f32 {
        liquid.flammability * self.amount
    }
    pub const fn clip_size(&self) -> f32 {
        50.0
    }
    pub fn remove(world: &mut World, id: EntityId) {
        Puddles::remove(world, id);
    }
    pub fn after_read(world: &mut World, id: EntityId) {
        Puddles::register(world, id);
    }
    pub fn after_sync(world: &mut World, id: EntityId) {
        if world.puddles.by_id[&id].liquid >= 0 {
            Puddles::register(world, id);
        }
    }

    pub fn update(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        id: EntityId,
        context: PuddleContext,
    ) {
        let (position, liquid_id) = {
            let puddle = &world.puddles.by_id[&id];
            (puddle.tile, puddle.liquid)
        };
        // ContentId -1 is the generated TypeIO null-liquid representation.
        if liquid_id < 0 {
            Self::remove(world, id);
            return;
        }
        let Some(tile) = world.tile_at(position).cloned() else {
            Self::remove(world, id);
            return;
        };
        let liquid = world.liquids[liquid_id as usize].clone();
        {
            let puddle = world.puddles.by_id.get_mut(&id).unwrap();
            let add_speed = if puddle.accepting > 0.0 { 3.0 } else { 0.0 };
            puddle.amount -= context.delta * (1.0 - liquid.viscosity) / (5.0 + add_speed);
            puddle.amount += puddle.accepting;
            puddle.amount = puddle.amount.min(Puddles::MAX_LIQUID);
            puddle.accepting = 0.0;
        }
        let amount = world.puddles.by_id[&id].amount;
        if amount >= Puddles::MAX_LIQUID / 1.5 {
            let deposited = ((amount - Puddles::MAX_LIQUID / 1.5) / 4.0).min(0.3 * context.delta);
            let mut targets = 0;
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let other = world
                    .tile(tile.x as i32 + dx, tile.y as i32 + dy)
                    .filter(|other| other.block == 0 || liquid.move_through_blocks)
                    .map(|other| other.pos());
                if let Some(other) = other {
                    targets += 1;
                    Puddles::deposit(
                        world, combat, other, position, liquid_id, deposited, false, false, context,
                    );
                }
            }
            world.puddles.by_id.get_mut(&id).unwrap().amount -= deposited * targets as f32;
        }
        if liquid.cap_puddles {
            let puddle = world.puddles.by_id.get_mut(&id).unwrap();
            puddle.amount = puddle.amount.clamp(0.0, Puddles::MAX_LIQUID);
        }
        if world.puddles.by_id[&id].amount <= 0.0 {
            Self::remove(world, id);
            return;
        }
        if world.tiles.get_puddle(tile.array(world.width())) != Some(id)
            && world.puddles.by_id[&id].added
        {
            Puddles::detach_displaced(world, id);
            return;
        }

        let puddle = &world.puddles.by_id[&id];
        let (x, y, amount) = (puddle.x, puddle.y, puddle.amount);
        if amount >= Puddles::MAX_LIQUID / 2.0 && puddle.update_time <= 0.0 {
            let size = (amount / (Puddles::MAX_LIQUID / 1.5)).clamp(0.0, 1.0) * 10.0;
            let rect = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
            for unit_id in units.units_in_rect(None, rect) {
                let unit = &units.units[&unit_id];
                let definition = &units.unit_types[&unit.type_id];
                if !unit.is_grounded()
                    || definition.hovering
                    || !rect.overlaps(unit.hitbox.hitbox(unit.x, unit.y))
                {
                    continue;
                }
                units.apply_status(
                    unit_id,
                    liquid.effect,
                    120.0,
                    context.wave_team,
                    &mut world.rng,
                );
                let unit = &units.units[&unit_id];
                if unit.vel.len2() > 0.1 * 0.1 {
                    Puddles::effect(
                        world,
                        "ripple",
                        unit.x,
                        unit.y,
                        units.unit_types[&unit.type_id].ripple_scale,
                        liquid.color,
                    );
                }
            }
            if liquid.temperature > 0.7 && tile.build.is_some() && chance(&mut world.rng, 0.5) {
                Fires::create_for_environment(
                    world,
                    Some(position),
                    context.network_client,
                    context.fire_enabled,
                    context.env,
                );
            }
            world.puddles.by_id.get_mut(&id).unwrap().update_time = 40.0;
            // BuildingComp.puddleOn is empty in the fixed upstream and has no
            // overriding classes; the liquid's real building reaction runs below.
        }
        if !context.headless && liquid.particle_effect != "none" {
            let puddle = world.puddles.by_id.get_mut(&id).unwrap();
            puddle.effect_time += context.delta;
            if puddle.effect_time >= liquid.particle_spacing {
                let size = (puddle.amount / (Puddles::MAX_LIQUID / 1.5)).clamp(0.0, 1.0) * 4.0;
                puddle.effect_time = 0.0;
                let effect_x = x + world.rng.range(size);
                let effect_y = y + world.rng.range(size);
                Puddles::effect(
                    world,
                    &liquid.particle_effect,
                    effect_x,
                    effect_y,
                    0.0,
                    Color::WHITE,
                );
            }
        }
        world.puddles.by_id.get_mut(&id).unwrap().update_time -= context.delta;
        if let Some(cell) = &liquid.cell {
            let amount = world.puddles.by_id[&id].amount;
            cell.update(
                &mut CellPuddleWorld {
                    world,
                    combat,
                    context,
                },
                position,
                liquid_id,
                amount,
                Puddles::MAX_LIQUID,
                context.delta,
                context.fire_enabled,
                Liquids::NEOPLASM,
            );
        }
    }

    pub fn draw(&self, world: &World, draw: &mut DrawList) {
        draw.z = Layer::DEBRIS - 1.0;
        let tile = world.tile_at(self.tile).unwrap();
        let liquid = &world.liquids[self.liquid as usize];
        let fraction = (self.amount / (Puddles::MAX_LIQUID / 1.5)).clamp(0.0, 1.0);
        let magnitude = if world.floors[&tile.floor].is_liquid {
            0.8
        } else {
            0.0
        };
        let scale = 25.0;
        draw.color = liquid.color;
        draw.color.shift_value(-0.05);
        circle(
            draw,
            self.x + Mathf::sin_scaled(world.time + self.liquid as f32 * 532.0, scale, magnitude),
            self.y + Mathf::sin_scaled(world.time + self.liquid as f32 * 53.0, scale, magnitude),
            fraction * 8.0,
        );
        let length = fraction * 6.0;
        let mut random = Rand::new(self.liquid as i64);
        for i in 0..3 {
            let mut vector = Vec2::ZERO;
            vector.trns(random.random_max(360.0), random.random_max(length));
            circle(
                draw,
                self.x
                    + vector.x
                    + Mathf::sin_scaled(world.time + i as f32 * 532.0, scale, magnitude),
                self.y
                    + vector.y
                    + Mathf::sin_scaled(world.time + i as f32 * 53.0, scale, magnitude),
                fraction * 5.0,
            );
        }
        draw.color = Color::WHITE;
        if liquid.light_color.a > 0.001 && fraction > 0.0 {
            Drawf::light_circle(
                draw,
                self.x,
                self.y,
                30.0 * fraction,
                liquid.light_color,
                liquid.color.a * fraction * 0.8,
            );
        }
        if let Some(cell) = &liquid.cell {
            let base_layer = if world.block(tile.block).solid || tile.build.is_some() {
                Layer::BLOCK_OVER
            } else {
                Layer::DEBRIS - 0.5
            };
            let length = fraction.max(0.3) * 9.0;
            random.set_seed(self.id as i64);
            for i in 0..cell.cells {
                draw.z = base_layer + i as f32 / 1000.0 + (self.id % 100) as f32 / 10000.0;
                let mut vector = Vec2::ZERO;
                vector.trns(random.random_max(360.0), random.random_max(length));
                draw.color = cell.color_from;
                draw.color.lerp(cell.color_to, random.random_max(1.0));
                let radius = fraction
                    * 3.8
                    * random.random(0.35, 1.0)
                    * Mathf::absin(
                        world.time + (i.wrapping_add(self.id) % 60) as f32 * 54.0,
                        75.0 * random.random(1.0, 2.0),
                        1.0,
                    );
                circle(
                    draw,
                    self.x
                        + vector.x
                        + Mathf::sin_scaled(world.time + i as f32 * 532.0, scale, magnitude),
                    self.y
                        + vector.y
                        + Mathf::sin_scaled(world.time + i as f32 * 53.0, scale, magnitude),
                    radius,
                );
            }
            draw.color = Color::WHITE;
        }
    }
}

fn circle(draw: &mut DrawList, x: f32, y: f32, radius: f32) {
    // Arc Fill.circle uses the packed circle texture, not a polygon approximation.
    draw.sprite("circle", x, y, radius * 2.0, radius * 2.0, 0.0);
}
