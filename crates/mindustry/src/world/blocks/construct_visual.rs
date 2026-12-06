// Source: core/src/mindustry/world/blocks/ConstructBlock.java
use crate::{
    TeamId,
    arc::{graphics::Color, util::Time},
    core::{World, runtime_context::UnitFrameContext},
    ctype::ContentRef,
    entities::CombatWorld,
    world::TileRef,
};

/// Runs at the original finish callback, before the build-end event/removal.
/// The sound invokes the native audio host at this same source point.
pub fn finish(
    world: &mut World,
    tile: &TileRef,
    block: &ContentRef,
    team: TeamId,
    breaking: bool,
    _combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
) -> std::io::Result<()> {
    let visibility_team = if breaking {
        if frame.services.headless {
            return Ok(());
        }
        frame
            .players
            .player(frame.services.local_player_id.unwrap())
            .team
    } else {
        team
    };
    if !frame.fog.is_visible_tile(
        Some(visibility_team),
        tile.x(),
        tile.y(),
        &frame.state.rules.borrow(),
        frame.state.is_campaign(),
    ) {
        return Ok(());
    }

    let original = world.resolve_tile(tile);
    let current_block = world.resolve_block(&original.block);
    let (x, y) = (original.drawx(current_block), original.drawy(current_block));
    let definition = world.resolve_block(block);
    let effect = if breaking {
        &definition.break_effect
    } else {
        &definition.place_effect
    };
    let color = if breaking {
        definition.map_color
    } else {
        Color::WHITE
    };
    frame.emit_position_effect(world, effect, x, y, definition.size as f32, color);

    if world.construction.sounds.should_play(Time::millis()) {
        let change_pitch = if breaking {
            world.resolve_block(block).break_pitch_change
        } else {
            world.resolve_block(block).place_pitch_change
        };
        let pitch = if change_pitch {
            world
                .construction
                .sounds
                .calculate_pitch(Time::millis(), !breaking, &mut world.rng)
        } else {
            1.0
        };
        let original = world.resolve_tile(tile);
        let current_block = world.resolve_block(&original.block);
        let (x, y) = (original.drawx(current_block), original.drawy(current_block));
        let definition = world.resolve_block(block);
        let sound = if breaking {
            definition.break_sound.clone()
        } else {
            definition.place_sound.clone()
        };
        drop(definition);
        frame.services.sound_at(&mut world.rng, &sound, x, y, pitch, 1.0);
    }
    Ok(())
}
