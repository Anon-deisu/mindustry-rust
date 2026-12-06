// Source: core/src/mindustry/ui/fragments/HintsFragment.java
use std::{cell::RefCell, collections::HashSet, rc::Rc};

use crate::{
    ContentId, EntityId,
    ai::types::ControllerState,
    arc::{events::EventListener, settings::Settings},
    content::{Blocks, Items, Planets, SectorPresets},
    core::{Logic, simulation_events::{SimulationEventBus, SimulationEvents}},
    ctype::ContentRef,
    entities::Unit,
    game::{Team, event_type::{BlockBuildBeginEvent, BlockBuildEndEvent, BuildingCommandEvent, ResetEvent, Trigger}, team::DERELICT},
    input::{Binding, BindingValue, DesktopInput, InputState, KeyBindings},
    type_::{Sector, SectorId, UnitEntityKind},
    world::{Building, blocks::{payloads::PayloadDefinition, storage::core_lifecycle::core_state_in_world}, meta::{BlockFlag, env}},
};

pub struct HintContext<'a> {
    pub logic: &'a Logic,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub input: &'a InputState,
    pub bindings: &'a KeyBindings,
    pub desktop: &'a DesktopInput,
    pub player_id: EntityId,
    pub network_active: bool,
    pub is_cutscene: bool,
    pub planet_dialog_shown: bool,
    pub content_info_shown: bool,
    pub mobile: bool,
    pub mouse_world: [f32; 2],
    pub total_playtime_millis: i64,
}

impl HintContext<'_> {
    fn sector(&self, key: SectorId) -> &Sector {
        self.planets.all[key.planet as usize].get_sector(key.id)
    }

    fn preset_sector(&self, preset: ContentId) -> &Sector {
        self.sector(self.presets.all[preset as usize].sector.unwrap())
    }

    fn current_sector(&self) -> Option<&Sector> {
        self.logic.state.get_sector().map(|key| self.sector(key))
    }

    fn is_tutorial(&self) -> bool {
        self.logic.state.rules.sector == self.presets.all[SectorPresets::GROUND_ZERO as usize].sector
    }

    fn is_serpulo(&self) -> bool {
        !self.logic.state.rules.has_env(env::SCORCHING)
    }

    fn player_unit(&self) -> Option<&Unit> {
        self.logic.players.player(self.player_id).unit(&self.logic.world, &self.logic.units)
    }

    fn live_player_unit(&self) -> Option<&Unit> {
        self.player_unit().filter(|unit| unit.is_valid())
    }

    fn core(&self) -> Option<&Building> {
        Team::get(self.logic.state.rules.default_team.into())
            .core(&self.logic.state.teams, &self.logic.world, &self.logic.units)
    }

    fn unlocked(&self, block: ContentId) -> bool {
        self.logic.world.block(block).content
            .unlocked_rules(self.logic.network_client, &self.logic.state.rules.researched)
    }

    fn unlocked_now(&self, block: ContentId) -> bool {
        self.logic.world.block(block).content.unlocked_now_rules(
            self.logic.state.is_campaign(), self.logic.network_client, &self.logic.state.rules.researched,
        )
    }

    fn placing(&self, block: ContentId) -> bool {
        self.desktop.handler.block.as_ref().is_some_and(|selected| *selected == self.logic.world.block_ref(block))
    }

    fn released(&self, binding: Binding) -> bool {
        match self.bindings.get(binding) {
            BindingValue::Key(key) => self.input.released(key),
            BindingValue::Axis(min, max) => self.input.released(min) || self.input.released(max),
        }
    }
}

#[derive(Default)]
pub struct HintEvents {
    pub events: HashSet<String>,
    pub placed_blocks: HashSet<ContentRef>,
}

