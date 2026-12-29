// Source: core/src/mindustry/entities/comp/WorldLabelComp.java
// Source: core/src/mindustry/entities/comp/EntityComp.java
// Source: core/src/mindustry/entities/comp/SyncComp.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: core/src/mindustry/entities/GroupDefs.java
// Source: core/src/mindustry/core/UI.java
// Source: core/src/mindustry/ui/Menus.java
// Source: core/src/mindustry/net/NetConnection.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
use std::{cell::RefCell, collections::HashMap, io, rc::Rc};

use crate::{
    EntityId,
    arc::math::geom::Rect,
    core::World,
    entities::{
        all_group::AllEntity,
        comp::world_label_comp::{WorldLabel, WorldLabelDrawContext, WorldLabelParent},
        draw_group::DrawEntity,
        entity_pool::EntityHandle,
        sync_group::SyncEntity,
    },
    graphics::{DrawList, FontKind, Viewport},
    net::NetConnectionRef,
};

/// Synchronous Net/NetClient operations performed by the source component.
pub trait WorldLabelContext {
    fn is_client(&self) -> bool;
    fn add_removed_entity(&mut self, id: EntityId);
    fn remove_world_label(
        &mut self,
        id: EntityId,
        target: Option<&NetConnectionRef>,
    ) -> io::Result<()>;
}

/// The sole WorldLabel body store. Network IDs are not keys: UI labels all use
/// Integer.MIN_VALUE, and Entityc.id(int) does not change allocation identity.
#[derive(Default)]
pub struct WorldLabels {
    entities: HashMap<EntityHandle, WorldLabel>,
    /// Label-only Drawc membership, not another entity body or update group.
    draw: Vec<EntityHandle>,
    draw_indices: HashMap<EntityHandle, usize>,
}

impl WorldLabels {
    pub fn insert(&mut self, label: WorldLabel) -> EntityHandle {
        let reference = label.identity.clone();
        self.entities.insert(reference.clone(), label);
        reference
    }

    pub fn create(&mut self) -> EntityHandle {
        self.insert(WorldLabel::create())
    }

    pub fn resolve(&self, reference: &EntityHandle) -> &WorldLabel {
        &self.entities[reference]
    }

    pub fn resolve_mut(&mut self, reference: &EntityHandle) -> &mut WorldLabel {
        self.entities.get_mut(reference).unwrap()
    }

    pub fn contains(&self, reference: &EntityHandle) -> bool {
        self.entities.contains_key(reference)
    }

    /// A fresh network constructor that was never added has no remove hook.
    pub fn discard_unadded(&mut self, reference: &EntityHandle) {
        self.entities.remove(reference);
    }

    pub fn draw_members(&self) -> &[EntityHandle] {
        &self.draw
    }

    /// Release unadded allocations with no retained Posc, UI, connection or
    /// caller reference. Removal itself never resets or pools a WorldLabel.
    pub fn collect_unreferenced(&mut self) {
        self.entities
            .retain(|reference, _| reference.reference_count() > 2);
    }

    pub fn add(world: &mut World, label: WorldLabel) -> EntityHandle {
        let reference = world.world_labels.insert(label);
        Self::add_existing(world, &reference);
        reference
    }

    pub fn add_existing(world: &mut World, reference: &EntityHandle) {
        if world.world_labels.resolve(reference).added {
            return;
        }
        world
            .all_entities
            .add(AllEntity::WorldLabel(reference.clone()));
        world
            .world_labels
            .draw_indices
            .insert(reference.clone(), world.world_labels.draw.len());
        world.world_labels.draw.push(reference.clone());
        world
            .sync_entities
            .add(SyncEntity::WorldLabel(reference.clone()));
        world
            .draw_entities
            .add(DrawEntity::WorldLabel(reference.clone()));
        world.world_labels.resolve_mut(reference).added = true;
    }

