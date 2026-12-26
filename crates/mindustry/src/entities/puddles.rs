// Source: core/src/mindustry/entities/Puddles.java
use super::{
    BulletSpawn, CombatWorld, UnitWorld,
    comp::puddle_comp::Puddle,
    entity_group,
    entity_pool::{EntityHandle, EntityPoolTask},
    fires::Fires,
};
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::World,
    game::GameState,
    type_::CellLiquidWorld,
    world::meta::{Attribute, env},
};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug)]
pub struct PuddleContext {
    pub delta: f32,
    pub environment_heat: f32,
    pub env: i32,
    pub network_client: bool,
    pub headless: bool,
    pub fire_enabled: bool,
    pub wave_team: TeamId,
}
impl PuddleContext {
    pub fn from_state(state: &GameState, delta: f32, network_client: bool, headless: bool) -> Self {
        Self {
            delta,
            environment_heat: state.env_attrs.get(Attribute::HEAT),
            env: state.rules.env,
            network_client,
            headless,
            fire_enabled: state.rules.fire,
            wave_team: state.rules.wave_team,
        }
    }
}

/// Visual effects and global triggers are dispatched by their runtime owners.
/// Fire entities and special projectiles are created immediately during deposit.
#[derive(Clone, Debug)]
pub enum PuddleEvent {
    Effect {
        name: String,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
    },
    /// Arguments to the upstream unreliable Call.createBullet. Local creation
    /// already occurred; the network owner must transmit this on a server.
    CreateBulletRpc {
        bullet_type: ContentId,
        team: TeamId,
        x: f32,
        y: f32,
        angle: f32,
        damage: f32,
        velocity_scale: f32,
        lifetime_scale: f32,
    },
    NeoplasmReact,
}

/// The single live puddle store. Tile-to-ID ownership is stored exclusively in
/// World.tiles, including IDs restored by save/network synchronization.
#[derive(Debug, Default)]
pub struct Puddles {
    pub by_id: BTreeMap<EntityId, Puddle>,
    pub events: Vec<PuddleEvent>,
    retired: BTreeMap<EntityId, Puddle>,
    free_puddles: Vec<Puddle>,
    unpooled: BTreeMap<EntityId, Puddle>,
    pool_created: bool,
}
impl Puddles {
    pub const MAX_LIQUID: f32 = 70.0;

    /// Generated Puddle.create uses Pools.obtain, whereas EntityMapping used
    /// by save loading directly constructs the class without creating a pool.
    pub fn obtain(world: &mut World) -> Puddle {
        world.puddles.pool_created = true;
        match world.puddles.free_puddles.pop() {
            Some(puddle) => puddle,
            None => Puddle::new(
                entity_group::next_id(),
                -1,
                -1,
                0.0,
                0.0,
                0.0,
                world.time,
                &mut world.rng,
            ),
        }
    }

    /// Called only by the shared, insertion-ordered Groups.updatePooling phase.
    pub fn free_puddle(world: &mut World, handle: EntityHandle) {
        let mut puddle = world.puddles.retired.remove(&handle.id()).unwrap();
        if !world.puddles.pool_created {
            // Pools.free ignores classes for which Pools.get was never called.
            world.puddles.unpooled.insert(puddle.id, puddle);
            return;
        }
        let retain = world.puddles.free_puddles.len() < 5000;
        puddle.reset_generated(world.time, &mut world.rng);
        if retain {
            world.puddles.free_puddles.push(puddle);
        } else {
            // Pool.free still resets an allocation when its free list is full.
            world.puddles.unpooled.insert(puddle.id, puddle);
        }
    }

    pub fn get(world: &World, tile: TilePosition) -> Option<&Puddle> {
        let tile = world.tile_at(tile)?;
        let id = world.tiles.get_puddle(tile.array(world.width()))?;
        world.puddles.by_id.get(&id)
    }

    pub fn get_mut(world: &mut World, tile: TilePosition) -> Option<&mut Puddle> {
        let tile = world.tile_at(tile)?;
        let id = world.tiles.get_puddle(tile.array(world.width()))?;
        world.puddles.by_id.get_mut(&id)
    }

