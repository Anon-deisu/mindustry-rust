// Source: core/src/mindustry/ui/fragments/PlanConfigFragment.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/world/blocks/units/UnitFactory.java
// Source: core/src/mindustry/world/blocks/payloads/Constructor.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadRouter.java
// Source: core/src/mindustry/world/blocks/payloads/PayloadSource.java
use super::block_config_fragment::{BuildingConfigContext, BuildingConfigValue};
use crate::{
    arc::{math::Mat, scene::ui::tooltip::TooltipTarget},
    core::World,
    ctype::{ContentKey, ContentType, ContentValue, UnlockContext},
    entities::{UnitWorld, comp::Player, units::BuildPlanRef},
    graphics::{Layer, draw::DrawList},
    io::type_io::Object,
    ui::{
        Bundle, Styles, UiInput,
        element::TextMetrics,
        item_selection::{ItemSelection, SelectableContent},
    },
    world::{
        Block, TILE_SIZE,
        blocks::{
            distribution::runtime::LogisticsBlock,
            payloads::{PayloadContent, PayloadDefinition, payload_source::PayloadSourceSelection},
            units::{CargoDefinition, UnitDefinition},
        },
    },
};
use std::rc::Rc;

/// Stored separately from the building actor: a plan has no building or tileConfig RPC.
#[derive(Default)]
pub struct PlanConfigFragment {
    selected: Option<BuildPlanRef>,
    table: Option<PlanTable>,
}

struct PlanTable {
    selector: ItemSelection,
    options: Vec<ContentValue>,
    packed_count: usize,
    elapsed: f32,
    scale_x: f32,
    closing_from: Option<f32>,
}

impl PlanConfigFragment {
    pub fn show_config(
        &mut self,
        plan: BuildPlanRef,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
    ) {
        if self.selected.as_ref().is_some_and(|old| old.ptr_eq(&plan))
            || plan.borrow().block.is_none()
        {
            self.hide();
            return;
        }
        let block = world.resolve_block(plan.borrow().block.as_ref().unwrap());
        if !block.configurable {
            return;
        }
        self.selected = Some(plan);
        self.table = None;
        let options = plan_configs(block, world, context);
        if options.is_empty() {
            return;
        }
        let items = contents(&options, world, context);
        let mut selector = ItemSelection::new(
            block.selection_rows as usize,
            block.selection_columns as usize,
            true,
        );
        selector.rebuild(&items, unlocks, context.planet, context.sun);
        // Table.pack() runs once. Searching changes the pane contents, not its anchor.
        let packed_count = selector
            .filtered(&items, unlocks, context.planet, context.sun)
            .len();
        self.table = Some(PlanTable {
            selector,
            options,
            packed_count,
            elapsed: 0.0,
            scale_x: 0.0,
            closing_from: None,
        });
    }

    pub fn hide(&mut self) {
        self.selected = None;
        if let Some(table) = &mut self.table {
            table.selector.cancel_pointer();
            table.closing_from = Some(table.scale_x);
            table.elapsed = 0.0;
        }
    }

    pub fn force_hide(&mut self) {
        self.selected = None;
        self.table = None;
    }

    pub(crate) fn validate(
        &mut self,
        selection: &[BuildPlanRef],
        player: &Player,
        world: &World,
        units: &UnitWorld,
    ) {
        let Some(plan) = &self.selected else { return };
        if plan.borrow().is_done(world)
            || !(selection.iter().any(|other| other.ptr_eq(plan))
                || player.dead(world, units)
                || player
                    .unit(world, units)
                    .unwrap()
                    .plans
                    .iter()
                    .any(|other| other.ptr_eq(plan)))
        {
            self.hide();
        }
    }

    pub(super) fn update(
        &mut self,
        delta_seconds: f32,
        world: &World,
        scale: f32,
        world_to_screen: &impl Fn(f32, f32) -> [f32; 2],
    ) {
        let Some(table) = &mut self.table else { return };
        table.elapsed += delta_seconds;
        if let Some(start) = table.closing_from {
            table.scale_x = start * (1.0 - table.elapsed / 0.06).max(0.0).powi(3);
            if table.elapsed >= 0.06 {
                self.table = None;
            }
            return;
        }
        table.scale_x = 1.0 - (1.0 - table.elapsed / 0.07).max(0.0).powi(3);
        let plan = self.selected.as_ref().unwrap().borrow();
        let block = world.resolve_block(plan.block.as_ref().unwrap());
        let [center, top] = world_to_screen(
            plan.draw_x(world),
            plan.draw_y(world) - block.size as f32 * TILE_SIZE / 2.0 - 1.0,
        );
        let width = table.selector.columns as f32 * 40.0 * scale;
        table
            .selector
            .set_bounds(center - width / 2.0, top, scale, table.packed_count);
    }