    pub fn remove(
        world: &mut World,
        reference: &EntityHandle,
        context: &mut dyn WorldLabelContext,
    ) {
        if !world.world_labels.resolve(reference).added {
            return;
        }
        world
            .all_entities
            .remove(&AllEntity::WorldLabel(reference.clone()));
        if let Some(index) = world.world_labels.draw_indices.remove(reference) {
            world.world_labels.draw.swap_remove(index);
            if index < world.world_labels.draw.len() {
                let moved = world.world_labels.draw[index].clone();
                world.world_labels.draw_indices.insert(moved, index);
            }
        }
        world
            .sync_entities
            .remove(&SyncEntity::WorldLabel(reference.clone()));
        world
            .draw_entities
            .remove(&DrawEntity::WorldLabel(reference.clone()));
        let label = world.world_labels.resolve_mut(reference);
        label.added = false;
        if context.is_client() {
            context.add_removed_entity(label.id);
        }
    }

    /// Public labels use hide(), which sends removal even when already unadded.
    pub fn hide(
        world: &mut World,
        reference: &EntityHandle,
        context: &mut dyn WorldLabelContext,
    ) -> io::Result<()> {
        Self::remove(world, reference, context);
        context.remove_world_label(world.world_labels.resolve(reference).id, None)
    }

    /// A player-specific label is absent from all/draw/sync on the server.
    pub fn show(
        world: &mut World,
        reference: &EntityHandle,
        connection: Option<&NetConnectionRef>,
    ) {
        if world.world_labels.resolve(reference).added {
            return;
        }
        let Some(connection) = connection else { return };
        connection
            .borrow_mut()
            .local_entities
            .push(SyncEntity::WorldLabel(reference.clone()));
        world.world_labels.resolve_mut(reference).added = true;
    }

    pub fn hide_for(
        world: &mut World,
        reference: &EntityHandle,
        connection: Option<&NetConnectionRef>,
        context: &mut dyn WorldLabelContext,
    ) -> io::Result<()> {
        if !world.world_labels.resolve(reference).added {
            return Ok(());
        }
        let Some(connection) = connection else {
            return Ok(());
        };
        {
            let mut session = connection.borrow_mut();
            let entity = SyncEntity::WorldLabel(reference.clone());
            if let Some(index) = session.local_entities.iter().position(|entry| entry == &entity) {
                session.local_entities.swap_remove(index);
            }
        }
        context.remove_world_label(world.world_labels.resolve(reference).id, Some(connection))?;
        world.world_labels.resolve_mut(reference).added = false;
        Ok(())
    }

    /// Generated update orders SyncComp before WorldLabelComp. Local labels
    /// are also non-Player entities, so their client interpolation still runs.
    pub fn update_one(
        world: &mut World,
        reference: &EntityHandle,
        delta: f32,
        now_millis: i64,
        context: &mut dyn WorldLabelContext,
    ) -> io::Result<()> {
        let label = world.world_labels.resolve_mut(reference);
        if context.is_client() {
            label.interpolate(now_millis);
        }
        if label.duration >= 0.0 {
            label.duration -= delta / 60.0;
            if label.duration <= 0.0 {
                Self::hide(world, reference, context)?;
                let expired = world.world_labels.resolve(reference).expired.clone();
                if let Some(expired) = expired {
                    expired(world, context)?;
                }
            }
        }
        Ok(())
    }

    /// Menus.removeWorldLabel selects Groups.sync's mapped allocation, not all
    /// labels with the requested ID. An unrelated Syncc is left untouched.
    pub fn remove_from_rpc(world: &mut World, id: EntityId, context: &mut dyn WorldLabelContext) {
        if let Some(SyncEntity::WorldLabel(reference)) = world.sync_entities.get_by_id(id) {
            Self::remove(world, &reference, context);
        }
    }

