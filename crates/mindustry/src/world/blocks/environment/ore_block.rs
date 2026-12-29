// Source: core/src/mindustry/world/blocks/environment/OreBlock.java
use super::{EnvironmentBlock, OverlayFloor};
use crate::{
    ContentId,
    arc::graphics::Color,
    core::World,
    ctype::ContentRef,
    graphics::unit_icons::RgbaImage,
    ui::Bundle,
    world::{Block, BlockKind, TILE_SIZE},
};

#[derive(Debug)]
pub struct OreBlock {
    pub overlay: OverlayFloor,
    pub wall_ore_suffix: String,
}
impl OreBlock {
    pub(super) const SHADOW: [u8; 4] = [0, 0, 0, (0.3_f32 * 255.0) as u8];

    /// OreBlock(String): ContentParser supplies itemDrop before init.
    pub fn for_mod(block: &mut Block, air: &ContentRef) -> Self {
        let overlay = OverlayFloor::new(block, air);
        block.kind = BlockKind::OreBlock;
        block.variants = 3;
        block.use_color = true;
        Self {
            overlay,
            wall_ore_suffix: "(Wall)".into(),
        }
    }

    pub fn new(
        block: &mut Block,
        air: &ContentRef,
        item: ContentId,
        localized_name: impl Into<String>,
        color: Color,
    ) -> Self {
        let ore = Self::for_mod(block, air);
        block.item_drop = Some(item);
        block.localized_name = localized_name.into();
        block.map_color = color;
        ore
    }
    pub fn setup(&self, block: &mut Block, item: ContentId, localized_name: &str, color: Color) {
        block.localized_name = self.ore_name(localized_name);
        block.item_drop = Some(item);
        block.map_color = color;
    }

    pub(crate) fn load_wall_ore_suffix(&mut self, bundle: &Bundle) {
        // Core.bundle.get("wallore") uses the missing-key label on an empty server bundle.
        bundle
            .get("wallore")
            .unwrap_or("???wallore???")
            .clone_into(&mut self.wall_ore_suffix);
    }

    fn ore_name(&self, item_name: &str) -> String {
        if self.overlay.floor.wall_ore {
            format!("{item_name} {}", self.wall_ore_suffix)
        } else {
            item_name.into()
        }
    }

    /// Runtime createIcons only fills transparent pixels. Read the unmodified
    /// source so this pass cannot project a second shadow from its own output.
    pub fn create_icon(source: &RgbaImage) -> Result<RgbaImage, std::num::TryFromIntError> {
        let offset = u32::try_from(source.width as i32 / TILE_SIZE as i32 - 1)?;
        let mut image = source.clone();
        for x in 0..source.width {
            for y in offset..source.height {
                if source.get_raw(x, y)[3] == 0 && source.get_raw(x, y - offset)[3] != 0 {
                    image.set_raw(x, y, Self::SHADOW);
                }
            }
        }
        Ok(image)
    }
}

impl World {
    /// OreBlock.setup uses the item's localized name, not block.<name>.name.
    /// Reapply that override after generic bundle loading, including mod items.
    pub fn refresh_ore_names(&mut self, bundle: Option<&Bundle>) {
        self.blocks.for_each_active_mut(|block| {
            if block.kind == BlockKind::OreBlock
                && let Some(id) = block.item_drop
            {
                let definition = &self.environment.definitions[&block.object_id()];
                if let EnvironmentBlock::OreBlock(ore) = &mut *definition.borrow_mut() {
                    if let Some(bundle) = bundle {
                        ore.load_wall_ore_suffix(bundle);
                    }
                    block.localized_name = ore.ore_name(&self.items[id as usize].localized_name);
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        type_::Item,
        world::{BlockClass, BlockStore, Definition},
    };

    #[test]
    fn ore_names_follow_localized_items_and_only_walls_append_the_bundle_suffix() {
        let mut base = Bundle::default();
        base.put("item.demo-crystal.name", "Crystal");
        let mut bundle = Bundle::with_parent("zh_CN", base);
        bundle.put("item.copper.name", "铜");
        bundle.put("wallore", "（墙）");
        bundle.put("block.demo-wall-ore.name", "Not the item name");
        let mut blocks = BlockStore::new();
        let air = blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut world = World::new(blocks, 2, 0);
        for (id, item_name, ore_name) in [
            (0, "copper", "ore-copper"),
            (1, "demo-crystal", "demo-wall-ore"),
        ] {
            let mut item = Item::new(id, item_name, Color::WHITE);
            item.load_services(&bundle, None);
            world.items.push(item);
            let mut block = Block::new(id + 1, ore_name);
            let mut ore = OreBlock::for_mod(&mut block, &air);
            ore.overlay.floor.wall_ore = id == 1;
            block.item_drop = Some(id);
            block.load_services(&bundle, None);
            let reference = world.blocks.declare(block, BlockClass::OreBlock);
            world.environment.definitions.insert(
                reference.object_id(),
                Definition::new(reference, EnvironmentBlock::OreBlock(ore)),
            );
        }
        world.refresh_ore_names(Some(&bundle));
        assert_eq!(world.blocks[1].localized_name, "铜");
        assert_eq!(world.blocks[2].localized_name, "Crystal （墙）");
    }
}
