// Source: core/src/mindustry/game/EventType.java
// Source: Arc/arc-core/src/arc/Events.java
use super::{
    GameHost, HostError, HostEvent, HostEventHub, HostHandle, HostReference, HostValue,
    event_objects::EventObject,
};
use crate::{
    EntityId,
    arc::events::EventListener,
    core::{
        logic::LogicEvent,
        simulation_events::{SimulationEventBus, SimulationEventContext, SimulationEvents},
    },
    ctype::{ContentType, ContentValue},
    game::event_type as events,
};
use std::rc::Rc;

/// Retain references when the event is fired, before the originating live
/// owner or a detached update can put a different entity in the same ID slot.
#[derive(Debug)]
pub(super) struct GameEvent(Box<[(&'static str, HostValue)]>);

impl GameEvent {
    fn host<const N: usize>(
        class: &'static str,
        fields: [(&'static str, HostValue); N],
    ) -> HostEvent {
        let event = Rc::new(Self(Box::new(fields)));
        HostEvent {
            class: class.to_owned(),
            trigger: None,
            payload: HostHandle::new(
                format!("mindustry.game.EventType.{class}"),
                format!("event:{class}:{:p}", Rc::as_ptr(&event)),
            )
            .retaining(HostReference::GameEvent(event)),
        }
    }
    pub(super) fn sector_captured(event: &events::SectorCaptureEvent) -> HostEvent {
        Self::host(
            "SectorCaptureEvent",
            [
                ("sector", EventObject::sector(event.sector)),
                ("initialCapture", HostValue::Bool(event.initial_capture)),
            ],
        )
    }
    pub(super) fn field(&self, field: &str) -> Result<HostValue, HostError> {
        self.0
            .iter()
            .find(|(name, _)| *name == field)
            .map(|(_, value)| value.clone())
            .ok_or_else(|| HostError::new(format!("Event has no field '{field}'")))
    }
}

fn content(value: &ContentValue) -> HostValue {
    match value {
        ContentValue::Block(block) => GameHost::block_value(block),
        ContentValue::Other(key) => GameHost::content(key.content_type, key.id),
    }
}
fn unit(context: &SimulationEventContext<'_>, id: EntityId) -> HostValue {
    if let Some(unit) = context.detached_units.iter().find(|u| u.id == id) {
        return GameHost::unit_value(&unit.reference);
    }
    if let Some(block) = context.units.block_units.get(&id) {
        return GameHost::unit_value(&block.unit.reference);
    }
    context
        .units
        .units
        .get(&id)
        .map_or(HostValue::Null, |u| GameHost::unit_value(&u.reference))
}

/// Bind once to the persistent Scripts realm. Check listener presence at fire
/// time: objects created before registration must not reach later listeners.
pub fn register_simulation_events(events: &SimulationEventBus, hub: HostEventHub) {
    macro_rules! on {
        ($event:ident, |$ctx:ident, $e:ident| { $($field:literal => $value:expr),* $(,)? }) => {{
            let subscriptions = hub.subscriptions.clone();
            events.on(&EventListener::<SimulationEvents, events::$event>::new(
                move |_, $ctx, $e| {
                    let class = stringify!($event);
                    if subscriptions.borrow().iter().any(|entry| entry.trigger.is_none() &&
                        entry.class.as_deref().is_none_or(|name| name == class))
                    {
                        let host = GameEvent::host(class, [$(($field, $value)),*]);
                        $ctx.world.script_events.push(LogicEvent::Simulation(host));
                    }
                    Ok(())
                },
            ));
        }};
    }

    on!(BuildSelectEvent, |ctx, e| {
        "tile" => GameHost::tile_value(e.tile.clone()),
        "team" => GameHost::team_value(e.team),
        "builder" => GameHost::unit_value(&e.builder),
        "breaking" => HostValue::Bool(e.breaking),
    });
    on!(UnitCreateEvent, |ctx, e| {
        "unit" => GameHost::unit_value(&e.unit),
        "spawner" => e.spawner.as_ref().map_or(HostValue::Null, GameHost::building_value),
        "spawnerUnit" => e.spawner_unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
    });
    on!(UnlockEvent, |ctx, e| {"content" => content(&e.content)});
    on!(ResearchEvent, |ctx, e| {"content" => content(&e.content)});

    on!(BlockBuildBeginEvent, |ctx, e| {
        "tile" => GameHost::tile_value(e.tile.clone()),
        "team" => GameHost::team_value(e.team),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "breaking" => HostValue::Bool(e.breaking),
    });
    on!(BlockBuildEndEvent, |ctx, e| {
        "tile" => GameHost::tile_value(e.tile.clone()),
        "team" => GameHost::team_value(e.team),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "breaking" => HostValue::Bool(e.breaking),
        "config" => GameHost::packet_value_with(&e.config, &|id| unit(ctx, id)),
    });
    on!(BlockDestroyEvent, |ctx, e| {
        "tile" => GameHost::tile_value(e.tile.reference().clone()),
    });
    on!(BuildRotateEvent, |ctx, e| {
        "build" => GameHost::building_value(&e.build),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "previous" => HostValue::Number(e.previous.into()),
    });
    on!(BuildTeamChangeEvent, |ctx, e| {
        "previous" => e.previous.map_or(HostValue::Null, GameHost::team_value),
        "build" => e.build.as_ref().map_or(HostValue::Null, GameHost::building_value),
    });
    on!(BuildDamageEvent, |ctx, e| {
        "build" => e.build.as_ref().map_or(HostValue::Null, GameHost::building_value),
        "source" => e.source.as_ref().map_or(HostValue::Null, EventObject::bullet),
    });
    on!(CoreChangeEvent, |ctx, e| {"core" => GameHost::building_value(&e.core)});
    on!(GeneratorPressureExplodeEvent, |ctx, e| {"build" => GameHost::building_value(&e.build)});
    on!(BuildingBulletDestroyEvent, |ctx, e| {
        "build" => GameHost::building_value(&e.build),
        "bullet" => EventObject::bullet(&e.bullet),
    });
    on!(UnitBulletDestroyEvent, |ctx, e| {
        "unit" => GameHost::unit_value(&e.unit),
        "bullet" => EventObject::bullet(&e.bullet),
    });
    on!(UnitDamageEvent, |ctx, e| {
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "bullet" => e.bullet.as_ref().map_or(HostValue::Null, EventObject::bullet),
    });
    on!(BulletCreateEvent, |ctx, e| {
        "bullet" => e.bullet.as_ref().map_or(HostValue::Null, EventObject::bullet),
    });
    on!(UnitDrownEvent, |ctx, e| {"unit" => GameHost::unit_value(&e.unit)});
    on!(UnitUnloadEvent, |ctx, e| {"unit" => GameHost::unit_value(&e.unit)});
    on!(UnitControlEvent, |ctx, e| {
        "player" => GameHost::player_value(&e.player),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
    });
    on!(UnitChangeEvent, |ctx, e| {
        "player" => GameHost::player_value(&e.player),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
    });
    on!(BuildingCommandEvent, |ctx, e| {
        "player" => GameHost::player_value(&e.player),
        "building" => GameHost::building_value(&e.building),
        "position" => EventObject::position(&e.position),
    });
    on!(PickupEvent, |ctx, e| {
        "carrier" => GameHost::unit_value(&e.carrier),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "build" => e.build.as_ref().map_or(HostValue::Null, GameHost::building_value),
    });
    on!(PayloadDropEvent, |ctx, e| {
        "carrier" => GameHost::unit_value(&e.carrier),
        "unit" => e.unit.as_ref().map_or(HostValue::Null, GameHost::unit_value),
        "build" => e.build.as_ref().map_or(HostValue::Null, GameHost::building_value),
    });
    on!(TileChangeEvent, |ctx, e| {
        "tile" => e.tile.clone().map_or(HostValue::Null, GameHost::tile_value),
    });
    on!(TilePreChangeEvent, |ctx, e| {
        "tile" => e.tile.clone().map_or(HostValue::Null, GameHost::tile_value),
    });
    on!(TileFloorChangeEvent, |ctx, e| {
        "tile" => e.tile.clone().map_or(HostValue::Null, GameHost::tile_value),
        "previous" => e.previous.as_ref().map_or(HostValue::Null, GameHost::block_value),
        "floor" => e.floor.as_ref().map_or(HostValue::Null, GameHost::block_value),
    });
    on!(TileOverlayChangeEvent, |ctx, e| {
        "tile" => e.tile.clone().map_or(HostValue::Null, GameHost::tile_value),
        "previous" => e.previous.as_ref().map_or(HostValue::Null, GameHost::block_value),
        "overlay" => e.overlay.as_ref().map_or(HostValue::Null, GameHost::block_value),
    });

    on!(TapEvent, |ctx, e| {
        "player" => e.player.as_ref().map_or(HostValue::Null, GameHost::player_value),
        "tile" => GameHost::tile_value(e.tile.clone()),
    });
    on!(ConfigEvent, |ctx, e| {
        "tile" => GameHost::building_value(&e.tile),
        "player" => e.player.as_ref().map_or(HostValue::Null, GameHost::player_value),
        "value" => GameHost::packet_value_with(&e.value, &|id| unit(ctx, id)),
    });
    on!(WithdrawEvent, |ctx, e| {
        "tile" => GameHost::building_value(&e.tile),
        "player" => GameHost::player_value(&e.player),
        "item" => GameHost::content(ContentType::Item, e.item),
        "amount" => HostValue::Number(e.amount.into()),
    });
    on!(DepositEvent, |ctx, e| {
        "tile" => GameHost::building_value(&e.tile),
        "player" => GameHost::player_value(&e.player),
        "item" => GameHost::content(ContentType::Item, e.item),
        "amount" => HostValue::Number(e.amount.into()),
    });

    on!(LaunchItemEvent, |ctx, e| {"stack" => EventObject::stack(e.stack)});
    on!(SchematicCreateEvent, |ctx, e| {"schematic" => EventObject::schematic(&e.schematic)});
    on!(SectorLaunchLoadoutEvent, |ctx, e| {
        "sector" => EventObject::sector(e.sector),
        "from" => EventObject::sector(e.from),
        "loadout" => EventObject::schematic(&e.loadout),
    });
    on!(SectorInvasionEvent, |ctx, e| {"sector" => EventObject::sector(e.sector)});
    on!(SectorLaunchEvent, |ctx, e| {"sector" => EventObject::sector(e.sector)});
    on!(SectorLoseEvent, |ctx, e| {"sector" => EventObject::sector(e.sector)});
    on!(TurnEvent, |ctx, _e| {});
    on!(WinEvent, |ctx, _e| {});
    on!(LoseEvent, |ctx, _e| {});
    on!(LineConfirmEvent, |ctx, _e| {});
    on!(BlockInfoEvent, |ctx, _e| {});
    on!(ResizeEvent, |ctx, _e| {});
    on!(MapMakeEvent, |ctx, _e| {});
    on!(WorldLoadBeginEvent, |ctx, _e| {});
    on!(WorldLoadEndEvent, |ctx, _e| {});

    register_triggers(events, hub);
}

fn register_triggers(events: &SimulationEventBus, hub: HostEventHub) {
    use events::Trigger;
    for trigger in Trigger::ALL {
        // These hooks already dispatch in their original logic/render scope.
        if matches!(
            trigger,
            Trigger::OpenConsole
                | Trigger::ImportMod
                | Trigger::Update
                | Trigger::BeforeGameUpdate
                | Trigger::AfterGameUpdate
                | Trigger::Shock
                | Trigger::BlastFreeze
                | Trigger::FireCreate
                | Trigger::FireExtinguish
                | Trigger::UnitCommandBoost
                | Trigger::SocketConfigChanged
                | Trigger::Draw
                | Trigger::DrawOver
                | Trigger::PreDraw
                | Trigger::PostDraw
                | Trigger::UniverseDrawBegin
                | Trigger::UniverseDraw
                | Trigger::UniverseDrawEnd
                | Trigger::UiDrawBegin
                | Trigger::UiDrawEnd
        ) {
            continue;
        }
        let subscriptions = hub.subscriptions.clone();
        events.run(trigger, move |_, context| {
            if subscriptions.borrow().iter().any(|entry| {
                entry
                    .class
                    .as_deref()
                    .is_none_or(|class| class == "Trigger")
                    && entry
                        .trigger
                        .as_deref()
                        .is_none_or(|name| name == trigger.name())
            }) {
                context
                    .world
                    .script_events
                    .push(LogicEvent::Trigger(trigger));
            }
            Ok(())
        });
    }
}
