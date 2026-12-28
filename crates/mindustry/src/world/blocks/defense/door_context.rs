// Source: core/src/mindustry/world/blocks/defense/Door.java
// Source: core/src/mindustry/world/blocks/defense/AutoDoor.java
// Source: core/src/mindustry/entities/Units.java (anyEntities)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (configure, recache)
use super::{
    auto_door::{AutoDoorBuild, AutoDoorContext},
    block_unit_world::BlockUnitWorldContext,
    door::{DoorBuild, DoorChainContext, DoorContext},
    runtime::{DefenseBlock, DefenseState},
};
use crate::{
    ContentId, TeamId,
    arc::{graphics::Color, math::Rect},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, combat_world::CombatEvent},
    io::type_io::Object,
    net::{rpc::RpcPacket, rpc_schema::RpcId},
    world::{Building, BuildingRef, Definition},
};
use std::io;

/// Proximity chains resolve the same DoorBuild through live, retired and payload owners.
pub struct DoorProximityContext<'a> {
    pub world: &'a mut World,
    pub units: &'a mut crate::entities::UnitWorld,
    pub detached: Option<(&'a mut Building, &'a mut DoorBuild)>,
    pub detached_unit: Option<&'a mut crate::entities::Unit>,
}
impl DoorProximityContext<'_> {
    fn building(&self, reference: &BuildingRef) -> &Building {
        self.world.resolve_building_ref_with_detached(
            self.units,
            reference,
            self.detached
                .as_ref()
                .map(|(building, _)| &**building)
                .as_slice(),
            self.detached_unit.as_deref().as_slice(),
            &[],
        )
    }
}
impl DoorChainContext for DoorProximityContext<'_> {
    fn door_mut(&mut self, reference: &BuildingRef) -> &mut DoorBuild {
        if let Some((building, state)) = &mut self.detached {
            if building.reference == *reference {
                return state;
            }
        }
        let state = if self
            .world
            .buildings
            .get(&reference.id())
            .is_some_and(|building| building.reference == *reference)
        {
            self.world.defense.states.get_mut(&reference.id()).unwrap()
        } else {
            self.world
                .building_ref_parts_mut(self.units)
                .find_payload(reference, self.detached_unit.as_deref_mut(), None)
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
        };
        let DefenseState::Door(state) = state else {
            unreachable!("Proximity chain contains DoorBuild objects");
        };
        state
    }
    fn adjacent_doors(&self, reference: &BuildingRef) -> Vec<BuildingRef> {
        self.building(reference)
            .proximity
            .iter()
            .filter(|other| {
                self.world
                    .defense
                    .blocks
                    .get(&self.building(other).block.object_id())
                    .is_some_and(|definition| {
                        matches!(&*definition.borrow(), DefenseBlock::Door(_))
                    })
            })
            .cloned()
            .collect()
    }
}

