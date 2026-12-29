// Source: core/src/mindustry/ui/fragments/HintsFragment.java
use crate::{
    ContentId,
    ai::types::ControllerState,
    arc::{
        events::EventListener,
        math::interp::Interp,
        settings::{SettingValue, Settings},
    },
    content::{Blocks, Items, Planets, SectorPresets},
    core::{
        Logic,
        simulation_events::{SimulationEventBus, SimulationEvents},
    },
    ctype::ContentRef,
    entities::Unit,
    game::{
        event_type::{
            BlockBuildBeginEvent, BlockBuildEndEvent, BuildingCommandEvent, ResetEvent, Trigger,
        },
        sector_info::core_storage_capacity,
        team::DERELICT,
    },
    graphics::draw::{DrawList, FontKind, align},
    input::{Binding, BindingValue, InputHandler, InputState, KeyBindings},
    type_::{Sector, SectorId},
    ui::{
        Bundle, Styles, UiInput,
        element::{Bounds, TextMetrics, WHITE, alpha},
        fonts::ContentIcons,
        format::format_icons,
        fragments::menu_fragment::MenuPlatform,
    },
    world::{
        blocks::payloads::PayloadState,
        meta::{BlockFlag, env},
    },
};
use std::{cell::RefCell, collections::HashSet, rc::Rc};

const FADE_OUT: f32 = 0.6;

/// Per-world facts. Construction events retain the actual block reference, not
/// a count or a content ID which can be reused by a later data patch.
#[derive(Default)]
pub struct HintEvents {
    pub placed_blocks: HashSet<ContentRef>,
    pub broken: bool,
    pub cannot_upgrade: bool,
    pub fire: bool,
    pub factory_control: bool,
    pub derelict_mouse: bool,
    pub derelict_break: bool,
}

impl HintEvents {
    fn register(events: &SimulationEventBus) -> Rc<RefCell<Self>> {
        let facts = Rc::new(RefCell::new(Self::default()));
        let state = facts.clone();
        events.on(&EventListener::<SimulationEvents, BlockBuildEndEvent>::new(
            move |_, context, event| {
                if event.breaking {
                    state.borrow_mut().broken = true;
                } else if event.unit
                    == context
                        .players
                        .player(context.local_player_id.unwrap())
                        .unit
                {
                    let tile = context.world.resolve_tile(&event.tile);
                    state.borrow_mut().placed_blocks.insert(tile.block.clone());
                }
                Ok(())
            },
        ));
        let state = facts.clone();
        events.run(Trigger::CannotUpgrade, move |_, _| {
            state.borrow_mut().cannot_upgrade = true;
            Ok(())
        });
        let state = facts.clone();
        events.run(Trigger::FireCreate, move |_, _| {
            state.borrow_mut().fire = true;
            Ok(())
        });
        let state = facts.clone();
        events.on(&EventListener::<SimulationEvents, ResetEvent>::new(
            move |_, _, _| {
                *state.borrow_mut() = Self::default();
                Ok(())
            },
        ));
        let state = facts.clone();
        events.on(
            &EventListener::<SimulationEvents, BuildingCommandEvent>::new(
                move |_, context, event| {
                    let building = context.building(&event.building);
                    // The conveyor and its router subclass do not extend PayloadBlockBuild.
                    if context
                        .world
                        .payloads
                        .states
                        .get(&building.id)
                        .is_some_and(|payload| {
                            !matches!(payload, PayloadState::Conveyor(_) | PayloadState::Router(_))
                        })
                    {
                        state.borrow_mut().factory_control = true;
                    }
                    Ok(())
                },
            ),
        );
        let state = facts.clone();
        events.on(
            &EventListener::<SimulationEvents, BlockBuildBeginEvent>::new(
                move |_, context, event| {
                    if event.unit
                        == context
                            .players
                            .player(context.local_player_id.unwrap())
                            .unit
                    {
                        let tile = context.world.resolve_tile(&event.tile);
                        if tile
                            .build_id()
                            .and_then(|id| context.world.construction.states.get(&id))
                            .is_some_and(|build| {
                                build
                                    .prev_build
                                    .iter()
                                    .any(|old| context.building(old).team == DERELICT)
                            })
                        {
                            state.borrow_mut().derelict_break = true;
                        }
                    }
                    Ok(())
                },
            ),
        );
        facts
    }
}

