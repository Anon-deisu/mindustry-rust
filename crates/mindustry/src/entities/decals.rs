// Source: core/src/mindustry/entities/comp/DecalComp.java
// Source: core/src/mindustry/entities/Effect.java
// Source: core/src/mindustry/entities/EntityGroup.java
// Source: annotations/src/main/java/mindustry/annotations/entity/EntityProcess.java
// Source: Arc/arc-core/src/arc/util/pooling/Pools.java
// Source: Arc/arc-core/src/arc/util/pooling/Pool.java
use std::collections::{BTreeMap, HashMap};

use crate::{
    EntityId,
    arc::{
        graphics::Color,
        math::{Mathf, Rect},
    },
    core::World,
    entities::{
        all_group::AllEntity,
        comp::decal_comp::Decal,
        draw_group::DrawEntity,
        entity_pool::{EntityHandle, EntityPoolTask},
    },
    graphics::{DrawList, Pal, TextureRegion, Viewport, draw::RegionSource},
};

/// The one Decal allocation store. Decals participate in the shared all-group
/// update/free phases and are excluded from serialization by their entity definition.
#[derive(Debug, Default)]
pub struct Decals {
    pub by_id: BTreeMap<EntityId, Decal>,
    retired: HashMap<EntityHandle, Decal>,
    free_decals: Vec<Decal>,
    unpooled: HashMap<EntityHandle, Decal>,
    /// An ID slot may be replaced while a group still holds the old allocation.
    retained: HashMap<EntityHandle, Decal>,
    pool_created: bool,
}

impl Decals {
    pub fn resolve(&self, handle: &EntityHandle) -> &Decal {
        self.by_id
            .values()
            .chain(self.retired.values())
            .chain(self.free_decals.iter())
            .chain(self.unpooled.values())
            .chain(self.retained.values())
            .find(|decal| decal.identity.ptr_eq(handle))
            .unwrap()
    }

    pub fn resolve_mut(&mut self, handle: &EntityHandle) -> &mut Decal {
        self.by_id
            .values_mut()
            .chain(self.retired.values_mut())
            .chain(self.free_decals.iter_mut())
            .chain(self.unpooled.values_mut())
            .chain(self.retained.values_mut())
            .find(|decal| decal.identity.ptr_eq(handle))
            .unwrap()
    }

    pub fn obtain(world: &mut World) -> Decal {
        world.decals.pool_created = true;
        match world.decals.free_decals.pop() {
            Some(decal) => decal,
            None => Decal::new(),
        }
    }

    pub fn add(world: &mut World, mut decal: Decal) {
        if decal.added {
            return;
        }
        let id = decal.id;
        world
            .all_entities
            .add(AllEntity::Decal(decal.identity.clone()));
        world
            .draw_entities
            .add(DrawEntity::Decal(decal.identity.clone()));
        decal.added = true;
        if let Some(previous) = world.decals.by_id.insert(id, decal) {
            world
                .decals
                .retained
                .insert(previous.identity.clone(), previous);
        }
    }

    pub fn remove(world: &mut World, id: EntityId) {
        let handle = world.decals.by_id[&id].identity.clone();
        Self::remove_ref(world, &handle);
    }

    pub fn remove_ref(world: &mut World, handle: &EntityHandle) {
        if !world.decals.resolve(handle).added {
            return;
        }
        world.all_entities.remove(&AllEntity::Decal(handle.clone()));
        world
            .draw_entities
            .remove(&DrawEntity::Decal(handle.clone()));
        let mut decal = if let Some(id) = world
            .decals
            .by_id
            .iter()
            .find_map(|(&id, decal)| decal.identity.ptr_eq(handle).then_some(id))
        {
            world.decals.by_id.remove(&id).unwrap()
        } else {
            world.decals.retained.remove(handle).unwrap()
        };
        decal.added = false;
        world
            .entity_free_queue
            .queue_free(EntityPoolTask::Decal(decal.identity.clone()));
        world.decals.retired.insert(handle.clone(), decal);
    }

