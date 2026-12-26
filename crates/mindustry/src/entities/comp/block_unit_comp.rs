// Source: core/src/mindustry/entities/comp/BlockUnitComp.java
use crate::{
    ContentId, EntityId, TeamId,
    entities::Unit,
    type_::UnitType,
    world::{Block, Building},
};

/// The internal BlockUnit object is a Unit with a linked building, never a member of Groups.unit.
pub struct BlockUnitComp {
    pub unit: Unit,
    pub tile: Option<EntityId>,
}

/// Building lifecycle calls retain their virtual World implementations.
pub trait BlockUnitContext {
    fn building(&self, id: EntityId) -> Option<&Building>;
    fn block(&self, id: ContentId) -> &Block;
    fn is_building_valid(&self, id: EntityId) -> bool;
    fn kill_building(&mut self, id: EntityId);
    fn damage_building(&mut self, id: EntityId, amount: f32, with_effect: bool);
    fn change_building_team(&mut self, id: EntityId, team: TeamId);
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
    pub fn new(id: EntityId, definition: &UnitType, team: TeamId) -> Self {
        Self {
            unit: Unit::new(id, definition, team),
            tile: None,
        }
    }
    pub fn tile(&mut self, building: &Building, block: &Block) {
        self.tile = Some(building.id);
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
        if let Some(building) = self.tile.and_then(|id| context.building(id)) {
            self.unit.team = building.team;
        }
        self.unit.dead = self.dead(context);
        self.unit.added = self.is_added(context);
    }
    pub fn icon_block(&self, context: &impl BlockUnitContext) -> ContentId {
        context.building(self.tile.unwrap()).unwrap().block
    }
    pub fn ammof(&self) -> f32 {
        self.unit.ammo
    }
    pub fn killed(&mut self, context: &mut impl BlockUnitContext) {
        context.kill_building(self.tile.unwrap());
    }
    pub fn damage(&mut self, amount: f32, with_effect: bool, context: &mut impl BlockUnitContext) {
        context.damage_building(self.tile.unwrap(), amount, with_effect);
    }
    pub fn dead(&self, context: &impl BlockUnitContext) -> bool {
        self.tile
            .and_then(|id| context.building(id))
            .is_none_or(|building| building.dead)
    }
    pub fn is_valid(&self, context: &impl BlockUnitContext) -> bool {
        self.tile.is_some_and(|id| context.is_building_valid(id))
    }
    pub fn is_added(&self, context: &impl BlockUnitContext) -> bool {
        self.is_valid(context)
    }
    pub fn team(&mut self, next: TeamId, context: &mut impl BlockUnitContext) {
        if let Some(id) = self.tile {
            if self.unit.team != next {
                self.unit.team = next;
                if context.building(id).unwrap().team != next {
                    context.change_building_team(id, next);
                }
            }
        }
    }
}