pub fn register(events: &SimulationEventBus, state: Rc<RefCell<HintEvents>>) {
    let actor = state.clone();
    events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(move |_, context, event| {
        let mut hints = actor.borrow_mut();
        if !event.breaking && event.unit.as_ref().is_some_and(|unit| {
            context.players.player(context.local_player_id.unwrap()).unit.as_ref() == Some(unit)
        }) {
            hints.placed_blocks.insert(context.world.resolve_tile(&event.tile).block.clone());
        }
        if event.breaking {
            hints.events.insert("break".into());
        }
        Ok(())
    }));

    let actor = state.clone();
    events.run(Trigger::CannotUpgrade, move |_, _| {
        actor.borrow_mut().events.insert("cannotupgrade".into());
        Ok(())
    });
    let actor = state.clone();
    events.run(Trigger::FireCreate, move |_, _| {
        actor.borrow_mut().events.insert("fire".into());
        Ok(())
    });

    let actor = state.clone();
    events.on(&EventListener::<SimulationEvents, ResetEvent>::new(move |_, _, _| {
        let mut hints = actor.borrow_mut();
        hints.placed_blocks.clear();
        hints.events.clear();
        Ok(())
    }));

    let actor = state.clone();
    events.on(&EventListener::<SimulationEvents, BuildingCommandEvent>::new(move |_, context, event| {
        let building = context.building(&event.building);
        // PayloadConveyorBuild and PayloadRouterBuild derive from Building, not PayloadBlockBuild.
        let is_payload_block = context.world.payloads.definitions.get(&building.block.object_id())
            .is_some_and(|definition| !matches!(&*definition.borrow(), PayloadDefinition::Conveyor(_) | PayloadDefinition::Router(_)));
        if is_payload_block {
            actor.borrow_mut().events.insert("factorycontrol".into());
        }
        Ok(())
    }));

    events.on(&EventListener::<SimulationEvents, BlockBuildBeginEvent>::new(move |_, context, event| {
        if event.unit.as_ref().is_some_and(|unit| {
            context.players.player(context.local_player_id.unwrap()).unit.as_ref() == Some(unit)
        }) {
            let derelict = context.world.resolve_tile(&event.tile).build.as_ref()
                .and_then(|reference| context.world.construction.states.get(&context.building(reference).id))
                .is_some_and(|construct| construct.prev_build.iter().any(|reference| context.building(reference).team == DERELICT));
            if derelict {
                state.borrow_mut().events.insert("derelictbreak".into());
            }
        }
        Ok(())
    }));
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DefaultHintKind {
    DesktopMove,
    Zoom,
    Breaking,
    DesktopShoot,
    DepositItems,
    DesktopPause,
    UnitControl,
    UnitSelectControl,
    Respawn,
    Launch,
    SchematicSelect,
    ConveyorPathfind,
    Boost,
    BlockInfo,
    Derelict,
    PayloadPickup,
    PayloadDrop,
    WaveFire,
    RebuildSelect,
    Guardian,
    CannotUpgrade,
    FactoryControl,
    CoreUpgrade,
    SerpuloCoreZone,
    PresetLaunch,
    PresetDifficulty,
    CoreIncinerate,
}

impl DefaultHintKind {
    pub const ALL: [Self; 27] = [
        Self::DesktopMove, Self::Zoom, Self::Breaking, Self::DesktopShoot, Self::DepositItems,
        Self::DesktopPause, Self::UnitControl, Self::UnitSelectControl, Self::Respawn, Self::Launch,
        Self::SchematicSelect, Self::ConveyorPathfind, Self::Boost, Self::BlockInfo, Self::Derelict,
        Self::PayloadPickup, Self::PayloadDrop, Self::WaveFire, Self::RebuildSelect, Self::Guardian,
        Self::CannotUpgrade, Self::FactoryControl, Self::CoreUpgrade, Self::SerpuloCoreZone,
        Self::PresetLaunch, Self::PresetDifficulty, Self::CoreIncinerate,
    ];

