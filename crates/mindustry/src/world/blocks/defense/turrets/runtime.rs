// Source: core/src/mindustry/world/blocks/defense/turrets/Turret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/ItemTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/LiquidTurret.java
// Source: core/src/mindustry/world/blocks/defense/turrets/PowerTurret.java
use super::{
    Turret, TurretBuild, TurretDefinition,
    point_defense_turret::{PointDefenseBuild, PointDefenseTurret},
    turret::{TurretEvent, TurretTargetId},
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{
        graphics::Color,
        math::{Angles, Mathf, Vec2},
    },
    core::World,
    entities::{
        BulletSpawn, CombatWorld, UnitWorld, pattern::Shot, predict::Predict, unit_sorts::UnitSort,
        units::weapon_mount::WeaponTargetId,
    },
    game::{FogControl, Rules, Teams},
    world::{
        Building,
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::{
    cell::Cell,
    collections::BTreeMap,
    io::{Read, Write},
};

#[derive(Default)]
pub struct TurretRuntime {
    pub blocks: BTreeMap<ContentId, TurretDefinition>,
    pub states: BTreeMap<EntityId, TurretBuild>,
    pub events: Vec<TurretEvent>,
    pub point_blocks: BTreeMap<ContentId, PointDefenseTurret>,
    pub point_states: BTreeMap<EntityId, PointDefenseBuild>,
}
#[derive(Clone)]
pub struct TurretShotTask {
    pub building: EntityId,
    pub barrel: i32,
    pub bullet: ContentId,
    pub shot: Shot,
}
pub fn run_turret_shot(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    task: TurretShotTask,
) {
    if !world.buildings.contains_key(&task.building) {
        if let Some((mut payload, location)) =
            crate::world::blocks::payloads::BuildPayload::take_carried(world, units, task.building)
        {
            run_payload_turret_shot(world, units, combat, &mut payload, &task);
            location.restore(world, units, payload);
        }
        return;
    }
    let Some(mut building) = world.buildings.remove(&task.building) else {
        return;
    };
    let config = world.defense.turrets.blocks[&building.block].clone();
    let mut state = world.defense.turrets.states.remove(&task.building).unwrap();
    let previous = state.barrel_counter;
    state.barrel_counter = task.barrel;
    let rules = units.rules.clone();
    let cheating = rules.teams.get(building.team).cheat;
    state.fire_bullet(
        &config,
        &mut building,
        task.bullet,
        &task.shot,
        world,
        combat,
        units,
        &rules,
        cheating,
    );
    state.barrel_counter = previous;
    world.defense.turrets.events.append(&mut state.events);
    world.defense.turrets.states.insert(task.building, state);
    world.buildings.insert(task.building, building);
}
pub fn run_payload_turret_shot(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    payload: &mut crate::world::blocks::payloads::BuildPayload,
    task: &TurretShotTask,
) {
    let config = world.defense.turrets.blocks[&payload.build.block].clone();
    let state = payload.defense.as_mut().unwrap().turret.as_mut().unwrap();
    let previous = state.barrel_counter;
    state.barrel_counter = task.barrel;
    let rules = units.rules.clone();
    let cheating = rules.teams.get(payload.build.team).cheat;
    state.fire_bullet(
        &config,
        &mut payload.build,
        task.bullet,
        &task.shot,
        world,
        combat,
        units,
        &rules,
        cheating,
    );
    state.barrel_counter = previous;
    world.defense.turrets.events.append(&mut state.events);
}
impl TurretRuntime {
    /// Rebind derived definition lookup tables after content patches; loaded ammo amounts are unchanged.
    pub fn refresh_ammo_multipliers(
        &mut self,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) {
        for config in self.blocks.values_mut() {
            match config {
                TurretDefinition::Item(item) => {
                    item.ammo_multipliers.clear();
                    for &(content, bullet) in &item.ammo_types {
                        item.ammo_multipliers
                            .insert(content, bullets[bullet as usize].ammo_multiplier);
                    }
                }
                TurretDefinition::Liquid(liquid) => {
                    liquid.ammo_multipliers.clear();
                    for &(content, bullet) in &liquid.ammo_types {
                        liquid
                            .ammo_multipliers
                            .insert(content, bullets[bullet as usize].ammo_multiplier);
                    }
                }
                _ => {}
            }
        }
    }
    pub fn control_unit(
        world: &World,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        building_id: EntityId,
    ) -> EntityId {
        let building = &world.buildings[&building_id];
        let config = &world.defense.turrets.blocks[&building.block];
        world.defense.turrets.states[&building_id].sync_control_unit(config, building, world, units)
    }
    fn update_point(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        rules: &Rules,
        id: EntityId,
        delta: f32,
    ) {
        let mut building = world.buildings.remove(&id).unwrap();
        if building.sleeping {
            world.buildings.insert(id, building);
            return;
        }
        let config = world.defense.turrets.point_blocks[&building.block].clone();
        let mut state = world.defense.turrets.point_states.remove(&id).unwrap();
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&building);
        consumption.should_consume = state.should_consume(&building);
        consumption.cheating = rules.teams.get(building.team).cheat;
        building.update_consumption(
            &world.blocks[building.block as usize],
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        let mut events = Vec::new();
        if building.enabled || !config.block.no_update_disabled {
            state.update_tile(
                &config,
                &mut building,
                world,
                combat,
                units,
                rules,
                delta,
                &mut events,
            );
        }
        world.defense.turrets.events.append(&mut events);
        world.defense.turrets.point_states.insert(id, state);
        world.buildings.insert(id, building);
    }
    pub fn control_shoot_target(
        world: &mut World,
        units: &UnitWorld,
        combat: &CombatWorld,
        id: EntityId,
        target: Option<WeaponTargetId>,
        shooting: bool,
        delta: f32,
    ) -> bool {
        let building = &world.buildings[&id];
        let Some(config) = world.defense.turrets.blocks.get(&building.block) else {
            return false;
        };
        let target = target.and_then(|target| match target {
            WeaponTargetId::Bullet(id) => combat.bullets.get(&id).map(|bullet| TargetSnapshot {
                position: Vec2::new(bullet.x, bullet.y),
                delta: Vec2::new(bullet.x - bullet.last_x, bullet.y - bullet.last_y),
                hit_size: combat.bullet_types[bullet.type_id as usize].hit_size,
                team: bullet.team,
                valid: bullet.added,
            }),
            WeaponTargetId::Unit(id) => units.units.get(&id).map(|u| TargetSnapshot {
                position: Vec2::new(u.x, u.y),
                delta: Vec2::new(u.delta_x, u.delta_y),
                hit_size: u.hit_size,
                team: u.team,
                valid: u.is_valid(),
            }),
            WeaponTargetId::Building(id) => world.buildings.get(&id).map(|b| TargetSnapshot {
                position: Vec2::new(b.x, b.y),
                delta: Vec2::ZERO,
                hit_size: world.block(b.block).size as f32 * 8.0,
                team: b.team,
                valid: !b.dead,
            }),
            WeaponTargetId::Position {
                team,
                x_bits,
                y_bits,
            } => Some(TargetSnapshot {
                position: Vec2::new(f32::from_bits(x_bits), f32::from_bits(y_bits)),
                delta: Vec2::ZERO,
                hit_size: 0.0,
                team,
                valid: true,
            }),
        });
        let state = world.defense.turrets.states.get_mut(&id).unwrap();
        if state.controlled() {
            return true;
        }
        state.logic_control_time = Turret::LOGIC_CONTROL_COOLDOWN;
        state.logic_shooting = shooting;
        let cheating = world.logistics.cheating_teams.contains(&building.team);
        if let Some(target) = target {
            if state.has_ammo(config, building, &combat.bullet_types, cheating) {
                let bullet =
                    &combat.bullet_types[state.peek_ammo(config, building).unwrap() as usize];
                let offset = if config.accurate_delay && !config.move_while_charging {
                    Vec2::new(
                        target.delta.x * config.shoot.base().first_shot_delay / delta,
                        target.delta.y * config.shoot.base().first_shot_delay / delta,
                    )
                } else {
                    Vec2::ZERO
                };
                state.target_pos = if config.predict_target && bullet.speed >= 0.01 {
                    Predict::intercept_moving(
                        Vec2::new(building.x, building.y),
                        Vec2::ZERO,
                        target.position,
                        target.delta,
                        offset,
                        true,
                        bullet.speed,
                        delta,
                    )
                } else {
                    target.position
                };
                if state.target_pos.x == 0.0 && state.target_pos.y == 0.0 {
                    state.target_pos = target.position;
                }
            }
        }
        true
    }
    pub fn sense(&self, building: &Building, sensor: crate::logic::LAccess) -> Option<f64> {
        use crate::logic::LAccess;
        let config = self.blocks.get(&building.block)?;
        let state = &self.states[&building.id];
        Some(match sensor {
            LAccess::Ammo => {
                if let TurretDefinition::Power(config) = config {
                    config.ammo_fraction(building) as f64
                } else {
                    state.total_ammo as f64
                }
            }
            LAccess::AmmoCapacity => {
                if matches!(config, TurretDefinition::Power(_)) {
                    1.0
                } else {
                    config.max_ammo as f64
                }
            }
            LAccess::Heat if matches!(config, TurretDefinition::Power(_)) => {
                if config.heat_requirement > 0.0 {
                    state.heat_req as f64
                } else {
                    f64::NAN
                }
            }
            LAccess::Rotation => state.rotation as f64,
            LAccess::ShootX => (state.target_pos.x / 8.0) as f64,
            LAccess::ShootY => (state.target_pos.y / 8.0) as f64,
            LAccess::Shooting => {
                if state.is_shooting {
                    1.0
                } else {
                    0.0
                }
            }
            LAccess::Progress => state.progress(config) as f64,
            _ => return None,
        })
    }
    pub fn ammo_content(&self, building: &Building) -> Option<crate::ctype::ContentKey> {
        use crate::ctype::{ContentKey, ContentType};
        match self.blocks.get(&building.block)? {
            TurretDefinition::Item(_) => {
                self.states[&building.id]
                    .ammo
                    .last()
                    .map(|entry| ContentKey {
                        content_type: ContentType::Item,
                        id: entry.item,
                    })
            }
            TurretDefinition::Liquid(_) => Some(ContentKey {
                content_type: ContentType::Liquid,
                id: building.liquids.as_ref().unwrap().current(),
            }),
            _ => None,
        }
    }
    pub fn load_drawers(world: &mut World, regions: &dyn crate::graphics::draw::RegionSource) {
        for (&id, config) in &mut world.defense.turrets.blocks {
            config.drawer.load(&mut world.blocks[id as usize], regions);
        }
    }
    pub fn draw_building(
        world: &World,
        building: &Building,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut crate::graphics::draw::DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::lod::Lod,
    ) -> bool {
        if let Some(config) = world.defense.turrets.point_blocks.get(&building.block) {
            world.defense.turrets.point_states[&building.id].draw(config, building, regions, draw);
            return true;
        }
        let Some(config) = world.defense.turrets.blocks.get(&building.block) else {
            return false;
        };
        let state = &world.defense.turrets.states[&building.id];
        config.drawer.draw(
            &crate::world::draw::DrawContext {
                world,
                building,
                block: world.block(building.block),
                warmup: state.shoot_warmup,
                total_progress: world.time,
                progress: state.progress(config),
                heat: state.heat,
                heat_fraction: state.heat_req / config.heat_requirement,
                heat_requirement: config.heat_requirement,
                lod,
                side_heat: state.side_heat,
                liquid_drop: None,
                output_liquids: &[],
                liquid_output_directions: &[],
            },
            regions,
            draw,
            random,
        );
        true
    }
    pub fn register(&mut self, definition: TurretDefinition) {
        self.blocks.insert(definition.block.id, definition);
    }
    pub fn register_point(&mut self, definition: PointDefenseTurret) {
        self.point_blocks.insert(definition.block.id, definition);
    }
    pub fn handles(&self, block: ContentId) -> bool {
        self.blocks.contains_key(&block) || self.point_blocks.contains_key(&block)
    }
    pub fn remove(&mut self, id: EntityId) {
        self.states.remove(&id);
        self.point_states.remove(&id);
    }
    pub fn begin_update(&mut self, world: &World) {
        self.states.retain(|id, _| world.buildings.contains_key(id));
        self.point_states
            .retain(|id, _| world.buildings.contains_key(id));
    }
    pub fn created(&mut self, building: &Building) {
        if let Some(config) = self.point_blocks.get(&building.block) {
            let mut state = PointDefenseBuild::default();
            state.block = building.block;
            state.base.base.placed(&config.base.base);
            self.point_states.insert(building.id, state);
            return;
        }
        let Some(config) = self.blocks.get(&building.block) else {
            return;
        };
        let mut state = TurretBuild::default();
        state.block = config.block.id;
        state.rotation = building.rotation as f32 * 90.0;
        state.activation_timer = config.activation_time;
        self.states.insert(building.id, state);
    }
    pub fn accept_item(&self, building: &Building, item: ContentId) -> Option<bool> {
        let config = self.blocks.get(&building.block)?;
        Some(match config {
            TurretDefinition::Item(config) => {
                let total = self
                    .states
                    .get(&building.id)
                    .map_or(0, |state| state.total_ammo);
                config
                    .ammo_multipliers
                    .get(&item)
                    .is_some_and(|multiplier| total as f32 + multiplier <= config.max_ammo as f32)
            }
            TurretDefinition::Liquid(_) => false,
            _ => return None,
        })
    }
    pub fn range(
        &self,
        building: &Building,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) -> Option<f32> {
        if let Some(config) = self.blocks.get(&building.block) {
            return Some(self.states[&building.id].range(config, building, bullets));
        }
        self.point_blocks
            .get(&building.block)
            .map(|config| config.range)
    }
    pub fn handle_item(&mut self, building: &Building, item: ContentId, pyratite: bool) -> bool {
        let Some(TurretDefinition::Item(config)) = self.blocks.get(&building.block) else {
            return false;
        };
        let state = self.states.entry(building.id).or_insert_with(|| {
            let mut state = TurretBuild::default();
            state.block = config.block.id;
            state.rotation = building.rotation as f32 * 90.0;
            state.activation_timer = config.activation_time;
            state
        });
        config.handle_item(state, item, pyratite);
        true
    }
    pub fn accept_stack(&self, building: &Building, item: ContentId, amount: i32) -> Option<i32> {
        let config = self.blocks.get(&building.block)?;
        Some(match config {
            TurretDefinition::Item(config) => {
                let total = self
                    .states
                    .get(&building.id)
                    .map_or(0, |state| state.total_ammo);
                config.ammo_multipliers.get(&item).map_or(0, |multiplier| {
                    (((config.max_ammo - total) as f32 / multiplier) as i32).min(amount)
                })
            }
            _ => return None,
        })
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> Option<bool> {
        match self.blocks.get(&building.block)? {
            TurretDefinition::Liquid(config) => Some(config.accept_liquid(building, liquid)),
            _ => None,
        }
    }
    pub fn read_state<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
    ) -> std::io::Result<bool> {
        self.read_state_mapped(id, block, input, revision, Some)
    }
    pub fn read_state_mapped<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
        item_map: impl FnMut(ContentId) -> Option<ContentId>,
    ) -> std::io::Result<bool> {
        if self.point_blocks.contains_key(&block) {
            let state = self.point_states.entry(id).or_default();
            state.block = block;
            state.read_state(input)?;
            return Ok(true);
        }
        let Some(config) = self.blocks.get(&block) else {
            return Ok(false);
        };
        let state = self.states.entry(id).or_default();
        state.block = config.block.id;
        if let TurretDefinition::Item(config) = config {
            config.read_state_mapped(state, input, revision, item_map)?;
        } else {
            state.read_base(input, revision)?;
        }
        Ok(true)
    }
    pub fn write_state<W: Write>(
        &self,
        id: EntityId,
        block: ContentId,
        output: &mut W,
    ) -> std::io::Result<bool> {
        if let Some(state) = self.point_states.get(&id) {
            state.write_state(output)?;
            return Ok(true);
        }
        let Some(config) = self.blocks.get(&block) else {
            return Ok(false);
        };
        let state = &self.states[&id];
        if let TurretDefinition::Item(config) = config {
            config.write_state(state, output)?;
        } else {
            state.write_base(output)?;
        }
        Ok(true)
    }
    pub fn version(&self, block: ContentId) -> Option<i8> {
        if self.point_blocks.contains_key(&block) {
            return Some(0);
        }
        self.blocks.get(&block).map(|config| {
            if matches!(config, TurretDefinition::Item(_)) {
                2
            } else {
                1
            }
        })
    }
    pub fn remap_item_ids(&mut self, id: EntityId, mapping: &BTreeMap<ContentId, ContentId>) {
        if let Some(state) = self.states.get_mut(&id) {
            for entry in &mut state.ammo {
                entry.item = mapping[&entry.item];
            }
        }
    }
    pub fn update_one_world(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        rules: &Rules,
        teams: &mut Teams,
        fog: &FogControl,
        campaign: bool,
        id: EntityId,
        delta: f32,
    ) {
        if world
            .defense
            .turrets
            .point_blocks
            .contains_key(&world.buildings[&id].block)
        {
            Self::update_point(world, combat, units, rules, id, delta);
            return;
        }
        let mut building = world.buildings.remove(&id).unwrap();
        if building.sleeping {
            world.buildings.insert(id, building);
            return;
        }
        let config = world.defense.turrets.blocks[&building.block].clone();
        let mut state = world.defense.turrets.states.remove(&id).unwrap_or_else(|| {
            let mut state = TurretBuild::default();
            state.block = config.block.id;
            state.rotation = building.rotation as f32 * 90.0;
            state.activation_timer = config.activation_time;
            state
        });
        let cheating = rules.teams.get(building.team).cheat;
        if let TurretDefinition::Item(item) = &config {
            if cheating && state.ammo.is_empty() {
                if let Some(&(item_id, _)) = item.ammo_types.first() {
                    item.handle_item(
                        &mut state,
                        item_id,
                        world.items[item_id as usize].name == "pyratite",
                    );
                }
            }
        }
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&building);
        consumption.should_consume = state.should_consume(&config);
        consumption.cheating = cheating;
        if config.heat_requirement > 0.0 {
            consumption.efficiency_scale = (state.heat_req / config.heat_requirement)
                .max(if cheating { 1.0 } else { 0.0 })
                .min(config.max_heat_efficiency);
        }
        let content = ConsumerContext {
            items: &world.items,
            liquids: &world.liquids,
        };
        building.update_consumption_with_extra(
            &world.blocks[building.block as usize],
            delta,
            consumption,
            content,
            |building| match &config {
                TurretDefinition::Item(_) => {
                    if state
                        .ammo
                        .last()
                        .is_some_and(|entry| entry.amount >= config.ammo_per_shot || cheating)
                    {
                        1.0
                    } else {
                        0.0
                    }
                }
                TurretDefinition::Liquid(liquid) => {
                    let module = building.liquids.as_ref().unwrap();
                    let consumed = if liquid.bullet(module.current()).is_some()
                        && module.current_amount() > 0.0
                    {
                        Some(module.current())
                    } else {
                        world
                            .liquids
                            .iter()
                            .find(|l| liquid.bullet(l.id).is_some() && module.get(l.id) > 0.0)
                            .map(|l| l.id)
                    };
                    let ed = building.edelta(delta);
                    if ed <= 0.00000001 {
                        0.0
                    } else {
                        consumed.map_or(0.0, |id| (module.get(id) / ed).min(1.0))
                    }
                }
                _ => 1.0,
            },
        );
        let mut context = TurretContext {
            world,
            combat,
            units,
            rules,
            teams,
            fog,
            campaign,
            delta,
            cheating,
        };

        if building.enabled || !config.block.no_update_disabled {
            state.update_tile(&config, &mut building, &mut context);
        }
        context
            .world
            .defense
            .turrets
            .events
            .append(&mut state.events);
        context.world.defense.turrets.states.insert(id, state);
        context.world.buildings.insert(id, building);
    }
}