    /// Called by the shared insertion-ordered Groups.updatePooling phase.
    pub fn free_decal(world: &mut World, handle: EntityHandle) {
        let mut decal = world.decals.retired.remove(&handle).unwrap();
        if !world.decals.pool_created {
            // Pools.free ignores classes whose pool has not been requested.
            world.decals.unpooled.insert(decal.identity.clone(), decal);
            return;
        }
        let retain = world.decals.free_decals.len() < 5000;
        decal.reset_generated();
        if retain {
            world.decals.free_decals.push(decal);
        } else {
            world.decals.unpooled.insert(decal.identity.clone(), decal);
        }
    }

    pub fn update_one(world: &mut World, id: EntityId, delta: f32) {
        let handle = world.decals.by_id[&id].identity.clone();
        Self::update_ref(world, &handle, delta);
    }

    pub fn update_ref(world: &mut World, handle: &EntityHandle, delta: f32) {
        if world.decals.resolve_mut(handle).timed.update(delta) {
            Self::remove_ref(world, handle);
        }
    }

    pub fn draw(world: &World, view: Viewport, draw: &mut DrawList) {
        world.draw_entities.each(|entity| {
            if let DrawEntity::Decal(reference) = entity {
                Self::draw_ref(world, &reference, view, draw);
            }
        });
    }

    /// Draw the same allocation held by Groups.draw, not its mutable ID slot.
    pub fn draw_ref(world: &World, reference: &EntityHandle, view: Viewport, draw: &mut DrawList) {
        let viewport = Rect::new(
            view.x - view.width / 2.0,
            view.y - view.height / 2.0,
            view.width,
            view.height,
        );
        let decal = world.decals.resolve(reference);
        let clip = decal.clip_size();
        if viewport.overlaps_xy(decal.x - clip / 2.0, decal.y - clip / 2.0, clip, clip) {
            decal.draw(draw);
        }
    }

    pub fn decal(
        world: &mut World,
        regions: &(impl RegionSource + ?Sized),
        headless: bool,
        region: Option<TextureRegion>,
        x: f32,
        y: f32,
        rotation: f32,
        lifetime: f32,
        color: Color,
    ) -> Option<EntityId> {
        if headless {
            return None;
        }
        let region = region?;
        if !regions.is_found(&region) {
            return None;
        }
        let tile = world.tile_world(x, y)?;
        if !world
            .floor(&tile.floor)
            .unwrap()
            .has_surface(world.resolve_block(&tile.floor))
        {
            return None;
        }
        let mut decal = Self::obtain(world);
        decal.x = x;
        decal.y = y;
        decal.rotation = rotation;
        decal.timed.lifetime = lifetime;
        decal.color = color;
        decal.region = Some(region);
        let id = decal.id;
        Self::add(world, decal);
        Some(id)
    }

    pub fn scorch(
        world: &mut World,
        regions: &(impl RegionSource + ?Sized),
        headless: bool,
        x: f32,
        y: f32,
        size: i32,
    ) -> Option<EntityId> {
        if headless {
            return None;
        }
        let size = size.clamp(0, 9);
        let variant = Mathf::random_int_max(2);
        let name = format!("scorch-{size}-{variant}");
        let region = Some(regions.region(&name));
        let rotation = (Mathf::random_int_max(4) * 90) as f32;
        Self::decal(
            world,
            regions,
            headless,
            region,
            x,
            y,
            rotation,
            3600.0,
            Pal::RUBBLE,
        )
    }

    pub fn rubble(
        world: &mut World,
        regions: &(impl RegionSource + ?Sized),
        headless: bool,
        x: f32,
        y: f32,
        block_size: i32,
    ) -> Option<EntityId> {
        if headless {
            return None;
        }
        let variant = if regions.has_region(&format!("rubble-{block_size}-1")) {
            Mathf::random_int_max(1)
        } else {
            0
        };
        let name = format!("rubble-{block_size}-{variant}");
        let region = Some(regions.region(&name));
        let rotation = (Mathf::random_int_max(4) * 90) as f32;
        Self::decal(
            world,
            regions,
            headless,
            region,
            x,
            y,
            rotation,
            3600.0,
            Pal::RUBBLE,
        )
    }
}