    pub fn name(&self) -> &'static str {
        match self {
            Self::DesktopMove => "desktopMove",
            Self::Zoom => "zoom",
            Self::Breaking => "breaking",
            Self::DesktopShoot => "desktopShoot",
            Self::DepositItems => "depositItems",
            Self::DesktopPause => "desktopPause",
            Self::UnitControl => "unitControl",
            Self::UnitSelectControl => "unitSelectControl",
            Self::Respawn => "respawn",
            Self::Launch => "launch",
            Self::SchematicSelect => "schematicSelect",
            Self::ConveyorPathfind => "conveyorPathfind",
            Self::Boost => "boost",
            Self::BlockInfo => "blockInfo",
            Self::Derelict => "derelict",
            Self::PayloadPickup => "payloadPickup",
            Self::PayloadDrop => "payloadDrop",
            Self::WaveFire => "waveFire",
            Self::RebuildSelect => "rebuildSelect",
            Self::Guardian => "guardian",
            Self::CannotUpgrade => "cannotUpgrade",
            Self::FactoryControl => "factoryControl",
            Self::CoreUpgrade => "coreUpgrade",
            Self::SerpuloCoreZone => "serpuloCoreZone",
            Self::PresetLaunch => "presetLaunch",
            Self::PresetDifficulty => "presetDifficulty",
            Self::CoreIncinerate => "coreIncinerate",
        }
    }

    pub fn valid(&self, mobile: bool) -> bool {
        match self {
            Self::DesktopMove | Self::Zoom | Self::DesktopShoot | Self::DesktopPause | Self::SchematicSelect | Self::Boost => !mobile,
            Self::Respawn => mobile,
            _ => true,
        }
    }

    pub fn show(&self, ctx: &HintContext<'_>, events: &HintEvents) -> bool {
        let state = &ctx.logic.state;
        let world = &ctx.logic.world;
        match self {
            Self::DesktopMove | Self::Zoom => true,
            Self::Breaking => ctx.is_tutorial() && state.teams.get(state.rules.default_team)
                .is_some_and(|team| team.get_count(&world.block_ref(Blocks::CONVEYOR)) > 5),
            Self::DesktopShoot => ctx.is_serpulo() && state.enemies > 0,
            Self::DepositItems => ctx.live_player_unit().is_some_and(Unit::has_item),
            Self::DesktopPause => ctx.is_tutorial() && !ctx.network_active && state.wave >= 2,
            Self::UnitControl => ctx.is_serpulo()
                && state.teams.get(state.rules.default_team).is_some_and(|team| team.units.len() > 2)
                && !ctx.network_active && ctx.live_player_unit().is_some(),
            Self::UnitSelectControl => ctx.is_serpulo()
                && state.teams.get(state.rules.default_team).is_some_and(|team| team.units.len() > 3)
                && !ctx.network_active && ctx.live_player_unit().is_some()
                && state.get_sector() != ctx.presets.all[SectorPresets::FUNGAL_PASS as usize].sector
                && ctx.preset_sector(SectorPresets::FUNGAL_PASS).save.is_none(),
            Self::Respawn => ctx.live_player_unit().is_some_and(|unit| !unit.spawned_by_core),
            Self::Launch => (ctx.is_tutorial() || state.rules.sector == ctx.presets.all[SectorPresets::ONSET as usize].sector)
                && ctx.current_sector().is_some_and(|sector| sector.is_captured(state, ctx.logic.network_client)),
            Self::SchematicSelect => events.placed_blocks.contains(&world.block_ref(Blocks::ROUTER))
                || events.placed_blocks.contains(&world.block_ref(Blocks::DUCT_ROUTER)),
            Self::ConveyorPathfind => ctx.placing(Blocks::TITANIUM_CONVEYOR),
            Self::Boost => ctx.live_player_unit().is_some_and(|unit| ctx.logic.units.resolve_unit_type(unit.type_ref()).can_boost),
            Self::BlockInfo => ctx.placing(Blocks::GRAPHITE_PRESS),
            Self::Derelict => events.events.contains("derelictmouse") && !ctx.is_tutorial(),
            Self::PayloadPickup => ctx.is_serpulo() && ctx.live_player_unit().is_some_and(|unit| is_payload(unit) && unit.payloads.is_empty()),
            Self::PayloadDrop => ctx.live_player_unit().is_some_and(|unit| is_payload(unit) && !unit.payloads.is_empty()),
            Self::WaveFire => events.events.contains("fire") && ctx.unlocked_now(Blocks::WAVE),
            Self::RebuildSelect => state.teams.get(state.rules.default_team).is_some_and(|team| team.plans.borrow().len() >= 10),
            Self::Guardian => state.boss().is_some_and(|reference| {
                let boss = ctx.logic.units.resolve_ref(world, reference, None);
                ctx.is_serpulo() && boss.shield_comp.armor >= 4.0 && ctx.unlocked(Blocks::SALVO) && !boss.is_flying()
            }),
            Self::CannotUpgrade => events.events.contains("cannotupgrade"),
            Self::FactoryControl => !(state.is_campaign() && ctx.current_sector().unwrap().preset == Some(SectorPresets::ONSET))
                && state.teams.get(state.rules.default_team).is_some_and(|team| {
                    team.get_count(&world.block_ref(Blocks::TANK_FABRICATOR))
                        + team.get_count(&world.block_ref(Blocks::GROUND_FACTORY)) > 0
                }),
            Self::CoreUpgrade => state.is_campaign() && state.get_sector().unwrap().planet == Planets::SERPULO
                && ctx.unlocked(Blocks::CORE_FOUNDATION) && ctx.core().is_some_and(|core| {
                    core.block == world.block_ref(Blocks::CORE_SHARD)
                        && core.items.as_ref().unwrap().has_stacks(&world.block(Blocks::CORE_FOUNDATION).requirements, 1.0)
                }),
            Self::SerpuloCoreZone => state.is_campaign() && state.get_planet() == Planets::SERPULO
                && world.block_indexer.is_block_present(Blocks::CORE_ZONE)
                && (!state.rules.attack_mode || state.stats.get_destroyed(&world.block_ref(Blocks::CORE_SHARD))
                    + state.stats.get_destroyed(&world.block_ref(Blocks::CORE_FOUNDATION))
                    + state.stats.get_destroyed(&world.block_ref(Blocks::CORE_NUCLEUS)) > 0),
            Self::PresetLaunch => state.is_campaign() && ctx.current_sector().unwrap().preset.is_none(),
            Self::PresetDifficulty => state.is_campaign() && ctx.current_sector().unwrap().preset.is_none()
                && ctx.current_sector().unwrap().threat >= 0.5
                && !ctx.preset_sector(SectorPresets::TAR_FIELDS).is_captured(state, ctx.logic.network_client),
            Self::CoreIncinerate => state.is_campaign() && ctx.core().is_some_and(|core| {
                let storage = core_state_in_world(world, &ctx.logic.units, &core.object_ref());
                core.items.as_ref().unwrap().get(Items::COPPER) >= storage.storage_capacity - 10
            }),
        }
    }

    pub fn complete(&self, ctx: &HintContext<'_>, events: &HintEvents, settings: &Settings) -> bool {
        let state = &ctx.logic.state;
        match self {
            Self::DesktopMove => ctx.input.axis(ctx.bindings, Binding::MoveX) != 0.0
                || ctx.input.axis(ctx.bindings, Binding::MoveY) != 0.0,
            Self::Zoom => ctx.input.scroll != 0.0,
            Self::Breaking => events.events.contains("break"),
            Self::DesktopShoot => ctx.logic.players.player(ctx.player_id).shooting,
            Self::DepositItems => ctx.live_player_unit().is_some_and(|unit| !unit.has_item()),
            Self::DesktopPause => ctx.input.tap(ctx.bindings, Binding::Pause),
            Self::UnitControl => ctx.live_player_unit().is_some_and(|unit| !unit.spawned_by_core),
            Self::UnitSelectControl => ctx.desktop.handler.command_mode
                && ctx.desktop.handler.command_units.borrow().first().is_some_and(|reference| {
                    matches!(ctx.logic.units.controller_ref(&ctx.logic.world, reference),
                        Some(ControllerState::Command(ai)) if ai.target_pos.is_some())
                }),
            Self::Respawn => ctx.live_player_unit().is_some_and(|unit| unit.spawned_by_core),
            Self::Launch => ctx.planet_dialog_shown,
            Self::SchematicSelect => ctx.released(Binding::SchematicSelect) || ctx.input.tap(ctx.bindings, Binding::Pick),
            Self::ConveyorPathfind => ctx.released(Binding::DiagonalPlacement) || (ctx.mobile && settings.get_bool("swapdiagonal")),
            Self::Boost => ctx.input.down(ctx.bindings, Binding::Boost),
            Self::BlockInfo => ctx.content_info_shown,
            Self::Derelict => events.events.contains("derelictbreak"),
            Self::PayloadPickup => ctx.player_unit().is_some_and(|unit| is_payload(unit) && !unit.payloads.is_empty()),
            Self::PayloadDrop => ctx.player_unit().is_some_and(|unit| is_payload(unit) && unit.payloads.is_empty()),
            Self::WaveFire => !ctx.logic.world.block_indexer.flagged(state.rules.default_team, BlockFlag::Extinguisher).is_empty(),
            Self::RebuildSelect => ctx.input.down(ctx.bindings, Binding::RebuildSelect),
            Self::Guardian => state.boss().is_none(),
            Self::CannotUpgrade | Self::CoreIncinerate => false,
            Self::FactoryControl => events.events.contains("factorycontrol"),
            Self::CoreUpgrade => events.placed_blocks.contains(&ctx.logic.world.block_ref(Blocks::CORE_FOUNDATION)),
            Self::SerpuloCoreZone => state.teams.cores(state.rules.default_team).len() > 1,
            Self::PresetLaunch => state.is_campaign() && ctx.current_sector().unwrap().preset == Some(SectorPresets::FROZEN_FOREST),
            Self::PresetDifficulty => state.is_campaign() && ctx.current_sector().unwrap().preset.is_some(),
        }
    }
}

fn is_payload(unit: &Unit) -> bool {
    matches!(unit.entity_kind, UnitEntityKind::Payload | UnitEntityKind::BuildingTetherPayload)
}
