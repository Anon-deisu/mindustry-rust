use super::*;
use crate::{content::Blocks,entities::UnitCombatAccess,input::PlaceMode,game::team::SHARDED};

#[test]
fn a_stationary_touch_starts_manual_shooting_at_the_arc_long_press_deadline() {
    super::movement::with_mobile_context(|ctx| {
        let mut mobile=MobileInput::default();
        let down=TouchEvent {phase:TouchPhase::Down,pointer:0,position:[320.0,240.0],time_ns:1};
        assert!(mobile.touch(down,ctx)?.is_empty());
        assert!(mobile.down);
        let events=mobile.update(300_000_001,1.0,ctx)?;
        assert!(events.is_empty());
        assert!(mobile.manual_shooting);
        assert!(ctx.frame.players.resolve_handle(ctx.player).shooting);
        Ok(())
    }).unwrap();
}

#[test]
fn cancel_releases_every_game_owned_gesture_and_resets_drag_state() {
    super::movement::with_mobile_context(|ctx| {
        let mut mobile=MobileInput::default();
        mobile.mode=PlaceMode::Breaking;
        mobile.line_mode=true;
        mobile.manual_shooting=true;
        mobile.down=true;
        mobile.selecting=true;
        ctx.handler.dropping_item=true;
        let cancel=TouchEvent {phase:TouchPhase::Cancel,pointer:0,position:[320.0,240.0],time_ns:100};
        assert!(mobile.touch(cancel,ctx)?.is_empty());
        assert!(!mobile.down);
        assert!(!mobile.line_mode);
        assert!(!mobile.selecting);
        assert!(!mobile.manual_shooting);
        assert!(!ctx.handler.dropping_item);
        Ok(())
    }).unwrap();
}

#[test]
fn tap_to_break_marks_a_tile_plan_and_confirmation_queues_the_real_build_order() {
    super::movement::with_mobile_context(|ctx| {
        let mut mobile = MobileInput::default();
        let mut access = UnitCombatAccess::new(ctx.units);
        ctx.world.set_block(
            20, 20, Blocks::COPPER_WALL, SHARDED, 0, ctx.combat, &mut access, ctx.frame,
        )?;
        mobile.action(MobileAction::Break, ctx)?;
        assert!(mobile.is_breaking());

        // At 2x zoom, 160 px right and up from center reaches world (160, 160).
        let down = TouchEvent {
            phase: TouchPhase::Down,
            pointer: 0,
            position: [480.0, 400.0],
            time_ns: 1,
        };
        mobile.touch(down, ctx)?;
        assert!(ctx.handler.select_plans.is_empty());
        let up = TouchEvent {
            phase: TouchPhase::Up,
            time_ns: 100_000_001,
            ..down
        };
        mobile.touch(up, ctx)?;
        assert_eq!(ctx.handler.select_plans.len(), 1);
        {
            let selected = ctx.handler.select_plans[0].borrow();
            assert!(selected.breaking);
            assert_eq!((selected.x, selected.y), (20, 20));
        }
        let player = ctx.frame.players.resolve_handle(ctx.player);
        assert!(player.unit(ctx.world, ctx.units).unwrap().plans.is_empty());

        mobile.action(MobileAction::Confirm, ctx)?;
        assert!(ctx.handler.select_plans.is_empty());
        assert!(mobile.removals.is_empty());
        let player = ctx.frame.players.resolve_handle(ctx.player);
        let unit = player.unit(ctx.world, ctx.units).unwrap();
        assert_eq!(unit.plans.len(), 1);
        let queued = unit.build_plan().unwrap();
        assert!(queued.breaking);
        assert_eq!((queued.x, queued.y), (20, 20));
        Ok(())
    })
    .unwrap();
}
