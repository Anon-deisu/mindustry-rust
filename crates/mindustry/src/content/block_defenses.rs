// Source: core/src/mindustry/content/Blocks.java
use super::{Blocks, Liquids};
use crate::{
    arc::graphics::Color,
    graphics::{Layer, Pal},
    world::{
        Block,
        blocks::defense::{
            auto_door::AutoDoor,
            base_shield::BaseShield,
            door::Door,
            radar::Radar,
            regen_projector::RegenProjector,
            runtime::{DefenseBlock, DefenseRuntime},
            shock_mine::ShockMine,
            shockwave_tower::ShockwaveTower,
            thruster::Thruster,
        },
        draw::{DrawDefault, DrawGlowRegion, DrawLiquidTile, DrawPulseShape, DrawShape, Drawer},
    },
};

/// Installs the source subclasses before their one canonical Block.init call.
pub fn install(
    blocks: &mut [Block],
    runtime: &mut DefenseRuntime,
    mut initialize: impl FnMut(&mut Block),
) {
    for (id, name) in [(Blocks::DOOR, "door"), (Blocks::DOOR_LARGE, "door-large")] {
        let mut config = Door::new(id, name);
        let source = &blocks[id as usize];
        metadata(&mut config.wall.block, source);
        config.wall.block.health = source.health;
        if id == Blocks::DOOR_LARGE {
            config.openfx = "dooropenlarge".into();
            config.closefx = "doorcloselarge".into();
            config.wall.block.size = source.size;
        }
        config.wall.init();
        initialize(&mut config.wall.block);
        register(blocks, runtime, DefenseBlock::Door(config));
    }

    let mut config = Thruster::new(Blocks::THRUSTER, "thruster");
    let source = &blocks[Blocks::THRUSTER as usize];
    metadata(&mut config.wall.block, source);
    config.wall.block.health = source.health;
    config.wall.block.size = source.size;
    config.wall.init();
    initialize(&mut config.wall.block);
    register(blocks, runtime, DefenseBlock::Thruster(config));

    let mut config = AutoDoor::new(Blocks::BLAST_DOOR, "blast-door");
    let source = &blocks[Blocks::BLAST_DOOR as usize];
    metadata(&mut config.wall.block, source);
    config.wall.block.health = source.health;
    config.wall.block.armor = source.armor;
    config.wall.block.size = source.size;
    config.wall.init();
    initialize(&mut config.wall.block);
    register(blocks, runtime, DefenseBlock::AutoDoor(config));

    let mut config = ShockMine::new(Blocks::SHOCK_MINE, "shock-mine");
    let source = &blocks[Blocks::SHOCK_MINE as usize];
    metadata(&mut config.block, source);
    config.block.has_shadow = source.has_shadow;
    config.block.health = source.health;
    config.damage = 25.0;
    config.tile_damage = 7.0;
    config.length = 10;
    config.tendrils = 4;
    initialize(&mut config.block);
    register(blocks, runtime, DefenseBlock::ShockMine(config));

    let mut config = Radar::new(Blocks::RADAR, "radar");
    let source = &blocks[Blocks::RADAR as usize];
    metadata(&mut config.block, source);
    config.block.outline_color = source.outline_color;
    config.block.fog_radius = source.fog_radius;
    initialize(&mut config.block);
    register(blocks, runtime, DefenseBlock::Radar(config));

    let mut config = RegenProjector::new(Blocks::REGEN_PROJECTOR, "regen-projector");
    let source = &blocks[Blocks::REGEN_PROJECTOR as usize];
    metadata(&mut config.block, source);
    config.block.size = source.size;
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
    initialize(&mut config.block);
    register(blocks, runtime, DefenseBlock::Regen(config));

    let mut config = ShockwaveTower::new(Blocks::SHOCKWAVE_TOWER, "shockwave-tower");
    let source = &blocks[Blocks::SHOCKWAVE_TOWER as usize];
    metadata(&mut config.block, source);
    config.block.size = source.size;
    config.range = 170.0;
    config.reload = 80.0;
    initialize(&mut config.block);
    register(blocks, runtime, DefenseBlock::Shockwave(config));

    for (id, name) in [
        (Blocks::SHIELD_PROJECTOR, "shield-projector"),
        (Blocks::LARGE_SHIELD_PROJECTOR, "large-shield-projector"),
    ] {
        let mut config = BaseShield::new(id, name);
        let source = &blocks[id as usize];
        metadata(&mut config.block, source);
        config.block.size = source.size;
        if id == Blocks::LARGE_SHIELD_PROJECTOR {
            config.radius = 400.0;
        }
        // BaseShield.init calls super.init before updateClipRadius.
        initialize(&mut config.block);
        config.init();
        register(blocks, runtime, DefenseBlock::BaseShield(config));
    }
}

/// Copies only source content declarations, retaining each constructor's Block fields and timers.
fn metadata(target: &mut Block, source: &Block) {
    target.content = source.content.clone();
    target.subclass = source.subclass.clone();
    target.category = source.category;
    target.build_visibility = source.build_visibility;
    target.requirements = source.requirements.clone();
    target.research_cost = source.research_cost.clone();
    for consumer in &source.consumers {
        target.add_consumer(consumer.clone());
    }
}

fn register(blocks: &mut [Block], runtime: &mut DefenseRuntime, definition: DefenseBlock) {
    let id = definition.block().id;
    blocks[id as usize] = definition.block().clone();
    runtime.register(definition);
}