pub struct DoorRuntimeContext<'a, 'b, 'frame, 'services> {
    pub core: &'a mut BlockUnitWorldContext<'b, 'frame, 'services>,
    /// onProximityRemoved can run after the owner left World but before its final retirement.
    pub detached: Option<(&'a mut Building, &'a mut DoorBuild)>,
    /// Actual carrier/builder held outside UnitWorld during its synchronous update.
    pub detached_unit: Option<&'a mut crate::entities::Unit>,
}
impl DoorRuntimeContext<'_, '_, '_, '_> {
    fn building(&self, reference: &BuildingRef) -> &Building {
        self.core.world.resolve_building_ref_with_detached(
            self.core.units,
            reference,
            self.detached
                .as_ref()
                .map(|(building, _)| &**building)
                .as_slice(),
            self.detached_unit.as_deref().as_slice(),
            &[],
        )
    }
    fn building_mut(&mut self, reference: &BuildingRef) -> &mut Building {
        self.core.world.resolve_building_ref_mut_with_detached(
            self.core.units,
            reference,
            self.detached.as_mut().map(|(building, _)| &mut **building),
            self.detached_unit.as_deref_mut(),
            None,
        )
    }
}
impl DoorContext for DoorRuntimeContext<'_, '_, '_, '_> {
    fn door(&self, reference: &BuildingRef) -> &DoorBuild {
        if let Some((building, state)) = &self.detached {
            if building.reference == *reference {
                return state;
            }
        }
        let state = if self
            .core
            .world
            .buildings
            .get(&reference.id())
            .is_some_and(|building| building.reference == *reference)
        {
            &self.core.world.defense.states[&reference.id()]
        } else {
            self.detached_unit
                .as_deref()
                .and_then(|unit| crate::world::building_ref::find_in_unit(unit, reference))
                .or_else(|| {
                    self.core
                        .world
                        .building_ref_parts(self.core.units)
                        .find_payload(reference)
                })
                .unwrap()
                .defense
                .as_ref()
                .unwrap()
                .defense
                .as_ref()
                .unwrap()
        };
        let DefenseState::Door(state) = state else {
            unreachable!("Door reference must retain its DoorBuild state");
        };
        state
    }
    fn any_entities(&self, reference: &BuildingRef) -> bool {
        let building = self.building(reference);
        let tile = super::block_unit_world::source_tile(building);
        let position = tile.position();
        let block = self.core.world.resolve_block(&tile.block(self.core.world));
        let side = block.size as f32 * 8.0;
        let x = (position >> 16) as i16 as f32 * 8.0 + block.offset;
        let y = position as i16 as f32 * 8.0 + block.offset;
        let rectangle = Rect::new(x - side / 2.0, y - side / 2.0, side, side);
        self.core
            .units
            .units_in_rect_with(
                self.core.world,
                None,
                rectangle,
                self.detached_unit.as_deref(),
            )
            .into_iter()
            .any(|reference| {
                let unit = self.core.units.resolve_ref(
                    self.core.world,
                    &reference,
                    self.detached_unit.as_deref(),
                );
                unit.is_grounded()
                    && !self.core.units.unit_type(unit.type_id).allow_leg_step
                    && unit.hitbox.hitbox_tile(unit.x, unit.y).overlaps(rectangle)
            })
    }
    fn generating(&self) -> bool {
        self.core.world.is_generating()
    }
    fn client(&self) -> bool {
        self.core.frame.services.net.client()
    }
    fn timer(&mut self, reference: &BuildingRef, timer: i32, interval: f32) -> bool {
        let time = self.core.world.time;
        self.building_mut(reference)
            .timer(timer as usize, interval, time)
    }
    fn effect(&mut self, reference: &BuildingRef) {
        let building = self.building(reference);
        let definition = self.core.world.defense.blocks[&building.block.object_id()].borrow();
        let name = {
            let DefenseBlock::Door(config) = &*definition else {
                unreachable!("DoorBuild uses Door effects");
            };
            if self.door(reference).open {
                config.closefx.clone()
            } else {
                config.openfx.clone()
            }
        };
        let (x, y, size) = (
            building.x,
            building.y,
            self.core.world.resolve_block(&building.block).size,
        );
        drop(definition);
        self.core.frame.emit_plain_effect(
            &self.core.world.timers,
            &name,
            x,
            y,
            size as f32,
            Color::WHITE,
        );
    }
    fn door_sound(&mut self, reference: &BuildingRef, sound: &str) {
        let building = self.building(reference);
        let (x, y) = (building.x, building.y);
        door_sound(
            self.core.world,
            self.core.combat,
            self.core.frame.services.headless,
            sound,
            x,
            y,
        );
    }
    fn recache(&mut self, reference: &BuildingRef) {
        let building = self.core.world.resolve_building_ref_with_detached(
            self.core.units,
            reference,
            self.detached
                .as_ref()
                .map(|(building, _)| &**building)
                .as_slice(),
            self.detached_unit.as_deref().as_slice(),
            &[],
        );
        self.core.frame.recache_building(self.core.world, building);
    }
    fn update_pathfinder(&mut self, reference: &BuildingRef) {
        let solid = !self.door(reference).open;
        let parts = crate::world::building_ref::BuildingRefParts {
            buildings: &self.core.world.buildings,
            retired_buildings: &self.core.world.retired_buildings,
            payloads: &self.core.world.payloads.states,
            units: &self.core.units.units,
            block_units: &self.core.units.block_units,
            retired_units: &self.core.units.retired_units,
        };
        let detached = self.detached.as_ref().map(|(building, _)| &**building);
        let building = parts.resolve(
            reference,
            detached.as_slice(),
            self.detached_unit.as_deref().as_slice(),
            &[],
        );
        update_pathfinder(
            self.core.world,
            &self.core.units.status_effects,
            &mut self.core.units.ai.control_pathfinder,
            self.core.frame,
            building,
            solid,
        );
    }
    fn configure(&mut self, reference: &BuildingRef, open: bool, any: bool) -> io::Result<()> {
        let value = Object::Boolean(open);
        let player = if any {
            None
        } else {
            let block = self.building(reference).block.clone();
            self.core.world.resolve_block_mut(&block).last_config =
                Some(std::rc::Rc::new(value.clone()));
            self.core.frame.services.local_player_id
        };
        crate::net::input_calls::tile_config(
            self.core.frame,
            self.core.world,
            self.core.units,
            self.core.combat,
            player,
            Some(reference),
            &value,
        )
    }
}

