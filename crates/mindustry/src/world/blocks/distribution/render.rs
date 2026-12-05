// Source: core/src/mindustry/world/blocks/distribution/Conveyor.java
// Source: core/src/mindustry/world/blocks/distribution/Duct.java
// Source: core/src/mindustry/world/blocks/distribution/DuctJunction.java
// Source: core/src/mindustry/world/blocks/distribution/DuctRouter.java
// Source: core/src/mindustry/world/blocks/distribution/OverflowDuct.java
// Source: core/src/mindustry/world/blocks/distribution/Sorter.java
use super::runtime::{LogisticsBlock, LogisticsRuntime, LogisticsState};
use crate::{
    ContentId,
    arc::{graphics::Color, math::Mathf},
    core::World,
    graphics::{
        DrawList, Layer,
        draw::{BlendMode, RegionSource, TextureRegion},
    },
    world::{Building, TILE_SIZE},
};

// Source: core/src/mindustry/Vars.java itemSize, in world units.
const ITEM_DRAW_SIZE: f32 = 5.0;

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
    let width = region.width / 2.0;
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
    /// Campaign subclasses override Building.drawLight independently of draw.
    pub fn draw_campaign_light(world: &World, building: &Building, draw: &mut DrawList) -> bool {
        let Some(definition) = world.logistics.definition(&building.block) else {
            return false;
        };
        let block = world.resolve_block(&building.block);
        match &*definition {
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
        let state = world.logistics.states.get_ref(&building.object_ref()).unwrap();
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
                if phase.cached() {
                    state.draw_cached(world, building, regions, draw);
                }
                if phase.dynamic() {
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                for i in 0..state.len {
                    if state.ids[i] < 0 {
                        continue;
                    }
                    let angle = rotation as f32 * 90.0;
                    let cos = Mathf::cos_deg(angle);
                    let sin = Mathf::sin_deg(angle);
                    let ix = building.x + cos * TILE_SIZE * state.ys[i]
                        - cos * TILE_SIZE / 2.0
                        - sin * state.xs[i] * TILE_SIZE / 2.0;
                    let iy = building.y + sin * TILE_SIZE * state.ys[i] - sin * TILE_SIZE / 2.0
                        + cos * state.xs[i] * TILE_SIZE / 2.0;
                    draw.z = Layer::BLOCK - 0.1
                        + (ix / world.unit_width() + iy / world.unit_height()) * 0.01;
                    let icon = item_icon(world, state.ids[i], regions);
                    draw.sprite(icon.name, ix, iy, ITEM_DRAW_SIZE, ITEM_DRAW_SIZE, 0.0);
                }
                true
            }
            (LogisticsBlock::Duct(config), LogisticsState::Duct(state)) => {
                for under in [true, false] {
                    if (under && !phase.cached()) || (!under && !phase.dynamic()) {
                        continue;
                    }
                    draw.z = Layer::BLOCK_UNDER + 0.2;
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
                                ITEM_DRAW_SIZE,
                                ITEM_DRAW_SIZE,
                                0.0,
                            );
                        }
                    }
                    draw.scale = [state.x_scale as f32, state.y_scale as f32];
                    draw.z = Layer::BLOCK_UNDER + 0.2;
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
                            ITEM_DRAW_SIZE,
                            ITEM_DRAW_SIZE,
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                    sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
                sprite(regions, draw, &block.name, building.x, building.y, 0.0);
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
        let names = match &*config {
            LogisticsBlock::MassDriver(_) => {
                vec![format!("{}-base", block.name), block.name.clone()]
            }
            LogisticsBlock::StackConveyor(_) => vec![format!("{}-0", block.name)],
            LogisticsBlock::LaunchPad(_) => {
                let preview = format!("{}-preview", block.name);
                vec![if regions.has_region(&preview) {
                    preview
                } else {
                    block.name.clone()
                }]
            }
            LogisticsBlock::DuctBridge(_) => {
                vec![block.name.clone(), format!("{}-dir", block.name)]
            }
            LogisticsBlock::DirectionLiquidBridge(_) => vec![
                format!("{}-bottom", block.name),
                block.name.clone(),
                format!("{}-dir", block.name),
            ],
            LogisticsBlock::DirectionalUnloader(_) => vec![
                block.name.clone(),
                format!("{}-top", block.name),
                format!("{}-arrow", block.name),
            ],
            LogisticsBlock::Conveyor(_) | LogisticsBlock::ArmoredConveyor(_) => {
                vec![format!("{}-0-0", block.name)]
            }
            LogisticsBlock::Duct(_) => vec!["duct-bottom".into(), format!("{}-top-0", block.name)],
            LogisticsBlock::DuctRouter(_)
            | LogisticsBlock::StackRouter(_)
            | LogisticsBlock::OverflowDuct(_) => {
                vec![block.name.clone(), format!("{}-top", block.name)]
            }
            LogisticsBlock::Conduit(_) | LogisticsBlock::ArmoredConduit(_) => {
                vec!["conduit-bottom".into(), format!("{}-top-0", block.name)]
            }
            LogisticsBlock::LiquidBlock => {
                vec![format!("{}-bottom", block.name), format!("{}-top", block.name)]
            }
            LogisticsBlock::LiquidRouter(_) => {
                vec![format!("{}-bottom", block.name), block.name.clone()]
            }
            LogisticsBlock::LiquidSource(_) => vec!["source-bottom".into(), block.name.clone()],
            LogisticsBlock::Sorter(_) | LogisticsBlock::ItemSource(_) => vec!["source-bottom".into(), block.name.clone()],
            LogisticsBlock::Battery(config) => {
                return Some(config.drawer.as_ref().unwrap().final_icons(block, regions));
            }
            LogisticsBlock::SolarGenerator(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::ThermalGenerator(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::ConsumeGenerator(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::HeaterGenerator(config) => {
                return Some(config.consumer.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::NuclearReactor(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::ImpactReactor(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            LogisticsBlock::VariableReactor(config) => {
                return Some(config.generator.drawer.final_icons(block, regions));
            }
            _ => return None,
        };
        Some(names.iter().map(|name| regions.region(name)).collect())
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
