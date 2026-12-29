// Source: core/src/mindustry/world/blocks/storage/Unloader.java
use crate::{
    ContentId,
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, Unit, UnitCombatAccess},
    game::Teams,
    world::{
        Block, Building, BuildingRef,
        blocks::{
            defense::block_unit_world::resolve_building,
            distribution::{runtime::LogisticsState, stack_refs, state_refs, transfer_refs},
        },
    },
};
use std::io::{self, Read, Write};
#[derive(Clone, Debug)]
pub struct Unloader {
    pub speed: f32,
    pub allow_core_unload: bool,
}
impl Default for Unloader {
    fn default() -> Self {
        Self {
            speed: 1.0,
            allow_core_unload: true,
        }
    }
}
impl Unloader {
    pub fn apply(&self, block: &mut Block) {
        block.update = true;
        block.solid = true;
        block.health = 70;
        block.has_items = true;
        block.configurable = true;
        // Block.init exposes Unloader's Item configuration to logic processors.
        block.logic_configurable = true;
        block.save_config = true;
        block.item_capacity = 0;
        block.no_update_disabled = true;
        block.clear_on_double_tap = true;
        block.unloadable = false;
        block.draw_cached = true;
        block.draw_dynamic = false;
    }
}
#[derive(Clone, Debug)]
pub struct ContainerStat {
    pub building: BuildingRef,
    pub load_factor: f32,
    pub can_load: bool,
    pub can_unload: bool,
    pub not_storage: bool,
    pub last_used: i32,
}

/// ContainerStat.reset clears only the building. In particular, lastUsed
/// survives a proximity change and breaks ties between equal-load neighbors.
#[derive(Debug)]
pub(crate) struct FreeContainerStat {
    load_factor: f32,
    can_load: bool,
    can_unload: bool,
    last_used: i32,
}