    pub(super) fn layout_text(&mut self, metrics: &impl TextMetrics) {
        if let Some(table) = &mut self.table {
            table.selector.layout_text(metrics);
        }
    }

    pub(super) fn cancel_pointer(&mut self) {
        if let Some(table) = &mut self.table {
            table.selector.cancel_pointer();
        }
    }

    pub(super) fn is_shown(&self) -> bool {
        self.selected.is_some() && self.table.as_ref().is_some_and(|table| table.scale_x > 0.0)
    }

    pub(super) fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        let table = self.table.as_ref().unwrap();
        table.selector.tooltip_targets(table.scale_x)
    }

    pub(super) fn has_keyboard_focus(&self) -> bool {
        self.table
            .as_ref()
            .is_some_and(|table| table.selector.has_keyboard_focus())
    }

    pub(super) fn has_mouse(&self, point: [f32; 2]) -> bool {
        self.table.as_ref().is_some_and(|table| {
            table.scale_x > 0.0
                && table
                    .selector
                    .bounds()
                    .contains(table.local_x(point[0]), point[1])
        })
    }

    pub(super) fn has_scroll_focus(&self, point: [f32; 2]) -> bool {
        self.table.as_ref().is_some_and(|table| {
            table.scale_x > 0.0
                && table
                    .selector
                    .has_scroll_focus([table.local_x(point[0]), point[1]])
        })
    }

    pub(super) fn consumes_pointer_down(&self, point: [f32; 2], left: bool) -> bool {
        self.table.as_ref().is_some_and(|table| {
            table.scale_x > 0.0
                && table
                    .selector
                    .consumes_pointer_down([table.local_x(point[0]), point[1]], left)
        })
    }

    fn holder(&self) -> Option<ContentValue> {
        let plan = self.selected.as_ref()?.borrow();
        match plan.config.as_deref()? {
            Object::Block(block) => Some(ContentValue::Block(block.clone())),
            Object::Content(kind, id) => Some(ContentValue::Other(ContentKey {
                content_type: *kind,
                id: *id,
            })),
            _ => None,
        }
    }

    pub(super) fn input(
        &mut self,
        event: UiInput,
        pointer: [f32; 2],
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
    ) {
        let holder = self.holder();
        let table = self.table.as_mut().unwrap();
        let items = contents(&table.options, world, context);
        let moved = UiInput::PointerMoved {
            x: table.local_x(pointer[0]),
            y: pointer[1],
        };
        table.selector.input(
            moved,
            holder.as_ref(),
            &items,
            unlocks,
            context.planet,
            context.sun,
        );
        if matches!(event, UiInput::PointerMoved { .. }) {
            return;
        }
        if let Some(content) = table.selector.input(
            event,
            holder.as_ref(),
            &items,
            unlocks,
            context.planet,
            context.sun,
        ) {
            self.selected.as_ref().unwrap().borrow_mut().config =
                content.map(|value| Rc::new(BuildingConfigValue::Content(value).into_object()));
            self.hide();
        }
    }

    pub(super) fn draw(
        &self,
        list: &mut DrawList,
        world: &World,
        unlocks: &impl UnlockContext,
        context: &BuildingConfigContext<'_>,
        bundle: &Bundle,
        styles: &Styles,
    ) {
        let Some(table) = &self.table else { return };
        list.z = Layer::MAX + 1.0;
        list.push_transform(Mat::from_values([
            table.scale_x,
            0.0,
            0.0,
            0.0,
            1.0,
            0.0,
            table.center() * (1.0 - table.scale_x),
            0.0,
            1.0,
        ]));
        table.selector.draw(
            list,
            self.holder().as_ref(),
            &contents(&table.options, world, context),
            unlocks,
            context.planet,
            context.sun,
            bundle,
            styles,
        );
        list.pop_transform();
    }
}

impl PlanTable {
    fn center(&self) -> f32 {
        let bounds = self.selector.bounds();
        bounds.x + bounds.width / 2.0
    }

    fn local_x(&self, x: f32) -> f32 {
        let center = self.center();
        (x - center) / self.scale_x + center
    }
}

