// Source: core/src/mindustry/world/blocks/distribution/DirectionalUnloader.java
use super::{ItemWorld, runtime::LogisticsState};
use crate::{
    ContentId, TilePosition,
    core::World,
    world::{Block, meta::BlockGroup},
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
    pub unload_item: Option<ContentId>,
    pub offset: i32,
}
impl DirectionalUnloaderBuild {
    pub fn update(
        &mut self,
        config: &DirectionalUnloader,
        world: &mut World,
        position: TilePosition,
        delta: f32,
    ) {
        let build = world.build_at(position).unwrap();
        let team = build.team;
        let rotation = build.rotation;
        self.unload_timer += build.edelta(delta);
        if self.unload_timer >= config.speed {
            let front = world.nearby(position, rotation).map(|build| build.tile);
            let back = world
                .nearby(position, (rotation + 2) % 4)
                .map(|build| build.tile);
            if let (Some(front), Some(back)) = (front, back) {
                let source = world.build_at(back).unwrap();
                let target = world.build_at(front).unwrap();
                if source.items.is_some()
                    && source.team == team
                    && target.team == team
                    && world.can_unload_items(back)
                    && (config.allow_core_unload
                        || !matches!(
                            world.logistics.states.get(&back),
                            Some(
                                LogisticsState::Core(_)
                                    | LogisticsState::Storage {
                                        linked_core: Some(_)
                                    }
                            )
                        ))
                {
                    let selected = if let Some(item) = self.unload_item {
                        (source.items.as_ref().unwrap().has(item)
                            && ItemWorld::accept_item(world, front, position, item))
                        .then_some(item)
                    } else {
                        (0..world.item_count)
                            .map(|i| ((i + self.offset as usize) % world.item_count) as ContentId)
                            .find(|&item| {
                                source.items.as_ref().unwrap().has(item)
                                    && ItemWorld::accept_item(world, front, position, item)
                            })
                    };
                    if let Some(item) = selected {
                        ItemWorld::handle_item(world, front, position, item);
                        world
                            .build_at_mut(back)
                            .unwrap()
                            .items
                            .as_mut()
                            .unwrap()
                            .remove(item, 1);
                        world.logistics.item_taken_events.push((back, item));
                        if self.unload_item.is_none() {
                            self.offset = item as i32 + 1;
                        }
                    }
                }
            }
            self.unload_timer %= config.speed;
        }
    }
    pub fn write(&self, out: &mut impl Write) -> io::Result<()> {
        out.write_all(&self.unload_item.unwrap_or(-1).to_be_bytes())?;
        out.write_all(&(self.offset as i16).to_be_bytes())
    }
    pub fn read(&mut self, input: &mut impl Read) -> io::Result<()> {
        let mut b = [0; 2];
        input.read_exact(&mut b)?;
        let item = i16::from_be_bytes(b);
        self.unload_item = if item == -1 { None } else { Some(item) };
        input.read_exact(&mut b)?;
        self.offset = i16::from_be_bytes(b) as i32;
        Ok(())
    }
}
