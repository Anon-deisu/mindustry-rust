// Source: core/src/mindustry/world/blocks/distribution/DirectionalUnloader.java
use super::{
    runtime::LogisticsState,
    stack_refs, state_refs,
    transfer_refs::{self, TransferView},
};
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{
        Block, Building, BuildingRef,
        blocks::defense::block_unit_world::{resolve_building, resolve_building_mut},
        meta::BlockGroup,
    },
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct DirectionalUnloader {
    pub speed: f32,
    pub allow_core_unload: bool,
}
impl Default for DirectionalUnloader {
    fn default() -> Self {
        Self {
            speed: 1.0,
            allow_core_unload: false,
        }
    }
}
impl DirectionalUnloader {
    pub fn apply(&self, block: &mut Block) {
        block.group = BlockGroup::Transportation;
        block.update = true;
        block.solid = true;
        block.has_items = true;
        block.configurable = true;
        block.save_config = true;
        block.rotate = true;
        block.item_capacity = 0;
        block.no_update_disabled = true;
        block.unloadable = false;
        block.is_duct = true;
        block.env_disabled = 0;
        block.clear_on_double_tap = true;
        block.priority = -1.0;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }
}
#[derive(Clone, Debug, Default)]
pub struct DirectionalUnloaderBuild {
    pub unload_timer: f32,
    pub unload_item: Option<crate::ctype::ContentRef>,
    pub offset: i32,
}
impl DirectionalUnloaderBuild {
    pub fn visit_resource_refs(&self, visit: &mut dyn FnMut(&crate::ctype::ContentRef)) {
        if let Some(reference) = &self.unload_item { visit(reference); }
    }

    pub fn update(
        &mut self,
        config: &DirectionalUnloader,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        let build = resolve_building(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        );
        let team = build.team;
        let rotation = build.rotation;
        self.unload_timer += build.edelta(delta);
        if self.unload_timer >= config.speed {
            let (front, back) = {
                let view = TransferView::new(
                    world,
                    access,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let current = view.capture(receiver);
                (
                    view.nearby_key(current, rotation)
                        .map(|key| view.reference(key)),
                    view.nearby_key(current, (rotation + 2) % 4)
                        .map(|key| view.reference(key)),
                )
            };
            if let (Some(front), Some(back)) = (front, back) {
                let source = resolve_building(
                    world,
                    access,
                    &back,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                let target = resolve_building(
                    world,
                    access,
                    &front,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                if source.items.is_some()
                    && source.team == team
                    && target.team == team
                    && stack_refs::can_unload_ref(
                        world,
                        access,
                        frame,
                        &back,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    )
                    && (config.allow_core_unload
                        || !matches!(
                            state_refs::state(
                                world,
                                access,
                                &back,
                                detached_unit.as_deref(),
                                detached_building.as_deref()
                            ),
                            Some(
                                LogisticsState::Core(_)
                                    | LogisticsState::Storage {
                                        linked_core: Some(_)
                                    }
                            )
                        ))
                {
                    let selected = if let Some(item) = self.unload_item.clone() {
                        (source.items.as_ref().unwrap().has(&item)
                            && transfer_refs::accept_item_ref(
                                world,
                                access,
                                frame,
                                &front,
                                receiver,
                                &item,
                                detached_unit.as_deref(),
                                detached_building.as_deref(),
                            ))
                        .then_some(item)
                    } else {
                        (0..world.item_count)
                            .map(|index| {
                                world.items.current_ref(((index + self.offset as usize) % world.item_count) as ContentId)
                            })
                            .find(|item| {
                                source.items.as_ref().unwrap().has(item)
                                    && transfer_refs::accept_item_ref(
                                        world,
                                        access,
                                        frame,
                                        &front,
                                        receiver,
                                        item,
                                        detached_unit.as_deref(),
                                        detached_building.as_deref(),
                                    )
                            })
                    };
                    if let Some(item) = selected {
                        // Keep front/back object identities across handleItem's synchronous callbacks.
                        let update_offset = self.unload_item.is_none();
                        transfer_refs::handle_item_ref(
                            world,
                            combat,
                            access,
                            frame,
                            &front,
                            receiver,
                            &item,
                            detached_unit.as_deref_mut(),
                            detached_building.as_deref_mut(),
                        )?;
                        resolve_building_mut(
                            world,
                            access,
                            &back,
                            detached_unit.as_deref_mut(),
                            detached_building.as_deref_mut(),
                        )
                        .items
                        .as_mut()
                        .unwrap()
                        .remove(&item, 1);
                        stack_refs::item_taken_ref(
                            world,
                            access,
                            frame,
                            &back,
                            &item,
                            detached_unit.as_deref_mut(),
                            detached_building.as_deref_mut(),
                        );
                        if update_offset {
                            self.offset = item.id() as i32 + 1;
                        }
                    }
                }
            }
            self.unload_timer %= config.speed;
        }
        Ok(())
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.unload_item.as_ref().map_or(-1, crate::ctype::ContentRef::id).to_be_bytes())?;
        out.write_all(&(self.offset as i16).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, map_item: &mut dyn FnMut(ContentId) -> Option<crate::ctype::ContentRef>) -> io::Result<()> {
        let mut b = [0; 2];
        input.read_exact(&mut b)?;
        let item = i16::from_be_bytes(b);
        self.unload_item = if item == -1 { None } else { map_item(item) };
        input.read_exact(&mut b)?;
        self.offset = i16::from_be_bytes(b) as i32;
        Ok(())
    }
}
