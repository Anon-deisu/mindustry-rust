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
    entities::{
        CombatWorld, UnitWorld,
        bullet::{Bullet, BulletType, defense_adapter::WallBulletRef},
        damage,
    },
    graphics::draw::{DrawList, TextureRegion},
    world::{
        Block, Building,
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

#[derive(Clone, Debug)]
pub enum DefenseBlock {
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
    pub fn block(&self) -> &Block {
        match self {
            Self::RepairTurret(v) => &v.block,
            Self::RepairTower(v) => &v.block,
            Self::Door(v) => &v.wall.block,
            Self::AutoDoor(v) => &v.wall.block,
            Self::ShockMine(v) => &v.block,
            Self::Thruster(v) => &v.wall.block,
            Self::TargetDummy(v) => &v.block,
            Self::Radar(v) => &v.block,
            Self::BaseShield(v) => &v.block,
            Self::Regen(v) => &v.block,
            Self::Shockwave(v) => &v.block,
            Self::Wall(v) => &v.block,
            Self::ShieldWall(v) => &v.wall.block,
            Self::Mend(v) => &v.block,
            Self::Overdrive(v) => &v.block,
            Self::Force(v) => &v.block,
        }
    }
}

/// Only subclass fields live here; Building remains exclusively in World.buildings.
pub enum DefenseState {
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

#[derive(Clone, Debug)]
pub enum DefenseEvent {
    Heal {
        building: EntityId,
        color: Color,
    },
    HealWave {
        x: f32,
        y: f32,
        pitch: f32,
        volume: f32,
    },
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
    ReactorSmoke {
        x: f32,
        y: f32,
    },
    ShieldBreak {
        x: f32,
        y: f32,
        radius: f32,
        team: TeamId,
        block: ContentId,
    },
    ForceProjectorBreak,
    Absorb {
        name: String,
        x: f32,
        y: f32,
    },
    ForceShrink {
        name: String,
        x: f32,
        y: f32,
        radius: f32,
        team: TeamId,
    },
}

#[derive(Default)]
pub struct DefenseRuntime {
    pub regen_shared: std::rc::Rc<std::cell::RefCell<super::regen_projector::RegenShared>>,
    pub blocks: BTreeMap<ContentId, DefenseBlock>,
    pub states: BTreeMap<EntityId, DefenseState>,
    pub events: Vec<DefenseEvent>,
    pub turrets: TurretRuntime,
}
pub struct DefensePayloadState {
    pub defense: Option<DefenseState>,
    pub turret: Option<super::turrets::TurretBuild>,
    pub point: Option<super::turrets::PointDefenseBuild>,
    pub tractor: Option<super::turrets::TractorBeamBuild>,
}
impl DefensePayloadState {
    pub fn filter_damage(&mut self, world: &World, building: &Building, damage: f32) -> f32 {
        let Some(DefenseBlock::ShieldWall(config)) = world.defense.blocks.get(&building.block)
        else {
            return damage;
        };
        shield_damage_fields(config, self.defense.as_mut().unwrap(), building, damage)
    }
    pub fn payload_accept_item(&self, world: &World, building: &Building, item: ContentId) -> bool {
        match world.defense.turrets.blocks.get(&building.block) {
            Some(super::turrets::TurretDefinition::Item(config)) => {
                config.accept_item(self.turret.as_ref().unwrap(), item)
            }
            Some(
                super::turrets::TurretDefinition::Liquid(_)
                | super::turrets::TurretDefinition::ContinuousLiquid(_),
            ) => false,
            _ => building.accept_item(world.block(building.block), item),
        }
    }
    pub fn payload_handle_item(
        &mut self,
        world: &mut World,
        building: &mut Building,
        item: ContentId,
    ) {
        if let Some(super::turrets::TurretDefinition::Item(config)) =
            world.defense.turrets.blocks.get(&building.block)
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
        match world.defense.turrets.blocks.get(&building.block) {
            Some(super::turrets::TurretDefinition::Liquid(config)) => {
                config.accept_liquid(building, liquid)
            }
            Some(super::turrets::TurretDefinition::ContinuousLiquid(config)) => {
                config.accept_liquid(building, liquid)
            }
            _ => building.accept_liquid(world.block(building.block), liquid),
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
    pub fn should_consume(&self, world: &World, building: &Building) -> bool {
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
            let DefenseBlock::Shockwave(config) = &world.defense.blocks[&building.block] else {
                unreachable!()
            };
            return state.should_consume(config);
        }
        if let Some(turret) = &self.turret {
            return turret.should_consume(&world.defense.turrets.blocks[&building.block], building);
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
    pub fn repair_turret_status(&self, building: &Building, tick: f64) -> Option<crate::world::meta::BlockStatus> {
        match self.states.get(&building.id) {
            Some(DefenseState::RepairTurret(state)) => Some(state.status(building, tick)),
            _ => None,
        }
    }
    pub fn repair_turret_ambient_volume(&self, building: &Building, block: &Block) -> Option<f32> {
        match self.states.get(&building.id) {
            Some(DefenseState::RepairTurret(state)) => Some(if state.should_ambient_sound(building) {
                block.ambient_sound_volume * building.efficiency
            } else { 0.0 }),
            _ => None,
        }
    }
    pub fn unit_on(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        owner: &mut crate::entities::Unit,
    ) -> std::io::Result<()> {
        let building =
            super::block_unit_world::resolve_building(world, units, reference, Some(owner), None);
        let Some(DefenseBlock::ShockMine(config)) = world.defense.blocks.get(&building.block)
        else {
            return Ok(());
        };
        let config = config.clone();
        crate::world::building_ref::with_building_ref_detached(
            world,
            units.world,
            reference,
            Some(owner),
            |target, world, units, owner| {
                let owner = owner.unwrap();
                let team = owner.team;
                match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        let mut building = world.buildings.remove(&id).unwrap();
                        let state = world.defense.states.remove(&id).unwrap();
                        let DefenseState::ShockMine(mine) = &state else {
                            unreachable!()
                        };
                        let result = mine.unit_on(
                            &mut building,
                            &config,
                            team,
                            &mut super::leaf_context::ShockMineOwnerContext {
                                world,
                                combat,
                                units: &mut crate::entities::UnitCombatAccess::new(units),
                                frame,
                                owner,
                            },
                        );
                        world.defense.states.insert(id, state);
                        finish_building_update(world, building);
                        result
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                        let DefenseState::ShockMine(mine) =
                            payload.defense.as_ref().unwrap().defense.as_ref().unwrap()
                        else {
                            unreachable!()
                        };
                        mine.unit_on(
                            &mut payload.build,
                            &config,
                            team,
                            &mut super::leaf_context::ShockMineOwnerContext {
                                world,
                                combat,
                                units: &mut crate::entities::UnitCombatAccess::new(units),
                                frame,
                                owner,
                            },
                        )
                    }
                }
            },
        )
    }
    pub fn generated_icons(
        &self,
        block: ContentId,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        match self.blocks.get(&block)? {
            DefenseBlock::Thruster(config) => Some(vec![
                regions.region(&config.wall.block.name),
                regions.region(&format!("{}-top", config.wall.block.name)),
            ]),
            DefenseBlock::Regen(config) => Some(config.icons(regions)),
            DefenseBlock::RepairTurret(config) => Some(config.icons(&config.block, regions)),
            DefenseBlock::Radar(config) => Some(vec![
                regions.region(&format!("{}-base", config.block.name)),
                regions.region(&config.block.name),
            ]),
            DefenseBlock::TargetDummy(config) => {
                let preview = format!("{}-preview", config.block.name);
                Some(vec![regions.region(if regions.has_region(&preview) {
                    &preview
                } else {
                    &config.block.name
                })])
            }
            _ => None,
        }
    }
    pub fn outline_regions(
        &self,
        block: ContentId,
        regions: &dyn crate::graphics::draw::RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        match self.blocks.get(&block)? {
            DefenseBlock::Regen(config) => {
                Some(config.drawer.outline_regions(&config.block, regions))
            }
            _ => None,
        }
    }
    pub fn post_wall_collision(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut crate::entities::UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        bullet: &mut Bullet,
        definition: &BulletType,
        detached_unit: Option<&mut crate::entities::Unit>,
        detached_building: Option<&mut Building>,
    ) -> std::io::Result<Option<bool>> {
        let building = super::block_unit_world::resolve_building(
            world,
            units,
            reference,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let config = match world.defense.blocks.get(&building.block) {
            Some(DefenseBlock::Wall(config)) => config.clone(),
            Some(DefenseBlock::Thruster(config)) => config.wall.clone(),
            Some(DefenseBlock::ShieldWall(config)) => config.wall.clone(),
            _ => return Ok(None),
        };
        let mut context = WallPostRuntimeContext {
            world,
            combat,
            units,
            frame,
            reference,
            detached_unit,
            detached_building,
        };
        config
            .post_collision(
                &mut WallBulletRef {
                    bullet,
                    definition,
                    owner_building: reference.clone(),
                },
                &mut context,
            )
            .map(Some)
    }
    pub fn load_drawers(world: &mut World, regions: &dyn crate::graphics::draw::RegionSource) {
        TurretRuntime::load_drawers(world, regions);
        for (&id, config) in &mut world.defense.blocks {
            match config {
                DefenseBlock::Regen(config) => config.drawer.load(&mut world.blocks[id as usize], regions),
                DefenseBlock::RepairTurret(config) => config.load_regions(&world.blocks[id as usize], regions),
                _ => {},
            }
        }
    }
    /// RepairTurret.draw mutates the original offset and lastEnd used by its next update.
    pub fn draw_repair_turret(
        world: &mut World,
        units: &UnitWorld,
        id: EntityId,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        lod: &crate::graphics::Lod,
    ) -> bool {
        let building = &world.buildings[&id];
        let Some(DefenseBlock::RepairTurret(config)) = world.defense.blocks.get(&building.block) else {
            return false;
        };
        let DefenseState::RepairTurret(state) = &world.defense.states[&id] else { unreachable!() };
        let target = state.target.as_ref().map(|reference| {
            crate::world::blocks::units::repair_turret_render::beam_target(
                units.resolve_ref(world, reference, None))
        });
        let block = &world.blocks[building.block as usize];
        let DefenseState::RepairTurret(state) = world.defense.states.get_mut(&id).unwrap() else {
            unreachable!()
        };
        state.draw(building, block, config, target, regions, world.time, draw, lod);
        true
    }
    /// Full draw overrides which replace Building.draw; additive overlays retain their separate pass.
    pub fn draw_building(
        world: &World,
        building: &Building,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
    ) -> bool {
        let Some(config) = world.defense.blocks.get(&building.block) else {
            return false;
        };
        match (config, &world.defense.states[&building.id]) {
            (DefenseBlock::Door(config), DefenseState::Door(state)) => state.draw(
                building,
                &regions.region(&config.wall.block.name),
                &regions.region(&format!("{}-open", config.wall.block.name)),
                draw,
            ),
            (DefenseBlock::AutoDoor(config), DefenseState::AutoDoor(state)) => state.draw(
                building,
                &regions.region(&config.wall.block.name),
                &regions.region(&format!("{}-open", config.wall.block.name)),
                draw,
            ),
            (DefenseBlock::Thruster(config), DefenseState::Wall { .. }) => config.draw_cached(
                building,
                &regions.region(&config.wall.block.name),
                &regions.region(&format!("{}-top", config.wall.block.name)),
                draw,
            ),
            (DefenseBlock::Radar(config), DefenseState::Radar(state)) => state.draw(
                building,
                config,
                &regions.region(&format!("{}-base", config.block.name)),
                &regions.region(&config.block.name),
                &regions.region(&format!("{}-glow", config.block.name)),
                world.time,
                draw,
            ),
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                let mut context = crate::world::draw::DrawContext {
                    world,
                    building,
                    block: world.block(building.block),
                    warmup: state.warmup,
                    total_progress: state.total_time,
                    progress: 0.0,
                    heat: 0.0,
                    heat_fraction: 0.0,
                    heat_requirement: 0.0,
                    lod,
                    side_heat: [0.0; 4],
                    liquid_drop: None,
                    output_liquids: &[],
                    liquid_output_directions: &[],
                };
                state.draw(config, &mut context, regions, draw, random);
            }
            _ => return false,
        }
        true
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
            world, access, reference, detached_unit.as_deref(), None,
        );
        if !matches!(world.defense.blocks.get(&building.block), Some(DefenseBlock::Door(_))) {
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
        match self.states.get(&building.id) {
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
    pub fn configured_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        open: bool,
    ) -> std::io::Result<()> {
        Self::configured_door_detached(world, units, combat, frame, reference, open, None)
    }
    pub fn configured_door_detached(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        open: bool,
        detached_unit: Option<&mut crate::entities::Unit>,
    ) -> std::io::Result<()> {
        let block = world.resolve_building_ref_with_detached(
            units, reference, &[], detached_unit.as_deref().as_slice(), &[],
        ).block;
        let DefenseBlock::Door(config) = world.defense.blocks[&block].clone() else {
            unreachable!("Door Boolean configuration dispatch retains its type");
        };
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        config.configure(
            reference,
            open,
            &mut super::door_context::DoorRuntimeContext {
                core: &mut core,
                detached: None,
                detached_unit,
            },
        );
        Ok(())
    }
    pub fn control_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
        access: crate::logic::LAccess,
        p1: f64,
    ) -> std::io::Result<bool> {
        let block = world.resolve_building_ref(units, reference, None).block;
        let Some(DefenseBlock::Door(config)) = world.defense.blocks.get(&block).cloned() else {
            return Ok(false);
        };
        if access == crate::logic::LAccess::Enabled {
            let mut core = super::block_unit_world::BlockUnitWorldContext {
                world,
                combat,
                units,
                frame,
            };
            config.control_enabled(
                reference,
                p1,
                &mut super::door_context::DoorRuntimeContext {
                    core: &mut core,
                    detached: None,
                    detached_unit: None,
                },
            )?;
        }
        Ok(true)
    }
    pub fn tapped_door(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        reference: &crate::world::BuildingRef,
    ) -> std::io::Result<bool> {
        let block = world.resolve_building_ref(units, reference, None).block;
        let Some(DefenseBlock::Door(config)) = world.defense.blocks.get(&block).cloned() else {
            return Ok(false);
        };
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        config.tapped(
            reference,
            &mut super::door_context::DoorRuntimeContext {
                core: &mut core,
                detached: None,
                detached_unit: None,
            },
        )?;
        Ok(true)
    }
    pub fn auto_door_toggle(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        tile: Option<i32>,
        open: bool,
    ) -> std::io::Result<()> {
        let Some(id) = tile
            .and_then(|position| world.tile_at(position))
            .and_then(|tile| tile.build_id())
        else {
            return Ok(());
        };
        let block = world.buildings[&id].block;
        let Some(DefenseBlock::AutoDoor(config)) = world.defense.blocks.get(&block).cloned() else {
            return Ok(());
        };
        let building = world.buildings.remove(&id).unwrap();
        let mut state = world.defense.states.remove(&id).unwrap();
        let DefenseState::AutoDoor(door) = &mut state else {
            unreachable!()
        };
        let mut core = super::block_unit_world::BlockUnitWorldContext {
            world,
            combat,
            units,
            frame,
        };
        door.set_open(
            &building,
            &config,
            open,
            &mut super::door_context::AutoDoorRuntimeContext { core: &mut core },
        );
        world.defense.states.insert(id, state);
        finish_building_update(world, building);
        Ok(())
    }
    /// Building.payloadDraw over the exact carried subclass state and its original Building.
    pub fn draw_payload(
        world: &World,
        building: &mut Building,
        state: &mut DefensePayloadState,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        delta: f32,
        animate_shields: bool,
        units: &UnitWorld,
        paused: bool,
        ui_scale: f32,
        display: &impl super::target_dummy::TargetDummyDisplay,
    ) -> bool {
        if !world.defense.handles(building.block) {
            return false;
        }
        let block = world.block(building.block);
        let previous_z = draw.z;
        if block.draw_cached {
            draw.z = block.building_cache_layer.layer();
            let cached = match (
                world.defense.blocks.get(&building.block),
                state.defense.as_ref(),
            ) {
                (Some(DefenseBlock::Wall(config)), Some(DefenseState::Wall { bits, .. })) => {
                    WallBuild::draw_cached_fields(
                        building,
                        config,
                        *bits,
                        regions,
                        draw,
                        |building, draw| {
                            crate::graphics::BlockRenderer::draw_building_default(
                                building, block, regions, draw,
                            )
                        },
                    );
                    true
                }
                (
                    Some(DefenseBlock::ShieldWall(config)),
                    Some(DefenseState::ShieldWall { bits, .. }),
                ) => {
                    WallBuild::draw_cached_fields(
                        building,
                        &config.wall,
                        *bits,
                        regions,
                        draw,
                        |building, draw| {
                            crate::graphics::BlockRenderer::draw_building_default(
                                building, block, regions, draw,
                            )
                        },
                    );
                    true
                }
                (Some(DefenseBlock::Thruster(config)), Some(DefenseState::Wall { .. })) => {
                    config.draw_cached(
                        building,
                        &regions.region(&block.name),
                        &regions.region(&format!("{}-top", block.name)),
                        draw,
                    );
                    true
                }
                (Some(DefenseBlock::Mend(_)), Some(DefenseState::Mend { .. })) => {
                    crate::graphics::BlockRenderer::draw_building_default(
                        building, block, regions, draw,
                    );
                    true
                }
                _ => false,
            };
            if !cached {
                Self::draw_payload_dynamic(
                    world,
                    building,
                    state,
                    regions,
                    draw,
                    random,
                    lod,
                    delta,
                    animate_shields,
                    units,
                    paused,
                    ui_scale,
                    display,
                );
            }
        }
        if block.draw_dynamic {
            draw.z = previous_z;
            Self::draw_payload_dynamic(
                world,
                building,
                state,
                regions,
                draw,
                random,
                lod,
                delta,
                animate_shields,
                units,
                paused,
                ui_scale,
                display,
            );
        }
        true
    }
    fn draw_payload_dynamic(
        world: &World,
        building: &Building,
        state: &mut DefensePayloadState,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
        random: &mut crate::arc::math::Rand,
        lod: crate::graphics::Lod,
        delta: f32,
        animate_shields: bool,
        units: &UnitWorld,
        paused: bool,
        ui_scale: f32,
        display: &impl super::target_dummy::TargetDummyDisplay,
    ) {
        let block = world.block(building.block);
        if let Some(turret) = state.turret.as_ref() {
            TurretRuntime::draw_turret_fields(
                world,
                building,
                &world.defense.turrets.blocks[&building.block],
                turret,
                regions,
                draw,
                random,
                lod,
            );
            return;
        }
        if let Some(point) = state.point.as_ref() {
            point.draw(
                &world.defense.turrets.point_blocks[&building.block],
                building,
                regions,
                draw,
            );
            return;
        }
        if let Some(tractor) = state.tractor.as_ref() {
            tractor.draw(
                &world.defense.turrets.tractor_blocks[&building.block],
                building,
                regions,
                draw,
                &lod,
                world.time,
                true,
            );
            return;
        }
        let config = &world.defense.blocks[&building.block];
        let state = state.defense.as_mut().unwrap();
        let team_color = crate::game::Team::get(building.team as i32).color;
        match (config, state) {
            (DefenseBlock::Wall(config), DefenseState::Wall { hit, .. }) => {
                WallBuild::draw_fields(building, config, hit, delta, paused, draw)
            }
            (DefenseBlock::Thruster(config), DefenseState::Wall { hit, .. }) => {
                WallBuild::draw_fields(building, &config.wall, hit, delta, paused, draw)
            }
            (DefenseBlock::ShieldWall(config), DefenseState::ShieldWall { hit, radius, .. }) => {
                ShieldWallBuild::draw_fields(
                    building,
                    config,
                    *hit,
                    *radius,
                    &regions.region(&format!("{}-glow", block.name)),
                    team_color,
                    world.time,
                    animate_shields,
                    draw,
                )
            }
            (DefenseBlock::Door(_), DefenseState::Door(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (DefenseBlock::AutoDoor(_), DefenseState::AutoDoor(state)) => state.draw(
                building,
                &regions.region(&block.name),
                &regions.region(&format!("{}-open", block.name)),
                draw,
            ),
            (
                DefenseBlock::Mend(config),
                DefenseState::Mend {
                    heat, phase_heat, ..
                },
            ) => MendBuild::draw_fields(
                building,
                config,
                *heat,
                *phase_heat,
                &regions.region(&format!("{}-top", block.name)),
                world.time,
                lod.alpha2,
                lod.l2,
                draw,
            ),
            (
                DefenseBlock::Overdrive(config),
                DefenseState::Overdrive {
                    heat, phase_heat, ..
                },
            ) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                OverdriveBuild::draw_fields(
                    building,
                    config,
                    *heat,
                    *phase_heat,
                    &regions.region(&format!("{}-top", block.name)),
                    world.time,
                    lod.alpha2,
                    lod.l2,
                    draw,
                );
            }
            (
                DefenseBlock::Force(config),
                DefenseState::Force {
                    buildup,
                    broken,
                    radscl,
                    hit,
                    phase_heat,
                    ..
                },
            ) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                ForceBuild::draw_overlay_fields(
                    building,
                    config,
                    *buildup,
                    *broken,
                    *radscl,
                    *hit,
                    *phase_heat,
                    &regions.region(&format!("{}-top", block.name)),
                    team_color,
                    animate_shields,
                    draw,
                );
            }
            (DefenseBlock::ShockMine(config), DefenseState::ShockMine(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-team", block.name)),
                    team_color,
                    draw,
                );
            }
            (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_shield(building, config, team_color, animate_shields, draw);
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building,
                    config,
                    &regions.region(&format!("{}-heat", block.name)),
                    world.time,
                    draw,
                );
            }
            (DefenseBlock::RepairTower(config), DefenseState::RepairTower(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                state.draw_overlay(
                    building, config, &regions.region(&format!("{}-glow", block.name)),
                    world.time, draw,
                );
            }
            (DefenseBlock::RepairTurret(config), DefenseState::RepairTurret(state)) => {
                let target = state.target.as_ref().map(|reference| {
                    crate::world::blocks::units::repair_turret_render::beam_target(
                        units.resolve_ref(world, reference, None))
                });
                state.draw(building, block, config, target, regions, world.time, draw, &lod);
            }
            (DefenseBlock::TargetDummy(config), DefenseState::TargetDummy(state)) => {
                crate::graphics::BlockRenderer::draw_building_default(
                    building, block, regions, draw,
                );
                Self::draw_target_dummy_fields(
                    world, units, building, config, state, regions, display, ui_scale, &lod, draw,
                );
            }
            (DefenseBlock::Radar(config), DefenseState::Radar(state)) => state.draw(
                building,
                config,
                &regions.region(&format!("{}-base", block.name)),
                &regions.region(&block.name),
                &regions.region(&format!("{}-glow", block.name)),
                world.time,
                draw,
            ),
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                let mut context = crate::world::draw::DrawContext {
                    world,
                    building,
                    block,
                    warmup: state.warmup,
                    total_progress: state.total_time,
                    progress: 0.0,
                    heat: 0.0,
                    heat_fraction: 0.0,
                    heat_requirement: 0.0,
                    lod,
                    side_heat: [0.0; 4],
                    liquid_drop: None,
                    output_liquids: &[],
                    liquid_output_directions: &[],
                };
                state.draw(config, &mut context, regions, draw, random);
            }
            _ => unreachable!("Defense payload retains its original subclass state"),
        }
    }
    pub fn fog_radius(&self, building: &Building) -> Option<f32> {
        let DefenseBlock::Radar(config) = self.blocks.get(&building.block)? else {
            return None;
        };
        let DefenseState::Radar(state) = &self.states[&building.id] else {
            unreachable!()
        };
        Some(state.fog_radius(config))
    }
    pub fn in_fog_to(&self, building: &Building, viewer: TeamId) -> Option<bool> {
        let DefenseBlock::BaseShield(_) = self.blocks.get(&building.block)? else {
            return None;
        };
        let DefenseState::BaseShield(state) = &self.states[&building.id] else {
            unreachable!()
        };
        Some(state.in_fog_to(viewer))
    }
    pub fn accept_payload_state(
        &self,
        building: &Building,
        state: &DefensePayloadState,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> Option<bool> {
        let Some(super::turrets::TurretDefinition::PayloadAmmo(config)) =
            self.turrets.blocks.get(&building.block)
        else {
            return None;
        };
        let super::turrets::TurretSpecialState::PayloadAmmo(ammo) =
            &state.turret.as_ref().unwrap().special
        else {
            unreachable!()
        };
        Some(ammo.accept_payload(config, super::turrets::runtime::payload_content(payload)))
    }
    pub fn draw_target_dummy(
        &self,
        world: &World,
        units: &UnitWorld,
        id: EntityId,
        regions: &dyn crate::graphics::draw::RegionSource,
        display: &impl super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
        lod: &crate::graphics::Lod,
        draw: &mut DrawList,
    ) -> bool {
        let building = &world.buildings[&id];
        let Some(DefenseBlock::TargetDummy(config)) = self.blocks.get(&building.block) else {
            return false;
        };
        let DefenseState::TargetDummy(state) = &self.states[&id] else {
            unreachable!()
        };
        Self::draw_target_dummy_fields(
            world, units, building, config, state, regions, display, ui_scale, lod, draw,
        );
        true
    }
    pub fn draw_target_dummy_fields(
        world: &World,
        units: &UnitWorld,
        building: &Building,
        config: &super::target_dummy::TargetDummy,
        state: &super::target_dummy::TargetDummyBuild,
        regions: &dyn crate::graphics::draw::RegionSource,
        display: &impl super::target_dummy::TargetDummyDisplay,
        ui_scale: f32,
        lod: &crate::graphics::Lod,
        draw: &mut DrawList,
    ) {
        let unit = state
            .unit
            .as_ref()
            .map(|reference| units.resolve_ref(world, reference, None));
        let definition = units.unit_type(config.unit_type);
        let flying_layer = match unit {
            Some(unit) => units.unit_type(unit.type_id).flying_layer,
            None => definition.flying_layer,
        };
        let tether_name = format!("{}-tether", config.block.name);
        let end_name = format!("{}-tether-end", config.block.name);
        let tether = regions.region(if regions.has_region(&tether_name) {
            &tether_name
        } else {
            &config.block.name
        });
        let end = regions.region(if regions.has_region(&end_name) {
            &end_name
        } else {
            &config.block.name
        });
        state.draw_overlay(
            building,
            config,
            unit,
            definition.ground_layer,
            definition.hit_size,
            flying_layer,
            Some(&tether),
            &end,
            crate::game::Team::get(building.team as i32).color,
            lod,
            ui_scale,
            display,
            draw,
        );
    }
    pub fn handle_payload_state(
        &self,
        building: &Building,
        state: &mut DefensePayloadState,
        payload: &crate::world::blocks::payloads::Payload,
    ) -> bool {
        if !matches!(
            self.turrets.blocks.get(&building.block),
            Some(super::turrets::TurretDefinition::PayloadAmmo(_))
        ) {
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
    pub fn outputs_items(&self, block: ContentId) -> Option<bool> {
        if self.turrets.blocks.contains_key(&block) {
            return Some(false);
        }
        match self.blocks.get(&block)? {
            DefenseBlock::Mend(_)
            | DefenseBlock::Overdrive(_)
            | DefenseBlock::Force(_)
            | DefenseBlock::Regen(_) => Some(false),
            DefenseBlock::Wall(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::TargetDummy(_)
            | DefenseBlock::Radar(_)
            | DefenseBlock::BaseShield(_)
            | DefenseBlock::Shockwave(_) => None,
            DefenseBlock::Thruster(_) | DefenseBlock::Door(_) | DefenseBlock::AutoDoor(_) => None,
            DefenseBlock::ShockMine(_) | DefenseBlock::RepairTower(_) | DefenseBlock::RepairTurret(_) => None,
        }
    }
    /// Turret.rotatedOutput override; BaseTurret-derived Point/Tractor inherit Block.
    pub fn rotated_output(&self, block: ContentId, _x: i32, _y: i32) -> Option<bool> {
        self.turrets.blocks.contains_key(&block).then_some(false)
    }
    pub fn draw_plan_region(
        &self,
        world: &World,
        plan: &crate::entities::units::BuildPlan,
        _plans: &[crate::entities::units::BuildPlan],
        plan_team: Option<TeamId>,
        regions: &dyn crate::graphics::draw::RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let block = world.block(plan.block.unwrap());
        let context = crate::world::draw::PlanContext {
            world,
            block,
            x: plan.x as f32 * 8.0 + block.offset,
            y: plan.y as f32 * 8.0 + block.offset,
            rotation: plan.rotation,
            plan_team,
            output_liquids: &[],
            liquid_output_directions: &[],
        };
        if let Some(config) = self.turrets.blocks.get(&block.id) {
            config.drawer.draw_plan(&context, regions, draw);
        } else if let Some(DefenseBlock::Door(_)) = self.blocks.get(&block.id) {
            let open = matches!(
                plan.config.as_deref(),
                Some(crate::io::type_io::Object::Boolean(true))
            );
            let region = regions.region(&if open {
                format!("{}-open", block.name)
            } else {
                block.name.clone()
            });
            draw.sprite(
                &region.name,
                context.x,
                context.y,
                region.width * region.scale,
                region.height * region.scale,
                0.0,
            );
        } else if let Some(DefenseBlock::Regen(config)) = self.blocks.get(&block.id) {
            config.draw_plan_region(&context, regions, draw);
        } else if let Some(DefenseBlock::Thruster(config)) = self.blocks.get(&block.id) {
            config.draw_plan_region(
                context.x,
                context.y,
                plan.rotation,
                &regions.region(&block.name),
                &regions.region(&format!("{}-top", block.name)),
                draw,
            );
        } else {
            return false;
        }
        true
    }
    /// Ranged.range in world units; only source classes implementing Ranged participate.
    pub fn range(
        &self,
        building: &Building,
        bullets: &[crate::entities::bullet::BulletDefinition],
    ) -> Option<f32> {
        if let Some(range) = self.turrets.range(building, bullets) {
            return Some(range);
        }
        match self.blocks.get(&building.block)? {
            DefenseBlock::RepairTurret(config) => Some(config.repair_radius),
            DefenseBlock::RepairTower(config) => Some(config.range),
            DefenseBlock::Mend(config) => Some(config.range),
            DefenseBlock::Overdrive(config) => Some(config.range),
            DefenseBlock::Force(config) => {
                let DefenseState::Force {
                    phase_heat, radscl, ..
                } = &self.states[&building.id]
                else {
                    unreachable!()
                };
                Some((config.radius + phase_heat * config.phase_radius_boost) * radscl)
            }
            DefenseBlock::Wall(_)
            | DefenseBlock::ShieldWall(_)
            | DefenseBlock::TargetDummy(_)
            | DefenseBlock::Radar(_)
            | DefenseBlock::BaseShield(_)
            | DefenseBlock::Shockwave(_)
            | DefenseBlock::Regen(_) => None,
            DefenseBlock::Thruster(_) | DefenseBlock::Door(_) | DefenseBlock::AutoDoor(_) => None,
            DefenseBlock::ShockMine(_) => None,
        }
    }
    /// Executes subclass field initializers for a newly constructed, unplaced payload building.
    pub fn create_payload_state(
        &self,
        building: &mut Building,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) -> Option<DefensePayloadState> {
        let block = building.block;
        if let Some(config) = self.blocks.get(&block) {
            return Some(DefensePayloadState {
                defense: Some(new_defense_state(config, building, time, random)),
                turret: None,
                point: None,
                tractor: None,
            });
        }
        if let Some(config) = self.turrets.blocks.get(&block) {
            let turret = super::turrets::TurretBuild::new(config);
            return Some(DefensePayloadState {
                defense: None,
                turret: Some(turret),
                point: None,
                tractor: None,
            });
        }
        if self.turrets.point_blocks.contains_key(&block) {
            let mut point = super::turrets::PointDefenseBuild::default();
            point.block = block;
            return Some(DefensePayloadState {
                defense: None,
                turret: None,
                point: Some(point),
                tractor: None,
            });
        }
        if let Some(config) = self.turrets.tractor_blocks.get(&block) {
            return Some(DefensePayloadState {
                defense: None,
                turret: None,
                point: None,
                tractor: Some(super::turrets::TractorBeamBuild::new(config)),
            });
        }
        None
    }
    pub fn state_revision(&self, block: ContentId) -> Option<i8> {
        self.turrets.version(block).or_else(|| {
            self.blocks.get(&block).map(|config| {
                if matches!(config, DefenseBlock::BaseShield(_) | DefenseBlock::RepairTurret(_)) {
                    1
                } else {
                    0
                }
            })
        })
    }
    pub fn write_payload_state<W: Write>(
        &self,
        block: ContentId,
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
            turret.write_state(&self.turrets.blocks[&block], output)?;
            return Ok(true);
        }
        if let Some(defense) = &state.defense {
            write_defense_fields(defense, output)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub fn read_payload_state<R: Read>(
        &self,
        building: &mut Building,
        time: f32,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        content_map: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::ctype::ContentKey>,
    ) -> std::io::Result<Option<DefensePayloadState>> {
        let Some(mut state) = self.create_payload_state(building, time, random) else {
            return Ok(None);
        };
        self.read_payload_state_into(building.block, &mut state, input, revision, content_map)?;
        Ok(Some(state))
    }
    pub fn read_payload_state_into<R: Read>(
        &self,
        block: ContentId,
        state: &mut DefensePayloadState,
        input: &mut R,
        revision: i8,
        content_map: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::ctype::ContentKey>,
    ) -> std::io::Result<()> {
        if let Some(tractor) = &mut state.tractor {
            tractor.read_state(input)?;
        } else if let Some(point) = &mut state.point {
            point.read_state(input)?;
        } else if let Some(turret) = &mut state.turret {
            turret.read_state_mapped(&self.turrets.blocks[&block], input, revision, content_map)?;
        } else {
            read_defense_fields_into(state.defense.as_mut().unwrap(), input, revision)?;
        }
        Ok(())
    }
    pub fn sense(&self, building: &Building, access: crate::logic::LAccess) -> Option<f64> {
        use crate::logic::LAccess;
        if let Some(config) = self.turrets.point_blocks.get(&building.block) {
            if access == LAccess::Range {
                return Some((config.range / 8.0) as f64);
            }
        }
        if let Some(config) = self.turrets.tractor_blocks.get(&building.block) {
            if access == LAccess::Range {
                return Some((config.range / 8.0) as f64);
            }
        }
        let config = self.blocks.get(&building.block)?;
        match (config, self.states.get(&building.id), access) {
            (DefenseBlock::Door(_), Some(DefenseState::Door(state)), LAccess::Enabled) => {
                Some(state.sense_enabled())
            }
            (DefenseBlock::AutoDoor(_), Some(DefenseState::AutoDoor(state)), LAccess::Enabled) => {
                Some(state.sense_enabled())
            }
            (
                DefenseBlock::Mend(config),
                Some(DefenseState::Mend { charge, .. }),
                LAccess::Progress,
            ) => Some((charge / config.reload).clamp(0.0, 1.0) as f64),
            (DefenseBlock::RepairTower(config), _, LAccess::Range) => Some((config.range / 8.0) as f64),
            (DefenseBlock::RepairTurret(config), _, LAccess::Range) => Some((config.repair_radius / 8.0) as f64),
            (DefenseBlock::Mend(config), _, LAccess::Range) => Some((config.range / 8.0) as f64),
            (DefenseBlock::Overdrive(config), _, LAccess::Range) => {
                Some((config.range / 8.0) as f64)
            }
            (DefenseBlock::Force(_), Some(DefenseState::Force { buildup, .. }), LAccess::Heat) => {
                Some(*buildup as f64)
            }
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    broken,
                    buildup,
                    phase_heat,
                    ..
                }),
                LAccess::Shield,
            ) => Some(if *broken {
                0.0
            } else {
                (config.shield_health + config.phase_shield_boost * phase_heat - buildup).max(0.0)
                    as f64
            }),
            (
                DefenseBlock::Force(config),
                Some(DefenseState::Force {
                    phase_heat, radscl, ..
                }),
                LAccess::Range,
            ) => Some(
                ((config.radius + phase_heat * config.phase_radius_boost) * radscl / 8.0) as f64,
            ),
            _ => None,
        }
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
            self.blocks.get(&building.block),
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
    pub fn refresh_block_base(&mut self, id: ContentId, block: &Block) {
        if let Some(definition) = self.blocks.get_mut(&id) {
            match definition {
                DefenseBlock::Wall(value) => value.block = block.clone(),
                DefenseBlock::Door(value) => value.wall.block = block.clone(),
                DefenseBlock::AutoDoor(value) => value.wall.block = block.clone(),
                DefenseBlock::ShieldWall(value) => value.wall.block = block.clone(),
                DefenseBlock::Mend(value) => value.block = block.clone(),
                DefenseBlock::Overdrive(value) => value.block = block.clone(),
                DefenseBlock::Force(value) => value.block = block.clone(),
                DefenseBlock::TargetDummy(value) => value.block = block.clone(),
                DefenseBlock::Thruster(value) => value.wall.block = block.clone(),
                DefenseBlock::ShockMine(value) => value.block = block.clone(),
                DefenseBlock::Radar(value) => value.block = block.clone(),
                DefenseBlock::BaseShield(value) => value.block = block.clone(),
                DefenseBlock::Regen(value) => value.block = block.clone(),
                DefenseBlock::Shockwave(value) => value.block = block.clone(),
                DefenseBlock::RepairTower(value) => value.block = block.clone(),
                DefenseBlock::RepairTurret(value) => value.block = block.clone(),
            }
        }
        if let Some(definition) = self.turrets.blocks.get_mut(&id) {
            definition.block = block.clone();
        }
        if let Some(definition) = self.turrets.point_blocks.get_mut(&id) {
            definition.block = block.clone();
        }
        if let Some(definition) = self.turrets.tractor_blocks.get_mut(&id) {
            definition.block = block.clone();
        }
    }
    pub fn take_payload_state(&mut self, id: EntityId) -> DefensePayloadState {
        let mut defense = self.states.remove(&id);
        match defense.as_mut() {
            Some(DefenseState::ShieldWall { radius, .. }) => *radius = 0.0,
            Some(DefenseState::Force { radscl, warmup, .. }) => {
                *radscl = 0.0;
                *warmup = 0.0;
            }
            _ => {}
        }
        DefensePayloadState {
            defense,
            turret: self.turrets.states.remove(&id),
            point: self.turrets.point_states.remove(&id),
            tractor: self.turrets.tractor_states.remove(&id),
        }
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: DefensePayloadState) {
        if let Some(defense) = state.defense {
            self.states.insert(id, defense);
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
    pub fn append_stats(
        &self,
        stats: &mut crate::world::meta::Stats,
        block: ContentId,
        bullets: &mut [crate::entities::bullet::BulletDefinition],
        liquids: &[crate::type_::Liquid],
        strength_label: &str,
    ) -> bool {
        use crate::world::meta::{Stat, StatUnit, StatValue};
        let wall_stats = |stats: &mut crate::world::meta::Stats, wall: &Wall| {
            if wall.chance_deflect > 0.0 {
                stats.add_value(Stat::BASE_DEFLECT_CHANCE, wall.chance_deflect);
            }
            if wall.lightning_chance > 0.0 {
                stats.add_number(
                    Stat::LIGHTNING_CHANCE,
                    wall.lightning_chance * 100.0,
                    StatUnit::PERCENT,
                );
                stats.add_value(Stat::LIGHTNING_DAMAGE, wall.lightning_damage);
            }
        };
        if let Some(config) = self.blocks.get(&block) {
            match config {
                DefenseBlock::Wall(wall) => wall_stats(stats, wall),
                DefenseBlock::Thruster(config) => wall_stats(stats, &config.wall),
                DefenseBlock::Door(config) => wall_stats(stats, &config.wall),
                DefenseBlock::AutoDoor(config) => wall_stats(stats, &config.wall),
                DefenseBlock::ShieldWall(wall) => {
                    wall_stats(stats, &wall.wall);
                    stats.add_value(Stat::SHIELD_HEALTH, wall.shield_health);
                }
                DefenseBlock::Mend(mend) => {
                    stats.time_period = mend.use_time;
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        mend.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, mend.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::Overdrive(overdrive) => {
                    stats.time_period = overdrive.use_time;
                    stats.add(
                        Stat::SPEED_INCREASE,
                        StatValue::Text(format!(
                            "+{}%",
                            (overdrive.speed_boost * 100.0 - 100.0) as i32
                        )),
                    );
                    stats.add_number(Stat::RANGE, overdrive.range / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::PRODUCTION_TIME,
                        overdrive.use_time / 60.0,
                        StatUnit::SECONDS,
                    );
                }
                DefenseBlock::Force(force) => {
                    if force.item_consumer.is_some() {
                        stats.time_period = force.phase_use_time;
                    }
                    stats.add_value(Stat::SHIELD_HEALTH, force.shield_health);
                    stats.add_number(Stat::RANGE, force.radius / 8.0, StatUnit::BLOCKS);
                    stats.add_number(
                        Stat::REGENERATION_RATE,
                        force.cooldown_normal * 60.0,
                        StatUnit::PER_SECOND,
                    );
                    stats.add_number(
                        Stat::COOLDOWN_TIME,
                        (force.shield_health / force.cooldown_broken_base / 60.0) as i32 as f32,
                        StatUnit::SECONDS,
                    );
                }
                DefenseBlock::TargetDummy(_)
                | DefenseBlock::Radar(_)
                | DefenseBlock::BaseShield(_) => {}
                DefenseBlock::ShockMine(_) => {}
                DefenseBlock::Regen(config) => {
                    stats.time_period = config.optional_use_time;
                    stats.add_number(
                        Stat::REPAIR_TIME,
                        config.repair_time_seconds() as f32,
                        StatUnit::SECONDS,
                    );
                    stats.add_number(Stat::RANGE, config.range as f32, StatUnit::BLOCKS);
                }
                DefenseBlock::Shockwave(config) => {
                    stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
                    stats.add_value(Stat::DAMAGE, config.bullet_damage);
                    stats.add_number(Stat::RANGE, config.range / 8.0, StatUnit::BLOCKS);
                }
                DefenseBlock::RepairTower(config) => config.append_stats(stats),
                DefenseBlock::RepairTurret(config) => config.append_stats(stats, liquids, strength_label),
            }
            return true;
        }
        if let Some(config) = self.turrets.point_blocks.get(&block) {
            if let Some(coolant) = &config.coolant {
                stats.remove(&Stat::BOOSTER);
                stats.add(
                    Stat::BOOSTER,
                    StatValue::Boosters {
                        reload: config.reload,
                        max_used: coolant.amount(),
                        multiplier: config.coolant_multiplier,
                        base_reload: true,
                        liquids: liquids
                            .iter()
                            .filter(|liquid| coolant.consumes(liquid))
                            .map(|liquid| liquid.id)
                            .collect(),
                    },
                );
            }
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            stats.add_number(Stat::RELOAD, 60.0 / config.reload, StatUnit::PER_SECOND);
            stats.add_value(Stat::DAMAGE, config.bullet_damage);
            return true;
        }
        if let Some(config) = self.turrets.tractor_blocks.get(&block) {
            stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
            if config.activation_time > 0.0 {
                stats.add_number(
                    Stat::ACTIVATION_TIME,
                    config.activation_time / 60.0,
                    StatUnit::SECONDS,
                );
            }
            stats.add_bool(Stat::TARGETS_AIR, config.target_air);
            stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
            if config.damage > 0.0 {
                stats.add_number(Stat::DAMAGE, config.damage * 60.0, StatUnit::PER_SECOND);
            }
            if config.status != crate::content::StatusEffects::NONE && config.status_chance > 0.0 {
                stats.add(
                    Stat::STATUS,
                    StatValue::StatusEffect {
                        status: config.status,
                        duration: config.status_duration,
                        chance: config.status_chance,
                    },
                );
            }
            return true;
        }
        let Some(config) = self.turrets.blocks.get(&block) else {
            return false;
        };
        if let Some(coolant) = &config.coolant {
            stats.remove(&Stat::BOOSTER);
            stats.add(
                Stat::BOOSTER,
                StatValue::Boosters {
                    reload: config.reload,
                    max_used: coolant.amount(),
                    multiplier: config.coolant_multiplier,
                    base_reload: true,
                    liquids: liquids
                        .iter()
                        .filter(|liquid| coolant.consumes(liquid))
                        .map(|liquid| liquid.id)
                        .collect(),
                },
            );
        }
        stats.add_number(Stat::SHOOT_RANGE, config.range / 8.0, StatUnit::BLOCKS);
        if config.activation_time > 0.0 {
            stats.add_number(
                Stat::ACTIVATION_TIME,
                config.activation_time / 60.0,
                StatUnit::SECONDS,
            );
        }
        stats.add_number(
            Stat::INACCURACY,
            config.inaccuracy as i32 as f32,
            StatUnit::DEGREES,
        );
        stats.add_number(
            Stat::RELOAD,
            60.0 / (config.reload
                + if config.reload_while_charging {
                    0.0
                } else {
                    config.shoot.base().first_shot_delay
                })
                * config.shoot.base().shots as f32,
            StatUnit::PER_SECOND,
        );
        stats.add_bool(Stat::TARGETS_AIR, config.target_air);
        stats.add_bool(Stat::TARGETS_GROUND, config.target_ground);
        if config.ammo_per_shot != 1 {
            stats.add_number(
                Stat::AMMO_USE,
                config.ammo_per_shot as f32,
                StatUnit::PER_SHOT,
            );
        }
        if config.heat_requirement > 0.0 {
            stats.add_number(Stat::INPUT, config.heat_requirement, StatUnit::HEAT_UNITS);
            if config.max_heat_efficiency > 0.0 {
                stats.add_number(
                    Stat::MAX_EFFICIENCY,
                    (config.max_heat_efficiency * 100.0) as i32 as f32,
                    StatUnit::PERCENT,
                );
            }
        }
        if matches!(config, super::turrets::TurretDefinition::Item(_)) {
            stats.remove(&Stat::ITEM_CAPACITY);
            stats.add_number(
                Stat::AMMO_CAPACITY,
                (config.max_ammo / config.ammo_per_shot.max(1)) as f32,
                StatUnit::SHOTS,
            );
        }
        use super::turrets::TurretDefinition;
        use crate::ctype::{ContentKey, ContentType};
        let mut show_unit = false;
        let mut block_name = None;
        let entries = match config {
            TurretDefinition::Item(config) => {
                block_name = Some(config.block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            ContentKey {
                                content_type: ContentType::Item,
                                id,
                            },
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::Liquid(config) => {
                block_name = Some(config.block.name.clone());
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            ContentKey {
                                content_type: ContentType::Liquid,
                                id,
                            },
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::Power(config) => vec![(
                ContentKey {
                    content_type: ContentType::Block,
                    id: block,
                },
                config.shoot_type,
            )],
            TurretDefinition::Laser(config) => {
                stats.remove(&Stat::BOOSTER);
                if let Some(coolant) = &config.coolant {
                    stats.add(
                        Stat::INPUT,
                        StatValue::Boosters {
                            reload: config.reload,
                            max_used: coolant.amount(),
                            multiplier: config.coolant_multiplier,
                            base_reload: false,
                            liquids: liquids
                                .iter()
                                .filter(|liquid| config.block.consumes_liquid(liquid.id))
                                .map(|liquid| liquid.id)
                                .collect(),
                        },
                    );
                }
                vec![(
                    ContentKey {
                        content_type: ContentType::Block,
                        id: block,
                    },
                    config.shoot_type,
                )]
            }
            TurretDefinition::Continuous(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                vec![(
                    ContentKey {
                        content_type: ContentType::Block,
                        id: block,
                    },
                    config.shoot_type,
                )]
            }
            TurretDefinition::ContinuousLiquid(config) => {
                stats.remove(&Stat::RELOAD);
                stats.remove(&Stat::INACCURACY);
                for &(_, bullet) in &config.ammo_types {
                    bullets[bullet as usize].stat_liquid_consumed = config.liquid_consumed;
                }
                config
                    .ammo_types
                    .iter()
                    .map(|&(id, bullet)| {
                        (
                            ContentKey {
                                content_type: ContentType::Liquid,
                                id,
                            },
                            bullet,
                        )
                    })
                    .collect()
            }
            TurretDefinition::PayloadAmmo(config) => {
                stats.remove(&Stat::ITEM_CAPACITY);
                show_unit = true;
                config.ammo_types.clone()
            }
            TurretDefinition::Base(_) => return true,
        };
        stats.add(
            Stat::AMMO,
            StatValue::Ammo {
                entries,
                show_unit,
                block_name,
            },
        );
        true
    }
    pub fn register(&mut self, block: DefenseBlock) {
        self.blocks.insert(block.block().id, block);
    }
    pub fn handles(&self, block: ContentId) -> bool {
        self.blocks.contains_key(&block) || self.turrets.handles(block)
    }
    pub fn update_one(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> std::io::Result<()> {
        if world.buildings[&id].sleeping {
            return Ok(());
        }
        if matches!(world.defense.blocks.get(&world.buildings[&id].block), Some(DefenseBlock::RepairTower(_))) {
            let mut building = world.buildings.remove(&id).unwrap();
            let mut state = world.defense.states.remove(&id).unwrap();
            let DefenseState::RepairTower(tower) = &mut state else { unreachable!() };
            building.update_time_scale(delta);
            let mut consumption = ConsumptionState::base(&building);
            consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
            consumption.should_consume = tower.should_consume();
            building.update_consumption(world.block(building.block), delta, consumption,
                ConsumerContext { items: &world.items, liquids: &world.liquids });
            if building.enabled || !world.block(building.block).no_update_disabled {
                tower.update_tile(&building, world, &mut crate::entities::UnitCombatAccess::new(units), frame, delta, None);
            }
            world.defense.states.insert(id, state);
            finish_building_update(world, building);
            Ok(())
        } else if world.defense.turrets.handles(world.buildings[&id].block) {
            TurretRuntime::update_one_world(world, combat, units, frame, id, delta)
        } else {
            Self::update_defense_one(world, combat, units, frame, id, delta)
        }
    }
    pub fn initialize_new_state(
        &mut self,
        building: &mut Building,
        time: f32,
        random: &mut crate::arc::math::Rand,
    ) {
        if let Some(config) = self.blocks.get(&building.block) {
            self.states.insert(
                building.id,
                new_defense_state(config, building, time, random),
            );
        }
        self.turrets.initialize_new_state(building);
    }
    pub fn created(&mut self, building: &Building) {
        if let Some(DefenseState::TargetDummy(state)) = self.states.get_mut(&building.id) {
            state.created(building);
        }
    }
    pub fn can_pickup(&self, building: &Building) -> Option<bool> {
        if matches!(
            self.blocks.get(&building.block),
            Some(DefenseBlock::TargetDummy(_) | DefenseBlock::Radar(_))
        ) {
            Some(false)
        } else {
            None
        }
    }
    pub fn draws_team(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks.get(&building.block),
            Some(DefenseBlock::ShockMine(_))
        )
        .then_some(false)
    }
    pub fn draws_cracks(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks.get(&building.block),
            Some(DefenseBlock::ShockMine(_))
        )
        .then_some(false)
    }
    pub fn accepts_damage(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks.get(&building.block),
            Some(DefenseBlock::TargetDummy(_))
        )
        .then_some(false)
    }
    pub fn collides(&self, building: &Building) -> Option<bool> {
        matches!(
            self.blocks.get(&building.block),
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
    ) -> bool {
        for id in candidates {
            let building = &world.buildings[id];
            let Some(DefenseBlock::Force(config)) = world.defense.blocks.get(&building.block)
            else {
                continue;
            };
            let DefenseState::Force {
                broken,
                buildup,
                radscl,
                hit,
                phase_heat,
                ..
            } = world.defense.states.get_mut(id).unwrap()
            else {
                unreachable!()
            };
            let radius = (config.radius + *phase_heat * config.phase_radius_boost) * *radscl;
            if !*broken
                && crate::arc::math::geom::Intersector::is_in_regular_polygon(
                    config.sides,
                    building.x,
                    building.y,
                    radius,
                    config.shield_rotation,
                    x,
                    y,
                )
            {
                world.defense.events.push(DefenseEvent::Absorb {
                    name: config.absorb_effect.clone(),
                    x,
                    y,
                });
                *hit = 1.0;
                *buildup += damage * config.crash_damage_multiplier;
                return true;
            }
        }
        false
    }
    pub fn remove(&mut self, id: EntityId) {
        self.states.remove(&id);
        self.turrets.remove(id);
    }
    pub fn wall_region(&self, world: &World, building: &Building) -> Option<String> {
        let config = match self.blocks.get(&building.block)? {
            DefenseBlock::Wall(config) => config,
            DefenseBlock::Thruster(config) => &config.wall,
            DefenseBlock::ShieldWall(config) => &config.wall,
            _ => return None,
        };
        if !config.autotile {
            return None;
        }
        let bits = neighbor_bits(world, building, config.block.size)
            .into_iter()
            .enumerate()
            .fold(0, |mask, (i, same)| mask | ((same as usize) << i));
        Some(format!(
            "{}-{}",
            config.block.name,
            super::super::tile_bitmask::VALUES[bits]
        ))
    }
    /// ShieldWall's damage override also applies to splash damage and other non-bullet sources.
    pub fn filter_damage(&mut self, building: &Building, damage: f32) -> f32 {
        let Some(DefenseBlock::ShieldWall(config)) = self.blocks.get(&building.block) else {
            return damage;
        };
        shield_damage_fields(
            config,
            self.states.get_mut(&building.id).unwrap(),
            building,
            damage,
        )
    }
    pub fn on_removed(&mut self, building: &Building) {
        let _ = self.on_removed_state(building);
    }
    /// Removal callbacks run before moving the same subclass fields into its retired owner.
    pub fn on_removed_state(&mut self, building: &Building) -> DefensePayloadState {
        self.building_on_removed(building);
        self.remove_state(building)
    }
    pub fn building_on_removed(&mut self, building: &Building) {
        if let (
            Some(DefenseBlock::Force(config)),
            Some(DefenseState::Force {
                broken: false,
                radscl,
                phase_heat,
                ..
            }),
        ) = (
            self.blocks.get(&building.block),
            self.states.get(&building.id),
        ) {
            let radius = (config.radius + phase_heat * config.phase_radius_boost) * radscl;
            if radius > 1.0 {
                self.events.push(DefenseEvent::ForceShrink {
                    name: config.force_shrink_effect.clone(),
                    x: building.x,
                    y: building.y,
                    radius,
                    team: building.team,
                });
            }
        }
    }
    pub fn remove_state(&mut self, building: &Building) -> DefensePayloadState {
        if let Some(config) = self.turrets.blocks.get(&building.block) {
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
        DefensePayloadState {
            defense: self.states.remove(&building.id),
            turret: self.turrets.states.remove(&building.id),
            point: self.turrets.point_states.remove(&building.id),
            tractor: self.turrets.tractor_states.remove(&building.id),
        }
    }
    pub fn read_state<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
    ) -> std::io::Result<bool> {
        self.read_state_mapped(id, block, input, revision, random, |content_type, id| {
            Some(crate::ctype::ContentKey { content_type, id })
        })
    }
    pub fn read_state_mapped<R: Read>(
        &mut self,
        id: EntityId,
        block: ContentId,
        input: &mut R,
        revision: i8,
        random: &mut crate::arc::math::Rand,
        content_map: impl FnMut(
            crate::ctype::ContentType,
            ContentId,
        ) -> Option<crate::ctype::ContentKey>,
    ) -> std::io::Result<bool> {
        if self.turrets.handles(block) {
            return self
                .turrets
                .read_state_mapped(id, block, input, revision, content_map);
        }
        if !self.blocks.contains_key(&block) {
            return Ok(false);
        }
        let state = self.states.get_mut(&id).unwrap();
        read_defense_fields_into(state, input, revision)?;
        Ok(true)
    }
    pub fn write_state<W: Write>(&self, id: EntityId, output: &mut W) -> std::io::Result<bool> {
        if let Some(state) = self.turrets.tractor_states.get(&id) {
            return self.turrets.write_state(id, state.block, output);
        }
        if let Some(state) = self.turrets.point_states.get(&id) {
            return self.turrets.write_state(id, state.block, output);
        }
        if let Some(state) = self.turrets.states.get(&id) {
            return self.turrets.write_state(id, state.block, output);
        }
        let Some(state) = self.states.get(&id) else {
            return Ok(false);
        };
        write_defense_fields(state, output)?;
        Ok(true)
    }
    /// Draws subclass overlays using the same canonical Building moved out only for this call.
    pub fn draw(
        &mut self,
        world: &mut World,
        delta: f32,
        paused: bool,
        animate_shields: bool,
        mut region: impl FnMut(&str) -> TextureRegion,
        mut team_color: impl FnMut(TeamId) -> Color,
        draw: &mut DrawList,
    ) {
        for (&id, state) in &mut self.states {
            let Some(base) = world.buildings.remove(&id) else {
                continue;
            };
            let config = &self.blocks[&base.block];
            let base = match (config, state) {
                (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                    let mut build = WallBuild {
                        base,
                        autotile_bits: *bits,
                        hit: *hit,
                    };
                    build.draw(config, delta, paused, draw);
                    *hit = build.hit;
                    build.base
                }
                (DefenseBlock::Thruster(config), DefenseState::Wall { bits, hit }) => {
                    let mut build = WallBuild {
                        base,
                        autotile_bits: *bits,
                        hit: *hit,
                    };
                    build.draw(&config.wall, delta, paused, draw);
                    *hit = build.hit;
                    build.base
                }
                (DefenseBlock::ShockMine(config), DefenseState::ShockMine(state)) => {
                    state.draw_overlay(
                        &base,
                        config,
                        &region(&format!("{}-team", config.block.name)),
                        team_color(base.team),
                        draw,
                    );
                    base
                }
                (
                    DefenseBlock::ShieldWall(config),
                    DefenseState::ShieldWall {
                        bits,
                        hit,
                        shield,
                        radius,
                        break_timer,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ShieldWallBuild {
                        wall: WallBuild {
                            base,
                            autotile_bits: *bits,
                            hit: *hit,
                        },
                        shield: *shield,
                        shield_radius: *radius,
                        break_timer: *break_timer,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-glow", config.wall.block.name)),
                        color,
                        world.time,
                        animate_shields,
                        draw,
                    );
                    build.wall.base
                }
                (
                    DefenseBlock::Mend(config),
                    DefenseState::Mend {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                    },
                ) => {
                    let build = MendBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Overdrive(config),
                    DefenseState::Overdrive {
                        heat,
                        charge,
                        phase_heat,
                        smooth_efficiency,
                        use_progress,
                    },
                ) => {
                    let build = OverdriveBuild {
                        base,
                        heat: *heat,
                        charge: *charge,
                        phase_heat: *phase_heat,
                        smooth_efficiency: *smooth_efficiency,
                        use_progress: *use_progress,
                    };
                    build.draw(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        world.time,
                        1.0,
                        true,
                        draw,
                    );
                    build.base
                }
                (
                    DefenseBlock::Force(config),
                    DefenseState::Force {
                        broken,
                        buildup,
                        radscl,
                        hit,
                        warmup,
                        phase_heat,
                    },
                ) => {
                    let color = team_color(base.team);
                    let build = ForceBuild {
                        base,
                        broken: *broken,
                        buildup: *buildup,
                        radscl: *radscl,
                        hit: *hit,
                        warmup: *warmup,
                        phase_heat: *phase_heat,
                    };
                    build.draw_overlay(
                        config,
                        &region(&format!("{}-top", config.block.name)),
                        color,
                        animate_shields,
                        draw,
                    );
                    build.base
                }
                (DefenseBlock::Door(_), DefenseState::Door(_))
                | (DefenseBlock::AutoDoor(_), DefenseState::AutoDoor(_))
                | (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(_))
                | (DefenseBlock::TargetDummy(_), DefenseState::TargetDummy(_))
                | (DefenseBlock::Radar(_), DefenseState::Radar(_))
                | (DefenseBlock::Regen(_), DefenseState::Regen(_)) => base,
                (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                    state.draw_shield(&base, config, team_color(base.team), animate_shields, draw);
                    base
                }
                (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                    state.draw_overlay(
                        &base,
                        config,
                        &region(&format!("{}-heat", config.block.name)),
                        world.time,
                        draw,
                    );
                    base
                }
                (DefenseBlock::RepairTower(config), DefenseState::RepairTower(state)) => {
                    state.draw_overlay(
                        &base, config, &region(&format!("{}-glow", config.block.name)),
                        world.time, draw,
                    );
                    base
                }
                _ => unreachable!("defense configuration and state must match"),
            };
            world.buildings.insert(id, base);
        }
    }
    fn update_defense_one(
        world: &mut World,
        combat: &mut CombatWorld,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> std::io::Result<()> {
        let mut building = world.buildings.remove(&id).unwrap();
        let config = world.defense.blocks[&building.block].clone();
        let block = &world.blocks[building.block as usize];
        building.update_time_scale(delta);
        let mut consumption = ConsumptionState::base(&building);
        consumption.cheating = frame.state.rules.teams.get(building.team).cheat;
        match (&config, &world.defense.states[&id]) {
            (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(state)) => {
                consumption.should_consume = state.should_consume(&building)
            }
            (DefenseBlock::RepairTower(_), DefenseState::RepairTower(state)) => {
                consumption.should_consume = state.should_consume()
            }
            (DefenseBlock::Regen(_), DefenseState::Regen(state)) => {
                consumption.should_consume = state.should_consume()
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                consumption.should_consume = state.should_consume(config)
            }
            _ => {}
        }
        building.update_consumption(
            block,
            delta,
            consumption,
            ConsumerContext {
                items: &world.items,
                liquids: &world.liquids,
            },
        );
        if !building.enabled && block.no_update_disabled {
            world.buildings.insert(id, building);
            return Ok(());
        }
        let mut state = world.defense.states.remove(&id).unwrap();
        let mut events = Vec::new();
        let mut context = RuntimeContext {
            world,
            frame,
            events: &mut events,
        };
        let mut result = Ok(());
        let building = match (&config, &mut state) {
            (DefenseBlock::RepairTurret(_), DefenseState::RepairTurret(state)) => {
                let mut building = building;
                state.update_tile(&mut building, context.world,
                    &mut crate::entities::UnitCombatAccess::new(units), delta, None);
                building
            }
            (DefenseBlock::RepairTower(_), DefenseState::RepairTower(state)) => {
                state.update_tile(&building, context.world,
                    &mut crate::entities::UnitCombatAccess::new(units), context.frame, delta, None);
                building
            }
            (DefenseBlock::Door(_), DefenseState::Door(_)) => building,
            (DefenseBlock::AutoDoor(config), DefenseState::AutoDoor(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::door_context::AutoDoorRuntimeContext { core: &mut core };
                result = state.update_tile(&mut building, config, &mut leaf);
                building
            }
            (DefenseBlock::ShockMine(_), DefenseState::ShockMine(_)) => building,
            (DefenseBlock::Thruster(config), DefenseState::Wall { bits, .. }) => {
                if config.wall.autotile {
                    *bits = neighbor_bits(context.world, &building, config.wall.block.size)
                        .into_iter()
                        .enumerate()
                        .fold(0, |bits, (i, same)| bits | ((same as u8) << i));
                }
                building
            }
            (DefenseBlock::Radar(config), DefenseState::Radar(state)) => {
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    delta,
                };
                state.update_tile(&building, config, delta, &mut leaf);
                building
            }
            (DefenseBlock::BaseShield(config), DefenseState::BaseShield(state)) => {
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    delta,
                };
                result = state.update_tile(&building, config, delta, &mut leaf);
                building
            }
            (DefenseBlock::Shockwave(config), DefenseState::Shockwave(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    delta,
                };
                result = state.update_tile(&mut building, config, delta, &mut leaf);
                building
            }
            (DefenseBlock::Regen(config), DefenseState::Regen(state)) => {
                let shared = context.world.defense.regen_shared.clone();
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    delta,
                };
                result = state.update_tile(
                    &mut building,
                    config,
                    &mut shared.borrow_mut(),
                    delta,
                    &mut leaf,
                );
                building
            }
            (DefenseBlock::TargetDummy(config), DefenseState::TargetDummy(state)) => {
                let mut building = building;
                let mut core = super::block_unit_world::BlockUnitWorldContext {
                    world: context.world,
                    combat,
                    units,
                    frame: context.frame,
                };
                let mut leaf = super::leaf_context::LeafRuntimeContext {
                    core: &mut core,
                    delta,
                };
                result = state.update_tile(&mut building, config, delta, &mut leaf);
                building
            }
            (DefenseBlock::Wall(config), DefenseState::Wall { bits, hit }) => {
                let mut build = WallBuild {
                    base: building,
                    autotile_bits: *bits,
                    hit: *hit,
                };
                if config.autotile {
                    build.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.base,
                        config.block.size,
                    ));
                }
                *bits = build.autotile_bits;
                *hit = build.hit;
                build.base
            }
            (
                DefenseBlock::ShieldWall(config),
                DefenseState::ShieldWall {
                    bits,
                    hit,
                    shield,
                    radius,
                    break_timer,
                },
            ) => {
                let mut build = ShieldWallBuild {
                    wall: WallBuild {
                        base: building,
                        autotile_bits: *bits,
                        hit: *hit,
                    },
                    shield: *shield,
                    shield_radius: *radius,
                    break_timer: *break_timer,
                };
                let can_consume = build.wall.base.potential_efficiency > 0.0;
                build.update_tile(config, delta, can_consume);
                if config.wall.autotile {
                    build.wall.update_autotile_bits(neighbor_bits(
                        context.world,
                        &build.wall.base,
                        config.wall.block.size,
                    ));
                }
                *bits = build.wall.autotile_bits;
                *hit = build.wall.hit;
                *shield = build.shield;
                *radius = build.shield_radius;
                *break_timer = build.break_timer;
                build.wall.base
            }
            (
                DefenseBlock::Mend(config),
                DefenseState::Mend {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                },
            ) => {
                let mut build = MendBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                };
                build.update_tile(config, delta, &mut context);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                build.base
            }
            (
                DefenseBlock::Overdrive(config),
                DefenseState::Overdrive {
                    heat,
                    charge,
                    phase_heat,
                    smooth_efficiency,
                    use_progress,
                },
            ) => {
                let mut build = OverdriveBuild {
                    base: building,
                    heat: *heat,
                    charge: *charge,
                    phase_heat: *phase_heat,
                    smooth_efficiency: *smooth_efficiency,
                    use_progress: *use_progress,
                };
                build.update_tile(config, delta, &mut context);
                *heat = build.heat;
                *charge = build.charge;
                *phase_heat = build.phase_heat;
                *smooth_efficiency = build.smooth_efficiency;
                *use_progress = build.use_progress;
                build.base
            }
            (
                DefenseBlock::Force(config),
                DefenseState::Force {
                    broken,
                    buildup,
                    radscl,
                    hit,
                    warmup,
                    phase_heat,
                },
            ) => {
                let mut build = ForceBuild {
                    base: building,
                    broken: *broken,
                    buildup: *buildup,
                    radscl: *radscl,
                    hit: *hit,
                    warmup: *warmup,
                    phase_heat: *phase_heat,
                };
                let mut force_context = ForceRuntimeContext {
                    common: &mut context,
                    combat,
                    units,
                    config,
                    delta,
                };
                result = build.update_tile(config, delta, &mut force_context);
                *broken = build.broken;
                *buildup = build.buildup;
                *radscl = build.radscl;
                *hit = build.hit;
                *warmup = build.warmup;
                *phase_heat = build.phase_heat;
                build.base
            }
            _ => unreachable!("defense configuration changed without replacing its building"),
        };
        context.world.defense.states.insert(id, state);
        finish_building_update(context.world, building);
        context.world.defense.events.append(context.events);
        result
    }
}

struct ForceRuntimeContext<'a, 'b, 'frame, 'services> {
    common: &'a mut RuntimeContext<'b, 'frame, 'services>,
    combat: &'a mut CombatWorld,
    units: &'a mut UnitWorld,
    config: &'a ForceProjector,
    delta: f32,
}
impl ForceContext for ForceRuntimeContext<'_, '_, '_, '_> {
    fn phase_valid(&self, building: &Building) -> bool {
        self.config.item_consumer.as_ref().is_some_and(|consumer| {
            consumer.efficiency(
                building,
                self.delta,
                ConsumptionState::base(building),
                ConsumerContext {
                    items: &self.common.world.items,
                    liquids: &self.common.world.liquids,
                },
            ) > 0.0
        })
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.common.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.common.world.block(building.block),
            ConsumerContext {
                items: &self.common.world.items,
                liquids: &self.common.world.liquids,
            },
        );
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        Mathf::chance_delta(&mut self.common.world.rng, chance, delta)
    }
    fn reactor_smoke(&mut self, building: &Building) {
        let x = building.x + self.common.world.rng.range(4.0);
        let y = building.y + self.common.world.rng.range(4.0);
        self.common.events.push(DefenseEvent::ReactorSmoke { x, y });
    }
    fn update_coolant(&mut self, building: &mut Building) -> Option<f32> {
        let coolant = self.config.coolant_consumer.as_ref()?;
        if coolant.efficiency(building, self.delta, &self.common.world.liquids) <= 0.0 {
            return None;
        }
        coolant.update(building, self.delta, &self.common.world.liquids);
        let liquid = building.liquids.as_ref().unwrap().current();
        Some(self.common.world.liquids[liquid as usize].heat_capacity)
    }
    fn shield_break(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ShieldBreak {
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
            block: building.block,
        });
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldBreak".into(),
            x: building.x,
            y: building.y,
            pitch: 1.0,
            volume: 1.0,
        });
    }
    fn force_projector_break_trigger(&mut self) {
        self.common.events.push(DefenseEvent::ForceProjectorBreak);
    }
    fn default_team(&self) -> TeamId {
        self.common.world.default_team
    }
    fn bullets_in_rect(&self, x: f32, y: f32, width: f32, height: f32) -> Vec<EntityId> {
        self.combat
            .intersect_bullets(crate::arc::math::Rect::new(x, y, width, height))
    }
    fn bullet(&self, id: EntityId) -> ShieldBulletSnapshot {
        let bullet = self.combat.bullet_ref(id);
        let definition = &self.combat.bullet_types[bullet.type_id as usize];
        ShieldBulletSnapshot {
            x: bullet.x,
            y: bullet.y,
            team: bullet.team,
            absorbable: definition.absorbable,
            absorbed: bullet.absorbed,
            shield_damage: definition.shield_damage(bullet),
        }
    }
    fn absorb_bullet(&mut self, id: EntityId) -> std::io::Result<ShieldBulletSnapshot> {
        self.combat.absorb_with_units(
            id,
            self.common.world,
            &mut crate::entities::UnitCombatAccess::new(self.units),
            self.common.frame,
        )?;
        Ok(self.bullet(id))
    }
    fn absorbed_bullet(&mut self, bullet: ShieldBulletSnapshot, hit_sound_volume: f32) {
        self.common.events.push(DefenseEvent::Sound {
            name: "shieldHit".into(),
            x: bullet.x,
            y: bullet.y,
            pitch: 1.0 + self.common.world.rng.range(0.1),
            volume: hit_sound_volume,
        });
        self.common.events.push(DefenseEvent::Absorb {
            name: self.config.absorb_effect.clone(),
            x: bullet.x,
            y: bullet.y,
        });
    }
    fn absorb_explosion_effect(&mut self, x: f32, y: f32) {
        self.common.events.push(DefenseEvent::Absorb {
            name: self.config.absorb_effect.clone(),
            x,
            y,
        });
    }
    fn force_shrink(&mut self, building: &Building, radius: f32) {
        self.common.events.push(DefenseEvent::ForceShrink {
            name: self.config.force_shrink_effect.clone(),
            x: building.x,
            y: building.y,
            radius,
            team: building.team,
        });
    }
}

struct WallPostRuntimeContext<'a, 'units, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    units: &'a mut crate::entities::UnitCombatAccess<'units>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    reference: &'a crate::world::BuildingRef,
    detached_unit: Option<&'a mut crate::entities::Unit>,
    detached_building: Option<&'a mut Building>,
}
impl super::wall::WallPostContext for WallPostRuntimeContext<'_, '_, '_, '_> {
    fn building(&self) -> &Building {
        super::block_unit_world::resolve_building(
            self.world,
            self.units,
            self.reference,
            self.detached_unit.as_deref(),
            self.detached_building.as_deref(),
        )
    }
    fn hit(&mut self) {
        crate::world::building_ref::with_building_ref_detached(
            self.world,
            self.units.world,
            self.reference,
            self.detached_unit.as_deref_mut(),
            |target, world, _, _| {
                let state = match target {
                    crate::world::building_ref::BuildingRefTarget::Live(id) => {
                        world.defense.states.get_mut(&id).unwrap()
                    }
                    crate::world::building_ref::BuildingRefTarget::Payload(payload) => {
                        payload.defense.as_mut().unwrap().defense.as_mut().unwrap()
                    }
                };
                match state {
                    DefenseState::Wall { hit, .. } | DefenseState::ShieldWall { hit, .. } => {
                        *hit = 1.0
                    }
                    _ => unreachable!(),
                }
            },
        );
    }
    fn chance(&mut self, probability: f64) -> bool {
        self.world.rng.chance(probability)
    }
    fn lightning(&mut self, wall: &Wall, rotation: f32) -> std::io::Result<()> {
        let building = self.building();
        let (team, x, y) = (building.team, building.x, building.y);
        self.combat.create_lightning_internal(
            self.world,
            self.units,
            self.detached_unit.as_deref_mut(),
            team,
            wall.lightning_color,
            wall.lightning_damage,
            x,
            y,
            rotation,
            wall.lightning_length,
            self.frame,
        )
    }
    fn sound(&mut self, name: &str) {
        let building = self.building();
        let (x, y) = (building.x, building.y);
        self.world.defense.events.push(DefenseEvent::Sound {
            name: name.into(),
            x,
            y,
            pitch: self.world.rng.random(0.9, 1.1),
            volume: 1.0,
        });
    }
}
fn neighbor_bits(world: &World, building: &Building, size: i32) -> [bool; 8] {
    let directions = [
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
        (0, -1),
        (1, -1),
    ];
    std::array::from_fn(|i| {
        let (dx, dy) = directions[i];
        world
            .build(building.tile_x() + dx * size, building.tile_y() + dy * size)
            .is_some_and(|other| other.block == building.block && other.team == building.team)
    })
}

struct RuntimeContext<'a, 'frame, 'services> {
    world: &'a mut World,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    events: &'a mut Vec<DefenseEvent>,
}
impl MendContext for RuntimeContext<'_, '_, '_> {
    fn time(&self) -> f32 {
        self.world.time
    }
    fn check_suppression(&mut self, building: &Building) -> bool {
        building.is_heal_suppressed(
            self.world.block(building.block).suppressable,
            self.world.time,
        )
    }
    fn timer(&mut self, building: &mut Building, timer: i32, interval: f32) -> bool {
        building.timer(timer as usize, interval, self.world.time)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.block(building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
    fn nearby_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world.block_indexer.each_block_with(
            self.world,
            Some(building.team),
            building.x,
            building.y,
            range,
            Some(building),
            |_| true,
        )
    }
    fn building(&self, id: EntityId) -> &Building {
        &self.world.buildings[&id]
    }
    fn is_heal_suppressed(&self, id: EntityId) -> bool {
        let building = &self.world.buildings[&id];
        building.is_heal_suppressed(
            self.world.block(building.block).suppressable,
            self.world.time,
        )
    }
    fn heal(&mut self, id: EntityId, amount: f32) {
        let building = self.world.buildings.get_mut(&id).unwrap();
        building.heal(amount);
        self.world.block_indexer.notify_health_changed(building);
    }
    fn health_changed(&mut self, building: &Building) {
        self.world.block_indexer.notify_health_changed(building);
    }
    fn recently_healed(&mut self, id: EntityId) {
        self.world.buildings.get_mut(&id).unwrap().last_heal_time = self.world.time;
    }
    fn heal_effect(&mut self, id: EntityId, color: Color) {
        self.events.push(DefenseEvent::Heal {
            building: id,
            color,
        });
    }
    fn mend_sound(&mut self, building: &Building, volume: f32) {
        self.events.push(DefenseEvent::HealWave {
            x: building.x,
            y: building.y,
            pitch: 1.0 + self.world.rng.range(0.1),
            volume,
        });
    }
}
impl OverdriveContext for RuntimeContext<'_, '_, '_> {
    fn nearby_overdrivable_buildings(&mut self, building: &Building, range: f32) -> Vec<EntityId> {
        self.world.block_indexer.each_block_with(
            self.world,
            Some(building.team),
            building.x,
            building.y,
            range,
            Some(building),
            |other| self.world.block(other.block).can_overdrive,
        )
    }
    fn apply_boost(&mut self, id: EntityId, intensity: f32, duration: f32) {
        self.world
            .buildings
            .get_mut(&id)
            .unwrap()
            .apply_boost(intensity, duration, true);
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.block(building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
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
    time: f32,
    random: &mut crate::arc::math::Rand,
) -> DefenseState {
    match config {
        DefenseBlock::RepairTurret(_) => DefenseState::RepairTurret(crate::world::blocks::units::repair_turret::RepairPointBuild::default()),
        DefenseBlock::RepairTower(_) => DefenseState::RepairTower(crate::world::blocks::units::repair_tower::RepairTowerBuild::new(random)),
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
        DefenseState::RepairTurret(state) => state.read_state(input, revision)?,
        DefenseState::Door(state) => state.read_state(input)?,
        DefenseState::AutoDoor(state) => state.read_state(input)?,
        DefenseState::Radar(state) => state.read_state(input)?,
        DefenseState::BaseShield(state) => state.read_state(input, revision)?,
        DefenseState::RepairTower(_) | DefenseState::Regen(_) | DefenseState::Shockwave(_) | DefenseState::ShockMine(_) => {}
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
        DefenseState::RepairTurret(state) => state.write_state(output)?,
        DefenseState::Door(state) => state.write_state(output)?,
        DefenseState::AutoDoor(state) => state.write_state(output)?,
        DefenseState::Radar(state) => state.write_state(output)?,
        DefenseState::BaseShield(state) => state.write_state(output)?,
        DefenseState::RepairTower(_) | DefenseState::Regen(_) | DefenseState::Shockwave(_) | DefenseState::ShockMine(_) => {}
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
