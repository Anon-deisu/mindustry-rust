// Source: core/src/mindustry/entities/comp/PuddleComp.java
// Source: core/src/mindustry/type/Liquid.java (drawPuddle)
// Source: core/src/mindustry/type/CellLiquid.java (drawPuddle)
use crate::{
    EntityId, TilePosition,
    ctype::ContentRef,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Vec2, geom::Rect},
    },
    content::Liquids,
    core::{World, runtime_context::UnitFrameContext},
    entities::{
        CombatWorld, UnitCombatAccess, UnitWorld, entity_group,
        entity_pool::EntityHandle,
        fires::Fires,
        puddles::{CellPuddleWorld, PuddleContext, Puddles, chance},
    },
    graphics::{DrawList, Drawf, Layer},
    type_::Liquid,
};
use std::io;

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
    pub x_last: f32,
    pub x_target: f32,
    pub y_last: f32,
    pub y_target: f32,
    pub amount: f32,
    pub tile: TilePosition,
    pub liquid: Option<ContentRef>,
}
impl Puddle {
    pub fn new(
        id: EntityId,
        tile: TilePosition,
        liquid: Option<ContentRef>,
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
            x_last: 0.0,
            x_target: 0.0,
            y_last: 0.0,
            y_target: 0.0,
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
        self.liquid = None;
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
    pub fn remove(world: &mut World, id: EntityId, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        Puddles::remove(world, id, services);
    }
    pub fn after_read(world: &mut World, id: EntityId) {
        Puddles::register(world, id);
    }
    pub fn after_read_ref(world: &mut World, identity: &EntityHandle) {
        Puddles::register_ref(world, identity);
    }
    pub fn after_sync(world: &mut World, id: EntityId) {
        let identity = world.puddles.by_id[&id].identity.clone();
        Self::after_sync_ref(world, &identity);
    }
    pub fn after_sync_ref(world: &mut World, identity: &EntityHandle) {
        if world.puddles.resolve(identity).liquid.is_some() {
            Puddles::register_ref(world, identity);
        }
    }

    pub fn update(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        id: EntityId,
        context: PuddleContext,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let identity = world.puddles.by_id[&id].identity.clone();
        Self::update_ref(world, combat, units, &identity, context, frame)
    }

    pub fn update_ref(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        identity: &EntityHandle,
        context: PuddleContext,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> io::Result<()> {
        let position = world.puddles.resolve(identity).tile;
        if world.puddles.resolve(identity).liquid.is_none() {
            Puddles::remove_ref(world, identity, frame.services);
            return Ok(());
        }
        let Some(tile) = world.tile_at(position).map(|tile| tile.object_ref()) else {
            Puddles::remove_ref(world, identity, frame.services);
            return Ok(());
        };
        {
            let viscosity = world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).viscosity;
            let puddle = world.puddles.resolve_mut(identity);
            let add_speed = if puddle.accepting > 0.0 { 3.0 } else { 0.0 };
            puddle.amount -= context.delta * (1.0 - viscosity) / (5.0 + add_speed);
            puddle.amount += puddle.accepting;
            puddle.amount = Mathf::min(puddle.amount, Puddles::MAX_LIQUID);
            puddle.accepting = 0.0;
        }
        let amount = world.puddles.resolve(identity).amount;
        if amount >= Puddles::MAX_LIQUID / 1.5 {
            let deposited = Mathf::min(
                (amount - Puddles::MAX_LIQUID / 1.5) / 4.0,
                0.3 * context.delta,
            );
            let mut targets = 0;
            for (dx, dy) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let other = world
                    .tile(tile.x() as i32 + dx, tile.y() as i32 + dy)
                    .filter(|other| {
                        other.block == world.block_ref(crate::content::Blocks::AIR)
                            || world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).move_through_blocks
                    })
                    .map(|other| other.pos());
                if let Some(other) = other {
                    targets += 1;
                    let liquid_ref = world.puddles.resolve(identity).liquid.as_ref().unwrap().clone();
                    Puddles::deposit_ref(
                        world,
                        combat,
                        &mut UnitCombatAccess::new(units),
                        frame,
                        other,
                        position,
                        &liquid_ref,
                        deposited,
                        false,
                        false,
                        context,
                        None,
                    )?;
                }
            }
            world.puddles.resolve_mut(identity).amount -= deposited * targets as f32;
        }
        if world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).cap_puddles {
            let puddle = world.puddles.resolve_mut(identity);
            puddle.amount = Mathf::clamp_range(puddle.amount, 0.0, Puddles::MAX_LIQUID);
        }
        if world.puddles.resolve(identity).amount <= 0.0 {
            Puddles::remove_ref(world, identity, frame.services);
            return Ok(());
        }
        if world.tiles.get_puddle(world.resolve_tile(&tile).array(world.width())).as_ref() != Some(identity)
            && world.puddles.resolve(identity).added
        {
            Puddles::detach_displaced(world, identity);
            return Ok(());
        }

        let puddle = world.puddles.resolve(identity);
        let (x, y, amount) = (puddle.x, puddle.y, puddle.amount);
        if amount >= Puddles::MAX_LIQUID / 2.0 && puddle.update_time <= 0.0 {
            let size = Mathf::clamp(amount / (Puddles::MAX_LIQUID / 1.5)) * 10.0;
            let rect = Rect::new(x - size / 2.0, y - size / 2.0, size, size);
            for reference in units.units_in_rect(world, None, rect) {
                let unit = units.resolve_ref(world, &reference, None);
                let definition = units.resolve_unit_type(unit.type_ref());
                if !unit.is_grounded()
                    || definition.hovering
                    || !rect.overlaps(unit.hitbox.hitbox(unit.x, unit.y))
                {
                    continue;
                }
                let effect = world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).effect.clone();
                units.apply_status_ref(
                    world,
                    combat,
                    &reference,
                    &effect,
                    120.0,
                    context.wave_team,
                    None,
                    frame,
                )?;
                let unit = units.resolve_ref(world, &reference, None);
                let (unit_x, unit_y, velocity2, ripple_scale) = (
                    unit.x,
                    unit.y,
                    unit.vel.len2(),
                    units.resolve_unit_type(unit.type_ref()).ripple_scale,
                );
                if velocity2 > 0.1 * 0.1 {
                    Puddles::effect(world, frame, "ripple", unit_x, unit_y, ripple_scale, world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).color);
                }
            }
            if world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).temperature > 0.7 && world.resolve_tile(&tile).build.is_some() && chance(&mut world.rng, 0.5) {
                if Fires::create_for_environment(
                    world,
                    Some(position),
                    context.network_client,
                    context.fire_enabled,
                    context.env,
                ) {
                    frame.fire_combat_trigger(
                        world, units, combat, crate::game::event_type::Trigger::FireCreate,
                        None, None,
                    )?;
                }
            }
            world.puddles.resolve_mut(identity).update_time = 40.0;
            // BuildingComp.puddleOn is empty in the fixed upstream and has no
            // overriding classes; the liquid's real building reaction runs below.
        }
        if !context.headless && world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).particle_effect != "none" {
            let particle_spacing = world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).particle_spacing;
            let puddle = world.puddles.resolve_mut(identity);
            puddle.effect_time += context.delta;
            if puddle.effect_time >= particle_spacing {
                let size = Mathf::clamp(puddle.amount / (Puddles::MAX_LIQUID / 1.5)) * 4.0;
                let effect_x = x + world.rng.range(size);
                let effect_y = y + world.rng.range(size);
                Puddles::effect(
                    world,
                    frame,
                    &world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).particle_effect,
                    effect_x,
                    effect_y,
                    0.0,
                    Color::WHITE,
                );
                world.puddles.resolve_mut(identity).effect_time = 0.0;
            }
        }
        world.puddles.resolve_mut(identity).update_time -= context.delta;
        if world.liquids.resolve(world.puddles.resolve(identity).liquid.as_ref().unwrap()).cell.is_some() {
            let amount = world.puddles.resolve(identity).amount;
            let mut access = UnitCombatAccess::new(units);
            let liquid_ref = world.puddles.resolve(identity).liquid.as_ref().unwrap().clone();
            let neoplasm = frame.services.registry.liquid_builtin_reference(Liquids::NEOPLASM);
            crate::type_::CellLiquid::update(
                &mut CellPuddleWorld {
                    world,
                    combat,
                    access: &mut access,
                    frame,
                    context,
                },
                position,
                &liquid_ref,
                amount,
                Puddles::MAX_LIQUID,
                context.delta,
                context.fire_enabled,
                &neoplasm,
            )?;
        }
        Ok(())
    }

    pub fn draw(&self, world: &World, draw: &mut DrawList) {
        draw.z = Layer::DEBRIS - 1.0;
        let tile = world.tile_at(self.tile).unwrap();
        let liquid = world.liquids.resolve(self.liquid.as_ref().unwrap());
        let fraction = Mathf::clamp(self.amount / (Puddles::MAX_LIQUID / 1.5));
        let magnitude = if world.floor(&tile.floor).unwrap().is_liquid {
            0.8
        } else {
            0.0
        };
        let scale = 25.0;
        draw.color = liquid.color;
        draw.color.shift_value(-0.05);
        circle(
            draw,
            self.x + Mathf::sin_scaled(world.time + liquid.id() as f32 * 532.0, scale, magnitude),
            self.y + Mathf::sin_scaled(world.time + liquid.id() as f32 * 53.0, scale, magnitude),
            fraction * 8.0,
        );
        let length = fraction * 6.0;
        let mut random = Rand::new(liquid.id() as i64);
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
            let base_layer = if world.resolve_block(&tile.block).solid || tile.build.is_some() {
                Layer::BLOCK_OVER
            } else {
                Layer::DEBRIS - 0.5
            };
            let length = Mathf::max(fraction, 0.3) * 9.0;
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
