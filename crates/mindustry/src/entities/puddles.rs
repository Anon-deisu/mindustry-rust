// Source: core/src/mindustry/entities/Puddles.java
use super::{
    BulletSpawn, CombatWorld, UnitWorld,
    all_group::AllEntity,
    comp::puddle_comp::Puddle,
    draw_group::DrawEntity,
    entity_group,
    entity_pool::{EntityHandle, EntityPoolTask},
    fires::Fires,
    sync_group::SyncEntity,
};
use crate::{
    EntityId, TeamId, TilePosition,
    arc::{
        graphics::Color,
        math::{Mathf, Rand},
    },
    core::{World, runtime_context::UnitFrameContext},
    entities::{Unit, UnitCombatAccess},
    game::{GameState, event_type::Trigger},
    type_::CellLiquidWorld,
    ctype::ContentRef,
    world::{
        Building,
        meta::{Attribute, env},
    },
};
use std::collections::{BTreeMap, HashMap};
use std::io;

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
            env: state.rules.borrow().env,
            network_client,
            headless,
            fire_enabled: state.rules.borrow().fire,
            wave_team: state.rules.borrow().wave_team,
        }
    }
}

/// Visual effects are dispatched by their runtime owner.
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
}

/// Canonical puddle allocations, retained across group removal and pool reuse.
/// World.tiles holds strong references; by_id is only the latest protocol slot.
#[derive(Debug, Default)]
pub struct Puddles {
    pub by_id: BTreeMap<EntityId, Puddle>,
    pub events: Vec<PuddleEvent>,
    retired: HashMap<EntityHandle, Puddle>,
    retained: Vec<Puddle>,
    free_puddles: Vec<Puddle>,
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
                None,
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
        let mut puddle = world.puddles.retired.remove(&handle).unwrap();
        if !world.puddles.pool_created {
            // Pools.free ignores classes for which Pools.get was never called.
            world.puddles.retained.push(puddle);
            return;
        }
        let retain = world.puddles.free_puddles.len() < 5000;
        puddle.reset_generated(world.time, &mut world.rng);
        if retain {
            world.puddles.free_puddles.push(puddle);
        } else {
            world.puddles.retained.push(puddle);
        }
    }

    /// The owning slot itself holds one handle. All additional handles are
    /// live source references (groups, tiles, a callback or the current stack).
    /// Call after the shared free queue releases its own reference entries.
    /// Every canonical allocation, including removed and pooled bodies, for content-edge tracing.
    pub fn objects(&self) -> impl Iterator<Item = &Puddle> {
        self.by_id.values().chain(self.retired.values())
            .chain(self.retained.iter()).chain(self.free_puddles.iter())
    }

    pub fn collect_unreferenced(&mut self) {
        self.retained
            .retain(|puddle| puddle.identity.reference_count() > 1);
    }

    pub fn store_unadded(world: &mut World, puddle: Puddle) -> EntityHandle {
        let identity = puddle.identity.clone();
        if let Some(previous) = world.puddles.by_id.insert(puddle.id, puddle) {
            world.puddles.retained.push(previous);
        }
        world.puddles.collect_unreferenced();
        identity
    }

    /// Own the original save object during afterRead without replacing a live ID slot.
    pub fn retain_unadded(&mut self, puddle: Puddle) -> EntityHandle {
        let reference = puddle.identity.clone();
        self.retained.push(puddle);
        reference
    }

    /// Promote the original afterRead object; do not register its tile again.
    pub fn add_retained(world: &mut World, reference: &EntityHandle) {
        if world.puddles.resolve(reference).added {
            return;
        }
        let puddle = world.puddles.take_live(reference);
        Self::store_unadded(world, puddle);
        Self::add_existing_ref(world, reference);
    }

    pub fn discard_unadded(world: &mut World, identity: &EntityHandle) {
        let puddle = world.puddles.take_live(identity);
        world.puddles.retained.push(puddle);
        world.puddles.collect_unreferenced();
    }

    fn take_live(&mut self, identity: &EntityHandle) -> Puddle {
        if self
            .by_id
            .get(&identity.id())
            .is_some_and(|puddle| puddle.identity.ptr_eq(identity))
        {
            self.by_id.remove(&identity.id()).unwrap()
        } else {
            let index = self
                .retained
                .iter()
                .position(|puddle| puddle.identity.ptr_eq(identity))
                .expect("Referenced Puddle must occupy its canonical live slot");
            self.retained.swap_remove(index)
        }
    }

    pub fn resolve(&self, identity: &EntityHandle) -> &Puddle {
        self.by_id
            .values()
            .chain(self.retired.values())
            .chain(self.retained.iter())
            .chain(self.free_puddles.iter())
            .find(|puddle| puddle.identity.ptr_eq(identity))
            .expect("Referenced Puddle allocation must remain in its canonical owning slot")
    }

    /// Resolve a held Java-style object reference across its canonical owning
    /// slot, including removal earlier in the same generated update method.
    pub fn resolve_mut(&mut self, identity: &EntityHandle) -> &mut Puddle {
        self.by_id
            .values_mut()
            .chain(self.retired.values_mut())
            .chain(self.retained.iter_mut())
            .chain(self.free_puddles.iter_mut())
            .find(|puddle| puddle.identity.ptr_eq(identity))
            .expect("Referenced Puddle allocation must remain in its canonical owning slot")
    }

    pub fn get(world: &World, tile: TilePosition) -> Option<&Puddle> {
        let tile = world.tile_at(tile)?;
        let identity = world.tiles.get_puddle(tile.array(world.width()))?;
        Some(world.puddles.resolve(&identity))
    }

    pub fn get_mut(world: &mut World, tile: TilePosition) -> Option<&mut Puddle> {
        let tile = world.tile_at(tile)?;
        let identity = world.tiles.get_puddle(tile.array(world.width()))?;
        Some(world.puddles.resolve_mut(&identity))
    }

    pub fn has_liquid(world: &World, tile: TilePosition, liquid: &ContentRef) -> bool {
        Self::has_liquid_ref(world, tile, liquid)
    }

    pub fn has_liquid_ref(world: &World, tile: TilePosition, liquid: &ContentRef) -> bool {
        Self::get(world, tile).is_some_and(|puddle| puddle.liquid.as_ref() == Some(liquid) && puddle.amount >= 0.5)
    }

    pub fn register(world: &mut World, id: EntityId) {
        let identity = world.puddles.by_id[&id].identity.clone();
        Self::register_ref(world, &identity);
    }

    pub fn register_ref(world: &mut World, identity: &EntityHandle) {
        let position = world.puddles.resolve(identity).tile;
        let tile = world
            .tile_at(position)
            .expect("Registered puddles have an existing world tile");
        let index = tile.array(world.width());
        world.tiles.set_puddle(index, Some(identity.clone()));
    }

    /// Gameplay deposit and save loading register the tile before generated add.
    pub fn add(world: &mut World, puddle: Puddle) {
        let identity = Self::store_unadded(world, puddle);
        Self::register_ref(world, &identity);
        Self::add_existing_ref(world, &identity);
    }

    /// Generated add for a canonical object already populated by readSync.
    /// afterSync owns tile registration and skips a null liquid.
    pub fn add_existing(world: &mut World, id: EntityId) {
        let identity = world.puddles.by_id[&id].identity.clone();
        Self::add_existing_ref(world, &identity);
    }

    pub fn add_existing_ref(world: &mut World, identity: &EntityHandle) {
        if world.puddles.resolve(identity).added {
            return;
        }
        world.all_entities.add(AllEntity::Puddle(identity.clone()));
        world
            .sync_entities
            .add(SyncEntity::Puddle(identity.clone()));
        world.draw_entities.add(DrawEntity::Puddle(identity.clone()));
        world.puddles.resolve_mut(identity).added = true;
    }

    /// Original Puddles.remove clears the tile slot; entity removal is performed
    /// separately by PuddleComp.remove and the generated entity group lifecycle.
    pub fn remove_tile(world: &mut World, position: TilePosition) {
        if let Some(tile) = world.tile_at(position) {
            let index = tile.array(world.width());
            world.tiles.set_puddle(index, None);
        }
    }

    pub fn remove(world: &mut World, id: EntityId, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        let identity = world.puddles.by_id[&id].identity.clone();
        Self::remove_ref(world, &identity, services);
    }

    pub fn remove_ref(world: &mut World, identity: &EntityHandle, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        if !world.puddles.resolve(identity).added {
            return;
        } // EntityProcess-generated remove guard.
        world
            .all_entities
            .remove(&AllEntity::Puddle(identity.clone()));
        world
            .sync_entities
            .remove(&SyncEntity::Puddle(identity.clone()));
        world.draw_entities.remove(&DrawEntity::Puddle(identity.clone()));
        let mut puddle = world.puddles.take_live(identity);
        puddle.added = false;
        Self::remove_tile(world, puddle.tile);
        if services.net.client() {
            services.net_client.as_deref_mut().unwrap().add_removed_entity(puddle.id);
        }
        world
            .entity_free_queue
            .queue_free(EntityPoolTask::Puddle(puddle.identity.clone()));
        world.puddles.retired.insert(identity.clone(), puddle);
    }

    pub fn remove_at(world: &mut World, tile: TilePosition, services: &mut crate::core::runtime_context::RuntimeServices<'_>) {
        if let Some(identity) = Self::get(world, tile).map(|puddle| puddle.identity.clone()) {
            Self::remove_ref(world, &identity, services);
        }
    }

    pub fn remove_amount(world: &mut World, tile: TilePosition, amount: f32) {
        if let Some(puddle) = Self::get_mut(world, tile) {
            puddle.amount -= amount;
        }
    }

    /// Groups.clear reaches the sync group after removing added all entities.
    /// Its remaining displaced puddles are not added, so their remove guard
    /// skips queueFree and clearing the sync mapping only releases references.
    pub fn clear_sync_mapping(&mut self) {
        self.retained
            .extend(std::mem::take(&mut self.by_id).into_values());
        self.collect_unreferenced();
    }

    pub fn deposit(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        target: TilePosition,
        source: TilePosition,
        liquid: &ContentRef,
        amount: f32,
        initial: bool,
        cap: bool,
        context: PuddleContext,
        owner: Option<&mut Unit>,
    ) -> io::Result<()> {
        Self::deposit_with_detached(
            world, combat, access, frame, target, source, liquid, amount, initial, cap, context,
            owner, None,
        )
    }

    pub fn deposit_with_detached(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        target: TilePosition,
        source: TilePosition,
        liquid: &ContentRef,
        amount: f32,
        initial: bool,
        cap: bool,
        context: PuddleContext,
        owner: Option<&mut Unit>,
        owner_building: Option<&mut Building>,
    ) -> io::Result<()> {
        Self::deposit_with_detached_ref(world, combat, access, frame, target, source, liquid,
            amount, initial, cap, context, owner, owner_building)
    }

    pub fn deposit_ref(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        target: TilePosition,
        source: TilePosition,
        liquid: &ContentRef,
        amount: f32,
        initial: bool,
        cap: bool,
        context: PuddleContext,
        owner: Option<&mut Unit>,
    ) -> io::Result<()> {
        Self::deposit_with_detached_ref(world, combat, access, frame, target, source, liquid,
            amount, initial, cap, context, owner, None)
    }

    pub fn deposit_with_detached_ref(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        target: TilePosition,
        source: TilePosition,
        liquid_ref: &ContentRef,
        amount: f32,
        initial: bool,
        cap: bool,
        context: PuddleContext,
        mut owner: Option<&mut Unit>,
        mut owner_building: Option<&mut Building>,
    ) -> io::Result<()> {
        let Some(tile) = world.tile_at(target) else {
            return Ok(());
        };
        let tile_reference = tile.object_ref();
        let (tile_x, tile_y, tile_floor) = (tile.worldx(), tile.worldy(), tile.floor.clone());
        let source_tile = world
            .tile_at(source)
            .expect("A liquid deposit source is an existing tile");
        let (source_x, source_y) = (source_tile.worldx(), source_tile.worldy());
        let (x, y) = (
            (tile_x + source_x) / 2.0,
            (tile_y + source_y) / 2.0,
        );
        let liquid = world.liquids.resolve(liquid_ref);
        if liquid.will_boil(context.environment_heat) {
            if chance_delta(&mut world.rng, 0.16_f32 as f64, context.delta) {
                frame.emit_plain_effect(
                    &world.timers,
                    &liquid.vapor_effect,
                    x,
                    y,
                    0.0,
                    liquid.gas_color,
                );
            }
            return Ok(());
        }
        if context.env & env::SPACE != 0 {
            // The source evaluates chanceDelta before comparing the two tiles.
            if chance_delta(&mut world.rng, 0.11_f32 as f64, context.delta) && target != source {
                let team = world.build_at(source).map_or(0, |building| building.team);
                let rotation = Mathf::angle(tile_x - source_x, tile_y - source_y)
                    + world.rng.range(50.0);
                let velocity_scale = world.rng.random(0.0, 0.2);
                let lifetime_scale = world.rng.random(0.6, 1.0);
                let special = combat
                    .special_bullets
                    .expect("Base bullet content is loaded before liquid deposition");
                let mut spawn = BulletSpawn::new(special.space_liquid, team, x, y, rotation);
                spawn.velocity_scale = velocity_scale;
                spawn.lifetime_scale = lifetime_scale;
                spawn.data_liquid = Some(liquid_ref.clone());
                combat.create_with_detached(
                    world,
                    spawn,
                    access,
                    owner.as_deref_mut(),
                    owner_building.as_deref_mut(),
                    frame,
                )?;
            }
            return Ok(());
        }
        let floor_liquid = {
            let floor = world.floor(&tile_floor).unwrap();
            floor.is_liquid.then(|| floor.liquid_drop.clone()).flatten()
        };
        if let Some(floor_liquid) = floor_liquid {
            if !liquid.can_stay_on.contains(&floor_liquid) {
                Self::react(
                    world,
                    combat,
                    access,
                    frame,
                    Some(&floor_liquid),
                    liquid_ref,
                    amount,
                    target,
                    x,
                    y,
                    context,
                    owner.as_deref_mut(),
                    owner_building.as_deref_mut(),
                )?;
                if initial {
                    if let Some(puddle) = Self::get(world, target) {
                        if puddle.last_ripple <= world.time - 40.0 {
                            let identity = puddle.identity.clone();
                            let current_floor = &world.resolve_tile(&tile_reference).floor;
                            let color = {
                                let floor = world.floor(current_floor).unwrap();
                                let current_floor_liquid = floor.liquid_drop.as_ref().unwrap();
                                world.liquids.resolve(current_floor_liquid).color
                            };
                            Self::effect(world, frame, "ripple", x, y, 1.0, color);
                            world.puddles.resolve_mut(&identity).last_ripple = world.time;
                        }
                    }
                }
                return Ok(());
            }
        }
        if world.resolve_block(&tile_floor).solid {
            return Ok(());
        }
        let existing = Self::get(world, target)
            .and_then(|puddle| puddle.liquid.clone().map(|liquid| (puddle.identity.clone(), liquid, puddle.x, puddle.y)));
        match existing {
            None => {
                if !context.network_client {
                    let mut puddle = Self::obtain(world);
                    puddle.tile = target;
                    puddle.liquid = Some(liquid_ref.clone());
                    puddle.amount = Mathf::min(amount, Self::MAX_LIQUID);
                    puddle.x = x;
                    puddle.y = y;
                    Self::add(world, puddle);
                }
            }
            Some((identity, current, _, _)) if &current == liquid_ref => {
                let puddle = world.puddles.resolve_mut(&identity);
                puddle.accepting = Mathf::max(amount, puddle.accepting);
                if initial
                    && puddle.last_ripple <= world.time - 40.0
                    && puddle.amount >= Self::MAX_LIQUID / 2.0
                {
                    let color = world.liquids.resolve(liquid_ref).color;
                    Self::effect(world, frame, "ripple", x, y, 1.0, color);
                    world.puddles.resolve_mut(&identity).last_ripple = world.time;
                }
            }
            Some((identity, current, puddle_x, puddle_y)) => {
                let mut added = Self::react(
                    world,
                    combat,
                    access,
                    frame,
                    Some(&current),
                    liquid_ref,
                    amount,
                    target,
                    (puddle_x + source_x) / 2.0,
                    (puddle_y + source_y) / 2.0,
                    context,
                    owner.as_deref_mut(),
                    owner_building.as_deref_mut(),
                )?;
                let puddle = world.puddles.resolve_mut(&identity);
                if cap {
                    // Java Mathf.clamp(value, 0, added) permits an inverted upper
                    // bound when the reaction removes liquid; f32::clamp does not.
                    added = Mathf::clamp_range(Self::MAX_LIQUID - puddle.amount, 0.0, added);
                }
                puddle.amount += added;
            }
        }
        Ok(())
    }

    fn react(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        destination: Option<&ContentRef>,
        liquid: &ContentRef,
        amount: f32,
        tile: TilePosition,
        x: f32,
        y: f32,
        context: PuddleContext,
        mut owner: Option<&mut Unit>,
        mut owner_building: Option<&mut Building>,
    ) -> io::Result<f32> {
        // The Java reactPuddle entry returns zero for a null destination liquid.
        let Some(destination) = destination else {
            return Ok(0.0);
        };
        let dest = world.liquids.resolve(destination);
        let incoming = world.liquids.resolve(liquid);
        if (dest.flammability > 0.3 && incoming.temperature > 0.7)
            || (incoming.flammability > 0.3 && dest.temperature > 0.7)
        {
            if Fires::create_for_environment(
                world,
                Some(tile),
                context.network_client,
                context.fire_enabled,
                context.env,
            ) {
                frame.fire_combat_trigger(
                    world, access, combat, Trigger::FireCreate,
                    owner.as_deref_mut(), owner_building.as_deref_mut(),
                )?;
            }
            if chance(&mut world.rng, 0.006 * amount as f64) {
                let rotation = world.rng.random_max(360.0);
                // Arguments consume randomness before the generated Call's
                // local execution, synchronous event and network-send gates.
                let special = combat
                    .special_bullets
                    .expect("Base bullet content is loaded before liquid reactions");
                combat.create_net_with_detached(
                    world,
                    BulletSpawn::new(special.fireball, 0, x, y, rotation),
                    access,
                    owner,
                    owner_building,
                    frame,
                )?;
            }
        } else if dest.temperature > 0.7 && incoming.temperature < 0.55 {
            if chance(&mut world.rng, (0.5 * amount) as f64) {
                Self::effect(world, frame, "steam", x, y, 0.0, Color::WHITE);
            }
            return Ok(-0.1 * amount);
        } else if incoming.temperature > 0.7 && dest.temperature < 0.55 {
            if chance(&mut world.rng, (0.8 * amount) as f64) {
                Self::effect(world, frame, "steam", x, y, 0.0, Color::WHITE);
            }
            return Ok(-0.7 * amount);
        }
        Ok(world.liquids.resolve(destination)
            .cell
            .as_ref()
            .map_or(0.0, |cell| cell.react(liquid, amount)))
    }

    pub(crate) fn effect(
        world: &World,
        frame: &mut UnitFrameContext<'_, '_>,
        name: &str,
        x: f32,
        y: f32,
        rotation: f32,
        color: Color,
    ) {
        frame.emit_plain_effect(&world.timers, name, x, y, rotation, color);
    }

    /// Called by the shared Groups.all dispatcher, which also contains fires
    /// and weather entities in their original interleaved insertion order.
    pub fn update_one(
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
        Puddle::update_ref(world, combat, units, identity, context, frame)?;
        // Generated PuddleComp early returns break its labeled component block;
        // SyncComp still runs on the same allocation, including after removal.
        if frame.services.net.client() {
            crate::io::world_entity_sync::interpolate_puddle(
                world.puddles.resolve_mut(identity),
                crate::arc::util::Time::millis(),
            );
        }
        Ok(())
    }

    pub(crate) fn detach_displaced(world: &mut World, identity: &EntityHandle) {
        // Source's force-removal path does not clear the replacement's tile slot.
        world
            .all_entities
            .remove_direct(&AllEntity::Puddle(identity.clone()));
        world
            .draw_entities
            .remove_direct(&DrawEntity::Puddle(identity.clone()));
        // The original retains the entity in the sync mapping and deliberately
        // does not free its pooled state on this path.
        world.puddles.resolve_mut(identity).added = false;
    }
}

