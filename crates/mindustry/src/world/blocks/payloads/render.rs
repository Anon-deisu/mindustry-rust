// Source: core/src/mindustry/world/blocks/payloads/PayloadBlock.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadConveyor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/BlockProducer.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadLoader.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadVoid.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/units/UnitAssembler.java
// Source: core/src/mindustry/world/blocks/units/UnitAssemblerModule.java
use super::{
    Payload, PayloadBlock, PayloadBlockState, PayloadContent, PayloadDefinition, PayloadRuntime,
    PayloadState,
};
use crate::{
    ContentId,
    arc::{
        graphics::Color,
        math::{Interp, Mathf, Rect, Vec2, geom::Intersector},
    },
    core::World,
    ctype::{ContentRef, ModOrigin},
    game::Team,
    graphics::{
        block_renderer::BlockRenderer,
        draw::{DrawList, RegionSource, TextureRegion},
        drawf::Drawf,
        layer::Layer,
        pal::Pal,
    },
    world::{Block, Building, TILE_SIZE, draw::sprite},
};

/// The payload model owns the real carried Building/Unit. A draw transform
/// supplies PayloadBlockBuild.updatePayload's position without making a second
/// live entity or inserting a visual-only object into World.
#[derive(Clone, Copy, Debug)]
pub struct PayloadTransform {
    pub x: f32,
    pub y: f32,
    pub rotation: f32,
}
pub trait PayloadDraw {
    fn draw_payload(
        &mut self,
        payload: &mut Payload,
        transform: PayloadTransform,
        draw: &mut DrawList,
    );
    fn payload_icon(&mut self, payload: &Payload) -> TextureRegion;
    fn draw_payload_shadow(
        &mut self,
        payload: &Payload,
        transform: PayloadTransform,
        alpha: f32,
        draw: &mut DrawList,
    );
    fn generated_icons(&mut self, block: &ContentRef) -> Vec<TextureRegion>;
    fn unit_full_icon(&mut self, unit: ContentId) -> TextureRegion;
    fn animate_shields(&self) -> bool;
}

impl PayloadRuntime {
    pub(crate) fn draw_select(
        &self,
        world: &World,
        units: &crate::entities::UnitWorld,
        building: &Building,
        regions: &impl RegionSource,
        draw: &mut DrawList,
    ) -> bool {
        use crate::world::blocks::units::{UnitDefinition, UnitState};
        let Some(handle) = self.definitions.get(&building.block.object_id()) else {
            return false;
        };
        let block = world.resolve_block(&building.block);
        let state = super::update::payload_state(world, units, &building.reference, None);
        let highlight = |draw: &mut DrawList, reference: &crate::world::BuildingRef| {
            let linked = world.resolve_building_ref(units, reference, None);
            let tile = world.resolve_tile(linked.tile_ref());
            let block = world.resolve_block(&tile.block);
            Drawf::selected(
                draw, tile.x as i32, tile.y as i32, block.size, block.offset,
                Pal::ACCENT, &regions.region("block-select"),
            );
        };
        match (&*handle.borrow(), state) {
            (PayloadDefinition::Router(_), PayloadState::Router(state)) => {
                let content = match &state.sorted {
                    Some(PayloadContent::Block(reference)) => Some(&world.resolve_block(reference).content),
                    Some(PayloadContent::Unit(id)) => Some(&units.unit_type(*id).unlockable),
                    _ => None,
                };
                building.draw_item_selection(block, content, draw);
            }
            (PayloadDefinition::Constructor(_), PayloadState::Producer(state)) => {
                if let Some(recipe) = &state.recipe {
                    let icon = world.resolve_block(recipe).ui_icon.as_ref().unwrap();
                    let offset = block.size as f32 * TILE_SIZE / 2.0;
                    let (x, y) = (building.x - offset, building.y + offset);
                    // Constructor fixes the dimensions even for non-square mod icons.
                    let size = 24.0 / 4.0;
                    draw.mix = Color::DARK_GRAY;
                    draw.sprite(&icon.name, x - 0.7, y - 1.0, size, size, 0.0);
                    draw.reset();
                    draw.sprite(&icon.name, x, y, size, size, 0.0);
                }
            }
            (
                PayloadDefinition::Units(UnitDefinition::Factory(factory)),
                PayloadState::Units(UnitState::Factory(state)),
            ) => {
                if factory.plans.len() > 1 {
                    let plan = factory.plans.get(state.current_plan as usize);
                    building.draw_item_selection(
                        block, plan.map(|plan| &units.unit_type(plan.unit).unlockable), draw,
                    );
                }
            }
            (
                PayloadDefinition::Units(UnitDefinition::Assembler(assembler)),
                PayloadState::Units(UnitState::Assembler(state)),
            ) => {
                for module in &state.modules {
                    highlight(draw, module);
                }
                let rect = assembler.get_rect(block, building.x, building.y, building.rotation);
                let mut color = Pal::ACCENT;
                color.lerp(Pal::REMOVE, state.invalid_warmup);
                Drawf::dash_rect(draw, color, rect.x, rect.y, rect.width, rect.height);
            }
            (
                PayloadDefinition::Units(UnitDefinition::AssemblerModule(_)),
                PayloadState::Units(UnitState::AssemblerModule(state)),
            ) => {
                if let Some(link) = &state.link {
                    highlight(draw, link);
                }
            }
            _ => return false,
        }
        true
    }