    pub fn has_liquid(world: &World, tile: TilePosition, liquid: ContentId) -> bool {
        Self::get(world, tile).is_some_and(|puddle| puddle.liquid == liquid && puddle.amount >= 0.5)
    }

    pub fn register(world: &mut World, id: EntityId) {
        let position = world.puddles.by_id[&id].tile;
        let tile = world
            .tile_at(position)
            .expect("Registered puddles have an existing world tile");
        let index = tile.array(world.width());
        world.tiles.set_puddle(index, Some(id));
    }

    pub fn add(world: &mut World, mut puddle: Puddle) {
        entity_group::check_next_id(puddle.id);
        let id = puddle.id;
        puddle.added = true;
        world.all_entities.add(id);
        world.puddles.by_id.insert(id, puddle);
        Self::register(world, id);
    }

    /// Original Puddles.remove clears the tile slot; entity removal is performed
    /// separately by PuddleComp.remove and the generated entity group lifecycle.
    pub fn remove_tile(world: &mut World, position: TilePosition) {
        if let Some(tile) = world.tile_at(position) {
            let index = tile.array(world.width());
            world.tiles.set_puddle(index, None);
        }
    }

    pub fn remove(world: &mut World, id: EntityId) {
        if !world.puddles.by_id[&id].added {
            return;
        } // EntityProcess-generated remove guard.
        world.all_entities.remove(id);
        let mut puddle = world.puddles.by_id.remove(&id).unwrap();
        puddle.added = false;
        Self::remove_tile(world, puddle.tile);
        world
            .entity_free_queue
            .queue_free(EntityPoolTask::Puddle(puddle.identity.clone()));
        world.puddles.retired.insert(id, puddle);
    }

    pub fn remove_at(world: &mut World, tile: TilePosition) {
        if let Some(id) = Self::get(world, tile).map(|puddle| puddle.id) {
            Self::remove(world, id);
        }
    }

    pub fn remove_amount(world: &mut World, tile: TilePosition, amount: f32) {
        if let Some(puddle) = Self::get_mut(world, tile) {
            puddle.amount -= amount;
        }
    }

