// Source: reference/Mindustry/core/src/mindustry/ui/fragments/BlockConfigFragment.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/units/Reconstructor.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/defense/TargetDummy.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/power/LightBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/power/PowerNode.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/storage/CoreBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/payloads/Constructor.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/payloads/PayloadSource.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadMassDriver.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/LogicBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/CanvasBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/logic/MessageBlock.java
// Source: core/src/mindustry/world/blocks/logic/SwitchBlock.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/distribution/Sorter.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/distribution/ItemBridge.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/distribution/MassDriver.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/distribution/DuctRouter.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/distribution/DirectionalUnloader.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/storage/Unloader.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/units/UnitCargoUnloadPoint.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/sandbox/ItemSource.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/sandbox/LiquidSource.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/campaign/LaunchPad.java
// Source: reference/Mindustry/core/src/mindustry/world/blocks/campaign/LandingPad.java
use super::plan_config_fragment::PlanConfigFragment;
use crate::{
    ContentId, EntityId,
    arc::math::geom::Point2,
    core::World,
    ctype::{ContentKey, ContentType, ContentValue, UnlockContext},
    entities::UnitWorld,
    game::{GameState, Team},
    graphics::draw::{DrawList, FontKind, align},
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        dialogs::campaign_build_config::{CampaignBuildAction, CampaignBuildConfigCommand},
        element::{Bounds, TextMetrics, WHITE, rgba},
        item_selection::{ItemSelection, SelectableContent},
    },
    world::{
        TILE_SIZE,
        blocks::{
            campaign::landing_pad::LandingPadBuild,
            defense::{runtime::DefenseState, target_dummy::TargetDummy},
            distribution::{
                mass_driver::DriverConfigureTap,
                runtime::{LogisticsBlock, LogisticsState},
                state_refs,
            },
            logic::{LogicBlock, MessageBlock},
            payloads::{PayloadDefinition, PayloadExtraState, PayloadState},
            units::{CargoDefinition, CargoState, UnitDefinition, UnitState},
        },
        meta::VisibilityContext,
    },
};

