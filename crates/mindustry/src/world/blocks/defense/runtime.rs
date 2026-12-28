// Source: core/src/mindustry/entities/comp/BuildingComp.java (defense update dispatch)
// Source: core/src/mindustry/world/blocks/defense/MendProjector.java
// Source: core/src/mindustry/world/blocks/defense/OverdriveProjector.java
use super::{
    ForceBuild, ForceProjector, MendBuild, MendProjector, OverdriveBuild, OverdriveProjector,
    ShieldWall, ShieldWallBuild, Wall, WallBuild,
    force_projector::{ForceContext, ShieldBulletSnapshot},
    mend_projector::MendContext,
    overdrive_projector::OverdriveContext,
    turrets::runtime::TurretRuntime,
};
use crate::{
    ContentId, EntityId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::{runtime_context::UnitFrameContext, world::World},
    ctype::ContentRef,
    entities::{
        CombatWorld, UnitWorld,
        bullet::{Bullet, BulletType, defense_adapter::WallBulletRef},
        damage,
    },
    graphics::draw::{DrawList, TextureRegion},
    world::{
        Block, Building, Definition,
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use std::collections::BTreeMap;
use std::io::{Read, Write};

/// Restores an executing object to its surviving tile or moves its complete state to retirement.
pub(crate) fn finish_building_update(world: &mut World, building: Building) {
    let id = building.id;
    if world
        .tile_at(building.tile)
        .is_some_and(|tile| tile.build.as_ref() == Some(&building.reference))
    {
        world.buildings.insert(id, building);
    } else {
        world.finish_removed_building(building);
    }
}

#[derive(Debug)]
pub enum DefenseBlock {
    BuildTurret(super::build_turret::BuildTurret),
    RepairTurret(crate::world::blocks::units::repair_turret::RepairTurret),
    RepairTower(crate::world::blocks::units::repair_tower::RepairTower),
    Door(super::door::Door),
    AutoDoor(super::auto_door::AutoDoor),
    ShockMine(super::shock_mine::ShockMine),
    Thruster(super::thruster::Thruster),
    TargetDummy(super::target_dummy::TargetDummy),
    Radar(super::radar::Radar),
    BaseShield(super::base_shield::BaseShield),
    Regen(super::regen_projector::RegenProjector),
    Shockwave(super::shockwave_tower::ShockwaveTower),
    Wall(Wall),
    ShieldWall(ShieldWall),
    Mend(MendProjector),
    Overdrive(OverdriveProjector),
    Force(ForceProjector),
}
impl DefenseBlock {
    pub fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        if let Self::Regen(config) = self {
            config.drawer.visit_block_refs(visitor);
        }
    }
}

/// Only subclass fields live here; Building remains exclusively in World.buildings.
pub enum DefenseState {
    BuildTurret(super::build_turret::BuildTurretBuild),
    RepairTurret(crate::world::blocks::units::repair_turret::RepairPointBuild),
    RepairTower(crate::world::blocks::units::repair_tower::RepairTowerBuild),
    Door(super::door::DoorBuild),
    AutoDoor(super::auto_door::AutoDoorBuild),
    ShockMine(super::shock_mine::ShockMineBuild),
    TargetDummy(super::target_dummy::TargetDummyBuild),
    Radar(super::radar::RadarBuild),
    BaseShield(super::base_shield::BaseShieldBuild),
    Regen(super::regen_projector::RegenProjectorBuild),
    Shockwave(super::shockwave_tower::ShockwaveTowerBuild),
    Wall {
        bits: u8,
        hit: f32,
    },
    ShieldWall {
        bits: u8,
        hit: f32,
        shield: f32,
        radius: f32,
        break_timer: f32,
    },
    Mend {
        heat: f32,
        charge: f32,
        phase_heat: f32,
        smooth_efficiency: f32,
    },
    Overdrive {
        heat: f32,
        charge: f32,
        phase_heat: f32,
        smooth_efficiency: f32,
        use_progress: f32,
    },
    Force {
        broken: bool,
        buildup: f32,
        radscl: f32,
        hit: f32,
        warmup: f32,
        phase_heat: f32,
    },
}

impl crate::world::blocks::explosion_shield::ExplosionShield for DefenseState {
    fn absorb_explosion(
        &mut self,
        definition: &Definition<DefenseBlock>,
        center_x: f32,
        center_y: f32,
        x: f32,
        y: f32,
        damage: f32,
        effect: &mut dyn FnMut(f32, f32),
    ) -> bool {
        let DefenseState::Force {
            broken,
            buildup,
            radscl,
            hit,
            phase_heat,
            ..
        } = self
        else {
            return false;
        };
        let absorb = !*broken
            && crate::arc::math::geom::Intersector::is_in_regular_polygon(
                definition.with_force(|config| config.sides),
                center_x,
                center_y,
                definition.with_force(|config| {
                    (config.radius + *phase_heat * config.phase_radius_boost) * *radscl
                }),
                definition.with_force(|config| config.shield_rotation),
                x,
                y,
            );
        if absorb {
            effect(x, y);
            *hit = 1.0;
            *buildup += damage * definition.with_force(|config| config.crash_damage_multiplier);
        }
        absorb
    }
}

#[derive(Clone, Debug)]
pub enum DefenseEvent {
    Lightning {
        team: TeamId,
        color: Color,
        damage: f32,
        x: f32,
        y: f32,
        rotation: f32,
        length: i32,
    },
    Sound {
        name: String,
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
    BuildingBulletDestroyed {
        building: EntityId,
        bullet: EntityId,
    },
    ForceProjectorBreak,
}

#[derive(Default)]
pub struct DefenseRuntime {
    pub regen_shared: std::rc::Rc<std::cell::RefCell<super::regen_projector::RegenShared>>,
    pub blocks: BTreeMap<u64, Definition<DefenseBlock>>,
    pub states: BTreeMap<EntityId, DefenseState>,
    pub events: Vec<DefenseEvent>,
    pub turrets: TurretRuntime,
}
#[derive(Default)]
pub struct DefensePayloadState {
    pub defense: Option<DefenseState>,
    pub standalone: Option<super::turrets::runtime::StandaloneTurretBuild>,
    pub turret: Option<super::turrets::TurretBuild>,
    pub point: Option<super::turrets::PointDefenseBuild>,
    pub tractor: Option<super::turrets::TractorBeamBuild>,
}
impl DefensePayloadState {
    pub fn base_turret(&self) -> Option<&super::turrets::BaseTurretBuild> {
        if let Some(DefenseState::BuildTurret(state)) = &self.defense {
            return Some(&state.base);
        }
        self.turret
            .as_ref()
            .map(|state| &state.base.base)
            .or_else(|| self.point.as_ref().map(|state| &state.base.base))
            .or_else(|| self.tractor.as_ref().map(|state| &state.base))
            .or_else(|| self.standalone.as_ref().map(|state| state.base()))
    }
    pub fn filter_damage(&mut self, world: &World, building: &Building, damage: f32) -> f32 {
        let Some(definition) = world.defense.blocks.get(&building.block.object_id()) else {
            return damage;
        };
        let definition = definition.borrow();
        let DefenseBlock::ShieldWall(config) = &*definition else {
            return damage;
        };
        shield_damage_fields(config, self.defense.as_mut().unwrap(), building, damage)
    }
    pub fn payload_accept_item(&self, world: &World, building: &Building, item: ContentId) -> bool {
        match world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
            .map(Definition::borrow)
            .as_deref()
        {
            Some(super::turrets::TurretDefinition::Item(config)) => {
                config.accept_item(self.turret.as_ref().unwrap(), item)
            }
            Some(
                super::turrets::TurretDefinition::Liquid(_)
                | super::turrets::TurretDefinition::ContinuousLiquid(_),
            ) => false,
            _ => building.accept_item(world.resolve_block(&building.block), item),
        }
    }
    pub fn payload_handle_item(
        &mut self,
        world: &mut World,
        building: &mut Building,
        item: ContentId,
    ) {
        if let Some(super::turrets::TurretDefinition::Item(config)) = world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
            .map(Definition::borrow)
            .as_deref()
        {
            let state = self.turret.as_mut().unwrap();
            config.handle_item(state, item, world.items[item as usize].name == "pyratite");
            world.defense.turrets.events.append(&mut state.events);
        } else {
            building.handle_item(item);
        }
    }
    pub fn payload_accept_liquid(
        &self,
        world: &World,
        building: &Building,
        liquid: ContentId,
    ) -> bool {
        match world
            .defense
            .turrets
            .blocks
            .get(&building.block.object_id())
            .map(Definition::borrow)
            .as_deref()
        {
            Some(super::turrets::TurretDefinition::Liquid(config)) => {
                config.accept_liquid(building, liquid)
            }
            Some(super::turrets::TurretDefinition::ContinuousLiquid(config)) => {
                config.accept_liquid(building, liquid)
            }
            _ => building.accept_liquid(world.resolve_block(&building.block), liquid),
        }
    }
    pub fn payload_handle_liquid(
        &mut self,
        world: &mut World,
        building: &mut Building,
        liquid: ContentId,
        amount: f32,
    ) {
        if !world
            .defense
            .turrets
            .handle_liquid(building, liquid, amount)
        {
            building.handle_liquid(liquid, amount);
        }
    }
    pub fn should_consume(&self, world: &World, units: &UnitWorld, building: &Building) -> bool {
        if let Some(DefenseState::BuildTurret(state)) = &self.defense {
            return !units.resolve_ref(world, &state.unit, None).plans.is_empty()
                && !building.is_heal_suppressed(
                    world.resolve_block(&building.block).suppressable,
                    world.time,
                );
        }
        if let Some(DefenseState::RepairTurret(state)) = &self.defense {
            return state.should_consume(building);
        }
        if let Some(DefenseState::RepairTower(state)) = &self.defense {
            return state.should_consume();
        }
        if let Some(DefenseState::Regen(state)) = &self.defense {
            return state.should_consume();
        }
        if let Some(DefenseState::Shockwave(state)) = &self.defense {
            let definition = world.defense.blocks[&building.block.object_id()].borrow();
            let DefenseBlock::Shockwave(config) = &*definition else {
                unreachable!()
            };
            return state.should_consume(config);
        }
        if let Some(turret) = &self.turret {
            return turret.should_consume(
                &world.defense.turrets.blocks[&building.block.object_id()].borrow(),
                building,
            );
        }
        if let Some(point) = &self.point {
            return point.should_consume(building);
        }
        if let Some(tractor) = &self.tractor {
            return tractor.should_consume(building);
        }
        building.enabled
    }
}
impl DefenseRuntime {
    pub fn repair_turret_status(
        &self,
        building: &Building,
        tick: f64,
    ) -> Option<crate::world::meta::BlockStatus> {
        match self.states.get(&building.id) {
            Some(DefenseState::RepairTurret(state)) => Some(state.status(building, tick)),
            _ => None,
        }
    }
    pub fn repair_turret_ambient_volume(&self, building: &Building, block: &Block) -> Option<f32> {
        match self.states.get(&building.id) {
            Some(DefenseState::RepairTurret(state)) => {
                Some(if state.should_ambient_sound(building) {
                    block.ambient_sound_volume * building.efficiency
                } else {
                    0.0
                })
            }
            _ => None,
        }
    }

    /// ForceProjector overrides BuildingComp.shouldAmbientSound in Java. Its
    /// loop is silent while the shield is broken or has not expanded yet;
    /// using the generic enabled fallback keeps it audible during cooldown.
    pub fn force_projector_ambient_volume(
        &self,
        building: &Building,
        block: &Block,
    ) -> Option<f32> {
        let Some(DefenseState::Force { broken, buildup, radscl, hit, warmup, phase_heat }) = self.states.get(&building.id) else {
            return None;
        };
        let definition = self.blocks.get(&building.block.object_id())?.borrow();
        let DefenseBlock::Force(config) = &*definition else {
            unreachable!("Force state must have a ForceProjector definition")
        };
        let radius = (config.radius + *phase_heat * config.phase_radius_boost) * *radscl;
        Some(if !*broken && radius > 1.0 {
            block.ambient_sound_volume * building.efficiency
        } else {
            0.0
        })
    }

    /// RegenProjector only consumes, and therefore only emits its loop, when
    /// it has a damaged target in range.
    pub fn regen_projector_ambient_volume(
        &self,
        building: &Building,
        block: &Block,
    ) -> Option<f32> {
        let Some(DefenseState::Regen(state)) = self.states.get(&building.id) else {
            return None;
        };
        Some(if state.should_consume() {
            block.ambient_sound_volume * building.efficiency
        } else {
            0.0
        })
    }

    pub fn load_drawers(world: &mut World, regions: &dyn crate::graphics::draw::RegionSource) {
        TurretRuntime::load_drawers(world, regions);
        for definition in world.defense.blocks.values() {
            let block = world.blocks.resolve_mut(definition.content_ref());
            match &mut *definition.borrow_mut() {
                DefenseBlock::Regen(config) => config.drawer.load(block, regions),
                DefenseBlock::RepairTurret(config) => config.load_regions(block, regions),
                _ => {}
            }
        }
    }

    pub fn door_proximity_added(
        world: &mut World,
        id: EntityId,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let reference = world.buildings[&id].object_ref();
        Self::door_proximity_added_ref(world, &reference, access, frame);
    }
    pub fn door_proximity_added_ref(
        world: &mut World,
        reference: &crate::world::BuildingRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        Self::door_proximity_added_ref_detached(world, reference, access, frame, None);
    }
    pub fn door_proximity_added_ref_detached(
        world: &mut World,
        reference: &crate::world::BuildingRef,
        access: &mut crate::entities::UnitCombatAccess<'_>,
        _frame: &mut UnitFrameContext<'_, '_>,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) {
        let building = super::block_unit_world::resolve_building(
            world,
            access,
            reference,
            detached_unit.as_deref(),
            None,
        );
        if !world
            .defense
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| matches!(&*definition.borrow(), DefenseBlock::Door(_)))
        {
            return;
        }
        super::door::DoorBuild::update_chained(
            reference,
            &mut super::door_context::DoorProximityContext {
                world,
                units: access.world,
                detached: None,
                detached_unit,
            },
        );
    }
    pub fn door_proximity_removed(
        world: &mut World,
        units: &mut UnitWorld,
        building: &mut Building,
        state: &mut super::door::DoorBuild,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) {
        let reference = building.object_ref();
        super::door::DoorBuild::on_proximity_removed(
            &reference,
            &mut super::door_context::DoorProximityContext {
                world,
                units,
                detached: Some((building, state)),
                detached_unit,
            },
        );
    }
    pub fn check_solid(&self, building: &Building) -> Option<bool> {
        Self::check_solid_state(self.states.get(&building.id))
    }
    pub fn check_solid_state(state: Option<&DefenseState>) -> Option<bool> {
        match state {
            Some(DefenseState::Door(state)) => Some(state.check_solid()),
            Some(DefenseState::AutoDoor(state)) => Some(state.check_solid()),
            _ => None,
        }
    }
    pub fn door_config(&self, building: &Building) -> Option<bool> {
        match self.states.get(&building.id) {
            Some(DefenseState::Door(state)) => Some(state.config()),
            _ => None,
        }
    }

    pub fn accept_payload_state(
        &self,
        building: &Building,
        state: &DefensePayloadState,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> Option<bool> {
        let definition = self
            .turrets
            .blocks
            .get(&building.block.object_id())?
            .borrow();
        let super::turrets::TurretDefinition::PayloadAmmo(config) = &*definition else {
            return None;
        };
        let super::turrets::TurretSpecialState::PayloadAmmo(ammo) =
            &state.turret.as_ref().unwrap().special
        else {
            unreachable!()
        };
        Some(ammo.accept_payload(config, &super::turrets::runtime::payload_content(payload)))
    }

    pub fn handle_payload_state(
        &self,
        building: &Building,
        state: &mut DefensePayloadState,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> bool {
        if !self
            .turrets
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|definition| {
                matches!(
                    &*definition.borrow(),
                    super::turrets::TurretDefinition::PayloadAmmo(_)
                )
            })
        {
            return false;
        }
        let super::turrets::TurretSpecialState::PayloadAmmo(ammo) =
            &mut state.turret.as_mut().unwrap().special
        else {
            unreachable!()
        };
        ammo.handle_payload(super::turrets::runtime::payload_content(payload));
        true
    }

    /// Executes subclass field initializers for a newly constructed, unplaced payload building.
    pub fn create_payload_state(
        &self,
        building: &mut Building,
        base: &Block,
        time: f32,
        random: &mut crate::arc::math::Rand,
        units: &mut UnitWorld,
    ) -> Option<DefensePayloadState> {
        let block = building.block.object_id();
        if let Some(config) = self.blocks.get(&block) {
            return Some(DefensePayloadState {
                defense: Some(new_defense_state(
                    &config.borrow(),
                    building,
                    base,
                    time,
                    random,
                    units,
                )),
                ..Default::default()
            });
        }
        if let Some(config) = self.turrets.blocks.get(&block) {
            let turret = super::turrets::TurretBuild::new(&config.borrow(), base);
            return Some(DefensePayloadState {
                turret: Some(turret),
                ..Default::default()
            });
        }
        if self.turrets.point_blocks.contains_key(&block) {
            let point = super::turrets::PointDefenseBuild::default();
            return Some(DefensePayloadState {
                point: Some(point),
                ..Default::default()
            });
        }
        if self.turrets.tractor_blocks.contains_key(&block) {
            return Some(DefensePayloadState {
                tractor: Some(super::turrets::TractorBeamBuild::default()),
                ..Default::default()
            });
        }
        self.turrets.new_standalone(block).map(|state| DefensePayloadState {
            standalone: Some(state),
            ..Default::default()
        })
    }
    pub fn state_revision(&self, block: &ContentRef) -> Option<i8> {
        self.turrets.version(block).or_else(|| {
            self.blocks.get(&block.object_id()).map(|config| {
                if matches!(
                    &*config.borrow(),
                    DefenseBlock::BaseShield(_) | DefenseBlock::RepairTurret(_)
                ) {
                    1
                } else {
                    0
                }
            })
        })
    }
    pub fn write_payload_state<W: Write>(
        &self,
        block: &ContentRef,
        state: &DefensePayloadState,
        output: &mut W,
    ) -> std::io::Result<bool> {
        if let Some(tractor) = &state.tractor {
            tractor.write_state(output)?;
            return Ok(true);
        }
        if let Some(point) = &state.point {
            point.write_state(output)?;
            return Ok(true);
        }
        if let Some(turret) = &state.turret {
            turret.write_state(&self.turrets.blocks[&block.object_id()].borrow(), output)?;
            return Ok(true);
        }
        if let Some(defense) = &state.defense {
            write_defense_fields(defense, output)?;
            return Ok(true);
        }
        Ok(state.standalone.is_some())
    }
    pub fn read_payload_state<R: Read>(
        &self,
        building: &mut Building,
        base: &Block,
        time: f32,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        units: &mut UnitWorld,
        resolve_item: impl FnMut(ContentId) -> Option<ContentId>,
        resolve_payload: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<Option<DefensePayloadState>> {
        let Some(mut state) = self.create_payload_state(building, base, time, random, units) else {
            return Ok(None);
        };
        self.read_payload_state_into(
            &building.block,
            &mut state,
            input,
            revision,
            resolve_item,
            resolve_payload,
        )?;
        Ok(Some(state))
    }
    pub fn read_payload_state_into<R: Read>(
        &self,
        block: &ContentRef,
        state: &mut DefensePayloadState,
        input: &mut R,
        revision: i8,
        resolve_item: impl FnMut(ContentId) -> Option<ContentId>,
        resolve_payload: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<()> {
        if let Some(tractor) = &mut state.tractor {
            tractor.read_state(input)?;
        } else if let Some(point) = &mut state.point {
            point.read_state(input)?;
        } else if let Some(turret) = &mut state.turret {
            turret.read_state_mapped(
                &self.turrets.blocks[&block.object_id()].borrow(),
                input,
                revision,
                resolve_item,
                resolve_payload,
            )?;
        } else if let Some(defense) = &mut state.defense {
            read_defense_fields_into(defense, input, revision)?;
        }
        Ok(())
    }

    pub fn set_prop(
        &mut self,
        building: &Building,
        access: crate::logic::LAccess,
        value: f64,
    ) -> bool {
        if access != crate::logic::LAccess::Shield {
            return false;
        }
        if let (
            Some(DefenseBlock::Force(config)),
            Some(DefenseState::Force {
                buildup,
                phase_heat,
                ..
            }),
        ) = (
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            self.states.get_mut(&building.id),
        ) {
            *buildup = (config.shield_health + config.phase_shield_boost * *phase_heat
                - value as f32)
                .max(0.0);
            true
        } else {
            false
        }
    }
    pub fn take_payload_state(&mut self, id: EntityId) -> DefensePayloadState {
        let mut state = self.detach_payload_state(id);
        match state.defense.as_mut() {
            Some(DefenseState::ShieldWall { radius, .. }) => *radius = 0.0,
            Some(DefenseState::Force { radscl, warmup, .. }) => {
                *radscl = 0.0;
                *warmup = 0.0;
            }
            _ => {}
        }
        state
    }
    pub fn detach_payload_state(&mut self, id: EntityId) -> DefensePayloadState {
        DefensePayloadState {
            defense: self.states.remove(&id),
            standalone: self.turrets.standalone_states.remove(&id),
            turret: self.turrets.states.remove(&id),
            point: self.turrets.point_states.remove(&id),
            tractor: self.turrets.tractor_states.remove(&id),
        }
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: DefensePayloadState) {
        if let Some(defense) = state.defense {
            self.states.insert(id, defense);
        }
        if let Some(standalone) = state.standalone {
            self.turrets.standalone_states.insert(id, standalone);
        }
        if let Some(turret) = state.turret {
            self.turrets.states.insert(id, turret);
        }
        if let Some(point) = state.point {
            self.turrets.point_states.insert(id, point);
        }
        if let Some(tractor) = state.tractor {
            self.turrets.tractor_states.insert(id, tractor);
        }
    }

    pub fn register(&mut self, reference: &ContentRef, block: DefenseBlock) {
        self.blocks.insert(
            reference.object_id(),
            Definition::new(reference.clone(), block),
        );
    }
    pub fn handles(&self, block: &ContentRef) -> bool {
        self.blocks.contains_key(&block.object_id()) || self.turrets.handles(block)
    }

    pub fn initialize_new_state(
        &mut self,
        building: &mut Building,
        base: &Block,
        time: f32,
        random: &mut crate::arc::math::Rand,
        units: &mut UnitWorld,
    ) {
        if let Some(config) = self.blocks.get(&building.block.object_id()) {
            self.states.insert(
                building.id,
                new_defense_state(&config.borrow(), building, base, time, random, units),
            );
        }
        self.turrets.initialize_new_state(building, base);
    }
    pub fn created(&mut self, building: &Building) {
        if let Some(DefenseState::TargetDummy(state)) = self.states.get_mut(&building.id) {
            state.created(building);
        }
    }
    pub fn can_pickup(&self, building: &Building) -> Option<bool> {
        if matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(DefenseBlock::TargetDummy(_) | DefenseBlock::Radar(_))
        ) {
            Some(false)
        } else {
            None
        }
    }
    pub fn draws_team(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(DefenseBlock::ShockMine(_))
        )
        .then_some(false)
    }
    pub fn draws_cracks(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(DefenseBlock::ShockMine(_))
        )
        .then_some(false)
    }
    pub fn accepts_damage(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(DefenseBlock::TargetDummy(_))
        )
        .then_some(false)
    }
    pub fn collides(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks
                .get(&building.block.object_id())
                .map(Definition::borrow)
                .as_deref(),
            Some(DefenseBlock::TargetDummy(_))
        )
        .then_some(false)
    }
    pub fn accept_item(&self, building: &Building, item: ContentId) -> Option<bool> {
        self.turrets.accept_item(building, item)
    }
    pub fn handle_item(&mut self, building: &Building, item: ContentId, pyratite: bool) -> bool {
        self.turrets.handle_item(building, item, pyratite)
    }
    pub fn accept_stack(&self, building: &Building, item: ContentId, amount: i32) -> Option<i32> {
        self.turrets.accept_stack(building, item, amount)
    }
    pub fn accept_liquid(&self, building: &Building, liquid: ContentId) -> Option<bool> {
        self.turrets.accept_liquid(building, liquid)
    }
    /// ExplosionShield dispatch used by crashing units and dynamic explosion waves.
    pub fn absorb_explosion_candidates(
        world: &mut World,
        candidates: &[EntityId],
        x: f32,
        y: f32,
        damage: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> bool {
        for id in candidates {
            let building = &world.buildings[id];
            let Some(definition) = world.defense.blocks.get(&building.block.object_id()) else {
                continue;
            };
            let definition = definition.clone();
            let (building_x, building_y) = (building.x, building.y);
            let state = world.defense.states.get_mut(id).unwrap();
            let mut emit = |effect_x: f32, effect_y: f32| {
                let effect = definition.with_force(|config| config.absorb_effect.clone());
                frame.emit_plain_effect(
                    &world.timers,
                    &effect,
                    effect_x,
                    effect_y,
                    0.0,
                    Color::WHITE,
                );
            };
            if crate::world::blocks::explosion_shield::ExplosionShield::absorb_explosion(
                state,
                &definition,
                building_x,
                building_y,
                x,
                y,
                damage,
                &mut emit,
            ) {
                return true;
            }
        }
        false
    }
    pub fn remove(&mut self, id: EntityId) {
        self.states.remove(&id);
        self.turrets.remove(id);
    }

    /// ShieldWall's damage override also applies to splash damage and other non-bullet sources.
    pub fn filter_damage(&mut self, building: &Building, damage: f32) -> f32 {
        let Some(definition) = self.blocks.get(&building.block.object_id()) else {
            return damage;
        };
        let definition = definition.borrow();
        let DefenseBlock::ShieldWall(config) = &*definition else {
            return damage;
        };
        shield_damage_fields(
            config,
            self.states.get_mut(&building.id).unwrap(),
            building,
            damage,
        )
    }
    pub fn on_removed(
        &mut self,
        building: &Building,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let _ = self.on_removed_state(building, timers, frame);
    }
    /// Removal callbacks run before moving the same subclass fields into its retired owner.
    pub fn on_removed_state(
        &mut self,
        building: &Building,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> DefensePayloadState {
        self.building_on_removed(building, timers, frame);
        self.remove_state(building)
    }
    pub fn building_on_removed(
        &mut self,
        building: &Building,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        let effect = {
            if let (
                Some(DefenseBlock::Force(config)),
                Some(DefenseState::Force {
                    broken: false,
                    radscl,
                    phase_heat,
                    ..
                }),
            ) = (
                self.blocks
                    .get(&building.block.object_id())
                    .map(Definition::borrow)
                    .as_deref(),
                self.states.get(&building.id),
            ) {
                let radius = (config.radius + phase_heat * config.phase_radius_boost) * radscl;
                (radius > 1.0).then(|| (config.force_shrink_effect.clone(), radius))
            } else {
                None
            }
        };
        if let Some((effect, radius)) = effect {
            frame.emit_plain_effect(
                timers,
                &effect,
                building.x,
                building.y,
                radius,
                crate::game::Team::get(building.team as i32).color,
            );
        }
    }
    pub fn remove_state(&mut self, building: &Building) -> DefensePayloadState {
        if let Some(definition) = self.turrets.blocks.get(&building.block.object_id()) {
            let config = definition.borrow();
            if config.loop_sound != "none" {
                self.turrets
                    .events
                    .push(super::turrets::turret::TurretEvent::Loop {
                        building: building.id,
                        name: config.loop_sound.clone(),
                        x: building.x,
                        y: building.y,
                        playing: false,
                        volume: 0.0,
                    });
            }
        }
        self.detach_payload_state(building.id)
    }
    pub fn read_state<R: Read>(
        &mut self,
        id: EntityId,
        block: &Block,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        resolve_payload: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<bool> {
        self.read_state_mapped(id, block, input, revision, random, Some, resolve_payload)
    }
    pub fn read_state_mapped<R: Read>(
        &mut self,
        id: EntityId,
        block: &Block,
        input: &mut R,
        revision: i8,
        _random: &mut crate::arc::math::Rand,
        resolve_item: impl FnMut(ContentId) -> Option<ContentId>,
        resolve_payload: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::world::blocks::payloads::PayloadContent>,
    ) -> std::io::Result<bool> {
        let reference = block.reference();
        if self.turrets.handles(&reference) {
            return self.turrets.read_state_mapped(
                id,
                block,
                input,
                revision,
                resolve_item,
                resolve_payload,
            );
        }
        if !self.blocks.contains_key(&reference.object_id()) {
            return Ok(false);
        }
        let state = self.states.get_mut(&id).unwrap();
        read_defense_fields_into(state, input, revision)?;
        Ok(true)
    }
    pub fn write_state<W: Write>(
        &self,
        building: &Building,
        output: &mut W,
    ) -> std::io::Result<bool> {
        let id = building.id;
        if self.turrets.tractor_states.contains_key(&id)
            || self.turrets.point_states.contains_key(&id)
            || self.turrets.states.contains_key(&id)
            || self.turrets.standalone_states.contains_key(&id)
        {
            return self.turrets.write_state(building, output);
        }
        let Some(state) = self.states.get(&id) else {
            return Ok(false);
        };
        write_defense_fields(state, output)?;
        Ok(true)
    }
}

pub(super) fn shield_damage_fields(
    config: &ShieldWall,
    state: &mut DefenseState,
    building: &Building,
    damage: f32,
) -> f32 {
    let DefenseState::ShieldWall {
        hit,
        shield,
        break_timer,
        ..
    } = state
    else {
        unreachable!()
    };
    let taken = if *break_timer > 0.0 || !building.can_consume() {
        0.0
    } else {
        Mathf::min(*shield, damage)
    };
    *shield -= taken;
    if taken > 0.0 {
        *hit = 1.0;
    }
    if *shield <= 0.00001 && taken > 0.0 {
        *break_timer = config.break_cooldown;
    }
    damage - taken
}
fn new_defense_state(
    config: &DefenseBlock,
    building: &mut Building,
    base: &Block,
    time: f32,
    random: &mut crate::arc::math::Rand,
    units: &mut UnitWorld,
) -> DefenseState {
    match config {
        DefenseBlock::BuildTurret(config) => DefenseState::BuildTurret(
            super::build_turret::BuildTurretBuild::create(config, building, base, units),
        ),
        DefenseBlock::RepairTurret(_) => DefenseState::RepairTurret(
            crate::world::blocks::units::repair_turret::RepairPointBuild::default(),
        ),
        DefenseBlock::RepairTower(_) => DefenseState::RepairTower(
            crate::world::blocks::units::repair_tower::RepairTowerBuild::new(random),
        ),
        DefenseBlock::Door(_) => DefenseState::Door(super::door::DoorBuild::default()),
        DefenseBlock::AutoDoor(config) => DefenseState::AutoDoor(
            super::auto_door::AutoDoorBuild::new(building, config, time, random),
        ),
        DefenseBlock::ShockMine(_) => DefenseState::ShockMine(super::shock_mine::ShockMineBuild),
        DefenseBlock::Radar(_) => DefenseState::Radar(super::radar::RadarBuild::default()),
        DefenseBlock::BaseShield(_) => {
            DefenseState::BaseShield(super::base_shield::BaseShieldBuild::default())
        }
        DefenseBlock::Regen(_) => {
            DefenseState::Regen(super::regen_projector::RegenProjectorBuild::default())
        }
        DefenseBlock::Shockwave(config) => DefenseState::Shockwave(
            super::shockwave_tower::ShockwaveTowerBuild::new(config, random),
        ),
        DefenseBlock::TargetDummy(_) => {
            DefenseState::TargetDummy(super::target_dummy::TargetDummyBuild::default())
        }
        DefenseBlock::Wall(_) | DefenseBlock::Thruster(_) => {
            DefenseState::Wall { bits: 0, hit: 0.0 }
        }
        DefenseBlock::ShieldWall(config) => DefenseState::ShieldWall {
            bits: 0,
            hit: 0.0,
            shield: config.shield_health,
            radius: 0.0,
            break_timer: 0.0,
        },
        DefenseBlock::Mend(config) => DefenseState::Mend {
            heat: 0.0,
            charge: random.random_max(config.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
        },
        DefenseBlock::Overdrive(config) => DefenseState::Overdrive {
            heat: 0.0,
            charge: random.random_max(config.reload),
            phase_heat: 0.0,
            smooth_efficiency: 0.0,
            use_progress: 0.0,
        },
        DefenseBlock::Force(_) => DefenseState::Force {
            broken: true,
            buildup: 0.0,
            radscl: 0.0,
            hit: 0.0,
            warmup: 0.0,
            phase_heat: 0.0,
        },
    }
}
fn read_defense_fields_into(
    state: &mut DefenseState,
    input: &mut impl Read,
    revision: i8,
) -> std::io::Result<()> {
    match state {
        DefenseState::BuildTurret(_) => {
            unreachable!("BuildTurret is read with its original Unit and TypeIO context")
        }
        DefenseState::RepairTurret(state) => state.read_state(input, revision)?,
        DefenseState::Door(state) => state.read_state(input)?,
        DefenseState::AutoDoor(state) => state.read_state(input)?,
        DefenseState::Radar(state) => state.read_state(input)?,
        DefenseState::BaseShield(state) => state.read_state(input, revision)?,
        DefenseState::RepairTower(_)
        | DefenseState::Regen(_)
        | DefenseState::Shockwave(_)
        | DefenseState::ShockMine(_) => {}
        DefenseState::TargetDummy(state) => state.read_state(input)?,
        DefenseState::Wall { .. } => {}
        DefenseState::ShieldWall { shield, radius, .. } => {
            *shield = super::read_f32(input)?;
            if *shield > 0.0 {
                *radius = 1.0;
            }
        }
        DefenseState::Mend {
            heat, phase_heat, ..
        }
        | DefenseState::Overdrive {
            heat, phase_heat, ..
        } => {
            *heat = super::read_f32(input)?;
            *phase_heat = super::read_f32(input)?;
        }
        DefenseState::Force {
            broken,
            buildup,
            radscl,
            warmup,
            phase_heat,
            ..
        } => {
            let mut byte = [0];
            input.read_exact(&mut byte)?;
            *broken = byte[0] != 0;
            *buildup = super::read_f32(input)?;
            *radscl = super::read_f32(input)?;
            *warmup = super::read_f32(input)?;
            *phase_heat = super::read_f32(input)?;
        }
    }
    Ok(())
}
fn write_defense_fields<W: Write>(state: &DefenseState, output: &mut W) -> std::io::Result<()> {
    match state {
        DefenseState::BuildTurret(_) => {
            unreachable!("BuildTurret is written with its original Unit and TypeIO context")
        }
        DefenseState::RepairTurret(state) => state.write_state(output)?,
        DefenseState::Door(state) => state.write_state(output)?,
        DefenseState::AutoDoor(state) => state.write_state(output)?,
        DefenseState::Radar(state) => state.write_state(output)?,
        DefenseState::BaseShield(state) => state.write_state(output)?,
        DefenseState::RepairTower(_)
        | DefenseState::Regen(_)
        | DefenseState::Shockwave(_)
        | DefenseState::ShockMine(_) => {}
        DefenseState::TargetDummy(state) => state.write_state(output)?,
        DefenseState::Wall { .. } => {}
        DefenseState::ShieldWall { shield, .. } => output.write_all(&shield.to_be_bytes())?,
        DefenseState::Mend {
            heat, phase_heat, ..
        }
        | DefenseState::Overdrive {
            heat, phase_heat, ..
        } => {
            output.write_all(&heat.to_be_bytes())?;
            output.write_all(&phase_heat.to_be_bytes())?;
        }
        DefenseState::Force {
            broken,
            buildup,
            radscl,
            warmup,
            phase_heat,
            ..
        } => {
            output.write_all(&[*broken as u8])?;
            for value in [buildup, radscl, warmup, phase_heat] {
                output.write_all(&value.to_be_bytes())?;
            }
        }
    }
    Ok(())
}