    pub fn deposit(
        world: &mut World,
        combat: &mut CombatWorld,
        target: TilePosition,
        source: TilePosition,
        liquid_id: ContentId,
        amount: f32,
        initial: bool,
        cap: bool,
        context: PuddleContext,
    ) {
        let Some(tile) = world.tile_at(target).cloned() else {
            return;
        };
        let source_tile = world
            .tile_at(source)
            .expect("A liquid deposit source is an existing tile");
        let (source_x, source_y) = (source_tile.worldx(), source_tile.worldy());
        let (x, y) = (
            (tile.worldx() + source_x) / 2.0,
            (tile.worldy() + source_y) / 2.0,
        );
        let liquid = &world.liquids[liquid_id as usize];
        if liquid.will_boil(context.environment_heat) {
            if chance_delta(&mut world.rng, 0.16_f32 as f64, context.delta) {
                world.puddles.events.push(PuddleEvent::Effect {
                    name: liquid.vapor_effect.clone(),
                    x,
                    y,
                    rotation: 0.0,
                    color: liquid.gas_color,
                });
            }
            return;
        }
        if context.env & env::SPACE != 0 {
            // The source evaluates chanceDelta before comparing the two tiles.
            if chance_delta(&mut world.rng, 0.11_f32 as f64, context.delta) && target != source {
                let team = world.build_at(source).map_or(0, |building| building.team);
                let rotation = Mathf::angle(tile.worldx() - source_x, tile.worldy() - source_y)
                    + world.rng.range(50.0);
                let velocity_scale = world.rng.random(0.0, 0.2);
                let lifetime_scale = world.rng.random(0.6, 1.0);
                let special = combat
                    .special_bullets
                    .expect("Base bullet content is loaded before liquid deposition");
                let mut spawn = BulletSpawn::new(special.space_liquid, team, x, y, rotation);
                spawn.velocity_scale = velocity_scale;
                spawn.lifetime_scale = lifetime_scale;
                spawn.data_liquid = Some(liquid_id);
                combat.create(world, spawn);
            }
            return;
        }
        let floor = &world.floors[&tile.floor];
        if floor.is_liquid {
            if let Some(floor_liquid) = floor.liquid_drop {
                if !liquid.can_stay_on.contains(&floor_liquid) {
                    Self::react(
                        world,
                        combat,
                        floor_liquid,
                        liquid_id,
                        amount,
                        target,
                        x,
                        y,
                        context,
                    );
                    let time = world.time;
                    if initial {
                        if let Some(puddle) = Self::get_mut(world, target) {
                            if puddle.last_ripple <= time - 40.0 {
                                puddle.last_ripple = time;
                                let color = world.liquids[floor_liquid as usize].color;
                                Self::effect(world, "ripple", x, y, 1.0, color);
                            }
                        }
                    }
                    return;
                }
            }
        }
        if floor.block.solid {
            return;
        }
        let existing = Self::get(world, target)
            .filter(|puddle| puddle.liquid >= 0)
            .map(|puddle| (puddle.id, puddle.liquid, puddle.x, puddle.y));
        match existing {
            None => {
                if !context.network_client {
                    let mut puddle = Self::obtain(world);
                    puddle.tile = target;
                    puddle.liquid = liquid_id;
                    puddle.amount = amount.min(Self::MAX_LIQUID);
                    puddle.x = x;
                    puddle.y = y;
                    Self::add(world, puddle);
                }
            }
            Some((id, current, _, _)) if current == liquid_id => {
                let puddle = world.puddles.by_id.get_mut(&id).unwrap();
                puddle.accepting = amount.max(puddle.accepting);
                if initial
                    && puddle.last_ripple <= world.time - 40.0
                    && puddle.amount >= Self::MAX_LIQUID / 2.0
                {
                    puddle.last_ripple = world.time;
                    let color = world.liquids[liquid_id as usize].color;
                    Self::effect(world, "ripple", x, y, 1.0, color);
                }
            }
            Some((id, current, puddle_x, puddle_y)) => {
                let mut added = Self::react(
                    world,
                    combat,
                    current,
                    liquid_id,
                    amount,
                    target,
                    (puddle_x + source_x) / 2.0,
                    (puddle_y + source_y) / 2.0,
                    context,
                );
                let puddle = world.puddles.by_id.get_mut(&id).unwrap();
                if cap {
                    // Java Mathf.clamp(value, 0, added) permits an inverted upper
                    // bound when the reaction removes liquid; f32::clamp does not.
                    added = (Self::MAX_LIQUID - puddle.amount).min(added).max(0.0);
                }
                puddle.amount += added;
            }
        }
    }

    fn react(
        world: &mut World,
        combat: &mut CombatWorld,
        destination: ContentId,
        liquid: ContentId,
        amount: f32,
        tile: TilePosition,
        x: f32,
        y: f32,
        context: PuddleContext,
    ) -> f32 {
        // The Java reactPuddle entry returns zero for a null destination liquid.
        if destination < 0 {
            return 0.0;
        }
        let dest = &world.liquids[destination as usize];
        let incoming = &world.liquids[liquid as usize];
        if (dest.flammability > 0.3 && incoming.temperature > 0.7)
            || (incoming.flammability > 0.3 && dest.temperature > 0.7)
        {
            Fires::create_for_environment(
                world,
                Some(tile),
                context.network_client,
                context.fire_enabled,
                context.env,
            );
            if chance(&mut world.rng, 0.006 * amount as f64) {
                let rotation = world.rng.random_max(360.0);
                // createNet's generated Call executes locally only on the
                // server/offline, after its argument expressions consumed RNG.
                if !context.network_client {
                    let special = combat
                        .special_bullets
                        .expect("Base bullet content is loaded before liquid reactions");
                    combat.create(world, BulletSpawn::new(special.fireball, 0, x, y, rotation));
                    world.puddles.events.push(PuddleEvent::CreateBulletRpc {
                        bullet_type: special.fireball,
                        team: 0,
                        x,
                        y,
                        angle: rotation,
                        damage: -1.0,
                        velocity_scale: 1.0,
                        lifetime_scale: 1.0,
                    });
                }
            }
        } else if dest.temperature > 0.7 && incoming.temperature < 0.55 {
            if chance(&mut world.rng, (0.5 * amount) as f64) {
                Self::effect(world, "steam", x, y, 0.0, Color::WHITE);
            }
            return -0.1 * amount;
        } else if incoming.temperature > 0.7 && dest.temperature < 0.55 {
            if chance(&mut world.rng, (0.8 * amount) as f64) {
                Self::effect(world, "steam", x, y, 0.0, Color::WHITE);
            }
            return -0.7 * amount;
        }
        world.liquids[destination as usize]
            .cell
            .as_ref()
            .map_or(0.0, |cell| cell.react(liquid, amount))
    }

