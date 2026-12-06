// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use std::collections::BTreeMap;

use crate::{
    EntityId,
    ai::types::command_ai::CommandError,
    core::World,
    entities::{
        UnitWorld,
        comp::player_comp::Player,
        draw_group::{DrawEntity, DrawGroup},
        entity_pool::EntityHandle,
        sync_group::{SyncEntity, SyncGroup},
    },
    game::{GameState, Rules},
};

/// Player identities and Groups.player membership share one entity store.
/// A removed player remains addressable by its local/network owner, just as a
/// Java Player reference survives removal from Groups.player.
pub struct PlayerWorld {
    pub players: BTreeMap<EntityId, Player>,
    pub player_group: PlayerGroup,
    pending: Vec<Player>,
    retired: Vec<Player>,
    pub sync_entities: SyncGroup,
    pub draw_entities: DrawGroup,
}

/// Groups.player has its own ordered identity membership, independent of IDs.
#[derive(Default)]
pub struct PlayerGroup {
    group: SyncGroup,
}
impl PlayerGroup {
    pub fn copy(&self) -> Vec<EntityId> {
        self.group.copy().iter().map(SyncEntity::id).collect()
    }
    pub fn handles(&self) -> Vec<EntityHandle> {
        self.group
            .copy()
            .into_iter()
            .map(|entity| match entity {
                SyncEntity::Player(handle) => handle,
                _ => unreachable!(),
            })
            .collect()
    }
    pub fn get_by_id(&self, id: EntityId) -> Option<EntityHandle> {
        self.group.get_by_id(id).map(|entity| match entity {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        })
    }
    pub fn contains(&self, id: EntityId) -> bool {
        self.group.get_by_id(id).is_some()
    }
    pub fn is_empty(&self) -> bool {
        self.group.is_empty()
    }
    pub fn size(&self) -> usize {
        self.group.size()
    }
    fn add(&self, handle: EntityHandle) {
        self.group.add(SyncEntity::Player(handle));
    }
    fn remove(&self, handle: &EntityHandle) {
        self.group.remove(&SyncEntity::Player(handle.clone()));
    }
    pub fn index(&self, index: usize) -> EntityHandle {
        match self.group.index(index) {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        }
    }
    pub fn current_update(&self) -> Option<EntityHandle> {
        self.group.current_update().map(|entity| match entity {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        })
    }
    pub fn allocation_id(&self) -> usize {
        self.group.allocation_id()
    }
    pub fn begin_update(&self) {
        self.group.begin_update();
    }
    pub fn next_update(&self) -> Option<EntityHandle> {
        self.group.next_update().map(|entity| match entity {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        })
    }
}

#[derive(Debug)]
pub struct PlayerUpdateError {
    pub player: EntityId,
    pub error: CommandError,
}
impl std::fmt::Display for PlayerUpdateError {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "player {}: {}", self.player, self.error)
    }
}
impl std::error::Error for PlayerUpdateError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.error)
    }
}

impl PlayerWorld {
    pub fn new(sync_entities: SyncGroup, draw_entities: DrawGroup) -> Self {
        Self {
            players: BTreeMap::new(),
            player_group: PlayerGroup::default(),
            pending: Vec::new(),
            retired: Vec::new(),
            sync_entities,
            draw_entities,
        }
    }
    pub fn create(&mut self) -> EntityId {
        let id = super::entity_group::next_id();
        self.install(Player::new(id));
        id
    }

    fn install(&mut self, player: Player) {
        if let Some(previous) = self.players.insert(player.id, player) {
            self.retired.push(previous);
        }
    }

