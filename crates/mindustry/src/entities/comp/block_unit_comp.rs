// Source: core/src/mindustry/entities/comp/BlockUnitComp.java
use crate::{
    EntityId, TeamId,
    ctype::ContentRef,
    entities::Unit,
    type_::UnitType,
    world::{Block, Building, BuildingRef},
};

/// The internal BlockUnit object is a Unit with a linked building, never a member of Groups.unit.
pub struct BlockUnitComp {
    pub unit: Unit,
    pub tile: Option<BuildingRef>,
}

/// Building lifecycle calls retain their virtual World implementations.
pub trait BlockUnitContext {
    fn building(&self, reference: &BuildingRef) -> &Building;
    fn block(&self, reference: &ContentRef) -> &Block;
    fn is_building_valid(&self, reference: &BuildingRef) -> bool;
    fn kill_building(&mut self, reference: &BuildingRef) -> std::io::Result<()>;
    fn damage_building(
        &mut self,
        reference: &BuildingRef,
        amount: f32,
        with_effect: bool,
    ) -> std::io::Result<()>;
    fn change_building_team(
        &mut self,
        reference: &BuildingRef,
        team: TeamId,
    ) -> std::io::Result<()>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnboundBlockUnit;
impl std::fmt::Display for UnboundBlockUnit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "Do not add BlockUnit entities to the game, they will simply crash. Internal use only.",
        )
    }
}
impl std::error::Error for UnboundBlockUnit {}

impl BlockUnitComp {
    pub fn new(id: EntityId, definition: &UnitType, team: TeamId, copper: &ContentRef) -> Self {
        Self {
            unit: Unit::new(id, definition, team, copper),
            tile: None,
        }
    }
    pub fn tile(&mut self, building: &Building, block: &Block) {
        self.tile = Some(building.object_ref());
        self.unit.max_health = block.health as f32;
        self.unit.health = building.health;
        self.unit.hit_size = block.size as f32 * 8.0 * 0.7;
        self.unit.hitbox.hit_size = self.unit.hit_size;
        self.unit.x = building.x;
        self.unit.y = building.y;
    }
    pub fn add(&self) -> Result<(), UnboundBlockUnit> {
        if self.tile.is_none() {
            Err(UnboundBlockUnit)
        } else {
            Ok(())
        }
    }
    pub fn update(&mut self, context: &impl BlockUnitContext) {
        if let Some(reference) = &self.tile {
            self.unit.team = context.building(reference).team;
        }
        self.unit.dead = self.dead(context);
        self.unit.added = self.is_added(context);
    }
    pub fn icon_block(&self, context: &impl BlockUnitContext) -> ContentRef {
        context.building(self.tile.as_ref().unwrap()).block.clone()
    }
    pub fn ammof(&self) -> f32 {
        self.unit.ammo
    }
    pub fn killed(&mut self, context: &mut impl BlockUnitContext) -> std::io::Result<()> {
        context.kill_building(self.tile.as_ref().unwrap())
    }
    pub fn damage(
        &mut self,
        amount: f32,
        with_effect: bool,
        context: &mut impl BlockUnitContext,
    ) -> std::io::Result<()> {
        context.damage_building(self.tile.as_ref().unwrap(), amount, with_effect)
    }
    pub fn dead(&self, context: &impl BlockUnitContext) -> bool {
        self.tile
            .as_ref()
            .is_none_or(|reference| context.building(reference).dead)
    }
    pub fn is_valid(&self, context: &impl BlockUnitContext) -> bool {
        self.tile
            .as_ref()
            .is_some_and(|reference| context.is_building_valid(reference))
    }
    pub fn is_added(&self, context: &impl BlockUnitContext) -> bool {
        self.is_valid(context)
    }
    pub fn team(
        &mut self,
        next: TeamId,
        context: &mut impl BlockUnitContext,
    ) -> std::io::Result<()> {
        if let Some(reference) = &self.tile {
            if self.unit.team != next {
                self.unit.team = next;
                if context.building(reference).team != next {
                    context.change_building_team(reference, next)?;
                }
            }
        }
        Ok(())
    }
}
