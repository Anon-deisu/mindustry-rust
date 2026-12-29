// Source: core/src/mindustry/maps/MapPreviewLoader.java
use crate::{
    arc::events::EventListener,
    core::{
        Logic,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    game::{
        Rules,
        event_type::{ResetEvent, Trigger, WorldLoadEvent},
    },
};

/// Only restrictions that the server enabled when the world loaded are latched.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct PreviewRules {
    fog: bool,
    forbid_schematics: bool,
    static_fog: bool,
}

impl PreviewRules {
    fn check(self, rules: &mut Rules) {
        if self.fog {
            rules.fog = true;
        }
        if self.forbid_schematics {
            rules.schematics_allowed = false;
        }
        if self.static_fog {
            rules.static_fog = true;
        }
    }
}

pub fn setup_loaders(events: &SimulationEventBus) {
    events.on(&EventListener::<SimulationEvents, WorldLoadEvent>::new(
        |_, context, _| {
            let client = context.net.client();
            let rules = &context.state.rules;
            context.state.preview_rules = PreviewRules {
                fog: client && rules.fog,
                forbid_schematics: client && !rules.schematics_allowed,
                static_fog: client && rules.static_fog,
            };
            Ok(())
        },
    ));
    events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
        |_, context, _| {
            context.state.preview_rules = PreviewRules::default();
            Ok(())
        },
    ));
    events.run(Trigger::Update, |_, context| {
        context.state.preview_rules.check(&mut context.state.rules);
        Ok(())
    });
}

impl Logic {
    pub fn check_previews(&mut self) {
        self.state.preview_rules.check(&mut self.state.rules);
    }
}