    pub(crate) fn effect(
        world: &mut World,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
    ) {
        world.puddles.events.push(PuddleEvent::Effect {
            name: name.into(),
            x,
            y,
            rotation,
            color,
        });
    }

    /// Called by the shared Groups.all dispatcher, which also contains fires
    /// and weather entities in their original interleaved insertion order.
    pub fn update_one(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        id: EntityId,
        context: PuddleContext,
    ) {
        Puddle::update(world, combat, units, id, context);
    }

    pub(crate) fn detach_displaced(world: &mut World, id: EntityId) {
        // Source's force-removal path does not clear the replacement's tile slot.
        world.all_entities.remove(id);
        // The original retains the entity in the sync mapping and deliberately
        // does not free its pooled state on this path.
        world.puddles.by_id.get_mut(&id).unwrap().added = false;
    }
}

pub(crate) fn chance(random: &mut Rand, probability: f64) -> bool {
    probability >= 1.0 || (random.next_float() as f64) < probability
}
fn chance_delta(random: &mut Rand, probability: f64, delta: f32) -> bool {
    (random.next_float() as f64) < probability * delta as f64
}

pub struct CellPuddleWorld<'a> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub context: PuddleContext,
}
impl CellLiquidWorld for CellPuddleWorld<'_> {
    fn nearby(&self, tile: TilePosition, dx: i32, dy: i32) -> Option<TilePosition> {
        let tile = self.world.tile_at(tile)?;
        self.world
            .tile(tile.x as i32 + dx, tile.y as i32 + dy)
            .map(|tile| tile.pos())
    }
    fn building_liquid(&self, tile: TilePosition, liquid: ContentId) -> Option<f32> {
        Some(self.world.build_at(tile)?.liquids.as_ref()?.get(liquid))
    }
    fn remove_building_liquid(&mut self, tile: TilePosition, liquid: ContentId, amount: f32) {
        self.world
            .build_at_mut(tile)
            .unwrap()
            .liquids
            .as_mut()
            .unwrap()
            .remove(liquid, amount);
    }
    fn deposit(
        &mut self,
        source: TilePosition,
        target: TilePosition,
        liquid: ContentId,
        amount: f32,
    ) {
        Puddles::deposit(
            self.world,
            self.combat,
            target,
            source,
            liquid,
            amount,
            true,
            false,
            self.context,
        );
    }
    fn damage_building(&mut self, tile: TilePosition, amount: f32) {
        let id = self.world.build_at(tile).unwrap().id;
        self.world.damage_building(id, amount);
    }
    fn puddle(&self, tile: TilePosition) -> Option<(ContentId, f32)> {
        Puddles::get(self.world, tile).map(|puddle| (puddle.liquid, puddle.amount))
    }
    fn subtract_puddle(&mut self, tile: TilePosition, amount: f32) {
        Puddles::remove_amount(self.world, tile, amount);
    }
    fn add_puddle_liquid(&mut self, tile: TilePosition, amount: f32) {
        Puddles::get_mut(self.world, tile).unwrap().amount += amount;
    }
    fn remove_puddle(&mut self, tile: TilePosition) {
        Puddles::remove_at(self.world, tile);
    }
    fn neoplasm_reacted(&mut self) {
        self.world.puddles.events.push(PuddleEvent::NeoplasmReact);
    }
}
