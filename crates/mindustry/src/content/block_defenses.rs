// Source: core/src/mindustry/content/Blocks.java
use super::{Blocks, Liquids};
use crate::{
    arc::graphics::Color,
    graphics::{Layer, Pal},
    world::{
        BlockStore,
        blocks::defense::runtime::{DefenseBlock, DefenseRuntime},
        draw::{DrawDefault, DrawGlowRegion, DrawLiquidTile, DrawPulseShape, DrawShape, Drawer},
    },
};

/// Assign the remaining Blocks.java fields before the shared Block.init pass.
pub fn install(blocks: &BlockStore, runtime: &DefenseRuntime) {
    let reference = blocks.current_ref(Blocks::DOOR_LARGE);
    let definition = &runtime.blocks[&reference.object_id()];
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Door(config) = &mut *definition else {
        unreachable!()
    };
    config.openfx = "dooropenlarge".into();
    config.closefx = "doorcloselarge".into();

    let reference = blocks.current_ref(Blocks::SHOCK_MINE);
    let definition = &runtime.blocks[&reference.object_id()];
    let mut definition = definition.borrow_mut();
    let DefenseBlock::ShockMine(config) = &mut *definition else {
        unreachable!()
    };
    config.damage = 25.0;
    config.tile_damage = 7.0;
    config.length = 10;
    config.tendrils = 4;

    let reference = blocks.current_ref(Blocks::REGEN_PROJECTOR);
    let definition = &runtime.blocks[&reference.object_id()];
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Regen(config) = &mut *definition else {
        unreachable!()
    };
    config.range = 28;
    config.base_color = Pal::REGEN;
    config.heal_percent = 4.0 / 60.0;
    let color = Color::rgba8888(0x8ca9e8ff);
    let mut liquid = DrawLiquidTile::new(Liquids::HYDROGEN);
    liquid.padding = 9.0 / 4.0;
    let mut glow = DrawGlowRegion::default();
    glow.color = Color::SKY;
    let mut pulse = DrawPulseShape::default();
    pulse.square = false;
    pulse.layer = Layer::EFFECT;
    pulse.color = color;
    let mut shape = DrawShape::default();
    shape.layer = Layer::EFFECT;
    shape.radius = 3.5;
    shape.use_warmup_radius = true;
    shape.time_scl = 2.0;
    shape.color = color;
    config.drawer = Drawer::multi(vec![
        Drawer::region("-bottom"),
        liquid.into(),
        DrawDefault.into(),
        glow.into(),
        pulse.into(),
        shape.into(),
    ]);

    let reference = blocks.current_ref(Blocks::SHOCKWAVE_TOWER);
    let definition = &runtime.blocks[&reference.object_id()];
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Shockwave(config) = &mut *definition else {
        unreachable!()
    };
    config.range = 170.0;
    config.reload = 80.0;

    let reference = blocks.current_ref(Blocks::LARGE_SHIELD_PROJECTOR);
    let definition = &runtime.blocks[&reference.object_id()];
    let mut definition = definition.borrow_mut();
    let DefenseBlock::BaseShield(config) = &mut *definition else {
        unreachable!()
    };
    config.radius = 400.0;
}
