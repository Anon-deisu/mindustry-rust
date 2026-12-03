// Source: core/src/mindustry/entities/comp/TargetDummyComp.java
use crate::{
    core::World,
    entities::{CombatWorld, Unit, UnitWorld},
    io::player_serialization::PlayerUnitResolver,
    net::Net,
    world::BuildingRef,
};

pub trait TargetDummyUnitContext {
    fn building_is_payload(&self, building: &BuildingRef) -> bool;
    fn building_is_valid(&self, building: &BuildingRef) -> bool;
    fn unit_despawn(&mut self, unit: &mut Unit) -> std::io::Result<()>;
    /// instanceof TargetDummyBuild then dummyHit(amount); other building types do nothing.
    fn dummy_hit(&mut self, building: &BuildingRef, amount: f32);
}
impl Unit {
    /// The field is the generated Unit.target_dummy_building, shared with entity IO.
    pub fn update_target_dummy(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut CombatWorld,
        net: &mut Net,
        resolver: &dyn PlayerUnitResolver,
    ) -> std::io::Result<()> {
        let invalid = self.target_dummy_building.as_ref().is_none_or(|reference| {
            let building =
                world.resolve_building_ref_with_detached(units, reference, &[], &[self], &[]);
            crate::world::blocks::defense::block_unit_world::source_tile(building)
                != crate::game::building_events::SourceTileRef::Empty
                && (building.dead
                    || !world
                        .build_at(building.tile)
                        .is_some_and(|current| current.reference == *reference))
        });
        if invalid {
            let reference = self.unit_ref();
            crate::net::call::unit_despawn_parts(
                net,
                world,
                units,
                combat,
                Some(&reference),
                Some(self),
                resolver,
            )?;
        }
        Ok(())
    }
    /// Invoke at rawDamage's replacement point, before shield/health/death mutation.
    pub fn target_dummy_raw_damage(&self, amount: f32, context: &mut impl TargetDummyUnitContext) {
        if let Some(building) = self.target_dummy_building.as_ref() {
            context.dummy_hit(building, amount);
        }
    }
    pub fn target_dummy_can_land(&self) -> bool {
        true
    }
}
