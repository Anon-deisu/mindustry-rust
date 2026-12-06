// Source: core/src/mindustry/content/Blocks.java
use super::{Blocks, ContentRegistry, Liquids};
use crate::{
    arc::graphics::Color,
    graphics::{Layer, Pal},
    world::{
        Block, BlockStore,
        blocks::defense::runtime::{DefenseBlock, DefenseRuntime},
        draw::{DrawDefault, DrawGlowRegion, DrawLiquidTile, DrawPulseShape, DrawShape, Drawer},
    },
};

/// Installs the source subclasses before their one canonical Block.init call.
pub fn install(
    blocks: &mut BlockStore,
    runtime: &mut DefenseRuntime,
    registry: &ContentRegistry,
    mut initialize: impl FnMut(&mut Block),
) {
    for id in [Blocks::DOOR, Blocks::DOOR_LARGE] {
        let reference = blocks.current_ref(id);
        let definition = runtime.blocks[&reference.object_id()].clone();
        let mut definition = definition.borrow_mut();
        let DefenseBlock::Door(config) = &mut *definition else {
            unreachable!()
        };
        let block = blocks.resolve_mut(&reference);

        if id == Blocks::DOOR_LARGE {
            config.openfx = "dooropenlarge".into();
            config.closefx = "doorcloselarge".into();
        }
        config.wall.init(block);
        initialize(block);
    }

    let reference = blocks.current_ref(Blocks::THRUSTER);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Thruster(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    config.wall.init(block);
    initialize(block);

    let reference = blocks.current_ref(Blocks::BLAST_DOOR);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::AutoDoor(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    config.wall.init(block);
    initialize(block);

    let reference = blocks.current_ref(Blocks::SHOCK_MINE);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::ShockMine(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    config.damage = 25.0;
    config.tile_damage = 7.0;
    config.length = 10;
    config.tendrils = 4;
    initialize(block);

    let reference = blocks.current_ref(Blocks::RADAR);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Radar(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    initialize(block);

    let reference = blocks.current_ref(Blocks::REGEN_PROJECTOR);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Regen(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    config.range = 28;
    config.base_color = Pal::REGEN;
    config.heal_percent = 4.0 / 60.0;
    let color = Color::rgba8888(0x8ca9e8ff);
    let mut liquid = DrawLiquidTile::new(registry.liquid_builtin_reference(Liquids::HYDROGEN));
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
    initialize(block);

    let reference = blocks.current_ref(Blocks::SHOCKWAVE_TOWER);
    let definition = runtime.blocks[&reference.object_id()].clone();
    let mut definition = definition.borrow_mut();
    let DefenseBlock::Shockwave(config) = &mut *definition else {
        unreachable!()
    };
    let block = blocks.resolve_mut(&reference);

    config.range = 170.0;
    config.reload = 80.0;
    initialize(block);

    for id in [Blocks::SHIELD_PROJECTOR, Blocks::LARGE_SHIELD_PROJECTOR] {
        let reference = blocks.current_ref(id);
        let definition = runtime.blocks[&reference.object_id()].clone();
        let mut definition = definition.borrow_mut();
        let DefenseBlock::BaseShield(config) = &mut *definition else {
            unreachable!()
        };
        let block = blocks.resolve_mut(&reference);

        if id == Blocks::LARGE_SHIELD_PROJECTOR {
            config.radius = 400.0;
        }
        // BaseShield.init calls super.init before updateClipRadius.
        initialize(block);
        config.init(block);
    }
}
