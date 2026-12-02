// Source: core/src/mindustry/world/blocks/storage/Unloader.java
use crate::world::blocks::distribution::{ItemWorld, runtime::LogisticsState};
use crate::{ContentId, TilePosition, core::World, world::Block};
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
    pub building: TilePosition,
    pub load_factor: f32,
    pub can_load: bool,
    pub can_unload: bool,
    pub not_storage: bool,
    pub last_used: i32,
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
        world: &World,
        position: TilePosition,
    ) {
        self.possible_blocks.clear();
        let build = world.build_at(position).unwrap();
        for &other in &build.proximity {
            let other_build = world.build_at(other).unwrap();
            if other_build.team != build.team {
                continue;
            }
            let not_storage = !matches!(
                world.logistics.states.get(&other),
                Some(LogisticsState::Core(_) | LogisticsState::Storage { .. })
            );
            let can_unload = world.can_unload_items(other)
                && (config.allow_core_unload
                    || not_storage
                    || matches!(
                        world.logistics.states.get(&other),
                        Some(LogisticsState::Storage { linked_core: None })
                    ))
                && other_build.items.is_some();
            if not_storage || can_unload {
                self.possible_blocks.push(ContainerStat {
                    building: other,
                    load_factor: 0.0,
                    can_load: false,
                    can_unload: false,
                    not_storage,
                    last_used: 0,
                });
            }
        }
    }
    fn possible_item(&mut self, world: &World, position: TilePosition, item: ContentId) -> bool {
        let (mut provider, mut receiver, mut distinct) = (false, false, false);
        for candidate in &mut self.possible_blocks {
            let other = world.build_at(candidate.building).unwrap();
            candidate.can_load = candidate.not_storage
                && ItemWorld::accept_item(world, candidate.building, position, item);
            candidate.can_unload = world.can_unload_items(candidate.building)
                && other
                    .items
                    .as_ref()
                    .is_some_and(|inventory| inventory.has(item));
            distinct |= (provider && candidate.can_load) || (receiver && candidate.can_unload);
            provider |= candidate.can_unload;
            receiver |= candidate.can_load;
        }
        distinct
    }
    pub fn update(
        &mut self,
        config: &Unloader,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) {
        self.unload_timer += world.build_at(position).unwrap().delta(delta);
        if self.unload_timer < config.speed || self.possible_blocks.len() < 2 {
            return;
        }
        let item = if let Some(item) = self.sort_item {
            self.possible_item(world, position, item).then_some(item)
        } else {
            (0..world.item_count)
                .map(|i| ((self.rotations as usize + i + 1) % world.item_count) as ContentId)
                .collect::<Vec<_>>()
                .into_iter()
                .find(|&item| self.possible_item(world, position, item))
        };
        if let Some(item) = item {
            self.rotations = item as i32;
            for candidate in &mut self.possible_blocks {
                candidate.load_factor = load_factor(world, candidate.building, item);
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
            self.unload_accumulate(config, world, position, item);
        } else {
            self.unload_timer = self.unload_timer.min(config.speed);
        }
    }
    pub fn unload_accumulate(
        &mut self,
        config: &Unloader,
        world: &mut World,
        position: TilePosition,
        item: ContentId,
    ) {
        let mut any = false;
        while self.unload_timer >= config.speed {
            self.dumping_to = self.possible_blocks.iter().position(|candidate| {
                candidate.can_load
                    && ItemWorld::accept_item(world, candidate.building, position, item)
            });
            self.dumping_from = self.possible_blocks.iter().rposition(|candidate| {
                candidate.can_unload
                    && world.can_unload_items(candidate.building)
                    && world
                        .build_at(candidate.building)
                        .unwrap()
                        .items
                        .as_ref()
                        .is_some_and(|items| items.has(item))
            });
            let (Some(to), Some(from)) = (self.dumping_to, self.dumping_from) else {
                break;
            };
            let destination = self.possible_blocks[to].building;
            let source = self.possible_blocks[from].building;
            self.possible_blocks[from].load_factor = load_factor(world, source, item);
            self.possible_blocks[to].load_factor = load_factor(world, destination, item);
            if self.possible_blocks[from].load_factor != self.possible_blocks[to].load_factor
                || !self.possible_blocks[from].can_load
            {
                ItemWorld::handle_item(world, destination, position, item);
                world.remove_stack(source, item, 1);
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
fn load_factor(world: &World, position: TilePosition, item: ContentId) -> f32 {
    let maximum = world.maximum_accepted(position, item);
    let other = world.build_at(position).unwrap();
    if maximum == 0 || other.items.is_none() {
        0.0
    } else {
        other.items.as_ref().unwrap().get(item) as f32 / maximum as f32
    }
}