/// The same game, controls, sector owners and UI state used by the active frame.
pub struct HintContext<'a> {
    pub logic: &'a Logic,
    pub planets: &'a Planets,
    pub presets: &'a SectorPresets,
    pub unit: Option<&'a Unit>,
    pub shooting: bool,
    pub input: &'a InputState,
    pub bindings: &'a KeyBindings,
    pub handler: &'a InputHandler,
    pub mouse_world: [f32; 2],
    pub rebuild_selecting: bool,
    pub swap_diagonal: bool,
    pub mobile: bool,
    pub network_active: bool,
    pub planet_shown: bool,
    pub content_shown: bool,
    pub cutscene: bool,
    pub playtime: i64,
    pub bundle: &'a Bundle,
    pub icons: &'a ContentIcons,
}

impl HintContext<'_> {
    fn sector(&self, id: SectorId) -> &Sector {
        self.planets.all[id.planet as usize].get_sector(id.id)
    }
    fn preset_sector(&self, preset: ContentId) -> &Sector {
        self.sector(self.presets.all[preset as usize].sector.unwrap())
    }
    fn at_preset(&self, preset: ContentId) -> bool {
        self.logic.state.get_sector() == self.presets.all[preset as usize].sector
    }
    fn released(&self, binding: Binding) -> bool {
        matches!(self.bindings.get(binding), BindingValue::Key(key) if self.input.released(key))
    }
}

