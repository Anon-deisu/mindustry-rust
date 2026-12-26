// Source: core/src/mindustry/entities/comp/BlockUnitComp.java
// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/Tile.java (buildDestroyed)
use crate::{
    ContentId, EntityId, TeamId, TilePosition,
    arc::math::Mathf,
    core::World,
    entities::{
        BulletSpawn, CombatWorld, UnitCombatAccess, UnitWorld,
        comp::block_unit_comp::BlockUnitContext,
        puddles::{PuddleContext, Puddles},
        simulation_timers::SimulationTask,
    },
    game::GameState,
    world::{Block, Building, blocks::payloads::BuildPayload},
};

/// Synchronous collaborators owned by the application/network/entity lifetimes.
/// No implementation may replace these calls with a deferred observation queue.
pub trait BuildingLifecycleHooks {
    /// Executes the generated Call.buildDestroyed RPC dispatch and returns whether its local body runs.
    fn call_build_destroyed(&mut self, building: &Building) -> bool;
    fn block_destroyed(&mut self, world: &mut World, state: &mut GameState, tile: TilePosition);
    fn building_team_changed(
        &mut self,
        world: &mut World,
        state: &mut GameState,
        previous: TeamId,
        building: EntityId,
    );
    fn update_pathfinder(
        &mut self,
        world: &World,
        state: &GameState,
        tile: TilePosition,
        network_client: bool,
    );
    fn build_health_update(&mut self, building: &Building);
    fn rubble(&mut self, world: &mut World, x: f32, y: f32, size: i32);
    /// Retains the unique removed object while a BlockUnit still refers to it.
    fn retain_removed_building(&mut self, building: Building);
    fn removed_building(&self, id: EntityId) -> Option<&Building>;
    fn removed_building_mut(&mut self, id: EntityId) -> Option<&mut Building>;
    /// The source registers a fresh graph updater even for an unplaced payload.
    fn reflow_carried_power(&mut self, world: &mut World, payload: &mut BuildPayload);
}

pub struct BlockUnitWorldContext<'a> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub units: &'a mut UnitWorld,
    pub state: &'a mut GameState,
    pub hooks: &'a mut dyn BuildingLifecycleHooks,
    pub network_client: bool,
    pub network_server: bool,
    pub headless: bool,
}

#[derive(Clone)]
pub struct BuildingSplashTask {
    pub x: f32,
    pub y: f32,
    pub size: i32,
    pub liquid: ContentId,
    pub amount: f32,
}

pub fn run_building_splash(
    world: &mut World,
    combat: &mut CombatWorld,
    task: BuildingSplashTask,
    context: PuddleContext,
) {
    let x = task.x + world.rng.range(task.size as f32 * 8.0 / 2.0);
    let y = task.y + world.rng.range(task.size as f32 * 8.0 / 2.0);
    if let Some(tile) = world.tile_world(x, y) {
        let tile = tile.pos();
        Puddles::deposit(
            world,
            combat,
            tile,
            tile,
            task.liquid,
            task.amount,
            true,
            true,
            context,
        );
    }
}

/// Values read during onDestroyed, not a cloned or second live Building.
struct DestroyPlan {
    id: EntityId,
    team: TeamId,
    x: f32,
    y: f32,
    block: Block,
    explosiveness: f32,
    flammability: f32,
    power: f32,
    liquids: Vec<(ContentId, f32)>,
    rubble: bool,
    control_unit: Option<EntityId>,
}