struct TurretContext<'a> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitWorld,
    rules: &'a Rules,
    teams: &'a mut Teams,
    fog: &'a FogControl,
    campaign: bool,
    delta: f32,
    cheating: bool,
}
#[derive(Clone, Copy)]
struct TargetSnapshot {
    position: Vec2,
    delta: Vec2,
    hit_size: f32,
    team: TeamId,
    valid: bool,
}
impl TurretContext<'_> {
    fn target(&self, id: TurretTargetId, viewer: TeamId) -> Option<TargetSnapshot> {
        let id = match id {
            TurretTargetId::Entity(id) => id,
            TurretTargetId::Fire(id) => {
                return self.world.fires.by_id.get(&id).map(|fire| TargetSnapshot {
                    position: Vec2::new(fire.x, fire.y),
                    delta: Vec2::ZERO,
                    hit_size: 0.0,
                    team: u8::MAX,
                    valid: fire.added,
                });
            }
        };
        match id {
            WeaponTargetId::Bullet(id) => {
                self.combat.bullets.get(&id).map(|bullet| TargetSnapshot {
                    position: Vec2::new(bullet.x, bullet.y),
                    delta: Vec2::new(bullet.x - bullet.last_x, bullet.y - bullet.last_y),
                    hit_size: self.combat.bullet_types[bullet.type_id as usize].hit_size,
                    team: bullet.team,
                    valid: bullet.added,
                })
            }
            WeaponTargetId::Position {
                team,
                x_bits,
                y_bits,
            } => Some(TargetSnapshot {
                position: Vec2::new(f32::from_bits(x_bits), f32::from_bits(y_bits)),
                delta: Vec2::ZERO,
                hit_size: 0.0,
                team,
                valid: true,
            }),
            WeaponTargetId::Unit(id) => self.units.units.get(&id).map(|unit| TargetSnapshot {
                position: Vec2::new(unit.x, unit.y),
                delta: Vec2::new(unit.delta_x, unit.delta_y),
                hit_size: unit.hit_size,
                team: unit.team,
                valid: unit.is_valid()
                    && unit.targetable(self.units.unit_type(unit.type_id), viewer),
            }),
            WeaponTargetId::Building(id) => {
                self.world.buildings.get(&id).map(|build| TargetSnapshot {
                    position: Vec2::new(build.x, build.y),
                    delta: Vec2::ZERO,
                    hit_size: self.world.block(build.block).size as f32 * 8.0,
                    team: build.team,
                    valid: !build.dead,
                })
            }
        }
    }
    fn find_enemy(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        bullet: ContentId,
        range: f32,
    ) -> Option<TurretTargetId> {
        if building.team == 0 {
            return None;
        }
        let ammo = &self.combat.bullet_types[bullet as usize];
        let sort = if ammo.unit_sort != UnitSort::Closest {
            ammo.unit_sort
        } else {
            config.unit_sort
        };
        let mut result = None;
        let (mut distance, mut priority) = (0.0, -99999.0);
        for unit in self.units.units.values() {
            let def = self.units.unit_type(unit.type_id);
            if unit.dead
                || unit.team == building.team
                || unit.team == 0
                || !unit.is_valid()
                || !unit.targetable(def, building.team)
                || !(config.unit_filter)(unit)
                || (unit.is_grounded() && !config.target_ground)
                || (!unit.is_grounded() && !config.target_air)
                || (!ammo.target_missiles
                    && def.constructor == crate::type_::UnitEntityKind::TimedKill)
                || !unit.within(building.x, building.y, range + unit.hit_size / 2.0)
                || !self.fog.is_visible(
                    Some(building.team),
                    unit.x,
                    unit.y,
                    self.rules,
                    self.campaign,
                )
            {
                continue;
            }
            let clustered = if matches!(sort, UnitSort::Grouped { .. }) {
                self.teams
                    .get_mut(unit.team)
                    .get_clustered(unit.x, unit.y, self.world.time, |id| {
                        let other = &self.units.units[&id];
                        (other.x, other.y, other.is_flying())
                    }) as f32
            } else {
                0.0
            };
            let cost = sort.cost(unit, building.x, building.y, clustered);
            if (result.is_none() || cost < distance || def.target_priority > priority)
                && def.target_priority >= priority
            {
                result = Some(TurretTargetId::Entity(WeaponTargetId::Unit(unit.id)));
                distance = cost;
                priority = def.target_priority;
            }
        }
        if result.is_some() || !config.target_ground || !config.target_blocks || !ammo.target_blocks
        {
            return result;
        }
        for other in self.world.buildings.values() {
            let block = self.world.block(other.block);
            if other.team == building.team
                || (other.team == 0 && !self.rules.core_capture)
                || other.dead
                || !block.targetable
                || !(config.building_filter)(other)
                || (!config.target_under_blocks && block.under_bullets)
                || !self.fog.is_discovered(
                    Some(building.team),
                    other.tile_x(),
                    other.tile_y(),
                    self.rules,
                    self.campaign,
                )
            {
                continue;
            }
            let cost =
                Mathf::dst(building.x, building.y, other.x, other.y) - block.size as f32 * 4.0;
            if cost < range
                && (result.is_none()
                    || (cost < distance && block.priority >= priority)
                    || block.priority > priority)
            {
                result = Some(TurretTargetId::Entity(WeaponTargetId::Building(other.id)));
                distance = cost;
                priority = block.priority;
            }
        }
        result
    }
}