    pub fn generated_icons(
        &self,
        block: &Block,
        regions: &impl RegionSource,
    ) -> Option<Vec<TextureRegion>> {
        let guard = self
            .definitions
            .get(&block.reference().object_id())?
            .borrow();
        let definition = &*guard;
        Some(match definition {
            PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_) => {
                vec![regions.region(&format!("{}-icon", block.name))]
            }
            PayloadDefinition::Void(config) => {
                vec![
                    regions.region(&block.name),
                    factory_region(&config.payload, block, "-top", regions),
                ]
            }
            PayloadDefinition::Constructor(config) => {
                producer_icons(&config.producer.payload, block, regions)
            }
            PayloadDefinition::SingleBlockProducer(config) => {
                producer_icons(&config.producer.payload, block, regions)
            }
            PayloadDefinition::Loader(config) => loader_icons(&config.payload, block, regions),
            PayloadDefinition::Unloader(config) => {
                loader_icons(&config.loader.payload, block, regions)
            }
            PayloadDefinition::Units(config) => config.generated_icons(block, regions),
            PayloadDefinition::Extra(config) => config.icons(block, regions),
            PayloadDefinition::Block(_) => base_icons(block, regions),
        })
    }
    pub fn draw(
        &self,
        world: &World,
        building: &Building,
        state: &mut PayloadState,
        units: &crate::entities::unit_world::UnitWorld,
        game: &crate::game::GameState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        payload_draw: &mut impl PayloadDraw,
        delta: f32,
    ) -> bool {
        let Some(handle) = self.definitions.get(&building.block.object_id()) else {
            return false;
        };
        let definition = handle.borrow();
        self.draw_state(
            world,
            building,
            &definition,
            state,
            units,
            game,
            regions,
            draw,
            payload_draw,
            delta,
        );
        true
    }
    /// Explicit state entry point also serves buildings inside another payload.
    pub fn draw_state(
        &self,
        world: &World,
        building: &Building,
        definition: &PayloadDefinition,
        state: &mut PayloadState,
        units: &crate::entities::unit_world::UnitWorld,
        game: &crate::game::GameState,
        regions: &impl RegionSource,
        draw: &mut DrawList,
        payload_draw: &mut impl PayloadDraw,
        delta: f32,
    ) {
        let block = world.resolve_block(&building.block);
        let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
        let region = regions.region(&block.name);
        match (definition, state) {
            (PayloadDefinition::Extra(config), PayloadState::Extra(state)) => {
                config.draw(state, world, building, regions, draw, payload_draw, delta)
            }
            (PayloadDefinition::Units(config), PayloadState::Units(state)) => config.draw(
                state,
                world,
                building,
                units,
                game,
                regions,
                draw,
                payload_draw,
            ),
            (PayloadDefinition::Block(_), PayloadState::Block(state)) => {
                draw_base(building, block, regions, draw);
                state.draw_team_top();
            }
            (PayloadDefinition::Conveyor(config), PayloadState::Conveyor(state)) => {
                draw_base(building, block, regions, draw);
                BlockRenderer::draw_team_top(building, block, regions, draw);
                let fraction = state.fract(config);
                draw.mix = Team::get(building.team as i32).color;
                draw.mix.a = Mathf::max((0.8 - (fraction - 0.5).abs() * 2.0) / 0.8, 0.0);
                let top = regions.region(&format!("{}-top", block.name));
                let size = block.size as f32 * TILE_SIZE;
                let tile = world.resolve_tile(building.tile_ref());
                let tile_block = world.resolve_block(&tile.block);
                let mut bounds = Rect::default();
                bounds.set_centered_square(
                    tile.drawx(tile_block),
                    tile.drawy(tile_block),
                    tile_block.size as f32 * TILE_SIZE,
                );
                let next = clip_region(bounds, size * fraction, &top);
                let previous = clip_region(bounds, size * (fraction - 1.0), &top);
                slice(draw, &top, next, x, y, size, 1.0, rotation);
                slice(draw, &top, previous, x, y, size, -1.0, rotation);
                let blends = |direction| {
                    if direction == building.rotation {
                        !state.blocked || state.next.is_some()
                    } else {
                        blends(world, building, block, direction)
                    }
                };
                for direction in 0..4 {
                    if blends(direction) && direction != building.rotation {
                        draw.color.a = 1.0 - Interp::POW5_IN.apply(fraction);
                        slice(
                            draw,
                            &top,
                            previous,
                            x,
                            y,
                            size,
                            -1.0,
                            (direction * 90 + 180) as f32,
                        );
                    }
                }
                draw.reset();
                let edge = regions.region(&format!("{}-edge", block.name));
                for direction in 0..4 {
                    if !blends(direction) {
                        sprite(draw, &edge, x, y, direction as f32 * 90.0);
                    }
                }
                draw.z = Layer::BLOCK_OVER;
                if let Some(payload) = &mut state.item {
                    draw_existing_payload(payload, draw, payload_draw);
                }
            }
            (PayloadDefinition::Router(config), PayloadState::Router(state)) => {
                sprite(draw, &region, x, y, 0.0);
                let fraction = state.conveyor.fract(&config.conveyor);
                draw.mix = Team::get(building.team as i32).color;
                draw.mix.a = Mathf::max((0.8 - (fraction - 0.5).abs() * 2.0) / 0.8, 0.0);
                sprite(
                    draw,
                    &regions.region(&format!("{}-top", block.name)),
                    x,
                    y,
                    state.smooth_rot,
                );
                draw.reset();
                sprite(
                    draw,
                    &regions.region(&format!("{}-over", block.name)),
                    x,
                    y,
                    0.0,
                );
                draw.z = Layer::BLOCK_OVER;
                if let Some(payload) = &mut state.conveyor.item {
                    draw_existing_payload(payload, draw, payload_draw);
                }
            }
            (PayloadDefinition::Void(config), PayloadState::Void(state)) => {
                sprite(draw, &region, x, y, 0.0);
                for direction in 0..4 {
                    if blends(world, building, block, direction) {
                        sprite(
                            draw,
                            &factory_region(&config.payload, block, "-in", regions),
                            x,
                            y,
                            (direction * 90 - 180) as f32,
                        );
                    }
                }
                sprite(
                    draw,
                    &factory_region(&config.payload, block, "-top", regions),
                    x,
                    y,
                    0.0,
                );
                draw.z = Layer::BLOCK_OVER;
                draw_block_payload(building, state, draw, payload_draw);
            }
            (PayloadDefinition::Constructor(_), PayloadState::Producer(state))
            | (PayloadDefinition::SingleBlockProducer(_), PayloadState::Producer(state)) => {
                let (config, recipe) = match definition {
                    PayloadDefinition::Constructor(config) => {
                        (&config.producer.payload, state.recipe.as_ref())
                    }
                    PayloadDefinition::SingleBlockProducer(config) => {
                        (&config.producer.payload, Some(&config.result))
                    }
                    _ => unreachable!(),
                };
                sprite(draw, &region, x, y, 0.0);
                sprite(
                    draw,
                    &factory_region(config, block, "-out", regions),
                    x,
                    y,
                    rotation,
                );
                if let Some(recipe_ref) = recipe {
                    let recipe = world.resolve_block(recipe_ref);
                    let progress = state.progress / recipe.build_time;
                    Drawf::shadow(draw, x, y, recipe.size as f32 * TILE_SIZE * 2.0, progress);
                    draw.z = Layer::BLOCK_BUILDING;
                    draw.color = Pal::ACCENT;
                    for icon in payload_draw.generated_icons(recipe_ref) {
                        draw.block_build(
                            &icon.name,
                            [x, y],
                            [icon.width * icon.scale, icon.height * icon.scale],
                            if recipe.rotate { rotation } else { 0.0 },
                            progress,
                            state.time,
                            1.0,
                        );
                    }
                    draw.color = Color::WHITE;
                    draw.z = Layer::BLOCK_BUILDING + 1.0;
                    draw.color = Pal::ACCENT;
                    draw.color.a = state.heat;
                    let line_x = x + Mathf::sin_scaled(
                        state.time,
                        10.0,
                        TILE_SIZE / 2.0 * recipe.size as f32 + 1.0,
                    );
                    let half = (recipe.size as f32 * TILE_SIZE + 1.0) / 2.0;
                    draw.line([line_x, y - half], [line_x, y + half]);
                    draw.reset();
                }
                draw_block_payload(building, &mut state.payload, draw, payload_draw);
                draw.z = Layer::BLOCK_BUILDING + 1.1;
                sprite(
                    draw,
                    &factory_region(config, block, "-top", regions),
                    x,
                    y,
                    0.0,
                );
            }
            (PayloadDefinition::Loader(config), PayloadState::Loader(state)) => draw_loader(
                world,
                building,
                &config.payload,
                &mut state.base,
                regions,
                draw,
                payload_draw,
            ),
            (PayloadDefinition::Unloader(config), PayloadState::Unloader(state)) => draw_loader(
                world,
                building,
                &config.loader.payload,
                &mut state.loader.base,
                regions,
                draw,
                payload_draw,
            ),
            _ => unreachable!("state matches payload definition"),
        }
    }
}
fn producer_icons(
    config: &PayloadBlock,
    block: &Block,
    regions: &impl RegionSource,
) -> Vec<TextureRegion> {
    vec![
        regions.region(&block.name),
        factory_region(config, block, "-out", regions),
        factory_region(config, block, "-top", regions),
    ]
}
fn loader_icons(
    config: &PayloadBlock,
    block: &Block,
    regions: &impl RegionSource,
) -> Vec<TextureRegion> {
    vec![
        regions.region(&block.name),
        factory_region(config, block, "-in", regions),
        factory_region(config, block, "-out", regions),
        factory_region(config, block, "-top", regions),
    ]
}
fn factory_region(
    config: &PayloadBlock,
    block: &Block,
    suffix: &str,
    regions: &impl RegionSource,
) -> TextureRegion {
    let mod_name = match &block.minfo.origin {
        Some(ModOrigin::Mod { name, .. }) => Some(name.as_str()),
        _ => None,
    };
    config.factory_region(block, suffix, mod_name, regions)
}
pub(crate) fn base_icons(block: &Block, regions: &impl RegionSource) -> Vec<TextureRegion> {
    let region = if block.variants == 0 {
        regions.region(&block.name)
    } else {
        regions.region(&format!("{}1", block.name))
    };
    let mut icons = vec![region];
    let team = format!("{}-team", block.name);
    if regions.has_region(&team) && !matches!(block.minfo.origin, Some(ModOrigin::Mod { .. })) {
        icons.push(regions.region(&format!("{}-team-sharded", block.name)));
    }
    icons
}
pub(crate) fn draw_base(
    building: &Building,
    block: &Block,
    regions: &impl RegionSource,
    draw: &mut DrawList,
) {
    let name = if block.variants == 0 {
        block.name.clone()
    } else {
        format!(
            "{}{}",
            block.name,
            Mathf::random_seed_int(building.tile as i64, 0, block.variants - 1) + 1
        )
    };
    sprite(
        draw,
        &regions.region(&name),
        building.x,
        building.y,
        if block.rotate && block.rotate_draw {
            building.rotation as f32 * 90.0
        } else {
            0.0
        },
    );
}
fn draw_existing_payload(
    payload: &mut Payload,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) {
    let transform = PayloadTransform {
        x: payload.x(),
        y: payload.y(),
        rotation: payload.rotation(),
    };
    renderer.draw_payload(payload, transform, draw);
}
pub(crate) fn draw_block_payload(
    building: &Building,
    state: &mut PayloadBlockState,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) {
    state.update_payload(building);
    if let Some(payload) = &mut state.payload {
        draw.z = Layer::BLOCK_OVER;
        renderer.draw_payload(
            payload,
            PayloadTransform {
                x: building.x + state.pay_vector.x,
                y: building.y + state.pay_vector.y,
                rotation: state.pay_rotation,
            },
            draw,
        );
    }
}
fn draw_loader(
    world: &World,
    building: &Building,
    config: &PayloadBlock,
    state: &mut PayloadBlockState,
    regions: &impl RegionSource,
    draw: &mut DrawList,
    renderer: &mut impl PayloadDraw,
) {
    let block = world.resolve_block(&building.block);
    let (x, y, rotation) = (building.x, building.y, building.rotation as f32 * 90.0);
    sprite(draw, &regions.region(&block.name), x, y, 0.0);
    let input = factory_region(config, block, "-in", regions);
    let mut connected = false;
    for direction in 0..4 {
        if blends(world, building, block, direction) && direction != building.rotation {
            sprite(draw, &input, x, y, (direction * 90 - 180) as f32);
            connected = true;
        }
    }
    if !connected {
        sprite(draw, &input, x, y, rotation);
    }
    sprite(
        draw,
        &factory_region(config, block, "-out", regions),
        x,
        y,
        rotation,
    );
    sprite(
        draw,
        &factory_region(config, block, "-top", regions),
        x,
        y,
        0.0,
    );
    draw.z = Layer::BLOCK_OVER;
    draw_block_payload(building, state, draw, renderer);
    let over = format!("{}-over", block.name);
    if regions.has_region(&over) {
        draw.z = Layer::BLOCK_OVER + 0.1;
        sprite(draw, &regions.region(&over), x, y, 0.0);
    }
}
fn clip_region(bounds: Rect, distance: f32, region: &TextureRegion) -> [f32; 4] {
    let mut sprite = bounds;
    sprite.move_by(distance, 0.0);
    let mut over = Rect::default();
    if !Intersector::intersect_rectangles(bounds, sprite, &mut over) {
        return [0.0; 4];
    }
    [
        (over.x - sprite.x) / sprite.width * region.width,
        (over.y - sprite.y) / sprite.height * region.height,
        over.width / sprite.width * region.width,
        over.height / sprite.height * region.height,
    ]
}
fn slice(
    draw: &mut DrawList,
    region: &TextureRegion,
    crop: [f32; 4],
    x: f32,
    y: f32,
    size: f32,
    sign: f32,
    rotation: f32,
) {
    // TextureRegion.set keeps fractional UVs but rounds the drawing dimensions.
    let width = crop[2].round() * region.scale;
    let height = crop[3].round() * region.scale;
    let mut offset = Vec2::new((size - width) * sign * 0.5, (size - height) * sign * 0.5);
    offset.rotate(rotation);
    draw.sprite_slice(
        &region.name,
        crop,
        [x + offset.x, y + offset.y],
        [width, height],
        rotation,
    );
}
pub fn blends(world: &World, building: &Building, block: &Block, direction: i32) -> bool {
    let size = block.size;
    let stride = size / 2 + 1;
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][direction as usize];
    let Some(other) = world.build(
        building.tile_x() + dx * stride,
        building.tile_y() + dy * stride,
    ) else {
        return false;
    };
    let other_block = world.resolve_block(&other.block);
    if !other_block.outputs_payload {
        return false;
    }
    let (dx, dy) = [(1, 0), (0, 1), (-1, 0), (0, -1)][other.rotation.rem_euclid(4) as usize];
    (other_block.size == size
        && (other.tile_x() - building.tile_x()).abs() % size == 0
        && (other.tile_y() - building.tile_y()).abs() % size == 0
        && ((other_block.rotate
            && other.tile_x() + dx * size == building.tile_x()
            && other.tile_y() + dy * size == building.tile_y())
            || !other_block.rotate
            || !other_block.output_facing))
        || (other_block.size != size
            && (if other.rotation % 2 == 0 {
                (other.y - building.y).abs()
            } else {
                (other.x - building.x).abs()
            }) <= ((size - other_block.size) as f32 * TILE_SIZE).abs() / 2.0
            && (!other_block.rotate
                || world
                    .nearby(other.tile, other.rotation)
                    .is_some_and(|front| front.reference == building.reference)
                || !other_block.output_facing))
}
