// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/DuctJunction.java
// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowDuct.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
use super::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState};
use crate::world::draw::sprite as draw_texture;
use crate::{
    ContentId,
    arc::{graphics::Color, math::Vec2},
    core::World,
    graphics::{
        BlockRenderer, DrawList, Layer,
        draw::{BlendMode, RegionSource, TextureRegion},
    },
    world::{Building, TILE_SIZE},
};

/// Vars.itemSize, in world units.
pub(super) const ITEM_SIZE: f32 = 5.0;

pub(crate) fn sprite(
    regions: &impl RegionSource,
    draw: &mut DrawList,
    name: &str,
    x: f32,
    y: f32,
    rotation: f32,
) {
    let region = regions.region(name);
    draw.sprite(
        &region.name,
        x,
        y,
        region.width * region.scale,
        region.height * region.scale,
        rotation,
    );
}
pub(crate) fn item_icon(
    world: &World,
    item: ContentId,
    regions: &impl RegionSource,
) -> TextureRegion {
    let content = &world.items[item as usize].unlockable;
    if let Some(icon) = &content.full_icon {
        return icon.clone();
    }
    let candidates = content.full_icon_candidates();
    let name = candidates[..5]
        .iter()
        .find(|name| regions.has_region(name))
        .unwrap_or(&candidates[5]);
    regions.region(name)
}
/// Crops use the same top/bottom half pixel selection as Autotiler.sliced.
pub(crate) fn sliced(
    draw: &mut DrawList,
    region: &TextureRegion,
    x: f32,
    y: f32,
    rotation: f32,
    bottom: bool,
) {
    let width = (region.width as i32 / 2) as f32;
    draw.sprite_slice(
        &region.name,
        [
            if bottom { region.width } else { 0.0 },
            0.0,
            width,
            region.height,
        ],
        [x, y],
        [width * region.scale, region.height * region.scale],
        rotation,
    );
}
impl LogisticsRuntime {
    /// Campaign blocks and cores override Building.drawLight independently of draw.
    pub fn draw_campaign_light(world: &World, building: &Building, draw: &mut DrawList) -> bool {
        let Some(definition) = world.logistics.definition(&building.block) else {
            return false;
        };
        let block = world.resolve_block(&building.block);
        match &*definition {
            LogisticsBlock::Core(_) => {
                super::super::storage::CoreBuild::draw_light(block, building, world.time, draw);
                true
            }
            LogisticsBlock::LandingPad(_) => {
                let LogisticsState::LandingPad(state) =
                    world.logistics.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!();
                };
                state.draw_light(block, building, draw);
                true
            }
            LogisticsBlock::Accelerator(_) => {
                let LogisticsState::Accelerator(state) =
                    world.logistics.states.get_ref(&building.reference).unwrap()
                else {
                    unreachable!();
                };
                state.draw_light(block, building, draw);
                true
            }
            _ => false,
        }
    }

    pub(crate) fn draw_distribution(
        world: &World,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        let Some(definition) = world.logistics.definition(&building.block) else {
            return false;
        };
        let state = world
            .logistics
            .states
            .get_ref(&building.object_ref())
            .unwrap();
        draw.z = Layer::BLOCK;
        Self::draw_distribution_state(
            world,
            building,
            &definition,
            state,
            regions,
            draw,
            super::payload_render::PayloadDrawPhase::Complete,
        )
    }
    pub(crate) fn draw_distribution_state(
        world: &World,
        building: &Building,
        definition: &LogisticsBlock,
        state: &LogisticsState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        phase: super::payload_render::PayloadDrawPhase,
    ) -> bool {
        let block = world.resolve_block(&building.block);
        let rotation = building.rotation;
        match (definition, state) {
            (LogisticsBlock::MassDriver(config), LogisticsState::MassDriver(state)) => {
                draw.z = Layer::BLOCK;
                state.draw(config, block, building, regions, draw);
                true
            }
            (LogisticsBlock::StackConveyor(config), LogisticsState::StackConveyor(state)) => {
                if phase.cached() && block.draw_cached {
                    draw.z = block.building_cache_layer.layer();
                    state.draw_cached(world, building, regions, draw);
                }
                if phase.dynamic() && block.draw_dynamic {
                    state.draw(config, world, building, regions, draw);
                }
                true
            }
            (LogisticsBlock::LaunchPad(config), LogisticsState::LaunchPad(state)) => {
                state.draw(
                    config,
                    block,
                    building,
                    &world.liquids,
                    world.time,
                    regions,
                    draw,
                );
                true
            }
            (LogisticsBlock::Unloader(_), LogisticsState::Unloader(state)) => {
                draw.z = Layer::BLOCK;
                BlockRenderer::draw_building_default(building, block, regions, draw);
                draw.color = state
                    .sort_item
                    .map_or(Color::CLEAR, |item| world.items[item as usize].color);
                let center = format!("{}-center", block.name);
                sprite(
                    regions,
                    draw,
                    if regions.has_region(&center) {
                        &center
                    } else {
                        "unloader-center"
                    },
                    building.x,
                    building.y,
                    0.0,
                );
                draw.color = Color::WHITE;
                true
            }
            (
                LogisticsBlock::DirectionalUnloader(_),
                LogisticsState::DirectionalUnloader(state),
            ) => {
                draw.z = Layer::BLOCK;
                draw_texture(
                    draw,
                    &block.base_region(regions),
                    building.x,
                    building.y,
                    0.0,
                );
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    building.x,
                    building.y,
                    rotation as f32 * 90.0,
                );
                if let Some(item) = state.unload_item {
                    draw.color = world.items[item as usize].color;
                    let center = format!("{}-center", block.name);
                    sprite(
                        regions,
                        draw,
                        if regions.has_region(&center) {
                            &center
                        } else {
                            "unloader-center"
                        },
                        building.x,
                        building.y,
                        0.0,
                    );
                    draw.color = Color::WHITE;
                } else {
                    sprite(
                        regions,
                        draw,
                        &format!("{}-arrow", block.name),
                        building.x,
                        building.y,
                        rotation as f32 * 90.0,
                    );
                }
                true
            }
            (
                LogisticsBlock::Conveyor(config) | LogisticsBlock::ArmoredConveyor(config),
                LogisticsState::Conveyor(state),
            ) => {
                let frame = state.animation_frame(
                    config,
                    world,
                    building.tile,
                    world.time,
                    world.logistics.editor,
                );
                draw.z = Layer::BLOCK_UNDER;
                for i in 0..4 {
                    if state.blending & (1 << i) != 0 {
                        let dir = rotation - i;
                        let [dx, dy] = crate::world::blocks::autotiler::direction(dir);
                        let region = regions.region(&format!("{}-0-{}", block.name, frame));
                        sliced(
                            draw,
                            &region,
                            building.x + dx as f32 * TILE_SIZE * 0.75,
                            building.y + dy as f32 * TILE_SIZE * 0.75,
                            if i == 0 {
                                rotation as f32 * 90.0
                            } else {
                                dir as f32 * 90.0
                            },
                            i != 0,
                        );
                    }
                }
                draw.z = Layer::BLOCK - 0.2;
                draw.sprite(
                    format!("{}-{}-{}", block.name, state.blend_bits, frame),
                    building.x,
                    building.y,
                    TILE_SIZE * state.blend_scale_x as f32,
                    TILE_SIZE * state.blend_scale_y as f32,
                    rotation as f32 * 90.0,
                );
                let angle = rotation as f32 * 90.0;
                let mut along = Vec2::ZERO;
                along.trns_xy(angle, TILE_SIZE, 0.0);
                draw.z = Layer::BLOCK - 0.1;
                for i in 0..state.len {
                    if state.ids[i] < 0 {
                        continue;
                    }
                    let mut offset = Vec2::ZERO;
                    offset.trns_xy(angle, -TILE_SIZE / 2.0, state.xs[i] * TILE_SIZE / 2.0);
                    let ix = building.x + along.x * state.ys[i] + offset.x;
                    let iy = building.y + along.y * state.ys[i] + offset.y;
                    draw.z = Layer::BLOCK - 0.1
                        + (ix / world.unit_width() + iy / world.unit_height()) * 0.01;
                    let icon = item_icon(world, state.ids[i], regions);
                    draw.sprite(icon.name, ix, iy, ITEM_SIZE, ITEM_SIZE, 0.0);
                }
                true
            }
            (LogisticsBlock::Duct(config), LogisticsState::Duct(state)) => {
                for under in [true, false] {
                    // CacheBatch records the entire bottom pass at its chunk layer.
                    let layer = if under {
                        if !(phase.cached() && block.draw_cached) {
                            continue;
                        }
                        block.building_cache_layer.layer()
                    } else {
                        if !(phase.dynamic() && block.draw_dynamic) {
                            continue;
                        }
                        Layer::BLOCK_UNDER + 0.2
                    };
                    draw.z = layer;
                    for i in 0..4 {
                        if state.blending & (1 << i) != 0 {
                            let dir = rotation - i;
                            let [dx, dy] = crate::world::blocks::autotiler::direction(dir);
                            let name = duct_region(block.name.as_str(), 0, under, regions);
                            let region = regions.region(&name);
                            sliced(
                                draw,
                                &region,
                                building.x + dx as f32 * TILE_SIZE * 0.75,
                                building.y + dy as f32 * TILE_SIZE * 0.75,
                                if i == 0 {
                                    rotation as f32 * 90.0
                                } else {
                                    dir as f32 * 90.0
                                },
                                i != 0,
                            );
                        }
                    }
                    if !under {
                        if let Some(item) = state.current {
                            draw.z = Layer::BLOCK_UNDER + 0.1;
                            let offset = state.item_offset(config, rotation, TILE_SIZE);
                            let icon = item_icon(world, item, regions);
                            draw.sprite(
                                icon.name,
                                building.x + offset[0],
                                building.y + offset[1],
                                ITEM_SIZE,
                                ITEM_SIZE,
                                0.0,
                            );
                        }
                    }
                    draw.scale = [state.x_scale as f32, state.y_scale as f32];
                    draw.z = layer;
                    let name = duct_region(&block.name, state.blend_bits, under, regions);
                    sprite(
                        regions,
                        draw,
                        &name,
                        building.x,
                        building.y,
                        rotation as f32 * 90.0,
                    );
                    draw.reset();
                    if under {
                        let cap = format!("{}-cap", block.name);
                        if regions.has_region(&cap) {
                            if state.capped {
                                sprite(
                                    regions,
                                    draw,
                                    &cap,
                                    building.x,
                                    building.y,
                                    rotation as f32 * 90.0,
                                );
                            }
                            if state.back_capped {
                                sprite(
                                    regions,
                                    draw,
                                    &cap,
                                    building.x,
                                    building.y,
                                    rotation as f32 * 90.0 + 180.0,
                                );
                            }
                        }
                    }
                }
                true
            }
            (LogisticsBlock::DuctJunction(config), LogisticsState::DuctJunction(state)) => {
                draw.z = Layer::BLOCK_UNDER;
                sprite(
                    regions,
                    draw,
                    &format!("{}-bottom", block.name),
                    building.x,
                    building.y,
                    0.0,
                );
                draw.z = Layer::BLOCK_UNDER + 0.1;
                for i in 0..4 {
                    if let Some(item) = state.item_data[i] {
                        let offset = state.item_offset(config, i, TILE_SIZE);
                        let icon = item_icon(world, item, regions);
                        draw.sprite(
                            icon.name,
                            building.x + offset[0],
                            building.y + offset[1],
                            ITEM_SIZE,
                            ITEM_SIZE,
                            0.0,
                        );
                    }
                }
                draw.color = config.transparent_color;
                sprite(
                    regions,
                    draw,
                    &format!("{}-bottom", block.name),
                    building.x,
                    building.y,
                    0.0,
                );
                draw.color = Color::WHITE;
                draw.z = Layer::BLOCK_UNDER + 0.2;
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    building.x,
                    building.y,
                    0.0,
                );
                true
            }
            (LogisticsBlock::DuctRouter(_), LogisticsState::DuctRouter(state)) => {
                draw.z = Layer::BLOCK;
                draw_texture(
                    draw,
                    &block.base_region(regions),
                    building.x,
                    building.y,
                    0.0,
                );
                if let Some(item) = state.sort_item {
                    draw.color = world.items[item as usize].color;
                    sprite(regions, draw, "center", building.x, building.y, 0.0);
                    draw.color = Color::WHITE;
                } else {
                    sprite(
                        regions,
                        draw,
                        &format!("{}-top", block.name),
                        building.x,
                        building.y,
                        rotation as f32 * 90.0,
                    );
                }
                true
            }
            (LogisticsBlock::StackRouter(config), LogisticsState::StackRouter(state)) => {
                // drawCached invokes the DuctRouter parent; the dynamic layer
                // adds only the power glow. Both feed the same sorted DrawList.
                if phase.cached() {
                    draw.z = Layer::BLOCK;
                    draw_texture(
                        draw,
                        &block.base_region(regions),
                        building.x,
                        building.y,
                        0.0,
                    );
                    if let Some(item) = state.router.sort_item {
                        draw.color = world.items[item as usize].color;
                        sprite(regions, draw, "center", building.x, building.y, 0.0);
                        draw.color = Color::WHITE;
                    } else {
                        sprite(
                            regions,
                            draw,
                            &format!("{}-top", block.name),
                            building.x,
                            building.y,
                            rotation as f32 * 90.0,
                        );
                    }
                }
                if !phase.dynamic() {
                    return true;
                }
                let requested = format!("{}-glow", block.name);
                let glow = if regions.has_region(&requested) {
                    requested.as_str()
                } else {
                    "arrow-glow"
                };
                if regions.has_region(glow) {
                    if let Some(power) = &building.power {
                        if power.status > 0.0 {
                            draw.z = Layer::BLOCK_ADDITIVE;
                            draw.color = config.glow_color;
                            draw.color.a = config.glow_alpha * power.status;
                            draw.blend = BlendMode::Additive;
                            sprite(
                                regions,
                                draw,
                                glow,
                                building.x,
                                building.y,
                                rotation as f32 * 90.0,
                            );
                            draw.blend = BlendMode::Normal;
                            draw.color = Color::WHITE;
                        }
                    }
                }
                true
            }
            (LogisticsBlock::OverflowDuct(_), LogisticsState::OverflowDuct(_)) => {
                draw.z = Layer::BLOCK;
                draw_texture(
                    draw,
                    &block.base_region(regions),
                    building.x,
                    building.y,
                    0.0,
                );
                sprite(
                    regions,
                    draw,
                    &format!("{}-top", block.name),
                    building.x,
                    building.y,
                    rotation as f32 * 90.0,
                );
                true
            }
            (LogisticsBlock::ItemSource(_), LogisticsState::ItemSource(state)) => {
                draw.z = Layer::BLOCK;
                state.draw_underlay(building, &world.items, regions, draw);
                BlockRenderer::draw_building_default(building, block, regions, draw);
                true
            }
            (LogisticsBlock::Sorter(_), LogisticsState::Sorter(state)) => {
                draw.z = Layer::BLOCK;
                if let Some(item) = state.sort_item {
                    draw.color = world.items[item as usize].color;
                    let r = TILE_SIZE / 2.0 - 0.00001;
                    draw.rect(building.x - r, building.y - r, r * 2.0, r * 2.0);
                    draw.color = Color::WHITE;
                } else {
                    let cross = format!("{}-cross", block.name);
                    sprite(
                        regions,
                        draw,
                        if regions.has_region(&cross) {
                            &cross
                        } else {
                            "cross-full"
                        },
                        building.x,
                        building.y,
                        0.0,
                    );
                }
                BlockRenderer::draw_building_default(building, block, regions, draw);
                true
            }
            _ => false,
        }
    }
    pub fn generated_icons(
        world: &World,
        reference: &crate::ctype::ContentRef,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let config = world.logistics.definition(reference)?;
        let block = world.resolve_block(reference);
        let base = || block.base_region(regions);
        let part = |suffix: &str| regions.region(&format!("{}-{suffix}", block.name));
        Some(match &*config {
            LogisticsBlock::MassDriver(_) => vec![part("base"), base()],
            LogisticsBlock::StackConveyor(_) => vec![part("0")],
            LogisticsBlock::LaunchPad(_) => {
                let preview = format!("{}-preview", block.name);
                vec![regions.region(if regions.has_region(&preview) {
                    &preview
                } else {
                    &block.name
                })]
            }
            LogisticsBlock::DirectionBridge(_) | LogisticsBlock::DuctBridge(_) => {
                vec![base(), part("dir")]
            }
            LogisticsBlock::DirectionLiquidBridge(_) => vec![part("bottom"), base(), part("dir")],
            LogisticsBlock::DirectionalUnloader(_) => vec![base(), part("top"), part("arrow")],
            LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => vec![part("0-0")],
            LogisticsBlock::Duct(_) => vec![regions.region("duct-bottom"), part("top-0")],
            LogisticsBlock::DuctRouter(_)
            | LogisticsBlock::StackRouter(_)
            | LogisticsBlock::OverflowDuct(_) => vec![base(), part("top")],
            LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_) => {
                vec![regions.region("conduit-bottom"), part("top-0")]
            }
            LogisticsBlock::LiquidBlock => vec![part("bottom"), part("top")],
            LogisticsBlock::LiquidJunction => vec![base()],
            LogisticsBlock::LiquidRouter(_) => vec![part("bottom"), base()],
            LogisticsBlock::LiquidSource(_)
            | LogisticsBlock::Sorter(_)
            | LogisticsBlock::ItemSource(_) => {
                vec![regions.region("source-bottom"), base()]
            }
            LogisticsBlock::Battery(config) => {
                config.drawer.as_ref().unwrap().final_icons(block, regions)
            }
            _ => config.power_generator()?.drawer.final_icons(block, regions),
        })
    }
}
fn duct_region(name: &str, bits: i32, under: bool, regions: &impl RegionSource) -> String {
    let requested = format!("{}-{}-{}", name, if under { "bottom" } else { "top" }, bits);
    if under && !regions.has_region(&requested) {
        format!("duct-bottom-{bits}")
    } else {
        requested
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graphics::Primitive,
        type_::Item,
        world::{Block, BlockClass, BlockStore, blocks::distribution::DuctBuild},
    };

    struct Regions;
    impl RegionSource for Regions {
        fn region(&self, name: &str) -> TextureRegion {
            TextureRegion::new(name, 32.0, 32.0)
        }
        fn has_region(&self, name: &str) -> bool {
            matches!(name, "duct-bottom-0" | "duct-top-0" | "copper")
        }
        fn is_found(&self, region: &TextureRegion) -> bool {
            self.has_region(&region.name)
        }
    }

    #[test]
    fn duct_cargo_draws_above_the_cached_bottom_and_below_the_cover() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let duct = blocks.declare(Block::new(1, "duct"), BlockClass::Duct);
        let mut world = World::new(blocks, 1, 0);
        let mut item = Item::new(0, "copper", Color::WHITE);
        item.unlockable.full_icon = Some(Regions.region("copper"));
        world.items.push(item);
        let config = LogisticsBlock::Duct(Default::default());
        config.apply(world.blocks.resolve_mut(&duct));
        let building = Building::new(world.resolve_block(&duct), 1, (1, 0), 0);
        let state = LogisticsState::Duct(DuctBuild {
            current: Some(0),
            progress: -1.0,
            received_direction: 2,
            x_scale: 1,
            y_scale: 1,
            ..Default::default()
        });
        let mut draw = DrawList::new();
        LogisticsRuntime::draw_distribution_state(
            &world,
            &building,
            &config,
            &state,
            &Regions,
            &mut draw,
            crate::world::blocks::distribution::payload_render::PayloadDrawPhase::Complete,
        );
        let [bottom, cargo, cover] = draw.commands.as_slice() else {
            unreachable!()
        };
        assert!(bottom.z < cargo.z && cargo.z < cover.z);
        assert!(matches!(
            &cargo.primitive,
            Primitive::Sprite { region, center, size, .. }
                if region == "copper" && *center == [-4.0, 0.0] && *size == [5.0, 5.0]
        ));
    }
}
