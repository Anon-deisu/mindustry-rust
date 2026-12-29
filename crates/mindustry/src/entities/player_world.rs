// Source: core/src/mindustry/entities/comp/PlayerComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use std::collections::BTreeMap;

use crate::{
    EntityId,
    ai::types::command_ai::CommandError,
    core::{World, runtime_context::UnitFrameContext},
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
    pub fn copy_into(&self, output: &mut Vec<EntityId>) {
        self.group.copy_ids_into(output);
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
    /// Read the live Seq slot, including swaps made by earlier event callbacks.
    pub fn handle_at(&self, index: usize) -> EntityHandle {
        match self.group.index(index) {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        }
    }
    pub fn contains(&self, id: EntityId) -> bool {
        self.group.get_by_id(id).is_some()
    }
    pub fn get_by_id(&self, id: EntityId) -> Option<EntityHandle> {
        self.group.get_by_id(id).map(|entity| match entity {
            SyncEntity::Player(handle) => handle,
            _ => unreachable!(),
        })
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
    pub(crate) fn group_cursor(&self) -> super::entity_group::GroupCursor {
        self.group.group_cursor()
    }
    pub(crate) fn begin_update(&self) {
        self.group.begin_update();
    }
    pub(crate) fn next_update(&self) -> Option<EntityHandle> {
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
        self.by_allocation_id(handle.allocation_id())
            .expect("A retained Player handle has one canonical object")
    }
    /// JNI callbacks run synchronously, including PlayerConnect before add.
    pub(crate) fn by_allocation_id(&self, identity: usize) -> Option<&Player> {
        self.players
            .values()
            .chain(self.pending.iter())
            .chain(self.retired.iter())
            .find(|player| player.reference.allocation_id() == identity)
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
    pub fn collect_retired(&mut self) {
        self.retired.retain(|player| {
            let link = player.con.as_ref().is_some_and(|con| con.sole_player_link(&player.reference));
            player.reference.reference_count() > 1 + usize::from(link)
        });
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
        if self.begin_remove(&handle) {
            self.resolve_handle_mut(&handle)
                .removed(world, units, rules)
                .map_err(|error| PlayerUpdateError { player: id, error })?;
        }
        Ok(())
    }

    fn begin_remove(&mut self, handle: &EntityHandle) -> bool {
        if !self.resolve_handle(handle).added {
            return false;
        }
        self.player_group.remove(handle);
        self.sync_entities.remove(&SyncEntity::Player(handle.clone()));
        self.draw_entities.remove(&DrawEntity::Player(handle.clone()));
        self.resolve_handle_mut(handle).added = false;
        true
    }

    pub fn remove_in_frame(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
        handle: &EntityHandle,
    ) -> std::io::Result<()> {
        if !frame.players.begin_remove(handle) {
            return Ok(());
        }
        // PlayerComp.clearUnit fires UnitChangeEvent before forgetting the
        // last snapshot and transition history. Listeners see added == false.
        if frame.players.resolve_handle(handle).unit.is_some() {
            frame.set_player_unit(world, units, handle, None)?;
        }
        frame.players.resolve_handle_mut(handle).finish_remove();
        if frame.services.net.client() {
            frame.services.net_client.as_deref_mut().unwrap().add_removed_entity(handle.id());
        }
        Ok(())
    }

    pub fn clear(
        world: &mut World,
        units: &mut UnitWorld,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> std::io::Result<()> {
        let group = frame.players.player_group.group.clone();
        group.try_clear(|entity| {
            let SyncEntity::Player(handle) = entity else { unreachable!() };
            Self::remove_in_frame(world, units, frame, &handle)
        })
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
