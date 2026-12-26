// Source: core/src/mindustry/entities/comp/FireComp.java
// Source: core/src/mindustry/entities/comp/TimedComp.java
use crate::{
    EntityId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand, Rect},
    },
    content::StatusEffects,
    core::World,
    entities::{
        BulletSpawn, CombatWorld, UnitWorld,
        fires::{FireContext, FireEvent, Fires},
        puddles::Puddles,
    },
    graphics::{DrawList, Drawf, Layer, Pal},
};

#[derive(Debug, Clone)]
pub struct Fire {
    pub id: EntityId,
    pub identity: crate::entities::entity_pool::EntityHandle,
    pub tile: Option<TilePosition>,
    pub x: f32,
    pub y: f32,
    pub time: f32,
    pub lifetime: f32,
    pub added: bool,
    pub puddle_flammability: f32,
    pub damage_timer: f32,
    pub spread_timer: f32,
    pub fireball_timer: f32,
    pub warmup: f32,
    pub animation: f32,
}

impl Fire {
    pub const FRAMES: i32 = 40;
    pub const DURATION: i32 = 90;
    pub const SPREAD_DELAY: f32 = 22.0;
    pub const FIREBALL_DELAY: f32 = 40.0;
    pub const TICKS_PER_FRAME: f32 = 90.0 / 40.0;
    pub const WARMUP_DURATION: f32 = 20.0;
    pub const DAMAGE_DELAY: f32 = 40.0;
    pub const TILE_DAMAGE: f32 = 1.8;
    pub const UNIT_DAMAGE: f32 = 3.0;

    pub fn new(random: &mut Rand) -> Self {
        // BaseProcessor.write sorts generated fields by name. Fresh entity
        // initializers therefore run in this order, not FireComp's declaration order.
        let animation = random.random_int_max(Self::FRAMES - 1) as f32;
        let damage_timer = random.random_max(Self::DAMAGE_DELAY);
        let fireball_timer = random.random_max(Self::FIREBALL_DELAY);
        let id = crate::entities::entity_group::next_id();
        let spread_timer = random.random_max(Self::SPREAD_DELAY);
        Self {
            id,
            identity: crate::entities::entity_pool::EntityHandle::new(id),
            tile: None,
            x: 0.0,
            y: 0.0,
            time: 0.0,
            lifetime: 0.0,
            added: false,
            puddle_flammability: 0.0,
            damage_timer,
            spread_timer,
            fireball_timer,
            warmup: 0.0,
            animation,
        }
    }
    pub fn set_id(&mut self, id: EntityId) {
        self.id = id;
        self.identity.set_id(id);
    }
    /// EntityProcess.reset sorts all generated fields by name and reruns
    /// primitive initializers. This runs when Groups.updatePooling frees the
    /// removed entity, not when the entity is next obtained.
    pub fn reset_generated(&mut self, random: &mut Rand) {
        self.added = false;
        self.animation = random.random_int_max(Self::FRAMES - 1) as f32;
        self.damage_timer = random.random_max(Self::DAMAGE_DELAY);
        self.fireball_timer = random.random_max(Self::FIREBALL_DELAY);
        self.set_id(crate::entities::entity_group::next_id());
        self.lifetime = 0.0;
        self.puddle_flammability = 0.0;
        self.spread_timer = random.random_max(Self::SPREAD_DELAY);
        self.tile = None;
        self.time = 0.0;
        self.warmup = 0.0;
        self.x = 0.0;
        self.y = 0.0;
    }
    pub fn fin(&self) -> f32 {
        self.time / self.lifetime
    }
    pub fn clip_size(&self) -> f32 {
        25.0
    }