    pub fn draw(
        world: &World,
        view: Viewport,
        context: WorldLabelDrawContext,
        draw: &mut DrawList,
        mut measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
        mut parent_position: impl FnMut(&WorldLabelParent) -> [f32; 2],
    ) {
        let viewport = Rect::new(
            view.x - view.width / 2.0,
            view.y - view.height / 2.0,
            view.width,
            view.height,
        );
        world.draw_entities.each(|entity| {
            if let DrawEntity::WorldLabel(reference) = entity {
                let label = world.world_labels.resolve(&reference);
                let clip = label.clip_size();
                if viewport.overlaps_xy(label.x - clip / 2.0, label.y - clip / 2.0, clip, clip) {
                    label.draw(draw, context, &mut measure, &mut parent_position);
                }
            }
        });
    }

    /// Draw one canonical label at its position in the shared Groups.draw Seq.
    pub fn draw_ref(
        world: &World,
        reference: &EntityHandle,
        view: Viewport,
        context: WorldLabelDrawContext,
        draw: &mut DrawList,
        mut measure: impl FnMut(FontKind, &str, f32) -> [f32; 2],
        mut parent_position: impl FnMut(&WorldLabelParent) -> [f32; 2],
    ) {
        let viewport = Rect::new(
            view.x - view.width / 2.0,
            view.y - view.height / 2.0,
            view.width,
            view.height,
        );
        let label = world.world_labels.resolve(reference);
        let clip = label.clip_size();
        if viewport.overlaps_xy(label.x - clip / 2.0, label.y - clip / 2.0, clip, clip) {
            label.draw(draw, context, &mut measure, &mut parent_position);
        }
    }
}

/// UI.labels is only an IntMap of references into the canonical body store.
/// The shared map lets expired Runnable closures retain their source UI map.
#[derive(Default)]
pub struct WorldLabelUi {
    labels: Rc<RefCell<HashMap<i32, EntityHandle>>>,
}

impl WorldLabelUi {
    pub fn clear(&mut self) {
        self.labels.borrow_mut().clear();
    }

    pub fn get(&self, id: i32) -> Option<EntityHandle> {
        self.labels.borrow().get(&id).cloned()
    }

    pub fn show_label(
        &mut self,
        world: &mut World,
        info: Option<&str>,
        id: i32,
        duration: f32,
        world_x: f32,
        world_y: f32,
        flags: i32,
        context: &mut dyn WorldLabelContext,
    ) {
        let Some(info) = info else {
            let reference = self.labels.borrow_mut().remove(&id);
            if let Some(reference) = reference {
                WorldLabels::remove(world, &reference, context);
            }
            return;
        };
        if id == -1 {
            Self::show_anonymous(world, info, duration, world_x, world_y, flags);
            return;
        }
        let reference = self
            .labels
            .borrow_mut()
            .entry(id)
            .or_insert_with(|| world.world_labels.create())
            .clone();
        let label = world.world_labels.resolve_mut(&reference);
        Self::configure(label, info, duration, world_x, world_y, flags);
        if label.duration >= 0.0 && label.expired.is_none() {
            let labels = self.labels.clone();
            label.expired = Some(Rc::new(move |_, _| {
                labels.borrow_mut().remove(&id);
                Ok(())
            }));
        }
        WorldLabels::add_existing(world, &reference);
    }

    /// UI.showLabel with id = -1 never enters the keyed UI map.
    pub(crate) fn show_anonymous(
        world: &mut World,
        info: &str,
        duration: f32,
        world_x: f32,
        world_y: f32,
        flags: i32,
    ) {
        let mut label = WorldLabel::create();
        Self::configure(&mut label, info, duration, world_x, world_y, flags);
        WorldLabels::add(world, label);
    }

    fn configure(
        label: &mut WorldLabel,
        info: &str,
        duration: f32,
        world_x: f32,
        world_y: f32,
        flags: i32,
    ) {
        label.set_id(i32::MIN);
        label.x = world_x;
        label.y = world_y;
        label.text = Some(info.into());
        label.flags = flags as i8;
        label.duration = if duration == f32::MAX { -1.0 } else { duration };
    }
}