pub(crate) fn chance(random: &mut Rand, probability: f64) -> bool {
    probability >= 1.0 || (random.next_float() as f64) < probability
}
fn chance_delta(random: &mut Rand, probability: f64, delta: f32) -> bool {
    (random.next_float() as f64) < probability * delta as f64
}

pub struct CellPuddleWorld<'a, 'units, 'frame, 'services> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub access: &'a mut UnitCombatAccess<'units>,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub context: PuddleContext,
}
impl CellLiquidWorld for CellPuddleWorld<'_, '_, '_, '_> {
    fn cell(&self, liquid: &ContentRef) -> &crate::type_::CellLiquid {
        self.world.liquids.resolve(liquid).cell.as_ref().unwrap()
    }
    fn nearby(&self, tile: TilePosition, dx: i32, dy: i32) -> Option<TilePosition> {
        let tile = self.world.tile_at(tile)?;
        self.world
            .tile(tile.x as i32 + dx, tile.y as i32 + dy)
            .map(|tile| tile.pos())
    }
    fn building_liquid(&self, tile: TilePosition, liquid: &ContentRef) -> Option<f32> {
        Some(self.world.build_at(tile)?.liquids.as_ref()?.get(liquid))
    }
    fn remove_building_liquid(&mut self, tile: TilePosition, liquid: &ContentRef, amount: f32) {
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
        liquid: &ContentRef,
        amount: f32,
    ) -> io::Result<()> {
        Puddles::deposit_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            target,
            source,
            liquid,
            amount,
            true,
            false,
            self.context,
            None,
        )
    }
    fn damage_building(&mut self, tile: TilePosition, amount: f32) -> io::Result<()> {
        let building = self.world.build_at(tile).unwrap().object_ref();
        crate::world::blocks::defense::block_unit_world::damage_building_direct_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            &building,
            amount,
            None,
            None,
        )
    }
    fn puddle(&self, tile: TilePosition) -> Option<(ContentRef, f32)> {
        Puddles::get(self.world, tile).and_then(|puddle| puddle.liquid.clone().map(|liquid| (liquid, puddle.amount)))
    }
    fn subtract_puddle(&mut self, tile: TilePosition, amount: f32) {
        Puddles::remove_amount(self.world, tile, amount);
    }
    fn add_puddle_liquid(&mut self, tile: TilePosition, amount: f32) {
        Puddles::get_mut(self.world, tile).unwrap().amount += amount;
    }
    fn remove_puddle(&mut self, tile: TilePosition) {
        Puddles::remove_at(self.world, tile, self.frame.services);
    }
    fn neoplasm_reacted(&mut self) -> io::Result<()> {
        self.frame
            .fire_trigger(self.world, self.access, self.combat, Trigger::NeoplasmReact)
    }
}