impl FreeContainerStat {
    pub(crate) fn recycle(
        pool: &mut Vec<Self>,
        previous: Vec<ContainerStat>,
        candidates: &mut [ContainerStat],
    ) {
        // Arc Pools.freeAll visits the old sorted list in order; obtain pops
        // from the same class pool, shared by all unloaders in the simulation.
        for entry in previous {
            if pool.len() < 5000 {
                pool.push(Self {
                    load_factor: entry.load_factor,
                    can_load: entry.can_load,
                    can_unload: entry.can_unload,
                    last_used: entry.last_used,
                });
            }
        }
        for candidate in candidates {
            let Some(entry) = pool.pop() else { break };
            candidate.load_factor = entry.load_factor;
            candidate.can_load = entry.can_load;
            candidate.can_unload = entry.can_unload;
            candidate.last_used = entry.last_used;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct UnloaderBuild {
    pub unload_timer: f32,
    pub rotations: i32,
    pub sort_item: Option<ContentId>,
    pub dumping_from: Option<usize>,
    pub dumping_to: Option<usize>,
    pub possible_blocks: Vec<ContainerStat>,
}
impl UnloaderBuild {
    pub const VERSION: u8 = 1;
    pub fn on_proximity_update(
        &mut self,
        config: &Unloader,
        world: &mut World,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        detached_unit: Option<&Unit>,
        detached_building: Option<&Building>,
    ) {
        let previous = std::mem::take(&mut self.possible_blocks);
        self.possible_blocks = Self::proximity_candidates(
            config,
            world,
            access,
            frame,
            receiver,
            detached_unit,
            detached_building,
        );
        FreeContainerStat::recycle(
            &mut world.logistics.free_container_stats,
            previous,
            &mut self.possible_blocks,
        );
    }
    pub fn proximity_candidates(
        config: &Unloader,
        world: &World,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        detached_unit: Option<&Unit>,
        detached_building: Option<&Building>,
    ) -> Vec<ContainerStat> {
        let mut possible_blocks = Vec::new();
        let build = resolve_building(world, access, receiver, detached_unit, detached_building);
        for reference in &build.proximity {
            let other =
                resolve_building(world, access, reference, detached_unit, detached_building);
            if !Teams::can_interact(build.team, other.team) {
                continue;
            }
            let state =
                state_refs::state(world, access, reference, detached_unit, detached_building);
            let not_storage = !matches!(
                state,
                Some(LogisticsState::Core(_) | LogisticsState::Storage { .. })
            );
            let can_unload = stack_refs::can_unload_ref(
                world,
                access,
                frame,
                reference,
                detached_unit,
                detached_building,
            ) && (config.allow_core_unload
                || not_storage
                || matches!(state, Some(LogisticsState::Storage { linked_core: None })))
                && other.items.is_some();
            if not_storage || can_unload {
                possible_blocks.push(ContainerStat {
                    building: reference.clone(),
                    load_factor: 0.0,
                    can_load: false,
                    can_unload: false,
                    not_storage,
                    last_used: 0,
                });
            }
        }
        possible_blocks
    }
    fn possible_item(
        &mut self,
        world: &World,
        access: &UnitCombatAccess<'_>,
        frame: &UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        item: ContentId,
        detached_unit: Option<&Unit>,
        detached_building: Option<&Building>,
    ) -> bool {
        let (mut provider, mut recipient, mut distinct) = (false, false, false);
        for candidate in &mut self.possible_blocks {
            candidate.can_load = candidate.not_storage
                && transfer_refs::accept_item_ref(
                    world,
                    access,
                    frame,
                    &candidate.building,
                    receiver,
                    item,
                    detached_unit,
                    detached_building,
                );
            candidate.can_unload = can_provide(
                world,
                access,
                frame,
                &candidate.building,
                item,
                detached_unit,
                detached_building,
            );
            distinct |= (provider && candidate.can_load) || (recipient && candidate.can_unload);
            provider |= candidate.can_unload;
            recipient |= candidate.can_load;
        }
        distinct
    }
    pub fn update(
        &mut self,
        config: &Unloader,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        delta: f32,
        detached_unit: Option<&mut Unit>,
        detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        self.unload_timer += resolve_building(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .delta(delta);
        if self.unload_timer < config.speed || self.possible_blocks.len() < 2 {
            return Ok(());
        }
        let item = if let Some(item) = self.sort_item {
            self.possible_item(
                world,
                access,
                frame,
                receiver,
                item,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            )
            .then_some(item)
        } else {
            let mut selected = None;
            for index in 0..world.item_count {
                let item = ((self.rotations as usize + index + 1) % world.item_count) as ContentId;
                if self.possible_item(
                    world,
                    access,
                    frame,
                    receiver,
                    item,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                ) {
                    selected = Some(item);
                    break;
                }
            }
            selected
        };
        if let Some(item) = item {
            self.rotations = item as i32;
            for candidate in &mut self.possible_blocks {
                candidate.load_factor = load_factor(
                    world,
                    access,
                    frame,
                    &candidate.building,
                    item,
                    detached_unit.as_deref(),
                    detached_building.as_deref(),
                );
                candidate.last_used = candidate.last_used.wrapping_add(1) % i32::MAX;
            }
            self.possible_blocks.sort_by(|a, b| {
                (!a.not_storage)
                    .cmp(&(!b.not_storage))
                    .then_with(|| (a.can_unload && !a.can_load).cmp(&(b.can_unload && !b.can_load)))
                    .then_with(|| (a.can_unload || !a.can_load).cmp(&(b.can_unload || !b.can_load)))
                    .then_with(|| a.load_factor.total_cmp(&b.load_factor))
                    .then_with(|| b.last_used.cmp(&a.last_used))
            });
            self.unload_accumulate(
                config,
                world,
                combat,
                access,
                frame,
                receiver,
                item,
                detached_unit,
                detached_building,
            )?;
        } else {
            self.unload_timer = self.unload_timer.min(config.speed);
        }
        Ok(())
    }
    pub fn unload_accumulate(
        &mut self,
        config: &Unloader,
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        receiver: &BuildingRef,
        item: ContentId,
        mut detached_unit: Option<&mut Unit>,
        mut detached_building: Option<&mut Building>,
    ) -> io::Result<()> {
        let mut any = false;
        while self.unload_timer >= config.speed {
            self.dumping_to = self.possible_blocks.iter().position(|candidate| {
                candidate.can_load
                    && transfer_refs::accept_item_ref(
                        world,
                        access,
                        frame,
                        &candidate.building,
                        receiver,
                        item,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    )
            });
            self.dumping_from = self.possible_blocks.iter().rposition(|candidate| {
                candidate.can_unload
                    && can_provide(
                        world,
                        access,
                        frame,
                        &candidate.building,
                        item,
                        detached_unit.as_deref(),
                        detached_building.as_deref(),
                    )
            });
            let (Some(to), Some(from)) = (self.dumping_to, self.dumping_from) else {
                break;
            };
            let destination = self.possible_blocks[to].building.clone();
            let source = self.possible_blocks[from].building.clone();
            self.possible_blocks[from].load_factor = load_factor(
                world,
                access,
                frame,
                &source,
                item,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            self.possible_blocks[to].load_factor = load_factor(
                world,
                access,
                frame,
                &destination,
                item,
                detached_unit.as_deref(),
                detached_building.as_deref(),
            );
            if self.possible_blocks[from].load_factor != self.possible_blocks[to].load_factor
                || !self.possible_blocks[from].can_load
            {
                transfer_refs::handle_item_ref(
                    world,
                    combat,
                    access,
                    frame,
                    &destination,
                    receiver,
                    item,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                )?;
                stack_refs::remove_stack_ref(
                    world,
                    access,
                    frame,
                    &source,
                    item,
                    1,
                    detached_unit.as_deref_mut(),
                    detached_building.as_deref_mut(),
                );
                self.possible_blocks[to].last_used = 0;
                self.possible_blocks[from].last_used = 0;
                self.unload_timer -= config.speed;
                any = true;
            } else {
                break;
            }
        }
        if !any {
            self.unload_timer = self.unload_timer.min(config.speed);
        }
        Ok(())
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.sort_item.unwrap_or(-1).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read, revision: u8) -> io::Result<()> {
        let id = if revision == 1 {
            let mut b = [0; 2];
            input.read_exact(&mut b)?;
            i16::from_be_bytes(b)
        } else {
            let mut b = [0];
            input.read_exact(&mut b)?;
            b[0] as i8 as i16
        };
        self.sort_item = if id == -1 { None } else { Some(id) };
        Ok(())
    }
}
fn can_provide(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> bool {
    stack_refs::can_unload_ref(
        world,
        access,
        frame,
        reference,
        detached_unit,
        detached_building,
    ) && resolve_building(world, access, reference, detached_unit, detached_building)
        .items
        .as_ref()
        .is_some_and(|items| items.has(item))
}
fn load_factor(
    world: &World,
    access: &UnitCombatAccess<'_>,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    item: ContentId,
    detached_unit: Option<&Unit>,
    detached_building: Option<&Building>,
) -> f32 {
    let maximum = stack_refs::maximum_accepted_ref(
        world,
        access,
        frame,
        reference,
        item,
        detached_unit,
        detached_building,
    );
    let other = resolve_building(world, access, reference, detached_unit, detached_building);
    if maximum == 0 || other.items.is_none() {
        0.0
    } else {
        other.items.as_ref().unwrap().get(item) as f32 / maximum as f32
    }
}
