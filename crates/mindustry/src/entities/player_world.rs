// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use std::collections::BTreeMap;

use crate::{
    EntityId,
    core::World,
    entities::{UnitWorld, comp::player_comp::Player, entity_group::EntityIdGroup},
    game::{GameState, Rules},
};

/// Player identities and Groups.player membership share one entity store.
/// A removed player remains addressable by its local/network owner, just as a
/// Java Player reference survives removal from Groups.player.
#[derive(Default)]
pub struct PlayerWorld {
    pub players: BTreeMap<EntityId, Player>,
    pub player_group: EntityIdGroup,
}

impl PlayerWorld {
    pub fn create(&mut self) -> EntityId {
        let id = super::entity_group::next_id();
        self.players.insert(id, Player::new(id));
        id
    }

    pub fn player(&self, id: EntityId) -> &Player {
        &self.players[&id]
    }

    pub fn player_mut(&mut self, id: EntityId) -> &mut Player {
        self.players.get_mut(&id).unwrap()
    }

    /// EntityProcess's generated add method is idempotent for an added entity.
    pub fn add(&mut self, id: EntityId) {
        let player = self.players.get_mut(&id).unwrap();
        if player.added {
            return;
        }
        self.player_group.add(id);
        player.added = true;
    }

    pub fn remove(&mut self, id: EntityId, units: &mut UnitWorld, rules: &Rules) {
        let player = self.players.get_mut(&id).unwrap();
        if !player.added {
            return;
        }
        self.player_group.remove(id);
        player.removed(units, rules);
        player.added = false;
    }

    pub fn clear(&mut self, units: &mut UnitWorld, rules: &Rules) {
        for id in self.player_group.copy() {
            self.remove(id, units, rules);
        }
    }

    /// Group iteration preserves Seq(false)'s swap-removal order, rather than
    /// the identity-sorted order of the backing ownership map.
    pub fn iter_group(&self) -> impl Iterator<Item = &Player> {
        self.player_group
            .copy()
            .into_iter()
            .map(|id| &self.players[&id])
    }

    pub fn update(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        state: &GameState,
        delta: f32,
    ) {
        self.player_group.begin_update();
        while let Some(id) = self.player_group.next_update() {
            self.players
                .get_mut(&id)
                .unwrap()
                .update(world, units, state, delta);
        }
    }
}