    /// EntityMapping constructs the generated object (consuming its fresh ID),
    /// then readSync assigns the incoming network ID before it is added.
    pub fn create_pending(&mut self, incoming_id: EntityId) -> EntityHandle {
        let mut player = Player::new(super::entity_group::next_id());
        player.set_id(incoming_id);
        let handle = player.reference.clone();
        self.pending.push(player);
        handle
    }
    pub fn resolve_handle(&self, handle: &EntityHandle) -> &Player {
        self.players
            .values()
            .chain(self.pending.iter())
            .chain(self.retired.iter())
            .find(|player| player.reference.ptr_eq(handle))
            .expect("A retained Player handle has one canonical object")
    }
    pub fn resolve_handle_mut(&mut self, handle: &EntityHandle) -> &mut Player {
        self.players
            .values_mut()
            .chain(self.pending.iter_mut())
            .chain(self.retired.iter_mut())
            .find(|player| player.reference.ptr_eq(handle))
            .expect("A retained Player handle has one canonical object")
    }
    pub fn resolve(&self, handle: &EntityHandle) -> &Player {
        self.resolve_handle(handle)
    }
    pub fn add_pending(&mut self, handle: &EntityHandle) {
        if let Some(index) = self
            .pending
            .iter()
            .position(|player| player.reference.ptr_eq(handle))
        {
            let player = self.pending.remove(index);
            self.install(player);
        }
        self.add_handle(handle);
    }
    pub fn retain_pending(&mut self, handle: &EntityHandle) {
        let index = self
            .pending
            .iter()
            .position(|player| player.reference.ptr_eq(handle))
            .unwrap();
        self.retired.push(self.pending.remove(index));
    }
    pub(crate) fn visit_retained(&self, visit: &mut dyn FnMut(&Player, bool)) {
        for player in self.players.values().chain(self.pending.iter()) {
            visit(player, true);
        }
        for player in &self.retired {
            visit(player, false);
        }
    }
    pub(crate) fn retain_reachable(&mut self, mut live: impl FnMut(&EntityHandle) -> bool) {
        self.retired.retain(|player| live(&player.reference));
    }

    pub fn player(&self, id: EntityId) -> &Player {
        &self.players[&id]
    }

    pub fn player_mut(&mut self, id: EntityId) -> &mut Player {
        self.players.get_mut(&id).unwrap()
    }

    /// NetworkIO changes the local Player's ID after Groups.clear and read,
    /// before add. The object and its loaded state are moved, not recreated.
    pub fn rekey_removed_player(&mut self, previous: EntityId, next: EntityId) {
        let mut player = self.players.remove(&previous).unwrap();
        assert!(!player.added);
        player.set_id(next);
        self.install(player);
    }

    /// EntityProcess's generated add method is idempotent for an added entity.
    pub fn add(&mut self, id: EntityId) {
        let handle = self.players[&id].reference.clone();
        self.add_handle(&handle);
    }
    pub fn add_handle(&mut self, handle: &EntityHandle) {
        if self.resolve_handle(handle).added {
            return;
        }
        self.player_group.add(handle.clone());
        self.sync_entities.add(SyncEntity::Player(handle.clone()));
        self.draw_entities.add(DrawEntity::Player(handle.clone()));
        self.resolve_handle_mut(handle).added = true;
    }
    pub fn remove(
        &mut self,
        id: EntityId,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), PlayerUpdateError> {
        let handle = self.players[&id].reference.clone();
        self.remove_handle(&handle, world, units, rules)
    }
    pub fn remove_handle(
        &mut self,
        handle: &EntityHandle,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), PlayerUpdateError> {
        if !self.resolve_handle(handle).added {
            return Ok(());
        }
        self.player_group.remove(handle);
        self.sync_entities
            .remove(&SyncEntity::Player(handle.clone()));
        self.draw_entities
            .remove(&DrawEntity::Player(handle.clone()));
        let player = self.resolve_handle_mut(handle);
        let id = player.id;
        player.added = false;
        player
            .removed(world, units, rules)
            .map_err(|error| PlayerUpdateError { player: id, error })?;
        Ok(())
    }

    pub fn clear(
        &mut self,
        world: &mut World,
        units: &mut UnitWorld,
        rules: &Rules,
    ) -> Result<(), PlayerUpdateError> {
        for handle in self.player_group.handles() {
            self.remove_handle(&handle, world, units, rules)?;
        }
        Ok(())
    }

    /// Group iteration preserves Seq(false)'s swap-removal order, rather than
    /// the identity-sorted order of the backing ownership map.
    pub fn iter_group(&self) -> impl Iterator<Item = &Player> {
        self.player_group
            .handles()
            .into_iter()
            .map(|handle| self.resolve_handle(&handle))
    }

    pub fn update(
        world: &mut World,
        units: &mut UnitWorld,
        combat: &mut crate::entities::CombatWorld,
        frame: &mut crate::core::runtime_context::UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> std::io::Result<()> {
        frame.players.player_group.begin_update();
        while let Some(handle) = frame.players.player_group.next_update() {
            Player::update(world, units, combat, frame, &handle, delta)?;
        }
        Ok(())
    }
}