impl TurretBuild {
    pub fn sync_control_unit(
        &self,
        config: &TurretDefinition,
        building: &Building,
        world: &World,
        units: &mut crate::entities::UnitCombatAccess<'_>,
    ) -> EntityId {
        let definition = &units.unit_types[&crate::content::unit_types::UnitTypes::BLOCK];
        let proxy = units
            .block_units
            .entry(self.control_unit_id)
            .or_insert_with(|| {
                crate::entities::comp::block_unit_comp::BlockUnitComp::new(
                    self.control_unit_id,
                    definition,
                    building.team,
                )
            });
        proxy.tile(building, &config.block);
        proxy.unit.team = building.team;
        proxy.unit.rotation = self.rotation;
        proxy.unit.dead = building.dead;
        proxy.unit.added = !building.dead
            && world
                .tile_at(building.tile)
                .is_some_and(|tile| tile.build == Some(building.id));
        proxy.unit.ammo = match config {
            TurretDefinition::Item(config) => self.total_ammo as f32 / config.max_ammo as f32,
            TurretDefinition::Power(config) => config.ammo_fraction(building),
            TurretDefinition::Liquid(config) => config.ammo_fraction(building),
            TurretDefinition::Base(_) => 1.0,
        };
        self.control_unit_id
    }
    fn refresh_player_control(
        &mut self,
        context: &mut TurretContext<'_>,
        config: &TurretDefinition,
        building: &Building,
    ) {
        let id = self.sync_control_unit(
            config,
            building,
            context.world,
            &mut crate::entities::UnitCombatAccess::new(context.units, context.rules),
        );
        let proxy = &context.units.block_units[&id].unit;
        self.player_control = match proxy.controller {
            crate::entities::units::unit_controller::UnitControllerKind::Player(player) => {
                Some(super::turret::TurretPlayerControl {
                    player,
                    aim: Vec2::new(proxy.aim_x, proxy.aim_y),
                    shooting: proxy.is_shooting,
                })
            }
            _ => None,
        };
    }
    fn can_heal(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &TurretContext<'_>,
    ) -> bool {
        config.target_healing
            && self.has_ammo(
                config,
                building,
                &context.combat.bullet_types,
                context.cheating,
            )
            && self.peek_ammo(config, building).is_some_and(|id| {
                let bullet = &context.combat.bullet_types[id as usize];
                bullet.collides_team && bullet.heals()
            })
    }
    fn validate_target(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &TurretContext<'_>,
    ) -> bool {
        if self.controlled() || self.logic_controlled() {
            return true;
        }
        if let Some(TurretTargetId::Fire(id)) = self.target {
            return context.world.fires.by_id.contains_key(&id);
        }
        let team = if self.can_heal(config, building, context) {
            0
        } else {
            building.team
        };
        self.target
            .and_then(|id| context.target(id, building.team))
            .is_some_and(|target| target.valid && target.team != team)
    }
    fn target_position(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        target: TargetSnapshot,
        context: &TurretContext<'_>,
    ) {
        if !self.has_ammo(
            config,
            building,
            &context.combat.bullet_types,
            context.cheating,
        ) {
            return;
        }
        let bullet =
            &context.combat.bullet_types[self.peek_ammo(config, building).unwrap() as usize];
        let offset = if config.accurate_delay && !config.move_while_charging {
            Vec2::new(
                target.delta.x * config.shoot.base().first_shot_delay / context.delta,
                target.delta.y * config.shoot.base().first_shot_delay / context.delta,
            )
        } else {
            Vec2::ZERO
        };
        self.target_pos = if config.predict_target && bullet.speed >= 0.01 {
            Predict::intercept_moving(
                Vec2::new(building.x, building.y),
                Vec2::ZERO,
                target.position,
                target.delta,
                offset,
                true,
                bullet.speed,
                context.delta,
            )
        } else {
            target.position
        };
        if self.target_pos.x == 0.0 && self.target_pos.y == 0.0 {
            self.target_pos = target.position;
        }
    }
    fn find_target(
        &mut self,
        config: &TurretDefinition,
        building: &Building,
        context: &mut TurretContext<'_>,
    ) {
        if let TurretDefinition::Liquid(liquid) = config {
            let current = building.liquids.as_ref().unwrap().current();
            if liquid.extinguish && context.world.liquids[current as usize].can_extinguish() {
                let (tx, ty) = (World::to_tile(building.x), World::to_tile(building.y));
                let range = config.range;
                let radius = (range / 8.0) as i32;
                let mut result = None;
                let mut nearest = 0.0;
                for x in -radius..=radius {
                    for y in -radius..=radius {
                        let Some(tile) = context.world.tile(tx + x, ty + y) else {
                            continue;
                        };
                        let Some(fire) =
                            crate::entities::fires::Fires::get_xy(context.world, tx + x, ty + y)
                        else {
                            continue;
                        };
                        let distance = Mathf::dst2(building.x, building.y, fire.x, fire.y);
                        if tile.build != Some(building.id)
                            && crate::entities::fires::Fires::has(context.world, tx + x, ty + y)
                            && distance <= range * range
                            && (result.is_none() || distance < nearest)
                            && tile
                                .build
                                .is_none_or(|id| context.world.buildings[&id].team == building.team)
                        {
                            result = Some(fire.id);
                            nearest = distance;
                        }
                    }
                }
                if let Some(fire) = result {
                    self.target = Some(TurretTargetId::Fire(fire));
                    return;
                }
            }
        }
        let bullet = self.peek_ammo(config, building).unwrap();
        let range = self.range(config, building, &context.combat.bullet_types);
        let tracking_range = range + config.tracking_range - config.range;
        self.target = context.find_enemy(config, building, bullet, range);
        if !Mathf::equal(tracking_range, range) && self.target.is_none() {
            self.target = context.find_enemy(config, building, bullet, tracking_range);
        }
        if self.target.is_none() && self.can_heal(config, building, context) {
            self.target = context
                .world
                .buildings
                .values()
                .filter(|other| {
                    other.team == building.team
                        && other.id != building.id
                        && other.damaged()
                        && Mathf::dst(building.x, building.y, other.x, other.y)
                            - context.world.block(other.block).size as f32 * 4.0
                            < range
                })
                .min_by(|a, b| {
                    (Mathf::dst(building.x, building.y, a.x, a.y)
                        - context.world.block(a.block).size as f32 * 4.0)
                        .total_cmp(
                            &(Mathf::dst(building.x, building.y, b.x, b.y)
                                - context.world.block(b.block).size as f32 * 4.0),
                        )
                })
                .map(|other| TurretTargetId::Entity(WeaponTargetId::Building(other.id)));
        }
    }
    fn update_tile(
        &mut self,
        config: &TurretDefinition,
        building: &mut Building,
        context: &mut TurretContext<'_>,
    ) {
        self.refresh_player_control(context, config, building);
        let delta = context.delta;
        if !self.validate_target(config, building, context) {
            self.target = None;
        }
        self.is_shooting = config.always_shooting
            || if let Some(player) = &self.player_control {
                player.shooting
            } else if self.logic_controlled() {
                self.logic_shooting
            } else {
                self.target.is_some()
            };
        if config.loop_sound != "none" {
            self.events.push(TurretEvent::Loop {
                building: building.id,
                name: config.loop_sound.clone(),
                x: building.x,
                y: building.y,
                playing: if matches!(config, TurretDefinition::Liquid(_)) {
                    self.was_shooting && building.enabled
                } else {
                    self.shoot_warmup > 0.01
                },
                volume: self.shoot_warmup * config.loop_sound_volume,
            });
        }
        let mut warmup_target =
            if (self.is_shooting && self.can_consume(config, building)) || self.charging(config) {
                1.0
            } else {
                0.0
            };
        if warmup_target > 0.0 && !self.controlled() {
            self.warmup_hold = 1.0;
        }
        if self.warmup_hold > 0.0 {
            self.warmup_hold -= delta / config.warmup_maintain_time;
            warmup_target = 1.0;
        }
        let warmup_speed = config.shoot_warmup_speed
            * if warmup_target > 0.0 {
                building.efficiency
            } else {
                1.0
            };
        self.shoot_warmup = if config.linear_warmup {
            Mathf::approach_delta(self.shoot_warmup, warmup_target, warmup_speed, delta)
        } else {
            Mathf::lerp_delta(self.shoot_warmup, warmup_target, warmup_speed, delta)
        };
        self.was_shooting = false;
        self.cur_recoil =
            Mathf::approach_delta(self.cur_recoil, 0.0, 1.0 / config.recoil_time, delta);
        if config.recoils > 0 {
            for recoil in self
                .cur_recoils
                .get_or_insert_with(|| vec![0.0; config.recoils as usize])
            {
                *recoil = Mathf::approach_delta(*recoil, 0.0, 1.0 / config.recoil_time, delta);
            }
        }
        self.heat = Mathf::approach_delta(self.heat, 0.0, 1.0 / config.cooldown_time, delta);
        self.charge = if self.charging(config) {
            Mathf::approach_delta(
                self.charge,
                1.0,
                1.0 / config.shoot.base().first_shot_delay,
                delta,
            )
        } else {
            0.0
        };
        self.recoil_offset.trns(
            self.rotation,
            -Mathf::pow(self.cur_recoil, config.recoil_pow) * config.recoil,
        );
        let unit = &mut context
            .units
            .block_units
            .get_mut(&self.control_unit_id)
            .unwrap()
            .unit;
        unit.rotation = self.rotation;
        if self.logic_control_time > 0.0 {
            self.logic_control_time -= delta;
        }
        if config.heat_requirement > 0.0 {
            let (heat, side_heat, _) =
                crate::world::blocks::heat::runtime::calculate_heat(context.world, building, false);
            self.heat_req = heat;
            self.side_heat = side_heat;
        }
        if config.block.rotate {
            building.rotation = ((self.rotation / 90.0 + 0.5).floor() as i32).rem_euclid(4);
        }
        if (config.reload_while_charging || !self.charging(config))
            && self.reload_counter < config.reload
        {
            let multiplier = if self.has_ammo(
                config,
                building,
                &context.combat.bullet_types,
                context.cheating,
            ) {
                context.combat.bullet_types[self.peek_ammo(config, building).unwrap() as usize]
                    .reload_multiplier
            } else {
                1.0
            };
            self.reload_counter += building.delta(delta) * multiplier * building.efficiency;
            let events = &mut self.events;
            self.base.update_cooling(
                &config.base,
                building,
                delta,
                multiplier,
                &context.world.liquids,
                &mut context.world.rng,
                |name, x, y| {
                    events.push(TurretEvent::Effect {
                        name: name.into(),
                        x,
                        y,
                        rotation: 0.0,
                        color: Color::WHITE,
                    })
                },
            );
        }
        if context.rules.fog {
            let change = if self.has_ammo(
                config,
                building,
                &context.combat.bullet_types,
                context.cheating,
            ) {
                context.combat.bullet_types[self.peek_ammo(config, building).unwrap() as usize]
                    .range_change
            } else {
                0.0
            };
            if change != self.last_range_change {
                self.last_range_change = change;
                self.events.push(TurretEvent::FogChanged(building.id));
            }
        }
        if self.activation_timer > 0.0 {
            self.activation_timer -= delta;
            return;
        }
        if self.has_ammo(
            config,
            building,
            &context.combat.bullet_types,
            context.cheating,
        ) {
            if self.reload_counter.is_nan() {
                self.reload_counter = 0.0;
            }
            if building.timer(
                config.timer_target as usize,
                if self.target.is_some() {
                    config.new_target_interval
                } else {
                    config.target_interval
                },
                context.world.time,
            ) {
                self.find_target(config, building, context);
            }
            if self.validate_target(config, building, context) {
                let can_shoot = if let Some(player) = &self.player_control {
                    self.target_pos = player.aim;
                    player.shooting
                } else if self.logic_controlled() {
                    self.logic_shooting
                } else {
                    let target = context.target(self.target.unwrap(), building.team).unwrap();
                    self.target_position(config, building, target, context);
                    if self.rotation.is_nan() {
                        self.rotation = 0.0;
                    }
                    Mathf::within(
                        building.x,
                        building.y,
                        target.position.x,
                        target.position.y,
                        self.range(config, building, &context.combat.bullet_types)
                            + target.hit_size / 1.9,
                    )
                };
                let target_rotation = Angles::angle_between(
                    building.x,
                    building.y,
                    self.target_pos.x,
                    self.target_pos.y,
                );
                if !self.controlled() {
                    let unit = &mut context
                        .units
                        .block_units
                        .get_mut(&self.control_unit_id)
                        .unwrap()
                        .unit;
                    unit.aim_x = self.target_pos.x;
                    unit.aim_y = self.target_pos.y;
                }
                if config.move_while_charging || !self.charging(config) {
                    self.rotation = Angles::move_toward(
                        self.rotation,
                        target_rotation,
                        config.rotate_speed * building.delta(delta) * building.potential_efficiency,
                    );
                }
                if !config.always_shooting
                    && Angles::angle_dist(self.rotation, target_rotation) < config.shoot_cone
                    && can_shoot
                {
                    self.was_shooting = true;
                    self.update_shooting(config, building, context);
                }
            } else {
                self.target = None;
            }
            if config.always_shooting {
                self.was_shooting = true;
                self.update_shooting(config, building, context);
            }
        }
    }
    fn update_shooting(
        &mut self,
        config: &TurretDefinition,
        building: &mut Building,
        context: &mut TurretContext<'_>,
    ) {
        if self.reload_counter >= config.reload
            && !self.charging(config)
            && self.shoot_warmup >= config.min_warmup
        {
            let bullet = self.peek_ammo(config, building).unwrap();
            self.shoot(config, building, bullet, context);
            self.reload_counter %= config.reload;
        }
    }
    fn shoot(
        &mut self,
        config: &TurretDefinition,
        building: &mut Building,
        bullet: ContentId,
        context: &mut TurretContext<'_>,
    ) {
        let (x, y) = (
            building.x + Angles::trnsx_xy(self.rotation - 90.0, config.shoot_x, config.shoot_y),
            building.y + Angles::trnsy_xy(self.rotation - 90.0, config.shoot_x, config.shoot_y),
        );
        let definition = context.combat.bullet_types[bullet as usize].clone();
        if config.shoot.base().first_shot_delay > 0.0 {
            self.events.push(TurretEvent::Sound {
                name: config.charge_sound.clone(),
                x,
                y,
                pitch: context
                    .world
                    .rng
                    .random(config.sound_pitch_min, config.sound_pitch_max),
                volume: 1.0,
            });
            self.events.push(TurretEvent::Effect {
                name: definition.charge_effect.clone(),
                x,
                y,
                rotation: self.rotation,
                color: Color::WHITE,
            });
        }
        let pattern = definition.shoot_pattern.as_ref().unwrap_or(&config.shoot);
        let mut random = context.world.rng.clone();
        let barrel = Cell::new(self.barrel_counter);
        pattern.shoot(
            self.barrel_counter,
            &mut random,
            &mut |shot, random| {
                self.queued_bullets += 1;
                self.barrel_counter = barrel.get();
                if shot.delay > 0.0 {
                    context.world.timers.schedule(
                        shot.delay,
                        crate::entities::simulation_timers::SimulationTask::Turret(
                            TurretShotTask {
                                building: building.id,
                                barrel: barrel.get(),
                                bullet,
                                shot,
                            },
                        ),
                    );
                } else {
                    std::mem::swap(&mut context.world.rng, random);
                    self.fire_bullet(
                        config,
                        building,
                        bullet,
                        &shot,
                        context.world,
                        context.combat,
                        context.units,
                        context.rules,
                        context.cheating,
                    );
                    std::mem::swap(&mut context.world.rng, random);
                }
            },
            Some(&mut || barrel.set(barrel.get().wrapping_add(1))),
        );
        self.barrel_counter = barrel.get();
        context.world.rng = random;
        if config.consume_ammo_once {
            self.use_ammo(
                config,
                building,
                &context.combat.bullet_types,
                context.cheating,
            );
        }
    }
    fn fire_bullet(
        &mut self,
        config: &TurretDefinition,
        building: &mut Building,
        bullet: ContentId,
        shot: &Shot,
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        rules: &Rules,
        cheating: bool,
    ) {
        self.queued_bullets -= 1;
        if building.dead
            || (!config.consume_ammo_once
                && !self.has_ammo(config, building, &combat.bullet_types, cheating))
        {
            return;
        }
        let definition = combat.bullet_types[bullet as usize].clone();
        let spread = world.rng.range(config.x_rand);
        let x = building.x
            + Angles::trnsx_xy(
                self.rotation - 90.0,
                config.shoot_x + shot.x + spread,
                config.shoot_y + shot.y,
            );
        let y = building.y
            + Angles::trnsy_xy(
                self.rotation - 90.0,
                config.shoot_x + shot.x + spread,
                config.shoot_y + shot.y,
            );
        let angle = self.rotation
            + shot.rotation
            + world.rng.range(config.inaccuracy + definition.inaccuracy);
        let base_life =
            1.0 - config.life_rnd + world.rng.random_max(config.life_rnd) + config.extra_life;
        let life = if definition.scale_life {
            ((base_life + config.scale_lifetime_offset)
                * Mathf::dst(x, y, self.target_pos.x, self.target_pos.y)
                / definition.range)
                .clamp(
                    self.min_range(config, building, &combat.bullet_types) / definition.range,
                    self.range(config, building, &combat.bullet_types) / definition.range,
                )
        } else {
            base_life
        };
        let mut spawn = BulletSpawn::new(bullet, building.team, x, y, angle);
        spawn.owner = Some(building.id);
        let proxy = self.sync_control_unit(
            config,
            building,
            world,
            &mut crate::entities::UnitCombatAccess::new(units, rules),
        );
        spawn.shooter = Some(proxy);
        spawn.damage_multiplier = rules.block_damage(building.team);
        spawn.velocity_scale = 1.0 - config.velocity_rnd
            + world.rng.random_max(config.velocity_rnd)
            + config.extra_velocity;
        spawn.lifetime_scale = life;
        spawn.mover = shot.mover.clone();
        spawn.aim = self.target_pos;
        combat.create_with_units(
            world,
            spawn,
            &mut crate::entities::UnitCombatAccess::new(units, rules),
        );
        self.events.push(TurretEvent::Effect {
            name: config
                .shoot_effect
                .as_ref()
                .unwrap_or(&definition.shoot_effect)
                .clone(),
            x,
            y,
            rotation: self.rotation + shot.rotation,
            color: definition.hit_color,
        });
        self.events.push(TurretEvent::Effect {
            name: config
                .smoke_effect
                .as_ref()
                .unwrap_or(&definition.smoke_effect)
                .clone(),
            x,
            y,
            rotation: self.rotation + shot.rotation,
            color: definition.hit_color,
        });
        self.events.push(TurretEvent::Sound {
            name: if definition.shoot_sound != "none" {
                definition.shoot_sound.clone()
            } else {
                config.shoot_sound.clone()
            },
            x,
            y,
            pitch: world
                .rng
                .random(config.sound_pitch_min, config.sound_pitch_max),
            volume: config.shoot_sound_volume,
        });
        self.events.push(TurretEvent::Effect {
            name: config.ammo_use_effect.clone(),
            x: building.x - Angles::trnsx(self.rotation, config.ammo_eject_back),
            y: building.y - Angles::trnsy(self.rotation, config.ammo_eject_back),
            rotation: self.rotation * if shot.x < 0.0 { -1.0 } else { 1.0 },
            color: Color::WHITE,
        });
        if config.shake > 0.0 {
            self.events.push(TurretEvent::Shake {
                x: building.x,
                y: building.y,
                intensity: config.shake,
            });
        }
        self.cur_recoil = 1.0;
        if config.recoils > 0 {
            self.cur_recoils.as_mut().unwrap()[(self.barrel_counter % config.recoils) as usize] =
                1.0;
        }
        self.heat = 1.0;
        self.total_shots = self.total_shots.wrapping_add(1);
        if !config.consume_ammo_once {
            self.use_ammo(config, building, &combat.bullet_types, cheating);
        }
    }
}