pub trait Hint {
    fn name(&self) -> &str;
    fn order(&self) -> usize;
    fn valid(&self, mobile: bool) -> bool;
    fn show(&self, context: &HintContext<'_>, events: &HintEvents) -> bool;
    fn complete(&self, context: &HintContext<'_>, events: &HintEvents) -> bool;

    fn text(&self, context: &HintContext<'_>) -> String {
        let key = format!("hint.{}", self.name());
        let text = if context.mobile {
            context
                .bundle
                .get(&format!("{key}.mobile"))
                .unwrap_or_else(|| context.bundle.get(&key).unwrap())
                .to_owned()
        } else {
            context
                .bundle
                .get(&key)
                .unwrap()
                .replace("tap", "click")
                .replace("Tap", "Click")
        };
        format_icons(&text, context.icons)
    }
    fn finished(&self, settings: &Settings) -> bool {
        settings.get_bool(&format!("{}-hint-done", self.name()))
    }
    fn finish(&self, settings: &mut Settings) {
        settings.put(
            format!("{}-hint-done", self.name()),
            SettingValue::Bool(true),
        );
    }
}

// Order, bundle keys and settings keys all follow the same Java enum declaration.
macro_rules! default_hints {
    ($($variant:ident => $key:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum DefaultHint { $($variant),+ }
        impl DefaultHint {
            pub const ALL: &'static [Self] = &[$(Self::$variant),+];
            pub fn name(self) -> &'static str {
                match self { $(Self::$variant => $key),+ }
            }
        }
    };
}

default_hints! {
    DesktopMove => "desktopMove",
    Zoom => "zoom",
    Breaking => "breaking",
    DesktopShoot => "desktopShoot",
    DepositItems => "depositItems",
    DesktopPause => "desktopPause",
    UnitControl => "unitControl",
    UnitSelectControl => "unitSelectControl",
    Respawn => "respawn",
    Launch => "launch",
    SchematicSelect => "schematicSelect",
    ConveyorPathfind => "conveyorPathfind",
    Boost => "boost",
    BlockInfo => "blockInfo",
    Derelict => "derelict",
    PayloadPickup => "payloadPickup",
    PayloadDrop => "payloadDrop",
    WaveFire => "waveFire",
    RebuildSelect => "rebuildSelect",
    Guardian => "guardian",
    CannotUpgrade => "cannotUpgrade",
    FactoryControl => "factoryControl",
    CoreUpgrade => "coreUpgrade",
    SerpuloCoreZone => "serpuloCoreZone",
    PresetLaunch => "presetLaunch",
    PresetDifficulty => "presetDifficulty",
    CoreIncinerate => "coreIncinerate",
}

impl Hint for DefaultHint {
    fn name(&self) -> &str {
        (*self).name()
    }
    fn order(&self) -> usize {
        *self as usize
    }
    fn valid(&self, mobile: bool) -> bool {
        match self {
            Self::DesktopMove
            | Self::Zoom
            | Self::DesktopShoot
            | Self::DesktopPause
            | Self::SchematicSelect
            | Self::Boost => !mobile,
            Self::Respawn => mobile,
            _ => true,
        }
    }
    fn show(&self, ctx: &HintContext<'_>, events: &HintEvents) -> bool {
        let logic = ctx.logic;
        let state = &logic.state;
        let world = &logic.world;
        let team = state.teams.get(state.rules.default_team);
        let live = ctx.unit.filter(|unit| unit.is_valid());
        let serpulo = !state.rules.has_env(env::SCORCHING);
        let tutorial = || ctx.at_preset(SectorPresets::GROUND_ZERO);
        let unlocked = |block| {
            world
                .block(block)
                .content
                .unlocked_rules(logic.network_client, &state.rules.researched)
        };
        let selected = |block| ctx.handler.block().as_ref() == Some(&world.block_ref(block));
        let core = || {
            team.and_then(|team| team.core()).map(|reference| {
                (
                    reference,
                    world.resolve_building_ref(&logic.units, reference, None),
                )
            })
        };
        match self {
            Self::DesktopMove | Self::Zoom => true,
            Self::Breaking => {
                tutorial()
                    && team
                        .is_some_and(|team| team.get_count(&world.block_ref(Blocks::CONVEYOR)) > 5)
            }
            Self::DesktopShoot => serpulo && state.enemies > 0,
            Self::DepositItems => live.is_some_and(Unit::has_item),
            Self::DesktopPause => tutorial() && !ctx.network_active && state.wave >= 2,
            Self::UnitControl => {
                serpulo
                    && team.is_some_and(|team| team.units.len() > 2)
                    && !ctx.network_active
                    && live.is_some()
            }
            Self::UnitSelectControl => {
                serpulo
                    && team.is_some_and(|team| team.units.len() > 3)
                    && !ctx.network_active
                    && live.is_some()
                    && !ctx.at_preset(SectorPresets::FUNGAL_PASS)
                    && ctx.preset_sector(SectorPresets::FUNGAL_PASS).save.is_none()
            }
            Self::Respawn => live.is_some_and(|unit| !unit.spawned_by_core),
            Self::Launch => {
                (tutorial() || ctx.at_preset(SectorPresets::ONSET))
                    && ctx
                        .sector(state.get_sector().unwrap())
                        .is_captured(state, logic.network_client)
            }
            Self::SchematicSelect => {
                events
                    .placed_blocks
                    .contains(&world.block_ref(Blocks::ROUTER))
                    || events
                        .placed_blocks
                        .contains(&world.block_ref(Blocks::DUCT_ROUTER))
            }
            Self::ConveyorPathfind => selected(Blocks::TITANIUM_CONVEYOR),
            Self::Boost => live.is_some_and(|unit| logic.units.unit_type(unit.type_id).can_boost),
            Self::BlockInfo => selected(Blocks::GRAPHITE_PRESS),
            Self::Derelict => events.derelict_mouse && !tutorial(),
            Self::PayloadPickup => {
                serpulo && live.is_some_and(|unit| unit.is_payload_carrier() && !unit.has_payload())
            }
            Self::PayloadDrop => {
                live.is_some_and(|unit| unit.is_payload_carrier() && unit.has_payload())
            }
            Self::WaveFire => {
                events.fire
                    && world.block(Blocks::WAVE).content.unlocked_now_rules(
                        state.is_campaign(),
                        logic.network_client,
                        &state.rules.researched,
                    )
            }
            Self::RebuildSelect => team.is_some_and(|team| team.plans.borrow().len() >= 10),
            Self::Guardian => {
                serpulo
                    && state
                        .boss()
                        .map(|reference| logic.units.resolve_ref(world, reference, None))
                        .is_some_and(|boss| {
                            boss.shield_comp.armor >= 4.0
                                && unlocked(Blocks::SALVO)
                                && !boss.is_flying()
                        })
            }
            Self::CannotUpgrade => events.cannot_upgrade,
            Self::FactoryControl => {
                !state
                    .get_sector()
                    .is_some_and(|id| ctx.sector(id).preset == Some(SectorPresets::ONSET))
                    && team.is_some_and(|team| {
                        team.get_count(&world.block_ref(Blocks::TANK_FABRICATOR))
                            + team.get_count(&world.block_ref(Blocks::GROUND_FACTORY))
                            > 0
                    })
            }
            Self::CoreUpgrade => {
                state.is_campaign()
                    && state.get_planet() == Planets::SERPULO
                    && unlocked(Blocks::CORE_FOUNDATION)
                    && core().is_some_and(|(_, build)| {
                        build.block == world.block_ref(Blocks::CORE_SHARD)
                            && build
                                .items
                                .as_ref()
                                .unwrap()
                                .has_stacks(&world.block(Blocks::CORE_FOUNDATION).requirements, 1.0)
                    })
            }
            Self::SerpuloCoreZone => {
                state.is_campaign()
                    && state.get_planet() == Planets::SERPULO
                    && world.block_indexer.is_block_present(Blocks::CORE_ZONE)
                    && (!state.rules.attack_mode
                        || [
                            Blocks::CORE_SHARD,
                            Blocks::CORE_FOUNDATION,
                            Blocks::CORE_NUCLEUS,
                        ]
                        .into_iter()
                        .any(|block| state.stats.get_destroyed(&world.block_ref(block)) > 0))
            }
            Self::PresetLaunch => state
                .get_sector()
                .is_some_and(|id| ctx.sector(id).preset.is_none()),
            Self::PresetDifficulty => state.get_sector().is_some_and(|id| {
                let sector = ctx.sector(id);
                sector.preset.is_none()
                    && sector.threat >= 0.5
                    && !ctx
                        .preset_sector(SectorPresets::TAR_FIELDS)
                        .is_captured(state, logic.network_client)
            }),
            Self::CoreIncinerate => {
                state.is_campaign()
                    && core().is_some_and(|(reference, build)| {
                        build.items.as_ref().unwrap().get(Items::COPPER)
                            >= core_storage_capacity(world, &logic.units, reference) - 10
                    })
            }
        }
    }
    fn complete(&self, ctx: &HintContext<'_>, events: &HintEvents) -> bool {
        let logic = ctx.logic;
        let state = &logic.state;
        let live = ctx.unit.filter(|unit| unit.is_valid());
        match self {
            Self::DesktopMove => {
                ctx.input.axis(ctx.bindings, Binding::MoveX) != 0.0
                    || ctx.input.axis(ctx.bindings, Binding::MoveY) != 0.0
            }
            Self::Zoom => ctx.input.scroll != 0.0,
            Self::Breaking => events.broken,
            Self::DesktopShoot => ctx.shooting,
            Self::DepositItems => live.is_some_and(|unit| !unit.has_item()),
            Self::DesktopPause => ctx.input.tap(ctx.bindings, Binding::Pause),
            Self::UnitControl => live.is_some_and(|unit| !unit.spawned_by_core),
            Self::UnitSelectControl => {
                ctx.handler.command_mode
                    && ctx
                        .handler
                        .command_units
                        .borrow()
                        .first()
                        .is_some_and(|reference| {
                            matches!(logic.units.controller_ref(&logic.world, reference),
                    Some(ControllerState::Command(ai)) if ai.target_pos.is_some())
                        })
            }
            Self::Respawn => live.is_some_and(|unit| unit.spawned_by_core),
            Self::Launch => ctx.planet_shown,
            Self::SchematicSelect => {
                ctx.released(Binding::SchematicSelect) || ctx.input.tap(ctx.bindings, Binding::Pick)
            }
            Self::ConveyorPathfind => {
                ctx.released(Binding::DiagonalPlacement) || (ctx.mobile && ctx.swap_diagonal)
            }
            Self::Boost => ctx.input.down(ctx.bindings, Binding::Boost),
            Self::BlockInfo => ctx.content_shown,
            Self::Derelict => events.derelict_break,
            Self::PayloadPickup => ctx
                .unit
                .is_some_and(|unit| unit.is_payload_carrier() && unit.has_payload()),
            Self::PayloadDrop => ctx
                .unit
                .is_some_and(|unit| unit.is_payload_carrier() && !unit.has_payload()),
            Self::WaveFire => !logic
                .world
                .block_indexer
                .flagged(state.rules.default_team, BlockFlag::Extinguisher)
                .is_empty(),
            Self::RebuildSelect => ctx.rebuild_selecting,
            Self::Guardian => state.boss().is_none(),
            Self::CannotUpgrade | Self::CoreIncinerate => false,
            Self::FactoryControl => events.factory_control,
            Self::CoreUpgrade => events
                .placed_blocks
                .contains(&logic.world.block_ref(Blocks::CORE_FOUNDATION)),
            Self::SerpuloCoreZone => state.teams.player_cores(&state.rules).len() > 1,
            Self::PresetLaunch => state
                .get_sector()
                .is_some_and(|id| ctx.sector(id).preset == Some(SectorPresets::FROZEN_FOREST)),
            Self::PresetDifficulty => state
                .get_sector()
                .is_some_and(|id| ctx.sector(id).preset.is_some()),
        }
    }
}

struct HintCard {
    hint: Rc<dyn Hint>,
    text: String,
    fade_in: f32,
    fade_out: f32,
    label: Bounds,
    skip: Bounds,
}

impl HintCard {
    fn new(hint: Rc<dyn Hint>, ctx: &HintContext<'_>) -> Self {
        Self {
            text: hint.text(ctx),
            hint,
            fade_in: 0.0,
            fade_out: 0.0,
            label: Bounds::default(),
            skip: Bounds::default(),
        }
    }

    fn draw(&mut self, list: &mut DrawList, view: &HintView<'_>) {
        let s = view.scale;
        let margin = 6.0 * s;
        let width = if view.platform.mobile { 270.0 } else { 400.0 } * s;
        let height = view
            .metrics
            .wrapped_height(&self.text, FontKind::Default, s, width);
        let panel_height = height + 2.0 * margin;
        let skip_height = 40.0 * s;
        let offset = Interp::Smooth.apply(self.fade_out / FADE_OUT);
        let group_alpha = 1.0 - offset;
        let panel_alpha = group_alpha * Interp::Smooth.apply(self.fade_in);
        let x = view.platform.margin_left;
        let center = (view.height + view.platform.margin_bottom - view.platform.margin_top) * 0.5;
        let y = (center - (panel_height + skip_height) * 0.5).round() - 200.0 * s * offset;
        self.skip = Bounds::new(x, y, 112.0 * s, skip_height);
        self.label = Bounds::new(x + margin, y + skip_height + margin, width, height);
        view.styles.drawables["black5"].draw(
            list,
            Bounds::new(x, y + skip_height, width + 2.0 * margin, panel_height),
            s,
            panel_alpha,
        );
        list.color = alpha(WHITE, panel_alpha);
        list.text_wrapped(
            &self.text,
            [self.label.x, self.label.y + height * 0.5],
            width,
            s,
            align::LEFT,
            FontKind::Default,
        );
        let style = view.styles.get("nonet");
        let color = if self.skip.contains(view.pointer[0], view.pointer[1]) {
            "overFontColor"
        } else {
            "fontColor"
        };
        list.color = alpha(style.color(color).unwrap(), group_alpha);
        list.text(
            view.bundle.resolve("@hint.skip"),
            [x + self.skip.width * 0.5, y + skip_height * 0.5],
            s,
            0.0,
            align::CENTER,
            style.font("font").unwrap(),
        );
        list.reset();
    }
}

pub struct HintView<'a> {
    pub metrics: &'a dyn TextMetrics,
    pub styles: &'a Styles,
    pub bundle: &'a Bundle,
    pub platform: MenuPlatform,
    pub height: f32,
    pub scale: f32,
    pub pointer: [f32; 2],
}

pub struct HintsFragment {
    pub hints: Vec<Rc<dyn Hint>>,
    events: Rc<RefCell<HintEvents>>,
    current: Option<HintCard>,
    exiting: Vec<HintCard>,
    visible: bool,
    pressed: bool,
    skip_requested: bool,
}

impl HintsFragment {
    /// Built with the HUD, in the menu before the first game is loaded.
    pub fn build(events: &SimulationEventBus, settings: &Settings, mobile: bool) -> Self {
        Self {
            hints: DefaultHint::ALL
                .iter()
                .copied()
                .filter(|hint| hint.valid(mobile) && !hint.finished(settings))
                .map(|hint| Rc::new(hint) as Rc<dyn Hint>)
                .collect(),
            events: HintEvents::register(events),
            current: None,
            exiting: Vec::new(),
            visible: false,
            pressed: false,
            skip_requested: false,
        }
    }