pub struct AutoDoorRuntimeContext<'a, 'b, 'frame, 'services> {
    pub core: &'a mut BlockUnitWorldContext<'b, 'frame, 'services>,
    pub detached_unit: Option<&'a mut crate::entities::Unit>,
}
impl AutoDoorContext for AutoDoorRuntimeContext<'_, '_, '_, '_> {
    fn client(&self) -> bool {
        self.core.frame.services.net.client()
    }
    fn time(&self) -> f32 {
        self.core.world.time
    }
    fn block_size(&self, building: &Building) -> i32 {
        self.core.world.resolve_block(&building.block).size
    }
    fn ground_units_in_rect(&self, team: TeamId, x: f32, y: f32, width: f32, height: f32) -> bool {
        self.core
            .units
            .units_in_rect_with(
                self.core.world,
                Some(team),
                Rect::new(x, y, width, height),
                self.detached_unit.as_deref(),
            )
            .into_iter()
            .any(|reference| {
                let unit = self.core.units.resolve_ref(
                    self.core.world,
                    &reference,
                    self.detached_unit.as_deref(),
                );
                unit.is_grounded() && !self.core.units.unit_type(unit.type_id).allow_leg_step
            })
    }
    fn toggle(
        &mut self,
        building: &Building,
        definition: &Definition<DefenseBlock>,
        state: &mut AutoDoorBuild,
        open: bool,
    ) -> io::Result<()> {
        // CallGenerator evaluates the local body before serializing/sending the reliable RPC.
        if building.tile_ref() != &self.core.world.empty_tile_ref()
            && self
                .core
                .frame
                .services
                .net
                .invokes_locally(RpcId::AutoDoorToggle)
        {
            state.set_open(building, definition, open, self);
        }
        if self
            .core
            .frame
            .services
            .net
            .transmits(RpcId::AutoDoorToggle)
        {
            self.core.frame.services.net.send_rpc(&RpcPacket::new(
                RpcId::AutoDoorToggle,
                |out| {
                    out.write_i32(building.tile)?;
                    out.write_bool(open)
                },
            )?)?;
        }
        Ok(())
    }
    fn update_pathfinder(&mut self, building: &Building, solid: bool) {
        update_pathfinder(
            self.core.world,
            &self.core.units.status_effects,
            &mut self.core.units.ai.control_pathfinder,
            self.core.frame,
            building,
            solid,
        );
    }
    fn effect(&mut self, building: &Building, name: &str, size: i32) {
        self.core.frame.emit_plain_effect(
            &self.core.world.timers,
            name,
            building.x,
            building.y,
            size as f32,
            Color::WHITE,
        );
    }
    fn sound(&mut self, building: &Building, name: &str) {
        door_sound(
            self.core.world,
            self.core.combat,
            self.core.frame.services.headless,
            name,
            building.x,
            building.y,
        );
    }
    fn recache(&mut self, building: &Building) {
        self.core.frame.recache_building(self.core.world, building);
    }
}

fn door_sound(
    world: &mut World,
    combat: &mut CombatWorld,
    headless: bool,
    name: &str,
    x: f32,
    y: f32,
) {
    if headless {
        return;
    }
    let pitch = world.rng.random(0.9, 1.1);
    combat.events.push(CombatEvent::Sound {
        name: name.into(),
        x,
        y,
        pitch,
        volume: 1.0,
    });
}

fn update_pathfinder(
    world: &World,
    status_effects: &[crate::type_::StatusEffect],
    control: &mut crate::ai::ControlPathfinder,
    frame: &mut UnitFrameContext<'_, '_>,
    building: &Building,
    solid: bool,
) {
    let status_damage = |status: ContentId| status_effects[status as usize].damage;
    let building_solid = |other: &Building| {
        if other.reference == building.reference {
            solid
        } else {
            match world.defense.states.get(&other.id) {
                Some(DefenseState::Door(state)) => state.check_solid(),
                Some(DefenseState::AutoDoor(state)) => state.check_solid(),
                _ => other.check_solid(),
            }
        }
    };
    let adapter = crate::ai::WorldPathAdapter {
        world,
        rules: &frame.state.rules,
        status_damage: &status_damage,
        building_solid: &building_solid,
    };
    frame.paths.update_source_tile(
        &adapter,
        super::block_unit_world::source_tile(building),
        building,
        control,
        frame.services.net.client(),
    );
}

impl DoorChainContext for DoorRuntimeContext<'_, '_, '_, '_> {
    fn door_mut(&mut self, reference: &BuildingRef) -> &mut DoorBuild {
        if let Some((building, state)) = &mut self.detached {
            if building.reference == *reference {
                return state;
            }
        }
        let state = if self
            .core
            .world
            .buildings
            .get(&reference.id())
            .is_some_and(|building| building.reference == *reference)
        {
            self.core
                .world
                .defense
                .states
                .get_mut(&reference.id())
                .unwrap()
        } else {
            self.core
                .world
                .building_ref_parts_mut(self.core.units)
                .find_payload(reference, self.detached_unit.as_deref_mut(), None)
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
                .defense
                .as_mut()
                .unwrap()
        };
        let DefenseState::Door(state) = state else {
            unreachable!("Door reference must retain its DoorBuild state");
        };
        state
    }
    fn adjacent_doors(&self, reference: &BuildingRef) -> Vec<BuildingRef> {
        self.building(reference)
            .proximity
            .iter()
            .filter(|other| {
                self.core
                    .world
                    .defense
                    .blocks
                    .get(&self.building(other).block.object_id())
                    .is_some_and(|definition| {
                        matches!(&*definition.borrow(), DefenseBlock::Door(_))
                    })
            })
            .cloned()
            .collect()
    }
}
