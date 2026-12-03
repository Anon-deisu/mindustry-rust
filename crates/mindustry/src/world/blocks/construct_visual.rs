// Source: core/src/mindustry/world/blocks/ConstructBlock.java
use crate::{
    ContentId, TeamId,
    arc::{graphics::Color, util::Time},
    core::{World, runtime_context::UnitFrameContext},
    entities::{CombatWorld, combat_world::CombatEvent},
    world::TileRef,
};

/// Runs at the original finish callback, before the build-end event/removal.
/// The sound uses the native application's existing canonical audio consumer.
pub fn finish(
    world: &mut World,
    tile: &TileRef,
    block: ContentId,
    team: TeamId,
    breaking: bool,
    combat: &mut CombatWorld,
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
        &frame.state.rules,
        frame.state.is_campaign(),
    ) {
        return Ok(());
    }

    let original = world.resolve_tile(tile);
    let current_block = world.block(original.block);
    let (x, y) = (original.drawx(current_block), original.drawy(current_block));
    let definition = world.block(block);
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
            world.block(block).break_pitch_change
        } else {
            world.block(block).place_pitch_change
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
        let current_block = world.block(original.block);
        let (x, y) = (original.drawx(current_block), original.drawy(current_block));
        let definition = world.block(block);
        combat.events.push(CombatEvent::Sound {
            name: if breaking {
                definition.break_sound.clone()
            } else {
                definition.place_sound.clone()
            },
            x,
            y,
            pitch,
            volume: 1.0,
        });
    }
    Ok(())
}