    pub fn shown(&self) -> bool {
        self.current.is_some()
    }

    pub fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
        if !visible {
            self.cancel_pointer();
        }
    }

    pub fn cancel_pointer(&mut self) {
        self.pressed = false;
        self.skip_requested = false;
    }

    pub fn consumes_pointer_down(&self, [x, y]: [f32; 2]) -> bool {
        self.visible
            && self
                .current
                .iter()
                .chain(&self.exiting)
                .any(|card| card.skip.contains(x, y))
    }

    pub fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.pressed
            || self.consumes_pointer_down(point)
            || (self.visible
                && self
                    .current
                    .iter()
                    .chain(&self.exiting)
                    .any(|card| card.label.contains(point[0], point[1])))
    }

    pub fn input(&mut self, event: &UiInput, point: [f32; 2]) -> bool {
        match event {
            UiInput::PointerDown => {
                self.pressed = self.consumes_pointer_down(point);
                self.pressed
            }
            UiInput::PointerUp if self.pressed => {
                self.pressed = false;
                self.skip_requested = self.consumes_pointer_down(point) && self.shown();
                true
            }
            _ => false,
        }
    }

    /// On completion, unlike idle polling, the next message has no playtime
    /// gate. Already performed tasks disappear without setting a preference.
    fn check_next(&mut self, ctx: &HintContext<'_>, settings: &Settings) {
        let events = self.events.borrow();
        self.hints.retain(|hint| {
            hint.valid(ctx.mobile)
                && !hint.finished(settings)
                && !(hint.show(ctx, &events) && hint.complete(ctx, &events))
        });
        self.hints.sort_by_key(|hint| hint.order());
        if !ctx.cutscene && ctx.logic.state.is_game() {
            if let Some(index) = self.hints.iter().position(|hint| hint.show(ctx, &events)) {
                self.current = Some(HintCard::new(self.hints.remove(index), ctx));
            }
        }
    }

    pub fn update(&mut self, delta: f32, ctx: &HintContext<'_>, settings: &mut Settings) {
        if !self.visible {
            return;
        }
        self.exiting.retain_mut(|card| {
            card.fade_in = (card.fade_in + delta).min(1.0);
            card.fade_out += delta;
            card.fade_out < FADE_OUT
        });
        if let Some(card) = &mut self.current {
            card.fade_in = (card.fade_in + delta).min(1.0);
            let complete = std::mem::take(&mut self.skip_requested)
                || card.hint.complete(ctx, &self.events.borrow());
            if complete || !card.hint.show(ctx, &self.events.borrow()) {
                let card = self.current.take().unwrap();
                if complete {
                    card.hint.finish(settings);
                    self.hints.retain(|hint| !Rc::ptr_eq(hint, &card.hint));
                }
                self.exiting.push(card);
                self.check_next(ctx, settings);
            }
        } else if !self.hints.is_empty() {
            let mut events = self.events.borrow_mut();
            let next = self.hints.iter().position(|hint| hint.show(ctx, &events));
            match next {
                Some(index) if self.hints[index].complete(ctx, &events) => {
                    self.hints.remove(index);
                }
                Some(index)
                    if !ctx.cutscene && ctx.logic.state.is_game() && ctx.playtime > 8000 =>
                {
                    // Idle display leaves this entry in the queue until completion.
                    self.current = Some(HintCard::new(self.hints[index].clone(), ctx));
                }
                _ => {
                    let [x, y] = ctx.mouse_world;
                    if ctx
                        .logic
                        .world
                        .build_world(x, y)
                        .is_some_and(|build| build.team == DERELICT)
                    {
                        events.derelict_mouse = true;
                    }
                }
            }
        }
    }

    pub fn draw(&mut self, list: &mut DrawList, view: &HintView<'_>) {
        if self.visible {
            for card in self.exiting.iter_mut().chain(&mut self.current) {
                card.draw(list, view);
            }
        }
    }
}