pub struct BuildingConfigContext<'a> {
    pub units: &'a UnitWorld,
    pub game: &'a GameState,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub planet: ContentId,
    pub sun: ContentId,
}
/// The configuration actor emits a value; only the Net tileConfig entry applies it.
#[derive(Clone, Debug, PartialEq)]
pub enum BuildingConfigValue {
    Clear,
    Integer(i32),
    Boolean(bool),
    Content(ContentValue),
    Ints(Vec<i32>),
    Point2Array(Vec<Point2>),
    UnitCommand(ContentId),
    Text(String),
    Bytes(Vec<u8>),
}
impl BuildingConfigValue {
    pub fn into_object(self) -> Object {
        match self {
            Self::Clear => Object::Null,
            Self::Integer(value) => Object::Integer(value),
            Self::Boolean(value) => Object::Boolean(value),
            Self::Content(ContentValue::Block(reference)) => Object::Block(reference),
            Self::Content(ContentValue::Other(key)) => Object::Content(key.content_type, key.id),
            Self::Ints(values) => Object::Ints(values),
            Self::Point2Array(points) => Object::Point2Array(points),
            Self::UnitCommand(command) => Object::UnitCommand(command as u16),
            Self::Text(text) => Object::String(text),
            Self::Bytes(bytes) => Object::Bytes(bytes),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum BuildingConfigCommand {
    Configure {
        building: EntityId,
        value: BuildingConfigValue,
    },
    ConfigureRef {
        building: crate::world::BuildingRef,
        value: BuildingConfigValue,
    },
    ConfigureWithSound {
        building: crate::world::BuildingRef,
        value: BuildingConfigValue,
        sound: String,
    },
    AcceptMessage {
        building: crate::world::BuildingRef,
        text: Vec<u16>,
    },
    OpenLogic {
        building: crate::world::BuildingRef,
    },
    OpenCanvas {
        building: crate::world::BuildingRef,
    },
    EditMessage {
        building: crate::world::BuildingRef,
    },
    PickLightColor {
        building: crate::world::BuildingRef,
        color: i32,
    },
    Campaign {
        building: crate::world::BuildingRef,
        command: CampaignBuildConfigCommand,
    },
    PlaySound {
        building: EntityId,
        sound: String,
    },
    PlayUiSound {
        building: EntityId,
        sound: String,
    },
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Panel {
    Items,
    Liquids,
    Constructor,
    PayloadRouter,
    PayloadSource,
    Factory,
    Reconstructor,
    Logic,
    Canvas,
    Message,
    Light,
    Dummy,
    Core,
    Campaign,
    Links,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Hit {
    Pencil,
    Command(ContentId),
    Team(crate::TeamId),
    Dummy(usize),
    Campaign(usize),
}

pub struct BlockConfigFragment {
    /// The two configuration actors share the native scene's input and camera pass.
    pub plan_config: PlanConfigFragment,
    pub selected: Option<EntityId>,
    pub visible: bool,
    pub scale_x: f32,
    actor_building: Option<EntityId>,
    actor_ref: Option<crate::world::BuildingRef>,
    panel: Option<Panel>,
    selector: Option<ItemSelection>,
    hiding: bool,
    elapsed: f32,
    animation_start: f32,
    display_holder: Option<ContentValue>,
    pointer: [f32; 2],
    bounds: Bounds,
    scale: f32,
    pressed: Option<Hit>,
    dummy_focus: Option<usize>,
    dummy_text: [String; 3],
    factory_columns: usize,
    factory_has_units: bool,
    dummy_cursor: usize,
    dummy_selection: Option<usize>,
    dummy_advances: [Vec<f32>; 3],
    dummy_offsets: [f32; 3],
    dummy_dragging: bool,
    campaign_actions: Vec<CampaignBuildAction>,
    actions: Vec<BuildingConfigCommand>,
}
impl Default for BlockConfigFragment {
    fn default() -> Self {
        Self {
            plan_config: PlanConfigFragment::default(),
            selected: None,
            visible: false,
            scale_x: 1.0,
            actor_building: None,
            actor_ref: None,
            panel: None,
            selector: None,
            hiding: false,
            elapsed: 0.0,
            animation_start: 1.0,
            display_holder: None,
            pointer: [0.0; 2],
            bounds: Bounds::default(),
            scale: 1.0,
            pressed: None,
            dummy_focus: None,
            dummy_text: std::array::from_fn(|_| String::new()),
            factory_columns: 2,
            factory_has_units: false,
            actions: Vec::new(),
            dummy_cursor: 0,
            dummy_selection: None,
            dummy_advances: std::array::from_fn(|_| Vec::new()),
            dummy_offsets: [0.0; 3],
            dummy_dragging: false,
            campaign_actions: Vec::new(),
        }
    }
}
impl BlockConfigFragment {
    pub fn take_actions(&mut self) -> Vec<BuildingConfigCommand> {
        std::mem::take(&mut self.actions)
    }
    pub fn play_ui_sound(&mut self, building: EntityId, sound: String) {
        self.actions
            .push(BuildingConfigCommand::PlayUiSound { building, sound });
    }
    pub fn has_keyboard_focus(&self) -> bool {
        self.plan_config.has_keyboard_focus()
            || self.is_shown()
                && (self.dummy_focus.is_some()
                    || self
                        .selector
                        .as_ref()
                        .is_some_and(ItemSelection::has_keyboard_focus))
    }
    pub fn campaign_building(&self) -> Option<&crate::world::BuildingRef> {
        self.selected.as_ref().and(self.actor_ref.as_ref())
    }
    pub fn set_campaign_actions(
        &mut self,
        building: &crate::world::BuildingRef,
        actions: Vec<CampaignBuildAction>,
    ) {
        if self.actor_ref.as_ref() == Some(building) {
            self.campaign_actions = actions;
        }
    }
    pub fn layout_text(&mut self, metrics: &impl TextMetrics) {
        self.plan_config.layout_text(metrics);
        if let Some(selector) = &mut self.selector {
            selector.layout_text(metrics);
        }
        if self.panel == Some(Panel::Dummy) {
            for index in 0..3 {
                self.dummy_advances[index] = (0..=self.dummy_text[index].len())
                    .map(|end| {
                        metrics.width(
                            &self.dummy_text[index][..end],
                            FontKind::Default,
                            self.scale,
                        )
                    })
                    .collect();
                if self.dummy_focus == Some(index + 2) {
                    let cursor = self.dummy_advances[index][self.dummy_cursor];
                    let width = self.dummy_cell(index + 2).width - 8.0 * self.scale;
                    if cursor < self.dummy_offsets[index] {
                        self.dummy_offsets[index] = cursor;
                    }
                    if cursor > self.dummy_offsets[index] + width {
                        self.dummy_offsets[index] = cursor - width;
                    }
                }
            }
        }
    }
    pub fn force_hide(&mut self) {
        self.plan_config.force_hide();
        self.clear_building();
    }
    fn clear_building(&mut self) {
        self.visible = false;
        self.selected = None;
        self.actor_building = None;
        self.actor_ref = None;
        self.selector = None;
        self.panel = None;
        self.hiding = false;
        self.cancel_building_pointer();
    }
    pub fn cancel_pointer(&mut self) {
        self.plan_config.cancel_pointer();
        self.cancel_building_pointer();
    }
    fn cancel_building_pointer(&mut self) {
        self.pressed = None;
        self.dummy_focus = None;
        self.dummy_dragging = false;
        if let Some(selector) = &mut self.selector {
            selector.cancel_pointer();
        }
    }
    pub fn is_shown(&self) -> bool {
        self.visible && self.selected.is_some()
    }
    pub fn selected_reference(&self) -> Option<&crate::world::BuildingRef> {
        self.selected.and(self.actor_ref.as_ref())
    }
    /// BuildingComp.onConfigureBuildTapped and the pencil-provider overrides.
    /// A false result consumes the tap without switching the selected configuration actor.
    pub fn on_configure_build_tapped(
        &mut self,
        world: &World,
        other: EntityId,
        context: &BuildingConfigContext<'_>,
    ) -> bool {
        let Some(id) = self.selected else {
            return true;
        };
        let building =
            world.resolve_building_ref(context.units, self.actor_ref.as_ref().unwrap(), None);
        let other = &world.buildings[&other];
        let block = world.resolve_block(&building.block);
        let same = building.reference == other.reference;
        let logistics = world
            .logistics
            .definitions
            .get(&building.block.object_id())
            .map(|handle| handle.borrow());
        if let Some(bridge) = logistics.as_deref().and_then(LogisticsBlock::item_bridge) {
            if world
                .logistics
                .states
                .get_ref(&other.reference)
                .and_then(LogisticsState::item_bridge)
                .is_some_and(|state| state.link == building.pos())
            {
                // Reverse in the original configure call order, then select the other bridge.
                self.configure(id, BuildingConfigValue::Integer(other.pos()));
                self.actions.push(BuildingConfigCommand::ConfigureRef {
                    building: other.reference.clone(),
                    value: BuildingConfigValue::Integer(-1),
                });
                return true;
            }
            if bridge.link_valid_buildings(world, context.units, building, other) {
                let state =
                    state_refs::state(world, context.units, &building.reference, None, None)
                        .unwrap()
                        .item_bridge()
                        .unwrap();
                let link = if state.link == other.pos() {
                    -1
                } else {
                    other.pos()
                };
                self.configure(id, BuildingConfigValue::Integer(link));
                return false;
            }
            return true;
        }
        let driver_tap = if let Some(LogisticsBlock::MassDriver(config)) = logistics.as_deref() {
            let LogisticsState::MassDriver(state) =
                state_refs::state(world, context.units, &building.reference, None, None).unwrap()
            else {
                unreachable!()
            };
            Some(state.on_configure_build_tapped(config, world, building, other))
        } else if let Some(config) = world.payloads.mass_driver(&building.block) {
            let PayloadState::Extra(PayloadExtraState::MassDriver(state)) =
                crate::ui::dialogs::building_view::payload_state(
                    world, context.units, &building.reference,
                )
            else {
                unreachable!()
            };
            Some(state.configure_tapped(building, other, world, &config))
        } else {
            None
        };
        if let Some(tap) = driver_tap {
            match tap {
                DriverConfigureTap::Configure { link, deselect } => {
                    if deselect {
                        self.hide_config();
                    }
                    self.configure(id, BuildingConfigValue::Integer(link));
                    return false;
                }
                DriverConfigureTap::Continue => return true,
            }
        }
        if let Some(node) = logistics.as_deref().and_then(LogisticsBlock::power_node) {
            if node.link_valid_buildings(world, building, other, true) {
                self.configure(id, BuildingConfigValue::Integer(other.pos()));
                return false;
            }
            if same {
                let mut points = Vec::new();
                if building.power.as_ref().unwrap().links.is_empty() {
                    for position in node.potential_links(world, building.pos()) {
                        if !crate::world::blocks::power::PowerNode::insulated(
                            world,
                            building.pos(),
                            position,
                        ) && (points.len() as i32) < node.max_nodes
                        {
                            let link = world.build_at(position).unwrap();
                            points.push(Point2::new(
                                link.tile_x() - building.tile_x(),
                                link.tile_y() - building.tile_y(),
                            ));
                        }
                    }
                }
                self.configure(id, BuildingConfigValue::Point2Array(points));
                self.hide_config();
                return false;
            }
            return true;
        }
        if matches!(
            logistics.as_deref(),
            Some(crate::world::blocks::distribution::runtime::LogisticsBlock::LandingPad(_))
        ) && (same || !LandingPadBuild::accessible(building, context.game))
        {
            self.hide_config();
            return false;
        }
        match block.subclass.as_deref() {
            Some("LogicBlock") => {
                if same || !LogicBlock::accessible(block, &context.game.rules) {
                    self.hide_config();
                    return false;
                }
                let definition = world.processors.definitions[&building.block.object_id()].borrow();
                let crate::world::blocks::logic::runtime::LogicDefinition::Processor(definition) =
                    &*definition
                else {
                    unreachable!()
                };
                if definition.valid_link(building, world, Some(other), &context.game.rules) {
                    self.configure(id, BuildingConfigValue::Integer(other.tile));
                    return false;
                }
            }
            Some("MessageBlock") => {
                if same || !MessageBlock::accessible(block, &context.game.rules) {
                    self.hide_config();
                    return false;
                }
                return true;
            }
            Some("CanvasBlock" | "LightBlock") => {
                if same {
                    self.hide_config();
                    return false;
                }
                return true;
            }
            _ => {}
        }
        if block.clear_on_double_tap && same {
            self.hide_config();
            if world
                .cargo
                .definitions
                .get(&building.block.object_id())
                .is_some_and(|handle| matches!(&*handle.borrow(), CargoDefinition::UnloadPoint(_)))
            {
                self.actions.push(BuildingConfigCommand::ConfigureRef {
                    building: self.actor_ref.as_ref().unwrap().clone(),
                    value: BuildingConfigValue::Clear,
                });
            } else {
                self.configure(id, BuildingConfigValue::Clear);
            }
            return false;
        }
        !same
    }
    pub fn hide_config(&mut self) {
        self.animation_start = self.scale_x;
        self.selected = None;
        self.hiding = true;
        self.elapsed = 0.0;
    }
    pub fn show_config(
        &mut self,
        world: &World,
        id: EntityId,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
    ) -> bool {
        let reference = world.buildings[&id].object_ref();
        self.show_config_ref(world, &reference, unlocks, context)
    }
    pub fn show_config_ref(
        &mut self,
        world: &World,
        reference: &crate::world::BuildingRef,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
    ) -> bool {
        let build = world.resolve_building_ref(context.units, reference, None);
        let id = build.id;
        let block = world.resolve_block(&build.block);
        let logistics = world
            .logistics
            .definitions
            .get(&build.block.object_id())
            .map(|definition| definition.borrow());
        if matches!(
            logistics.as_deref(),
            Some(crate::world::blocks::distribution::runtime::LogisticsBlock::Accelerator(_))
        ) {
            self.hide_config();
            self.actions.push(BuildingConfigCommand::Campaign {
                building: reference.clone(),
                command: CampaignBuildConfigCommand::ConfigureAccelerator,
            });
            return false;
        }
        if let Some(switch) = &block.switch {
            self.actions
                .push(BuildingConfigCommand::ConfigureWithSound {
                    building: build.reference.clone(),
                    value: BuildingConfigValue::Boolean(!build.enabled),
                    sound: switch.click_sound.clone(),
                });
            return false;
        }
        let panel = match block.subclass.as_deref() {
            _ if world.payloads.mass_driver(&build.block).is_some() => Panel::Links,
            _ if logistics.as_deref().is_some_and(|definition| {
                definition.power_node().is_some()
                    || definition.item_bridge().is_some()
                    || matches!(definition, LogisticsBlock::MassDriver(_))
            }) =>
            {
                Panel::Links
            }
            _ if matches!(
                logistics.as_deref(),
                Some(crate::world::blocks::distribution::runtime::LogisticsBlock::LandingPad(_))
            ) && LandingPadBuild::accessible(build, context.game) =>
            {
                Panel::Items
            }
            _ if matches!(
                logistics.as_deref(),
                Some(crate::world::blocks::distribution::runtime::LogisticsBlock::LaunchPad(_))
            ) => {
                if !context.game.is_campaign() || unlocks.is_client() {
                    self.hide_config();
                    return false;
                }
                Panel::Campaign
            }
            Some(
                "Sorter"
                | "DuctRouter"
                | "StackRouter"
                | "Unloader"
                | "DirectionalUnloader"
                | "UnitCargoUnloadPoint"
                | "ItemSource",
            ) => Panel::Items,
            Some("LiquidSource") => Panel::Liquids,
            Some("Constructor") => Panel::Constructor,
            Some("PayloadRouter") => Panel::PayloadRouter,
            Some("PayloadSource") => Panel::PayloadSource,
            Some("UnitFactory") => Panel::Factory,
            Some("Reconstructor") => {
                let definition = world.payloads.definitions[&build.block.object_id()].borrow();
                let PayloadDefinition::Units(UnitDefinition::Reconstructor(definition)) =
                    &*definition
                else {
                    unreachable!()
                };
                let PayloadState::Units(UnitState::Reconstructor(state)) =
                    crate::ui::dialogs::building_view::payload_state(
                        world,
                        context.units,
                        &reference,
                    )
                else {
                    unreachable!()
                };
                if !state.can_set_command(definition, build.team, context.units, context.game) {
                    return false;
                }
                Panel::Reconstructor
            }
            Some("LogicBlock") if LogicBlock::accessible(block, &context.game.rules) => {
                Panel::Logic
            }
            Some("MessageBlock") if MessageBlock::accessible(block, &context.game.rules) => {
                Panel::Message
            }
            Some("CanvasBlock") => Panel::Canvas,
            Some("LightBlock") => Panel::Light,
            Some("TargetDummy") => Panel::Dummy,
            Some("CoreBlock") => {
                if !context.game.rules.core_build_and_config
                    || (build.team == context.game.rules.default_team
                        && context.game.teams.cores(build.team).len() == 1)
                {
                    self.hide_config();
                    return false;
                }
                Panel::Core
            }
            _ => return false,
        };
        self.selected = Some(id);
        self.actor_building = Some(id);
        self.actor_ref = Some(build.reference.clone());
        self.panel = Some(panel);
        self.visible = true;
        self.hiding = false;
        self.elapsed = 0.0;
        self.scale_x = 0.0;
        self.animation_start = 0.0;
        self.pressed = None;
        self.dummy_focus = None;
        self.dummy_selection = None;
        self.dummy_offsets = [0.0; 3];
        self.dummy_dragging = false;
        self.campaign_actions.clear();
        if panel == Panel::Campaign {
            self.campaign_actions = crate::ui::dialogs::campaign_build_config::launch_pad_actions(
                context.game.rules.sector.unwrap(),
            );
        }
        if panel == Panel::Dummy {
            let DefenseState::TargetDummy(state) =
                crate::ui::dialogs::building_view::defense_state(world, context.units, &reference)
            else {
                unreachable!()
            };
            self.dummy_text = [
                (state.unit_armor as i32).to_string(),
                crate::arc::util::strings::auto_fixed(state.reset_time / 60.0, 2),
                (state.dummy_size / TILE_SIZE).to_string(),
            ];
        }
        if panel == Panel::Factory {
            let definition = world.payloads.definitions[&build.block.object_id()].borrow();
            let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition else {
                unreachable!()
            };
            let count = factory
                .plans
                .iter()
                .map(|plan| context.units.unit_type(plan.unit))
                .filter(|unit| {
                    unit.unlocked_now(unlocks) && !context.game.rules.is_unit_banned(unit.id)
                })
                .count();
            self.factory_columns = count.min(block.selection_columns as usize).max(2);
            self.factory_has_units = count != 0;
        }
        self.selector = if matches!(
            panel,
            Panel::Items
                | Panel::Liquids
                | Panel::Constructor
                | Panel::PayloadRouter
                | Panel::PayloadSource
                | Panel::Factory
        ) {
            let defaults = matches!(
                block.subclass.as_deref(),
                Some(
                    "DuctRouter"
                        | "StackRouter"
                        | "DirectionalUnloader"
                        | "UnitCargoUnloadPoint"
                        | "PayloadRouter"
                )
            );
            let mut selector = if defaults {
                ItemSelection::new(5, 4, true)
            } else {
                ItemSelection::new(
                    block.selection_rows as usize,
                    block.selection_columns as usize,
                    true,
                )
            };
            selector.rebuild(
                &self.contents(world, context),
                unlocks,
                context.planet,
                context.sun,
            );
            selector.scroll = block.select_scroll;
            Some(selector)
        } else {
            None
        };
        self.display_holder = self.holder(world, context.units);
        true
    }
    fn contents<'a>(
        &self,
        world: &'a World,
        context: &'a BuildingConfigContext<'_>,
    ) -> Vec<SelectableContent<'a>> {
        let building =
            world.resolve_building_ref(context.units, self.actor_ref.as_ref().unwrap(), None);
        let rules = &context.game.rules;
        let visible = |block: &crate::world::Block| {
            block.is_visible(
                rules,
                Some(context.visibility),
                context.advanced_launch_pad_unlocked,
            )
        };
        let select_block = |block: &'a crate::world::Block| SelectableContent {
            content: &block.content,
            hidden: block.is_hidden(
                rules,
                Some(context.visibility),
                context.advanced_launch_pad_unlocked,
            ),
        };
        match self.panel.unwrap() {
            Panel::Items => world
                .items
                .iter()
                .map(|item| SelectableContent {
                    content: &item.unlockable,
                    hidden: item.hidden,
                })
                .collect(),
            Panel::Liquids => world
                .liquids
                .iter()
                .map(|liquid| SelectableContent {
                    content: &liquid.unlockable,
                    hidden: liquid.hidden,
                })
                .collect(),
            Panel::Factory => {
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition
                else {
                    unreachable!()
                };
                factory
                    .plans
                    .iter()
                    .map(|plan| context.units.unit_type(plan.unit))
                    .filter(|unit| !rules.is_unit_banned(unit.id))
                    .map(|unit| SelectableContent {
                        content: &unit.unlockable,
                        hidden: unit.is_hidden(),
                    })
                    .collect()
            }
            Panel::Constructor => {
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Constructor(constructor) = &*definition else {
                    unreachable!()
                };
                if constructor.filter.is_empty() {
                    world
                        .blocks
                        .iter()
                        .filter(|block| {
                            constructor.can_produce(
                                block,
                                visible(block),
                                rules.is_block_banned(&block.reference()),
                                block.environment_buildable(Some(context.planet), context.sun),
                            )
                        })
                        .map(select_block)
                        .collect()
                } else {
                    constructor
                        .filter
                        .iter()
                        .map(|reference| select_block(world.resolve_block(reference)))
                        .collect()
                }
            }
            Panel::PayloadRouter | Panel::PayloadSource => {
                let source = self.panel == Some(Panel::PayloadSource);
                let size = world.resolve_block(&building.block).size;
                let mut contents: Vec<_> = world
                    .blocks
                    .iter()
                    .filter(|block| {
                        visible(block)
                            && !rules.is_block_banned(&block.reference())
                            && block.environment_buildable(Some(context.planet), context.sun)
                            && if source {
                                !block.removed && block.size < size && block.allowed_in_payloads
                            } else {
                                block.size <= size && block.subclass.as_deref() != Some("CoreBlock")
                            }
                    })
                    .map(select_block)
                    .collect();
                contents.extend(
                    context
                        .units
                        .unit_types
                        .values()
                        .filter(|unit| {
                            (!source || !unit.removed)
                                && !unit.is_hidden()
                                && !rules.is_unit_banned(unit.id)
                                && unit.supports_env(rules.env)
                        })
                        .map(|unit| SelectableContent {
                            content: &unit.unlockable,
                            hidden: unit.is_hidden(),
                        }),
                );
                contents
            }
            _ => Vec::new(),
        }
    }
    fn holder(&self, world: &World, units: &UnitWorld) -> Option<ContentValue> {
        if world
            .cargo
            .definitions
            .get(
                &world
                    .resolve_building_ref(units, self.actor_ref.as_ref().unwrap(), None)
                    .block
                    .object_id(),
            )
            .is_some_and(|handle| matches!(&*handle.borrow(), CargoDefinition::UnloadPoint(_)))
        {
            let body = world.cargo.state_ref(self.actor_ref.as_ref().unwrap());
            let body = body.borrow();
            let CargoState::UnloadPoint(state) = &*body else {
                unreachable!("cargo unload configuration owns its original item state");
            };
            return state.item.map(|id| {
                ContentValue::Other(ContentKey {
                    content_type: ContentType::Item,
                    id,
                })
            });
        }
        if self.panel == Some(Panel::Factory) {
            let definition = world.payloads.definitions[&world
                .resolve_building_ref(units, self.actor_ref.as_ref().unwrap(), None)
                .block
                .object_id()]
                .borrow();
            let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition else {
                unreachable!()
            };
            let PayloadState::Units(UnitState::Factory(state)) =
                crate::ui::dialogs::building_view::payload_state(
                    world,
                    units,
                    self.actor_ref.as_ref().unwrap(),
                )
            else {
                unreachable!()
            };
            state.unit_type(factory).map(|id| {
                ContentValue::Other(ContentKey {
                    content_type: ContentType::Unit,
                    id,
                })
            })
        } else if matches!(
            self.panel,
            Some(
                Panel::Items
                    | Panel::Liquids
                    | Panel::Constructor
                    | Panel::PayloadRouter
                    | Panel::PayloadSource
            )
        ) {
            match crate::world::building_configuration::configuration_for_reference(
                world,
                units,
                self.actor_ref.as_ref().unwrap(),
            )
            .expect("registered content configuration provider")
            {
                Object::Block(reference) => Some(ContentValue::Block(reference)),
                Object::Content(content_type, id) => {
                    Some(ContentValue::Other(ContentKey { content_type, id }))
                }
                Object::Null => None,
                _ => unreachable!("content selection owns a content configuration"),
            }
        } else {
            None
        }
    }
    fn commands(
        &self,
        world: &World,
        context: &BuildingConfigContext<'_>,
    ) -> (Vec<ContentId>, Option<ContentId>, usize, f32) {
        let building =
            world.resolve_building_ref(context.units, self.actor_ref.as_ref().unwrap(), None);
        match self.panel.unwrap() {
            Panel::Factory => {
                if !self.factory_has_units {
                    return (Vec::new(), None, self.factory_columns, 40.0);
                }
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition
                else {
                    unreachable!()
                };
                let PayloadState::Units(UnitState::Factory(state)) =
                    crate::ui::dialogs::building_view::payload_state(
                        world,
                        context.units,
                        self.actor_ref.as_ref().unwrap(),
                    )
                else {
                    unreachable!()
                };
                if !state.can_set_command(factory, context.units) {
                    return (Vec::new(), None, self.factory_columns, 40.0);
                }
                let unit = context.units.unit_type(state.unit_type(factory).unwrap());
                (
                    unit.commands.clone(),
                    state.command.or(unit.default_command),
                    self.factory_columns,
                    40.0,
                )
            }
            Panel::Reconstructor => {
                let definition = world.payloads.definitions[&building.block.object_id()].borrow();
                let PayloadDefinition::Units(UnitDefinition::Reconstructor(definition)) =
                    &*definition
                else {
                    unreachable!()
                };
                let PayloadState::Units(UnitState::Reconstructor(state)) =
                    crate::ui::dialogs::building_view::payload_state(
                        world,
                        context.units,
                        self.actor_ref.as_ref().unwrap(),
                    )
                else {
                    unreachable!()
                };
                let unit = state
                    .output_unit(definition, building.team, context.units, context.game)
                    .map(|id| context.units.unit_type(id));
                (
                    unit.map_or_else(
                        || {
                            world
                                .unit_commands
                                .iter()
                                .map(|command| command.id)
                                .collect()
                        },
                        |unit| unit.commands.clone(),
                    ),
                    state
                        .command
                        .or_else(|| unit.and_then(|unit| unit.default_command)),
                    5,
                    44.0,
                )
            }
            _ => (Vec::new(), None, 1, 40.0),
        }
    }
    pub fn update(
        &mut self,
        delta_seconds: f32,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        scale: f32,
        margins: [f32; 2],
        world_to_screen: impl Fn(f32, f32) -> [f32; 2],
    ) {
        self.plan_config.update(delta_seconds, world, scale, &world_to_screen);
        if !self.visible {
            return;
        }
        self.elapsed += delta_seconds;
        let progress = (self.elapsed / if self.hiding { 0.06 } else { 0.07 }).clamp(0.0, 1.0);
        let interpolation = 1.0 - (1.0 - progress).powi(3);
        let target = if self.hiding { 0.0 } else { 1.0 };
        self.scale_x = self.animation_start + (target - self.animation_start) * interpolation;
        if self.hiding && progress >= 1.0 {
            self.clear_building();
            return;
        }
        let Some(_) = self.selected else {
            return;
        };
        let build =
            world.resolve_building_ref(context.units, self.actor_ref.as_ref().unwrap(), None);
        let block = world.resolve_block(&build.block);
        if block.is_air()
            || !world.building_is_valid(build)
            || (self.panel == Some(Panel::Core) && !context.game.rules.core_build_and_config)
        {
            self.hide_config();
            return;
        }
        self.display_holder = self.holder(world, context.units);
        self.scale = scale;
        // MessageBuild.updateTableAlign anchors the pencil above the sign;
        // the other BuildingComp configuration tables hang below the block.
        let above = self.panel == Some(Panel::Message);
        let offset = block.size as f32 * TILE_SIZE / 2.0 + 1.0;
        let point = world_to_screen(build.x, build.y + if above { offset } else { -offset });
        let center = point[0] - margins[0];
        let anchor = point[1] - margins[1];
        let (commands, _, columns, cell) = self.commands(world, context);
        let command_height = commands.len().div_ceil(columns) as f32 * cell * scale;
        let contents = self.contents(world, context);
        let count = self.selector.as_ref().map_or(0, |selector| {
            selector
                .filtered(&contents, unlocks, context.planet, context.sun)
                .len()
        });
        let (width, height) = match self.panel.unwrap() {
            // Link blocks inherit Building.buildConfiguration: an empty table
            // keeps world selection active without adding a screen-space widget.
            Panel::Links => (0.0, 0.0),
            Panel::Dummy => (360.0 * scale, 188.0 * scale),
            Panel::Core => (96.0 * scale, 64.0 * scale),
            Panel::Reconstructor => (commands.len().min(5) as f32 * cell * scale, command_height),
            Panel::Factory if !self.factory_has_units => (80.0 * scale, 40.0 * scale),
            Panel::Logic | Panel::Canvas | Panel::Message | Panel::Light => {
                (40.0 * scale, 40.0 * scale)
            }
            Panel::Campaign => (
                self.campaign_actions.len() as f32 * 40.0 * scale,
                40.0 * scale,
            ),
            _ => {
                let selector = self.selector.as_mut().unwrap();
                let width = selector.columns as f32 * 40.0 * scale;
                selector.set_bounds(center - width / 2.0, anchor, scale, count);
                (
                    width,
                    selector.bounds().height
                        + command_height
                        + if commands.is_empty() {
                            0.0
                        } else {
                            4.0 * scale
                        }
                        + if self.campaign_actions.is_empty() {
                            0.0
                        } else {
                            40.0 * scale
                        },
                )
            }
        };
        let bottom = if above { anchor } else { anchor - height };
        self.bounds = Bounds::new(center - width / 2.0, bottom, width, height);
    }
    pub fn has_config_mouse(&self, point: [f32; 2]) -> bool {
        self.plan_config.has_mouse(point)
            || self.visible && self.scale_x != 0.0 && {
                let point = self.actor_point(point);
                self.bounds.contains(point[0], point[1])
            }
    }
    pub fn item_tooltip_targets(&self) -> Vec<crate::arc::scene::ui::tooltip::TooltipTarget> {
        if self.plan_config.is_shown() {
            return self.plan_config.tooltip_targets();
        }
        if self.is_shown() && self.scale_x > 0.0 {
            if let Some(selector) = &self.selector {
                return selector.tooltip_targets(self.scale_x);
            }
        }
        Vec::new()
    }
    pub fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.plan_config.has_scroll_focus(point)
            || self.visible
                && self.scale_x != 0.0
                && self
                    .selector
                    .as_ref()
                    .is_some_and(|selector| selector.has_scroll_focus(self.actor_point(point)))
    }
    fn actor_point(&self, point: [f32; 2]) -> [f32; 2] {
        let origin = self.bounds.x + self.bounds.width / 2.0;
        [(point[0] - origin) / self.scale_x + origin, point[1]]
    }
    fn command_cell(&self, index: usize, columns: usize, size: f32, count: usize) -> Bounds {
        let size = size * self.scale;
        Bounds::new(
            self.bounds.x + (index % columns) as f32 * size,
            self.bounds.y + (count.div_ceil(columns) - index / columns - 1) as f32 * size,
            size,
            size,
        )
    }
    fn campaign_hit(&self, [x, y]: [f32; 2]) -> Option<usize> {
        let count = self.campaign_actions.len();
        (0..count).find(|&index| self.command_cell(index, count, 40.0, count).contains(x, y))
    }
    fn dummy_cell(&self, index: usize) -> Bounds {
        Bounds::new(
            self.bounds.x + (if index < 2 { 8.0 } else { 120.0 }) * self.scale,
            self.bounds.y + self.bounds.height
                - (index as f32 + 1.0) * 34.0 * self.scale
                - 8.0 * self.scale,
            (if index < 2 { 344.0 } else { 200.0 }) * self.scale,
            32.0 * self.scale,
        )
    }
    fn hit(
        &self,
        point: [f32; 2],
        world: &World,
        context: &BuildingConfigContext<'_>,
    ) -> Option<Hit> {
        let contains = |bounds: Bounds| bounds.contains(point[0], point[1]);
        if let Some(index) = self.campaign_hit(point)
            && self.campaign_actions[index].enabled
        {
            return Some(Hit::Campaign(index));
        }
        match self.panel.unwrap() {
            Panel::Logic | Panel::Canvas | Panel::Message | Panel::Light => {
                contains(self.bounds).then_some(Hit::Pencil)
            }
            Panel::Factory | Panel::Reconstructor => {
                let (commands, _, columns, size) = self.commands(world, context);
                commands
                    .iter()
                    .enumerate()
                    .find(|(index, _)| {
                        contains(self.command_cell(*index, columns, size, commands.len()))
                    })
                    .map(|(_, command)| Hit::Command(*command))
            }
            Panel::Core => Team::base_teams()
                .iter()
                .enumerate()
                .find(|(index, _)| contains(self.command_cell(*index, 3, 32.0, 6)))
                .map(|(_, team)| Hit::Team(team.id)),
            Panel::Dummy => (0..5)
                .find(|&index| contains(self.dummy_cell(index)))
                .map(Hit::Dummy),
            _ => None,
        }
    }
    fn configure(&mut self, _building: EntityId, value: BuildingConfigValue) {
        self.actions.push(BuildingConfigCommand::ConfigureRef {
            building: self.actor_ref.as_ref().unwrap().clone(),
            value,
        });
    }
    /// Read the actual config actor listeners separately from hasConfigMouse:
    /// visible padding can block a world listener without consuming its event.
    pub fn consumes_pointer_down(
        &self,
        left_button: bool,
        point: [f32; 2],
        world: &World,
        context: &BuildingConfigContext<'_>,
    ) -> bool {
        if self.plan_config.consumes_pointer_down(point, left_button) {
            return true;
        }
        if self.selected.is_none() || self.scale_x == 0.0 {
            return false;
        }
        let point = self.actor_point(point);
        self.selector
            .as_ref()
            .is_some_and(|selector| selector.consumes_pointer_down(point, left_button))
            || left_button && self.hit(point, world, context).is_some()
    }
    pub fn input(
        &mut self,
        event: UiInput,
        world: &mut World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
    ) -> bool {
        if let UiInput::PointerMoved { x, y } = event {
            self.pointer = [x, y];
        }
        if !self.plan_config.is_shown() && (self.selected.is_none() || self.scale_x == 0.0) {
            return false;
        }
        let keyboard = matches!(
            event,
            UiInput::Text(_)
                | UiInput::KeyBackspace
                | UiInput::KeyDelete
                | UiInput::KeyLeft
                | UiInput::KeyRight
                | UiInput::KeyHome
                | UiInput::KeyEnd
                | UiInput::KeyUp
                | UiInput::KeyDown
                | UiInput::KeyTab
                | UiInput::SelectAll
                | UiInput::KeyEnter
                | UiInput::KeyShiftEnter
        );
        let captured = if keyboard {
            self.has_keyboard_focus()
        } else {
            matches!(
                event,
                UiInput::PointerMoved { .. }
                    | UiInput::PointerDown
                    | UiInput::PointerUp
                    | UiInput::Scroll { .. }
            ) && self.has_config_mouse(self.pointer)
        };
        if self.plan_config.is_shown() {
            self.plan_config.input(event, self.pointer, world, unlocks, context);
            return captured;
        }
        let id = self.selected.unwrap();
        let point = self.actor_point(self.pointer);
        if matches!(event, UiInput::PointerMoved { .. }) && self.dummy_dragging {
            let index = self.dummy_focus.unwrap();
            let x = point[0] - self.dummy_cell(index).x - 4.0 * self.scale
                + self.dummy_offsets[index - 2];
            self.dummy_cursor = self.dummy_advances[index - 2]
                .iter()
                .enumerate()
                .min_by(|(_, a), (_, b)| (*a - x).abs().total_cmp(&(*b - x).abs()))
                .map_or(0, |(index, _)| index);
        }
        let block = world
            .resolve_building_ref(context.units, self.actor_ref.as_ref().unwrap(), None)
            .block
            .clone();
        let before = self.actions.len();
        if self.selector.is_some() {
            let holder = self.holder(world, context.units);
            let items = self.contents(world, context);
            let selector = self.selector.as_mut().unwrap();
            selector.input(
                UiInput::PointerMoved {
                    x: point[0],
                    y: point[1],
                },
                holder.as_ref(),
                &items,
                unlocks,
                context.planet,
                context.sun,
            );
            let forwarded = if matches!(event, UiInput::PointerMoved { .. }) {
                UiInput::PointerMoved {
                    x: point[0],
                    y: point[1],
                }
            } else {
                event.clone()
            };
            let change = selector.input(
                forwarded,
                holder.as_ref(),
                &items,
                unlocks,
                context.planet,
                context.sun,
            );
            let close = selector.close_select;
            let scroll = selector.scroll;
            world.resolve_block_mut(&block).select_scroll = scroll;
            if let Some(content) = change {
                let value = if self.panel == Some(Panel::Factory) {
                    let definition = world.payloads.definitions[&block.object_id()].borrow();
                    let PayloadDefinition::Units(UnitDefinition::Factory(factory)) = &*definition
                    else {
                        unreachable!()
                    };
                    BuildingConfigValue::Integer(content.map_or(-1, |content| {
                        let ContentValue::Other(content) = content else {
                            unreachable!("factory selector contains unit types");
                        };
                        factory
                            .plans
                            .iter()
                            .position(|plan| plan.unit == content.id)
                            .unwrap() as i32
                    }))
                } else {
                    content.map_or(BuildingConfigValue::Clear, BuildingConfigValue::Content)
                };
                if world
                    .cargo
                    .definitions
                    .get(&block.object_id())
                    .is_some_and(|handle| {
                        matches!(&*handle.borrow(), CargoDefinition::UnloadPoint(_))
                    })
                {
                    self.actions.push(BuildingConfigCommand::ConfigureRef {
                        building: self.actor_ref.as_ref().unwrap().clone(),
                        value,
                    });
                } else {
                    self.configure(id, value);
                }
                if close {
                    self.hide_config();
                }
                return true;
            }
        }
        match event {
            UiInput::PointerDown => {
                self.pressed = self.hit(point, world, context);
                self.dummy_focus = match self.pressed {
                    Some(Hit::Dummy(index @ 2..=4)) => Some(index),
                    _ => None,
                };
                self.dummy_selection = None;
                if let Some(index) = self.dummy_focus {
                    let x = point[0] - self.dummy_cell(index).x - 4.0 * self.scale
                        + self.dummy_offsets[index - 2];
                    self.dummy_cursor = self.dummy_advances[index - 2]
                        .iter()
                        .enumerate()
                        .min_by(|(_, a), (_, b)| (*a - x).abs().total_cmp(&(*b - x).abs()))
                        .map_or(0, |(index, _)| index);
                    self.dummy_selection = Some(self.dummy_cursor);
                    self.dummy_dragging = true;
                }
            }
            UiInput::PointerUp => {
                self.dummy_dragging = false;
                let pressed = self.pressed.take();
                if pressed == self.hit(point, world, context) {
                    match pressed {
                        Some(Hit::Pencil) => {
                            self.actions.push(match self.panel.unwrap() {
                                Panel::Logic => BuildingConfigCommand::OpenLogic { building: self.actor_ref.as_ref().unwrap().clone() },
                                Panel::Canvas => BuildingConfigCommand::OpenCanvas { building: self.actor_ref.as_ref().unwrap().clone() },
                                Panel::Message => {
                                    BuildingConfigCommand::EditMessage { building: self.actor_ref.as_ref().unwrap().clone() }
                                }
                                Panel::Light => {
                                    let Object::Integer(color) = crate::world::building_configuration::configuration_for_reference(world, context.units, self.actor_ref.as_ref().unwrap())
                                        .expect("light configuration provider")
                                    else {
                                        unreachable!()
                                    };
                                    BuildingConfigCommand::PickLightColor {
                                        building: self.actor_ref.as_ref().unwrap().clone(),
                                        color,
                                    }
                                }
                                _ => unreachable!(),
                            });
                            if matches!(self.panel, Some(Panel::Message | Panel::Light)) {
                                self.hide_config();
                            }
                        }
                        Some(Hit::Command(command)) => {
                            self.configure(id, BuildingConfigValue::UnitCommand(command));
                            if self.panel == Some(Panel::Reconstructor) {
                                self.hide_config();
                            }
                        }
                        Some(Hit::Team(team))
                            if team
                                != world
                                    .resolve_building_ref(
                                        context.units,
                                        self.actor_ref.as_ref().unwrap(),
                                        None,
                                    )
                                    .team =>
                        {
                            self.configure(id, BuildingConfigValue::Integer(team as i32))
                        }
                        Some(Hit::Dummy(index @ 0..=1)) => {
                            let DefenseState::TargetDummy(state) =
                                crate::ui::dialogs::building_view::defense_state(
                                    world,
                                    context.units,
                                    self.actor_ref.as_ref().unwrap(),
                                )
                            else {
                                unreachable!()
                            };
                            let mut values = state.config(
                                world
                                    .resolve_building_ref(
                                        context.units,
                                        self.actor_ref.as_ref().unwrap(),
                                        None,
                                    )
                                    .team,
                            );
                            values[index] = 1 - values[index];
                            self.configure(id, BuildingConfigValue::Ints(values.to_vec()));
                        }
                        Some(Hit::Campaign(index)) => {
                            self.actions.push(BuildingConfigCommand::Campaign {
                                building: self.actor_ref.as_ref().unwrap().clone(),
                                command: self.campaign_actions[index].command.clone(),
                            });
                            if self.panel == Some(Panel::Campaign) {
                                self.hide_config();
                            }
                        }
                        _ => {}
                    }
                }
            }
            UiInput::Text(text) if self.dummy_focus.is_some() => {
                let index = self.dummy_focus.unwrap();
                self.erase_dummy_selection(index);
                let field = &mut self.dummy_text[index - 2];
                for character in text.chars() {
                    if character.is_ascii_digit()
                        || (index != 2 && character == '.' && !field.contains('.'))
                    {
                        field.insert(self.dummy_cursor, character);
                        self.dummy_cursor += 1;
                    }
                }
                self.submit_dummy(world, context, id, index);
            }
            UiInput::KeyBackspace if self.dummy_focus.is_some() => {
                let index = self.dummy_focus.unwrap();
                if !self.erase_dummy_selection(index) && self.dummy_cursor > 0 {
                    self.dummy_cursor -= 1;
                    self.dummy_text[index - 2].remove(self.dummy_cursor);
                }
                self.submit_dummy(world, context, id, index);
            }
            UiInput::KeyDelete if self.dummy_focus.is_some() => {
                let index = self.dummy_focus.unwrap();
                if !self.erase_dummy_selection(index)
                    && self.dummy_cursor < self.dummy_text[index - 2].len()
                {
                    self.dummy_text[index - 2].remove(self.dummy_cursor);
                }
                self.submit_dummy(world, context, id, index);
            }
            UiInput::SelectAll if self.dummy_focus.is_some() => {
                self.dummy_selection = Some(0);
                self.dummy_cursor = self.dummy_text[self.dummy_focus.unwrap() - 2].len();
            }
            UiInput::KeyHome if self.dummy_focus.is_some() => {
                self.dummy_selection = None;
                self.dummy_cursor = 0;
            }
            UiInput::KeyEnd if self.dummy_focus.is_some() => {
                self.dummy_selection = None;
                self.dummy_cursor = self.dummy_text[self.dummy_focus.unwrap() - 2].len();
            }
            UiInput::KeyLeft if self.dummy_focus.is_some() => {
                self.dummy_selection = None;
                self.dummy_cursor = self.dummy_cursor.saturating_sub(1);
            }
            UiInput::KeyRight if self.dummy_focus.is_some() => {
                self.dummy_selection = None;
                self.dummy_cursor = (self.dummy_cursor + 1)
                    .min(self.dummy_text[self.dummy_focus.unwrap() - 2].len());
            }
            _ => {}
        }
        self.actions.len() != before || captured
    }
    fn erase_dummy_selection(&mut self, index: usize) -> bool {
        let Some(anchor) = self.dummy_selection.take() else {
            return false;
        };
        let start = anchor.min(self.dummy_cursor);
        let end = anchor.max(self.dummy_cursor);
        self.dummy_text[index - 2].replace_range(start..end, "");
        self.dummy_cursor = start;
        start != end
    }
    fn dummy_value(&self, index: usize) -> Option<i32> {
        let text = &self.dummy_text[index - 2];
        match index {
            2 => text.parse::<i32>().ok().filter(|&value| value < 100_000),
            3 => text
                .parse::<f32>()
                .ok()
                .filter(|value| *value >= 0.0)
                .map(|value| (value * 60.0) as i32),
            4 => text
                .parse::<f32>()
                .ok()
                .filter(|value| *value >= 0.1 && *value <= TargetDummy::MAX_DUMMY_SIZE)
                .map(|value| (value * TILE_SIZE).to_bits() as i32),
            _ => unreachable!(),
        }
    }
    fn submit_dummy(
        &mut self,
        world: &World,
        context: &BuildingConfigContext<'_>,
        id: EntityId,
        index: usize,
    ) {
        if let Some(value) = self.dummy_value(index) {
            let DefenseState::TargetDummy(state) = crate::ui::dialogs::building_view::defense_state(
                world,
                context.units,
                self.actor_ref.as_ref().unwrap(),
            ) else {
                unreachable!()
            };
            self.configure(
                id,
                BuildingConfigValue::Ints(
                    state
                        .configure_int(
                            world
                                .resolve_building_ref(
                                    context.units,
                                    self.actor_ref.as_ref().unwrap(),
                                    None,
                                )
                                .team,
                            index,
                            value,
                        )
                        .to_vec(),
                ),
            );
        }
    }
    pub fn tooltip(
        &self,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        bundle: &Bundle,
    ) -> Option<String> {
        if !self.is_shown() || self.scale_x == 0.0 {
            return None;
        }
        if let Some(Hit::Command(command)) =
            self.hit(self.actor_point(self.pointer), world, context)
        {
            return Some(
                world.unit_commands[command as usize]
                    .localized(bundle)
                    .to_string(),
            );
        }
        if let Some(index) = self.campaign_hit(self.actor_point(self.pointer)) {
            return (!self.campaign_actions[index].label.is_empty())
                .then(|| self.campaign_actions[index].label.clone());
        }
        self.selector.as_ref().and_then(|selector| {
            selector.tooltip(
                &self.contents(world, context),
                unlocks,
                context.planet,
                context.sun,
            )
        })
    }
    pub fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        if self.visible {
            self.draw_building(list, world, unlocks, context, bundle, styles);
        }
        self.plan_config.draw(list, world, unlocks, context, bundle, styles);
    }
    fn draw_building(
        &self,
        list: &mut DrawList,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        list.z = crate::graphics::Layer::MAX + 1.0;
        let origin = self.bounds.x + self.bounds.width / 2.0;
        list.push_transform(crate::arc::math::Mat::from_values([
            self.scale_x,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            origin * (1.0 - self.scale_x),
            0.0,
            1.0,
        ]));
        let point = if self.scale_x == 0.0 {
            self.pointer
        } else {
            self.actor_point(self.pointer)
        };
        let button = |list: &mut DrawList, bounds: Bounds, checked: bool, hit: Hit, style: &str| {
            let state = if self.pressed == Some(hit) {
                "down"
            } else if checked {
                "checked"
            } else if bounds.contains(point[0], point[1]) {
                "over"
            } else {
                "up"
            };
            styles
                .get(style)
                .drawable(state)
                .unwrap()
                .draw(list, bounds, self.scale, 1.0);
        };
        if let Some(selector) = &self.selector {
            let items = self.contents(world, context);
            if self.panel == Some(Panel::Factory) && !self.factory_has_units {
                styles.drawables["black3"].draw(list, self.bounds, self.scale, 1.0);
                list.color = rgba(0xbfbfbfff);
                list.text(
                    bundle.resolve("@none"),
                    [origin, self.bounds.y + self.bounds.height / 2.0],
                    self.scale,
                    0.0,
                    align::CENTER,
                    FontKind::Default,
                );
            } else {
                selector.draw(
                    list,
                    self.display_holder.as_ref(),
                    &items,
                    unlocks,
                    context.planet,
                    context.sun,
                    bundle,
                    styles,
                );
            }
        }
        if !self.campaign_actions.is_empty() {
            let launch = self.panel == Some(Panel::Campaign);
            if !launch {
                styles.drawables["black6"].draw(
                    list,
                    Bounds::new(self.bounds.x, self.bounds.y, self.bounds.width, 40.0 * self.scale),
                    self.scale,
                    1.0,
                );
            }
            let style = if launch { "cleari" } else { "clearNonei" };
            let count = self.campaign_actions.len();
            for (index, action) in self.campaign_actions.iter().enumerate() {
                let bounds = self.command_cell(index, count, 40.0, count);
                let tint = if action.enabled {
                    button(list, bounds, false, Hit::Campaign(index), style);
                    WHITE
                } else {
                    let style = styles.get(style);
                    style.drawable("disabled").unwrap().draw(list, bounds, self.scale, 1.0);
                    style.color("imageDisabledColor").unwrap()
                };
                if let Some(icon) = action.icon {
                    if launch {
                        list.color = tint;
                        crate::ui::icon_draw::centered(
                            list,
                            crate::ui::fonts::icon_code(icon).unwrap(),
                            [bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0],
                        );
                    } else {
                        crate::ui::styles::Drawable::Icon(icon)
                            .draw_tinted(list, bounds, self.scale, tint, 1.0);
                    }
                }
            }
        }
        match self.panel.unwrap() {
            Panel::Factory | Panel::Reconstructor => {
                let (commands, checked, columns, cell) = self.commands(world, context);
                if !commands.is_empty() {
                    let height = commands.len().div_ceil(columns) as f32 * cell * self.scale;
                    let bounds = Bounds::new(
                        self.bounds.x,
                        self.bounds.y,
                        if self.panel == Some(Panel::Factory) {
                            self.bounds.width
                        } else {
                            columns as f32 * cell * self.scale
                        },
                        height,
                    );
                    styles.drawables["black6"].draw(list, bounds, self.scale, 1.0);
                    if self.panel == Some(Panel::Factory) {
                        list.color = rgba(0x7f7f7fff);
                        list.rect(
                            bounds.x,
                            bounds.y + bounds.height,
                            bounds.width,
                            4.0 * self.scale,
                        );
                    }
                    for (index, command) in commands.iter().enumerate() {
                        let bounds = self.command_cell(index, columns, cell, commands.len());
                        button(
                            list,
                            bounds,
                            checked == Some(*command),
                            Hit::Command(*command),
                            "clearNoneTogglei",
                        );
                        world.unit_commands[*command as usize]
                            .get_icon()
                            .draw(list, bounds, self.scale, 1.0);
                    }
                }
            }
            Panel::Logic | Panel::Canvas | Panel::Message | Panel::Light => {
                button(list, self.bounds, false, Hit::Pencil, "cleari");
                crate::ui::styles::Drawable::Icon("pencil").draw(
                    list,
                    self.bounds,
                    self.scale,
                    1.0,
                );
            }
            Panel::Core => {
                for (index, team) in Team::base_teams().iter().enumerate() {
                    let bounds = self.command_cell(index, 3, 32.0, 6);
                    button(
                        list,
                        bounds,
                        world
                            .resolve_building_ref(
                                context.units,
                                self.actor_ref.as_ref().unwrap(),
                                None,
                            )
                            .team
                            == team.id,
                        Hit::Team(team.id),
                        "clearTogglei",
                    );
                    list.color = team.color;
                    list.rect(
                        bounds.x + 4.0 * self.scale,
                        bounds.y + 4.0 * self.scale,
                        24.0 * self.scale,
                        24.0 * self.scale,
                    );
                }
            }
            Panel::Dummy => {
                let DefenseState::TargetDummy(state) =
                    crate::ui::dialogs::building_view::defense_state(
                        world,
                        context.units,
                        self.actor_ref.as_ref().unwrap(),
                    )
                else {
                    unreachable!()
                };
                styles.drawables["black6"].draw(list, self.bounds, self.scale, 1.0);
                for (index, label) in [
                    "@rules.enemyteam",
                    "@stat.flying",
                    "@stat.armor",
                    "@stat.resettime",
                    "@stat.hitsize",
                ]
                .iter()
                .enumerate()
                {
                    let cell = self.dummy_cell(index);
                    if index < 2 {
                        let checked = if index == 0 {
                            state.unit_team
                                != world
                                    .resolve_building_ref(
                                        context.units,
                                        self.actor_ref.as_ref().unwrap(),
                                        None,
                                    )
                                    .team
                        } else {
                            state.boosting
                        };
                        styles
                            .get("defaultCheck")
                            .drawable(if checked { "checkboxOn" } else { "checkboxOff" })
                            .unwrap()
                            .draw(
                                list,
                                Bounds::new(
                                    cell.x,
                                    cell.y + 4.0 * self.scale,
                                    24.0 * self.scale,
                                    24.0 * self.scale,
                                ),
                                self.scale,
                                1.0,
                            );
                    } else {
                        styles
                            .get("defaultField")
                            .drawable(if self.dummy_value(index).is_some() {
                                "background"
                            } else {
                                "invalidBackground"
                            })
                            .unwrap()
                            .draw(list, cell, self.scale, 1.0);
                        list.push_clip(cell.rect());
                        if self.dummy_focus == Some(index) {
                            if let Some(anchor) = self.dummy_selection {
                                let start = anchor.min(self.dummy_cursor);
                                let end = anchor.max(self.dummy_cursor);
                                let positions = &self.dummy_advances[index - 2];
                                styles
                                    .get("defaultField")
                                    .drawable("selection")
                                    .unwrap()
                                    .draw(
                                        list,
                                        Bounds::new(
                                            cell.x + 4.0 * self.scale + positions[start]
                                                - self.dummy_offsets[index - 2],
                                            cell.y + 4.0 * self.scale,
                                            positions[end] - positions[start],
                                            cell.height - 8.0 * self.scale,
                                        ),
                                        self.scale,
                                        1.0,
                                    );
                            }
                        }
                        list.color = WHITE;
                        list.text(
                            &self.dummy_text[index - 2],
                            [
                                cell.x + 4.0 * self.scale - self.dummy_offsets[index - 2],
                                cell.y + cell.height / 2.0,
                            ],
                            self.scale,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                        if self.dummy_focus == Some(index) {
                            styles.get("defaultField").drawable("cursor").unwrap().draw(
                                list,
                                Bounds::new(
                                    cell.x
                                        + 4.0 * self.scale
                                        + self.dummy_advances[index - 2][self.dummy_cursor]
                                        - self.dummy_offsets[index - 2],
                                    cell.y + 4.0 * self.scale,
                                    self.scale,
                                    cell.height - 8.0 * self.scale,
                                ),
                                self.scale,
                                1.0,
                            );
                        }
                        list.pop_clip();
                    }
                    list.color = WHITE;
                    list.text(
                        bundle.resolve(label),
                        [
                            self.bounds.x + (if index < 2 { 40.0 } else { 8.0 }) * self.scale,
                            cell.y + cell.height / 2.0,
                        ],
                        self.scale,
                        0.0,
                        align::LEFT,
                        FontKind::Default,
                    );
                    if index >= 3 {
                        list.text(
                            bundle.resolve(if index == 3 {
                                "@unit.seconds"
                            } else {
                                "@unit.blocks"
                            }),
                            [
                                cell.x + cell.width + 8.0 * self.scale,
                                cell.y + cell.height / 2.0,
                            ],
                            self.scale,
                            0.0,
                            align::LEFT,
                            FontKind::Default,
                        );
                    }
                }
            }
            _ => {}
        }
        list.pop_transform();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::{Block, BlockClass, BlockStore, Building, blocks::distribution::ItemBridge};

    #[test]
    fn bridge_world_selection_reverses_a_link_through_two_ordered_configures() {
        let mut blocks = BlockStore::new();
        blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let bridge = blocks.declare(Block::new(1, "bridge"), BlockClass::ItemBridge);
        let mut world = World::new(blocks, 0, 0);
        world.resize(5, 1);
        world.register_logistics_block(
            &bridge,
            LogisticsBlock::ItemBridge(ItemBridge {
                range: 4,
                ..Default::default()
            }),
        );
        for x in [1, 4] {
            let block = world.blocks.resolve(&bridge);
            let mut building = Building::new(block, 1, (0, 0), 0);
            building.set_id(x);
            let tile = world.tiles.getn_mut(x, 0);
            tile.block = bridge.clone();
            tile.build = Some(building.object_ref());
            building.set_tile(tile, block, 0);
            world.buildings.insert(x, building);
            world.initialize_new_logistics_state_for(x);
        }
        let left = world.buildings[&1].pos();
        let right = world.buildings[&4].pos();
        world.configure_item_bridge(left, right);
        let units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let game = GameState::default();
        let context = BuildingConfigContext {
            units: &units,
            game: &game,
            visibility: &crate::core::logic::build_visibility_for(&world, &game, false),
            advanced_launch_pad_unlocked: false,
            planet: 0,
            sun: 0,
        };
        let unlocks = crate::ctype::RuntimeUnlockContext {
            state: &game,
            network_client: false,
            settings: &mut crate::arc::settings::Settings::new(),
            unlocked_event: |_| {},
        };
        let mut panel = BlockConfigFragment::default();
        assert!(panel.show_config(&world, 4, &unlocks, &context));
        assert!(panel.on_configure_build_tapped(&world, 1, &context));
        let configure = |id, target| BuildingConfigCommand::ConfigureRef {
            building: world.buildings[&id].object_ref(),
            value: BuildingConfigValue::Integer(target),
        };
        assert_eq!(panel.take_actions(), [configure(4, left), configure(1, -1)]);
        assert!(panel.show_config(&world, 1, &unlocks, &context));
        assert!(!panel.on_configure_build_tapped(&world, 4, &context));
        assert_eq!(panel.take_actions(), [configure(1, -1)]);
    }
}
