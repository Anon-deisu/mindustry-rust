// Source: core/src/mindustry/world/blocks/payloads/Payload.java
// Source: core/src/mindustry/world/blocks/payloads/UnitPayload.java
// Source: core/src/mindustry/world/blocks/payloads/BuildPayload.java
use super::{Payload, PayloadRef, PayloadRequirements};
use crate::{
    ContentId,
    core::World,
    ctype::ContentRef,
    entities::{Unit, UnitRef, UnitWorld},
    world::{Building, BuildingRef, TILE_SIZE},
};

impl PayloadRef {
    pub fn unit_ref(&self) -> Option<UnitRef> {
        match &*self.borrow() {
            Payload::Unit(payload) => Some(payload.unit.clone()),
            Payload::Build(_) => None,
        }
    }
    pub fn building_ref(&self) -> Option<BuildingRef> {
        match &*self.borrow() {
            Payload::Build(payload) => Some(payload.build.clone()),
            Payload::Unit(_) => None,
        }
    }
    pub fn x(&self, world: &World, units: &UnitWorld) -> f32 {
        self.x_with_detached(world, units, None, None)
    }
    pub fn x_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> f32 {
        match &*self.borrow() {
            Payload::Unit(payload) => units.resolve_ref(world, &payload.unit, detached_unit).x,
            Payload::Build(payload) => world.resolve_building_ref_with_detached(
                units, &payload.build, detached_building.as_slice(), detached_unit.as_slice(), &[],
            ).x,
        }
    }
    pub fn y(&self, world: &World, units: &UnitWorld) -> f32 {
        self.y_with_detached(world, units, None, None)
    }
    pub fn y_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> f32 {
        match &*self.borrow() {
            Payload::Unit(payload) => units.resolve_ref(world, &payload.unit, detached_unit).y,
            Payload::Build(payload) => world.resolve_building_ref_with_detached(
                units, &payload.build, detached_building.as_slice(), detached_unit.as_slice(), &[],
            ).y,
        }
    }
    pub fn rotation(&self, world: &World, units: &UnitWorld) -> f32 {
        self.rotation_with_detached(world, units, None, None)
    }
    pub fn rotation_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, _detached_building: Option<&Building>,
    ) -> f32 {
        match &*self.borrow() {
            Payload::Unit(payload) => units.resolve_ref(world, &payload.unit, detached_unit).rotation,
            Payload::Build(_) => 0.0,
        }
    }
    pub fn size(&self, world: &World, units: &UnitWorld) -> f32 {
        self.size_with_detached(world, units, None, None)
    }
    pub fn size_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> f32 {
        match &*self.borrow() {
            Payload::Unit(payload) => units.resolve_ref(world, &payload.unit, detached_unit).hit_size,
            Payload::Build(payload) => {
                let build = world.resolve_building_ref_with_detached(
                    units, &payload.build, detached_building.as_slice(), detached_unit.as_slice(), &[],
                );
                world.resolve_block(&build.block).size as f32 * TILE_SIZE
            }
        }
    }
    pub fn fits(&self, size: f32, world: &World, units: &UnitWorld) -> bool {
        self.size(world, units) / TILE_SIZE <= size
    }
    pub fn fits_with_detached(
        &self, size: f32, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> bool {
        self.size_with_detached(world, units, detached_unit, detached_building) / TILE_SIZE <= size
    }
    pub fn is_dead(&self, world: &World, units: &UnitWorld) -> bool {
        self.is_dead_with_detached(world, units, None, None)
    }
    pub fn is_dead_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> bool {
        match &*self.borrow() {
            Payload::Unit(_) => false,
            Payload::Build(payload) => world.resolve_building_ref_with_detached(
                units, &payload.build, detached_building.as_slice(), detached_unit.as_slice(), &[],
            ).dead,
        }
    }
    pub fn content_ref(&self, world: &World, units: &UnitWorld) -> ContentRef {
        self.content_ref_with_detached(world, units, None, None)
    }
    pub fn content_ref_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> ContentRef {
        match &*self.borrow() {
            Payload::Unit(payload) => units.resolve_ref(world, &payload.unit, detached_unit).type_ref().clone(),
            Payload::Build(payload) => world.resolve_building_ref_with_detached(
                units, &payload.build, detached_building.as_slice(), detached_unit.as_slice(), &[],
            ).block.clone(),
        }
    }
    pub fn content_id(&self, world: &World, units: &UnitWorld) -> ContentId {
        self.content_ref(world, units).id()
    }
    pub fn content_id_with_detached(
        &self, world: &World, units: &UnitWorld,
        detached_unit: Option<&Unit>, detached_building: Option<&Building>,
    ) -> ContentId {
        self.content_ref_with_detached(world, units, detached_unit, detached_building).id()
    }
    pub fn content_equals(&self, other: &Self, world: &World, units: &UnitWorld) -> bool {
        match (&*self.borrow(), &*other.borrow()) {
            (Payload::Unit(left), Payload::Unit(right)) => {
                units.resolve_ref(world, &left.unit, None).type_ref()
                    == units.resolve_ref(world, &right.unit, None).type_ref()
            }
            (Payload::Build(left), Payload::Build(right)) => {
                world.resolve_building_ref(units, &left.build, None).block
                    == world.resolve_building_ref(units, &right.build, None).block
            }
            _ => false,
        }
    }
    pub fn set(
        &self, world: &mut World, units: &mut UnitWorld,
        x: f32, y: f32, rotation: f32,
        detached_unit: Option<&mut Unit>, detached_building: Option<&mut Building>,
    ) {
        if let Some(reference) = self.unit_ref() {
            let unit = units.resolve_ref_mut(world, &reference, detached_unit);
            unit.x = x;
            unit.y = y;
            unit.rotation = rotation;
        } else {
            let reference = self.building_ref().unwrap();
            let building = world.resolve_building_ref_mut_with_detached(
                units, &reference, detached_building, detached_unit, None,
            );
            building.x = x;
            building.y = y;
        }
    }
    pub fn requirements(&self, world: &World, units: &UnitWorld) -> PayloadRequirements {
        let content = self.content_ref(world, units);
        match &*self.borrow() {
            Payload::Build(_) => world.resolve_block(&content).requirements.clone(),
            Payload::Unit(_) => units.resolve_unit_type(&content).get_total_requirements(
                &crate::content::runtime_context::RuntimeUnitRequirements { world, units },
            ),
        }
    }
    pub fn build_time(&self, world: &World, units: &UnitWorld) -> f32 {
        let content = self.content_ref(world, units);
        match &*self.borrow() {
            Payload::Build(_) => world.resolve_block(&content).build_time,
            Payload::Unit(_) => units.resolve_unit_type(&content).get_build_time(
                &crate::content::runtime_context::RuntimeUnitRequirements { world, units },
            ),
        }
    }
}