impl BlockUnitWorldContext<'_> {
    fn destroy_plan(&self, id: EntityId) -> DestroyPlan {
        let building = self.building(id).unwrap();
        let block = self.world.block(building.block);
        let mut explosiveness = block.base_explosiveness;
        let mut flammability = 0.0;
        let mut power = 0.0;
        if block.has_items {
            for item in &self.world.items {
                let amount = building
                    .items
                    .as_ref()
                    .unwrap()
                    .get(item.id)
                    .min(block.item_capacity) as f32;
                explosiveness += item.explosiveness * amount;
                flammability += item.flammability * amount;
                power += item.charge * amount.powf(1.1) * 150.0;
            }
        }
        let mut liquids = Vec::new();
        if block.has_liquids {
            let module = building.liquids.as_ref().unwrap();
            flammability += module.sum(|liquid, amount| {
                self.world.liquids[liquid as usize].flammability * amount / 2.0
            });
            explosiveness += module.sum(|liquid, amount| {
                self.world.liquids[liquid as usize].explosiveness * amount / 2.0
            });
            module.each(|liquid, amount| liquids.push((liquid, amount)));
        }
        if let Some(consumer) = &block.cons_power {
            if consumer.buffered {
                power += building.power.as_ref().unwrap().status * consumer.capacity;
            }
        }
        let floor = self
            .world
            .tile_at(building.tile)
            .map_or(crate::content::Blocks::AIR, |tile| tile.floor);
        let floor = &self.world.floors[&floor];
        let control_unit = self
            .world
            .defense
            .turrets
            .states
            .get(&id)
            .map(|state| state.control_unit_id)
            .or_else(|| {
                BuildPayload::find_carried(self.world, self.units, id)
                    .and_then(|payload| payload.defense.as_ref())
                    .and_then(|state| state.turret.as_ref())
                    .map(|state| state.control_unit_id)
            });
        DestroyPlan {
            id,
            team: building.team,
            x: building.x,
            y: building.y,
            block: block.clone(),
            explosiveness,
            flammability,
            power,
            liquids,
            rubble: block.create_rubble && !floor.block.solid && !floor.is_liquid,
            control_unit,
        }
    }

    fn on_destroyed(&mut self, plan: &DestroyPlan) {
        if self.state.rules.damage_explosions {
            for &(liquid, amount) in &plan.liquids {
                let splash = (amount / 4.0).clamp(0.0, 10.0);
                let mut i = 0;
                while (i as f32) < (amount / 5.0).clamp(0.0, 30.0) {
                    self.world.timers.schedule(
                        i as f32 / 2.0,
                        SimulationTask::BuildingSplash(BuildingSplashTask {
                            x: plan.x,
                            y: plan.y,
                            size: plan.block.size,
                            liquid,
                            amount: splash,
                        }),
                    );
                    i += 1;
                }
            }
        }
        self.combat.dynamic_explosion(
            self.world,
            &mut UnitCombatAccess::new(self.units, &self.state.rules),
            plan.x,
            plan.y,
            plan.flammability * plan.block.flammability_scale,
            plan.explosiveness * 3.5 * plan.block.explosiveness_scale,
            plan.power,
            8.0 * plan.block.size as f32 / 2.0,
            self.state.rules.damage_explosions,
            true,
            None,
            plan.block.destroy_effect.clone(),
            plan.block.base_shake,
        );
        if plan.rubble {
            self.hooks
                .rubble(self.world, plan.x, plan.y, plan.block.size);
        }
        if !self.headless {
            let pitch = self
                .world
                .rng
                .random(plan.block.destroy_pitch_min, plan.block.destroy_pitch_max);
            let sound = plan.block.destroy_sound(&mut self.world.rng).to_owned();
            self.destroy_sound(plan, sound, pitch);
            if plan.explosiveness > 40.0 {
                let sound = if self.world.rng.chance(0.5) {
                    "blockExplodeExplosive"
                } else {
                    "blockExplodeExplosiveAlt"
                };
                let pitch = self
                    .world
                    .rng
                    .random(plan.block.destroy_pitch_min, plan.block.destroy_pitch_max);
                self.destroy_sound(plan, sound.into(), pitch);
            } else if plan.flammability > 5.0 {
                let pitch = self
                    .world
                    .rng
                    .random(plan.block.destroy_pitch_min, plan.block.destroy_pitch_max);
                self.destroy_sound(plan, "blockExplodeFlammable".into(), pitch);
            }
            if plan.power > 30000.0 {
                let pitch = self
                    .world
                    .rng
                    .random(plan.block.destroy_pitch_min, plan.block.destroy_pitch_max);
                self.destroy_sound(plan, "blockExplodeElectricBig".into(), pitch);
            } else if plan.power > 2000.0 {
                let pitch = self
                    .world
                    .rng
                    .random(plan.block.destroy_pitch_min, plan.block.destroy_pitch_max);
                self.destroy_sound(plan, "blockExplodeElectric".into(), pitch);
            }
        }
        if let Some(config) = self.world.defense.turrets.blocks.get(&plan.block.id) {
            if config.loop_sound != "none" {
                self.world
                    .defense
                    .turrets
                    .events
                    .push(super::turrets::turret::TurretEvent::Loop {
                        building: plan.id,
                        name: config.loop_sound.clone(),
                        x: plan.x,
                        y: plan.y,
                        playing: false,
                        volume: 0.0,
                    });
            }
        }
    }

    fn destroy_sound(&mut self, plan: &DestroyPlan, name: String, pitch: f32) {
        self.combat
            .events
            .push(crate::entities::combat_world::CombatEvent::Sound {
                name,
                x: plan.x,
                y: plan.y,
                pitch,
                volume: plan.block.destroy_sound_volume,
            });
    }

    fn after_destroyed(&mut self, plan: &DestroyPlan) {
        if let Some(bullet) = plan.block.destroy_bullet {
            let team = if plan.block.destroy_bullet_same_team {
                plan.team
            } else {
                0
            };
            let mut spawn = BulletSpawn::new(
                bullet,
                team,
                plan.x,
                plan.y,
                Mathf::random_seed_max(plan.id as i64, 360.0),
            );
            spawn.owner = Some(plan.id);
            spawn.shooter = plan.control_unit;
            spawn.damage_multiplier = self.state.rules.block_damage(plan.team);
            self.combat.create_with_units(
                self.world,
                spawn,
                &mut UnitCombatAccess::new(self.units, &self.state.rules),
            );
        }
    }

    fn health_changed(&mut self, id: EntityId) {
        if self.network_server {
            let building = self
                .world
                .buildings
                .get(&id)
                .or_else(|| {
                    BuildPayload::find_carried(self.world, self.units, id)
                        .map(|payload| &payload.build)
                })
                .unwrap();
            self.hooks.build_health_update(building);
        }
        let mut indexer = std::mem::take(&mut self.world.block_indexer);
        indexer.notify_health_changed(self.building(id).unwrap());
        self.world.block_indexer = indexer;
    }

    pub fn killed(&mut self, id: EntityId) {
        let tile = self.building(id).unwrap().tile;
        if let Some(building) = self.world.buildings.get_mut(&id) {
            building.dead = true;
        } else {
            let (mut payload, location) =
                BuildPayload::take_carried(self.world, self.units, id).unwrap();
            payload.build.dead = true;
            location.restore(self.world, self.units, payload);
        }
        self.hooks.block_destroyed(self.world, self.state, tile);
        let plan = self.destroy_plan(id);
        self.on_destroyed(&plan);
        if let Some(building) = self.world.take_building(id) {
            self.hooks.retain_removed_building(building);
        }
        if let Some(proxy_id) = plan.control_unit {
            if let Some(proxy) = self.units.block_units.get_mut(&proxy_id) {
                proxy.unit.dead = true;
                proxy.unit.added = false;
            }
        }
        self.after_destroyed(&plan);
    }

    fn check_allow_update(&mut self, id: EntityId) {
        let building = self.building(id).unwrap();
        let block = self.world.block(building.block);
        let rules = &self.state.rules;
        let allowed = building.team != 0
            && block.supports_env(rules.env)
            && (rules.editor
                || block.privileged
                || !rules.limit_map_area
                || !rules.disable_outside_area
                || (building.tile_x() >= rules.limit_x
                    && building.tile_y() >= rules.limit_y
                    && building.tile_x() <= rules.limit_x + rules.limit_width
                    && building.tile_y() <= rules.limit_y + rules.limit_height));
        if !allowed {
            if let Some(building) = self.world.buildings.get_mut(&id) {
                building.enabled = false;
            } else {
                let (mut payload, location) =
                    BuildPayload::take_carried(self.world, self.units, id).unwrap();
                payload.build.enabled = false;
                location.restore(self.world, self.units, payload);
            }
        }
    }
}