/// getPlanConfigs runs once, in content-loader order. Later search rebuilds
/// filter these same source objects and must not substitute a reused block ID.
fn plan_configs(
    base: &Block,
    world: &World,
    context: &BuildingConfigContext<'_>,
) -> Vec<ContentValue> {
    let id = base.reference().object_id();
    let rules = &context.game.rules;
    let visible = |block: &Block| {
        block.is_visible(
            rules,
            Some(context.visibility),
            context.advanced_launch_pad_unlocked,
        )
    };
    let unit_value = |id| context.units.unit_type(id).unlockable.content_value();
    if let Some(definition) = world.payloads.definitions.get(&id) {
        return match &*definition.borrow() {
            PayloadDefinition::Units(UnitDefinition::Factory(factory)) => {
                factory.plan_configs(rules).map(unit_value).collect()
            }
            PayloadDefinition::Constructor(constructor) => world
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
                .map(|block| ContentValue::Block(block.reference()))
                .collect(),
            PayloadDefinition::Router(_) => world
                .blocks
                .iter()
                .filter(|block| {
                    visible(block)
                        && block.size <= base.size
                        && block.subclass.as_deref() != Some("CoreBlock")
                        && !rules.is_block_banned(&block.reference())
                        && block.environment_buildable(Some(context.planet), context.sun)
                })
                .map(|block| ContentValue::Block(block.reference()))
                .chain(
                    context
                        .units
                        .unit_types
                        .values()
                        .filter(|unit| {
                            !unit.is_hidden()
                                && !rules.is_unit_banned(unit.id)
                                && unit.supports_env(rules.env)
                        })
                        .map(|unit| unit.unlockable.content_value()),
                )
                .collect(),
            PayloadDefinition::Extra(extra) => extra
                .plan_configs(
                    base,
                    world,
                    context.units,
                    &PayloadSourceSelection {
                        rules,
                        visibility: Some(context.visibility),
                        advanced_launch_pad_unlocked: context.advanced_launch_pad_unlocked,
                        planet: Some(context.planet),
                        sun: context.sun,
                    },
                )
                .into_iter()
                .map(|option| match option {
                    PayloadContent::Block(block) => ContentValue::Block(block),
                    PayloadContent::Unit(unit) => unit_value(unit),
                    PayloadContent::Other(key) => ContentValue::Other(key),
                })
                .collect(),
            _ => Vec::new(),
        };
    }
    let logistics = world
        .logistics
        .definitions
        .get(&id)
        .map(|handle| handle.borrow());
    if matches!(
        logistics.as_deref(),
        Some(
            LogisticsBlock::Sorter(_)
                | LogisticsBlock::DuctRouter(_)
                | LogisticsBlock::StackRouter(_)
                | LogisticsBlock::Unloader(_)
                | LogisticsBlock::DirectionalUnloader(_)
                | LogisticsBlock::LandingPad(_)
                | LogisticsBlock::ItemSource(_)
        )
    ) || world
        .cargo
        .definitions
        .get(&id)
        .is_some_and(|handle| matches!(&*handle.borrow(), CargoDefinition::UnloadPoint(_)))
    {
        world
            .items
            .iter()
            .map(|item| item.unlockable.content_value())
            .collect()
    } else if matches!(logistics.as_deref(), Some(LogisticsBlock::LiquidSource(_))) {
        world
            .liquids
            .iter()
            .map(|liquid| liquid.unlockable.content_value())
            .collect()
    } else {
        Vec::new()
    }
}

fn contents<'a>(
    options: &[ContentValue],
    world: &'a World,
    context: &'a BuildingConfigContext<'_>,
) -> Vec<SelectableContent<'a>> {
    options
        .iter()
        .map(|value| match value {
            ContentValue::Block(reference) => {
                let block = world.resolve_block(reference);
                SelectableContent {
                    content: &block.content,
                    hidden: block.is_hidden(
                        &context.game.rules,
                        Some(context.visibility),
                        context.advanced_launch_pad_unlocked,
                    ),
                }
            }
            ContentValue::Other(key) => match key.content_type {
                ContentType::Unit => {
                    let unit = context.units.unit_type(key.id);
                    SelectableContent {
                        content: &unit.unlockable,
                        hidden: unit.is_hidden(),
                    }
                }
                ContentType::Item => {
                    let item = &world.items[key.id as usize];
                    SelectableContent {
                        content: &item.unlockable,
                        hidden: item.hidden,
                    }
                }
                ContentType::Liquid => {
                    let liquid = &world.liquids[key.id as usize];
                    SelectableContent {
                        content: &liquid.unlockable,
                        hidden: liquid.hidden,
                    }
                }
                _ => unreachable!("only units, items, liquids and blocks occur in plan selectors"),
            },
        })
        .collect()
}