    pub fn update(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        id: EntityId,
        context: FireContext,
    ) {
        let fire = world.fires.by_id.get_mut(&id).unwrap();
        fire.animation =
            (fire.animation + context.delta / Self::TICKS_PER_FRAME) % Self::FRAMES as f32;
        fire.warmup += context.delta;
        if !context.headless {
            world.fires.events.push(FireEvent::SoundLoop {
                x: fire.x,
                y: fire.y,
                volume: 0.07,
            });
        }
        let speed = 1.0 + Mathf::max_zero(context.environment_water * 10.0);
        fire.time = Mathf::clamp_range(fire.time + context.delta * speed, 0.0, fire.lifetime);
        if !context.network_client {
            if fire.time >= fire.lifetime || fire.tile.is_none() || fire.lifetime.is_nan() {
                Fires::remove(world, id);
                return;
            }
            let position = fire.tile.unwrap();
            let puddle_flammability = fire.puddle_flammability;
            let tile = world.tile_at(position).unwrap();
            let x = tile.worldx();
            let y = tile.worldy();
            let (tile_x, tile_y) = (tile.x as i32, tile.y as i32);
            let building = tile.build;
            let flammability = world.tile_flammability(position) + puddle_flammability;
            let fire = world.fires.by_id.get_mut(&id).unwrap();
            if building.is_none() && flammability <= 0.0 {
                fire.time += context.delta * 8.0;
            }
            if building.is_some() {
                fire.lifetime += Mathf::clamp_range(flammability / 8.0, 0.0, 0.6) * context.delta;
            }
            if flammability > 1.0 {
                fire.spread_timer +=
                    context.delta * Mathf::clamp_range(flammability / 5.0, 0.3, 2.0);
                if fire.spread_timer >= Self::SPREAD_DELAY {
                    fire.spread_timer = 0.0;
                    let [dx, dy] =
                        [[1, 0], [0, 1], [-1, 0], [0, -1]][world.rng.random_int_max(3) as usize];
                    let target = world.tile(tile_x + dx, tile_y + dy).map(|tile| tile.pos());
                    Fires::create(world, target, context);
                }
            }
            let fire = world.fires.by_id.get_mut(&id).unwrap();
            if flammability > 0.0 {
                fire.fireball_timer +=
                    context.delta * Mathf::clamp_range(flammability / 10.0, 0.0, 0.5);
                if fire.fireball_timer >= Self::FIREBALL_DELAY {
                    fire.fireball_timer = 0.0;
                    let (x, y) = (fire.x, fire.y);
                    let rotation = world.rng.random_max(360.0);
                    let fireball = combat.special_bullets.as_ref().unwrap().fireball;
                    combat.create(
                        world,
                        BulletSpawn::new(fireball, crate::game::team::DERELICT, x, y, rotation),
                    );
                }
            }
            let fire = world.fires.by_id.get_mut(&id).unwrap();
            fire.damage_timer += context.delta;
            if fire.damage_timer >= Self::DAMAGE_DELAY {
                fire.damage_timer = 0.0;
                let puddle_flammability = Puddles::get(world, position).map_or(0.0, |puddle| {
                    puddle.get_flammability(&world.liquids[puddle.liquid as usize]) / 3.0
                });
                world.fires.by_id.get_mut(&id).unwrap().puddle_flammability = puddle_flammability;
                if let Some(building) = building {
                    world.damage_building(building, Self::TILE_DAMAGE);
                }
                let area = Rect::new(x - 8.0, y - 8.0, 16.0, 16.0);
                // Damage.damageUnits(null, ...) uses Groups.unit.intersect,
                // whose quadtree visit order also orders status RNG draws.
                let targets = units.unit_index.intersect_with(None, area, |id| {
                    units.units.get(&id).map(|unit| {
                        Rect::new(
                            unit.x - unit.hit_size / 2.0,
                            unit.y - unit.hit_size / 2.0,
                            unit.hit_size,
                            unit.hit_size,
                        )
                    })
                });
                let rules = units.rules.clone();
                for unit in targets {
                    let target = &units.units[&unit];
                    let definition = units.unit_type(target.type_id);
                    if target.is_flying()
                        || definition.immunities.contains(&StatusEffects::BURNING)
                        || !target.hittable(definition)
                    {
                        continue;
                    }
                    units.damage_unit(unit, Self::UNIT_DAMAGE, &rules);
                    units.apply_status(
                        unit,
                        StatusEffects::BURNING,
                        60.0 * 5.0,
                        context.wave_team,
                        &mut world.rng,
                    );
                }
            }
        }
        // TimedComp.update has priority 100 and runs after FireComp.update,
        // including on clients. Fire's own speed increment does not replace it.
        let fire = world.fires.by_id.get_mut(&id).unwrap();
        let next = fire.time + context.delta;
        fire.time = if next.is_nan() || fire.lifetime.is_nan() {
            f32::NAN
        } else {
            next.min(fire.lifetime)
        };
        if fire.time >= fire.lifetime {
            Fires::remove(world, id);
        }
    }

    /// Region dimensions are actual atlas pixels; Arc's game draw scale is 1/4.
    pub fn draw(&self, draw: &mut DrawList, time: f32, region_size: impl Fn(&str) -> [f32; 2]) {
        let alpha = Mathf::clamp(self.warmup / Self::WARMUP_DURATION);
        draw.color = Color::new(1.0, 1.0, 1.0, alpha);
        draw.z = Layer::EFFECT;
        let region = format!("fire{}", (self.animation as i32).min(Self::FRAMES - 1));
        let size = region_size(&region);
        draw.sprite(
            region,
            self.x + Mathf::random_seed_range(self.y as i32 as i64, 2.0),
            self.y + Mathf::random_seed_range(self.x as i32 as i64, 2.0),
            size[0] / 4.0,
            size[1] / 4.0,
            0.0,
        );
        draw.reset();
        Drawf::light_circle(
            draw,
            self.x,
            self.y,
            50.0 + Mathf::absin(time, 5.0, 5.0),
            Pal::LIGHT_FLAME,
            0.6 * alpha,
        );
    }
}