impl BlockUnitContext for BlockUnitWorldContext<'_> {
    fn building(&self, id: EntityId) -> Option<&Building> {
        self.world
            .buildings
            .get(&id)
            .or_else(|| {
                BuildPayload::find_carried(self.world, self.units, id).map(|payload| &payload.build)
            })
            .or_else(|| self.hooks.removed_building(id))
    }
    fn block(&self, id: ContentId) -> &Block {
        self.world.block(id)
    }
    fn is_building_valid(&self, id: EntityId) -> bool {
        self.building(id).is_some_and(|building| {
            !building.dead
                && self
                    .world
                    .tile_at(building.tile)
                    .is_some_and(|tile| tile.build == Some(id))
        })
    }
    fn kill_building(&mut self, id: EntityId) {
        let building = self
            .world
            .buildings
            .get(&id)
            .or_else(|| {
                BuildPayload::find_carried(self.world, self.units, id).map(|payload| &payload.build)
            })
            .unwrap();
        if self.hooks.call_build_destroyed(building) {
            self.killed(id);
        }
    }
    fn damage_building(&mut self, id: EntityId, amount: f32, _with_effect: bool) {
        let building = self.building(id).unwrap();
        if building.dead {
            return;
        }
        let multiplier = self.state.rules.block_health(building.team);
        let damage = if Mathf::zero(multiplier) {
            building.health + 1.0
        } else {
            amount / multiplier
        };
        if let Some(mut building) = self.world.buildings.remove(&id) {
            building.last_damage_time = self.world.time;
            if !self.network_client {
                building.health -= self.world.defense.filter_damage(&building, damage);
            }
            self.world.buildings.insert(id, building);
        } else {
            let (mut payload, location) =
                BuildPayload::take_carried(self.world, self.units, id).unwrap();
            payload.build.last_damage_time = self.world.time;
            if !self.network_client {
                payload.build.health -= payload.defense.as_mut().map_or(damage, |state| {
                    state.filter_damage(self.world, &payload.build, damage)
                });
            }
            location.restore(self.world, self.units, payload);
        }
        self.health_changed(id);
        if self.building(id).unwrap().health <= 0.0 {
            self.kill_building(id);
        }
    }
    fn change_building_team(&mut self, id: EntityId, next: TeamId) {
        if self.building(id).unwrap().team == next {
            return;
        }
        let block = self.building(id).unwrap().block;
        let last = self
            .world
            .block(block)
            .force_team
            .unwrap_or(self.building(id).unwrap().team);
        if last == next {
            if let Some(building) = self.world.buildings.get_mut(&id) {
                building.team = last;
            } else {
                let (mut payload, location) =
                    BuildPayload::take_carried(self.world, self.units, id).unwrap();
                payload.build.team = last;
                location.restore(self.world, self.units, payload);
            }
            return;
        }
        let valid = self.is_building_valid(id);
        let tile = self.building(id).unwrap().tile;
        if valid {
            // forceTeam assignment occurs before removal, as in BuildingComp.changeTeam.
            self.world.buildings.get_mut(&id).unwrap().team = last;
            let mut indexer = std::mem::take(&mut self.world.block_indexer);
            indexer.remove_index(self.world, self.world.tile_at(tile).unwrap());
            self.world.block_indexer = indexer;
        }
        if let Some(building) = self.world.buildings.get_mut(&id) {
            building.team = next;
            if building.power.is_some() {
                self.world.change_team_power(tile);
            }
        } else {
            let (mut payload, location) =
                BuildPayload::take_carried(self.world, self.units, id).unwrap();
            payload.build.team = next;
            if payload.build.power.is_some() {
                self.hooks.reflow_carried_power(self.world, &mut payload);
            }
            location.restore(self.world, self.units, payload);
        }
        if valid {
            let mut indexer = std::mem::take(&mut self.world.block_indexer);
            indexer.add_index(self.world, self.world.tile_at(tile).unwrap());
            self.world.block_indexer = indexer;
            self.hooks
                .building_team_changed(self.world, self.state, last, id);
            self.hooks
                .update_pathfinder(self.world, self.state, tile, self.network_client);
            self.world.rebuild_proximity();
        }
        self.check_allow_update(id);
    }
}
