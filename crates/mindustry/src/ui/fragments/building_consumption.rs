// Source: entities/comp/BuildingComp.java (displayConsumption)
// Source: world/consumers/Consume*.java (build), ui/ReqImage.java, ui/MultiReqImage.java
//! Persistent requirement actors belonging to the original hovered Building.
//! This view reads inventory; it never consumes items, advances a plan, or
//! substitutes efficiency / consumeTriggerValid for the original UI predicate.
use crate::{
    TeamId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    core::Logic,
    ctype::{ContentRef, ContentValue},
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    ui::{
        Bundle,
        element::{Bounds, TextMetrics, WHITE},
        format::format_amount,
        multi_req_image::MultiReqImage,
        req_image::ReqImage,
    },
    world::{Building, BuildingRef, consumers::{Consumer, ConsumerRef, RequirementRef}},
};

mod dynamic;

/// StatValues.stack's image and optional, creation-time amount Label. Capturing
/// presentation data does not duplicate a Building or a content definition.
pub(super) struct Requirement {
    pub image: ReqImage,
    pub amount: Option<i32>,
    pub stretch: bool,
    pub content: Option<ContentValue>,
    pub name: Option<String>,
    tooltip: Option<Tooltip>,
}

impl Drop for Requirement {
    fn drop(&mut self) {
        if let Some(tooltip) = &self.tooltip { tooltip.set_attached(false); }
    }
}

impl Requirement {
    pub fn new(region: &TextureRegion, amount: Option<i32>, valid: bool) -> Self {
        Self {
            image: ReqImage::new(&region.name, [region.width, region.height], valid),
            amount,
            stretch: false,
            content: None,
            name: None,
            tooltip: None,
        }
    }

    pub fn with_content(mut self, content: ContentValue, name: &str) -> Self {
        self.content = Some(content);
        self.name = Some(name.to_owned());
        self.tooltip = Some(Tooltip::new(name));
        self
    }

    fn amount_text(&self, bundle: &Bundle) -> Option<String> {
        self.amount.filter(|amount| *amount != 0)
            .map(|amount| format_amount(amount as i64, bundle))
    }

    fn size(&self, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) -> [f32; 2] {
        let image = 32.0 * scale;
        match self.amount_text(bundle) {
            Some(text) => [
                image.max(metrics.width(&text, FontKind::Outline, scale)),
                image.max(metrics.wrapped_height(&text, FontKind::Outline, scale, 0.0)),
            ],
            None => [image, image],
        }
    }

    fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32, bundle: &Bundle) {
        if !self.image.visible { return; }
        // The stack's first Table is left aligned, containing an explicit 32px
        // Image. A plain ReqImage(TextureRegion) instead fills its actor.
        let image_bounds = if self.amount.is_some() {
            Bounds::new(bounds.x, bounds.y + (bounds.height - 32.0 * scale) / 2.0,
                32.0 * scale, 32.0 * scale)
        } else { bounds };
        self.image.draw_image(list, image_bounds, self.stretch);
        if let Some(text) = self.amount_text(bundle) {
            list.color = WHITE;
            list.text(text, [bounds.x, bounds.y], scale, 0.0,
                align::LEFT | align::BOTTOM, FontKind::Outline);
        }
        self.image.draw_invalid(list, bounds, scale);
    }
}

enum Layout {
    Grid { left: bool },
    Single { top: bool },
    Cycle { time: f32, active: Option<usize> },
}

/// Each Consume.build adds one outer cell, not one global merged four-column
/// grid. Four-column wrapping is local to each Items/Liquids/Payload group.
pub(super) struct ConsumptionGroup {
    requirements: Vec<Requirement>,
    layout: Layout,
}

impl ConsumptionGroup {
    pub fn grid(requirements: Vec<Requirement>) -> Self {
        Self { requirements, layout: Layout::Grid { left: false } }
    }
    pub fn grid_left(requirements: Vec<Requirement>) -> Self {
        Self { requirements, layout: Layout::Grid { left: true } }
    }
    pub fn single(requirement: Requirement, top: bool) -> Self {
        Self { requirements: vec![requirement], layout: Layout::Single { top } }
    }
    pub fn cycle(requirements: Vec<Requirement>) -> Self {
        Self { requirements, layout: Layout::Cycle { time: 0.0, active: None } }
    }
    pub fn requirements_mut(&mut self) -> &mut [Requirement] { &mut self.requirements }

    fn act(&mut self, delta: f32) {
        // MultiReqImage.super.act visits only the previously visible children
        // before its own hide-all/select step.
        for requirement in &mut self.requirements { requirement.image.act(); }
        if let Layout::Cycle { time, active } = &mut self.layout {
            *active = MultiReqImage::active_index(time, delta, self.requirements.len(),
                |index| self.requirements[index].image.valid());
            for (index, requirement) in self.requirements.iter_mut().enumerate() {
                requirement.image.visible = Some(index) == *active;
            }
        }
    }

    fn grid_sizes(&self, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) -> ([f32; 4], Vec<f32>) {
        let mut columns = [0.0_f32; 4];
        let mut rows = vec![0.0_f32; self.requirements.len().div_ceil(4)];
        for (index, requirement) in self.requirements.iter().enumerate() {
            let size = requirement.size(scale, bundle, metrics);
            columns[index % 4] = columns[index % 4].max(size[0]);
            rows[index / 4] = rows[index / 4].max(size[1]);
        }
        (columns, rows)
    }

    fn size(&self, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) -> [f32; 2] {
        match self.layout {
            Layout::Grid { .. } => {
                let (columns, rows) = self.grid_sizes(scale, bundle, metrics);
                [columns.iter().take(self.requirements.len().min(4)).map(|width| width + 8.0 * scale).sum(), rows.iter().sum()]
            }
            Layout::Single { .. } | Layout::Cycle { .. } => [32.0 * scale, 32.0 * scale],
        }
    }

    fn draw(&self, list: &mut DrawList, bounds: Bounds, scale: f32, bundle: &Bundle,
        metrics: &dyn TextMetrics, links: &mut Vec<RequirementLink>) {
        let mut emit = |requirement: &Requirement, bounds: Bounds| {
            if !requirement.image.visible { return; }
            requirement.draw(list, bounds, scale, bundle);
            if let Some(content) = &requirement.content {
                links.push(RequirementLink {
                    bounds,
                    content: content.clone(),
                    name: requirement.name.clone().unwrap(),
                    tooltip: requirement.tooltip.clone().unwrap(),
                });
            }
        };
        match self.layout {
            Layout::Grid { left } => {
                let (columns, rows) = self.grid_sizes(scale, bundle, metrics);
                for (index, requirement) in self.requirements.iter().enumerate() {
                    let size = requirement.size(scale, bundle, metrics);
                    let column = index % 4;
                    let row = index / 4;
                    let x = bounds.x + columns[..column].iter().sum::<f32>() + column as f32 * 8.0 * scale
                        + if left { 0.0 } else { (columns[column] - size[0]) / 2.0 };
                    let y = bounds.y + bounds.height - rows[..=row].iter().sum::<f32>() + (rows[row] - size[1]) / 2.0;
                    emit(requirement, Bounds::new(x, y, size[0], size[1]));
                }
            }
            Layout::Single { .. } | Layout::Cycle { .. } => {
                for requirement in &self.requirements { emit(requirement, bounds); }
            }
        }
    }
}

#[derive(Clone)]
pub(super) struct RequirementLink {
    bounds: Bounds,
    pub(super) content: ContentValue,
    name: String,
    tooltip: Tooltip,
}

// ClickListener.touchUp must hit the original stack actor. Two consumers
// can display the same content, each with its own listener.
impl PartialEq for RequirementLink {
    fn eq(&self, other: &Self) -> bool {
        self.tooltip.same_listener(&other.tooltip)
    }
}

enum Predicate {
    Payloads(Vec<RequirementRef<crate::type_::PayloadStack>>, Option<crate::type_::PayloadSeq>),
    PayloadFilter(Vec<crate::world::blocks::payloads::PayloadContent>, Option<crate::type_::PayloadSeq>),
    Items(Vec<crate::type_::ItemStackRef>),
    Liquids(Vec<RequirementRef<crate::type_::LiquidStack>>),
    Liquid,
    LandingPad,
    ItemFilter(Vec<ContentRef>),
    LiquidFilter(Vec<ContentRef>),
}

struct StaticGroup {
    consumer: ConsumerRef,
    predicate: Predicate,
    group: ConsumptionGroup,
}

#[derive(Default)]
pub struct BuildingConsumption {
    target: Option<(BuildingRef, TeamId)>,
    same_team_when_built: bool,
    groups: Vec<StaticGroup>,
    consumer_order: Vec<ConsumerRef>,
    dynamic: dynamic::DynamicConsumption,
    links: Vec<RequirementLink>,
}

impl BuildingConsumption {
    pub fn clear(&mut self) {
        self.target = None;
        self.same_team_when_built = false;
        self.groups.clear();
        self.consumer_order.clear();
        self.dynamic = dynamic::DynamicConsumption::default();
        self.links.clear();
    }

    pub fn hide(&mut self) {
        self.links.clear();
    }

    pub fn prepare(&mut self, logic: &Logic, reference: &BuildingRef, player_team: TeamId,
        planets: &crate::content::Planets, presets: &crate::content::SectorPresets) {
        let rebuild = self.target.as_ref().is_none_or(|(target, team)| target != reference || *team != player_team);
        if rebuild {
            self.clear();
            self.target = Some((reference.clone(), player_team));
        }
        let world = &logic.world;
        let building = world.resolve_building_ref(&logic.units, reference, None);
        if rebuild { self.same_team_when_built = building.team == player_team; }
        // Building.display decides this once while constructing the Table.
        // Changing the building's team alone is not a display rebuild.
        if !self.same_team_when_built { return; }
        if rebuild {
            self.consumer_order = world.resolve_block(&building.block).consumers.iter()
                .filter(|reference| { let consumer = reference.base(); !(consumer.optional && consumer.booster) })
                .cloned().collect();
        }
        let groups = &mut self.groups;
        self.dynamic.prepare(logic, reference, rebuild, planets, presets, |consumer| {
            if let Some(group) = make_static(logic, building, consumer, planets, presets) { groups.push(group); }
        });
        for (order_index, reference) in self.consumer_order.iter().enumerate() {
            let occurrence = self.consumer_order[..order_index].iter().filter(|other| other.ptr_eq(reference)).count();
            if let Some(index) = self.dynamic.consumer_index(reference, occurrence) {
                self.dynamic.update_predicates(index, logic, building);
                continue;
            }
            let Some(index) = self.groups.iter().enumerate().filter(|(_, entry)| entry.consumer.ptr_eq(reference)).nth(occurrence).map(|(index, _)| index) else { continue; };
            let entry = &mut self.groups[index];
            let requirements = entry.group.requirements_mut();
            match &entry.predicate {
                Predicate::Payloads(stacks, inventory) => {
                    for (requirement, stack) in requirements.iter_mut().zip(stacks) {
                        let (content, amount) = { let stack = stack.borrow(); (stack.item.clone(), stack.amount) };
                        let multiplier = dynamic::consumer_multiplier(logic, &building.reference).unwrap_or_else(|| {
                            let multiplier = entry.consumer.base().multiplier.clone(); multiplier.get(building)
                        });
                        requirement.image.valid = inventory.as_ref().unwrap().contains_amount(&content,
                            crate::world::consumers::ConsumeItems::required_amount(amount, multiplier));
                    }
                }
                Predicate::PayloadFilter(contents, inventory) => {
                    for (requirement, content) in requirements.iter_mut().zip(contents) {
                        requirement.image.valid = inventory.as_ref().unwrap().contains_amount(content, 1);
                    }
                }
                Predicate::Items(stacks) => {
                    for (requirement, stack) in requirements.iter_mut().zip(stacks) {
                        let (item, amount) = {
                            let stack = stack.borrow();
                            (stack.item.clone(), stack.amount)
                        };
                        let multiplier = dynamic::consumer_multiplier(logic, &building.reference)
                            .unwrap_or_else(|| {
                                let multiplier = entry.consumer.base().multiplier.clone();
                                multiplier.get(building)
                            });
                        requirement.image.valid = building.items.as_ref().unwrap()
                            .has_amount(item.as_ref().unwrap(), crate::world::consumers::ConsumeItems::required_amount(amount, multiplier));
                    }
                }
                Predicate::Liquids(liquids) => {
                    for (requirement, stack) in requirements.iter_mut().zip(liquids) {
                        requirement.image.valid = building.liquids.as_ref().unwrap().get(&stack.borrow().liquid) > 0.0;
                    }
                }
                Predicate::Liquid => {
                    let consumer = entry.consumer.borrow();
                    let Consumer::Liquid(consumer) = &*consumer else { unreachable!("ConsumeLiquid actor") };
                    requirements[0].image.valid = building.liquids.as_ref().unwrap().get(consumer.liquid.as_ref().unwrap()) > 0.0;
                }
                Predicate::LandingPad => {
                    let consumer = entry.consumer.borrow();
                    let Consumer::LandingPadLiquid(consumer) = &*consumer else { unreachable!("LandingPad consumer actor") };
                    requirements[0].image.valid = building.liquids.as_ref().unwrap().get(consumer.liquid.liquid.as_ref().unwrap()) >= consumer.liquid.amount;
                }
                Predicate::ItemFilter(items) => {
                    for (requirement, item) in requirements.iter_mut().zip(items) {
                        requirement.image.valid = building.items.as_ref().unwrap().has(item);
                    }
                }
                Predicate::LiquidFilter(liquids) => {
                    let consumed = entry.consumer.consumed_liquid(building, &world.liquids);
                    for (requirement, liquid) in requirements.iter_mut().zip(liquids) {
                        requirement.image.valid = consumed.as_ref() == Some(liquid);
                    }
                }
            }
        }
        self.dynamic.act(logic.time.delta);
        for entry in &mut self.groups { entry.group.act(logic.time.delta); }
    }

    fn groups(&self) -> impl Iterator<Item = &ConsumptionGroup> {
        self.consumer_order.iter().enumerate().filter_map(|(index, reference)| {
            let occurrence = self.consumer_order[..index].iter().filter(|other| other.ptr_eq(reference)).count();
            self.groups.iter().filter(|entry| entry.consumer.ptr_eq(reference)).nth(occurrence).map(|entry| &entry.group)
                .or_else(|| self.dynamic.consumer_index(reference, occurrence).map(|index| self.dynamic.group(index)))
        }).chain(self.dynamic.extra_groups())
    }

    pub fn displayed_for_team(&self) -> bool { self.same_team_when_built }

    pub fn height(&self, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) -> f32 {
        self.groups().map(|group| group.size(scale, bundle, metrics)[1]).fold(0.0, f32::max)
    }

    pub fn draw(&mut self, list: &mut DrawList, bounds: Bounds, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) {
        let mut links = Vec::new();
        let mut x = bounds.x;
        for group in self.groups() {
            let [width, height] = group.size(scale, bundle, metrics);
            let y = if matches!(group.layout, Layout::Single { top: true }) {
                bounds.y + bounds.height - height
            } else { bounds.y + (bounds.height - height) / 2.0 };
            group.draw(list, Bounds::new(x, y, width, height), scale, bundle, metrics, &mut links);
            x += width;
        }
        self.links = links;
        list.color = WHITE;
    }

    pub(super) fn link_at(&self, point: [f32; 2]) -> Option<&RequirementLink> {
        self.links.iter().rev().find(|link| link.bounds.contains(point[0], point[1]))
    }

    pub fn content_at(&self, point: [f32; 2]) -> Option<ContentValue> {
        self.link_at(point).map(|link| link.content.clone())
    }

    pub fn tooltip_at(&self, point: [f32; 2]) -> Option<&str> {
        self.link_at(point).map(|link| link.name.as_str())
    }

    /// Each target retains the original requirement actor's listener identity.
    /// Drawing publishes only visible children, including MultiReqImage's
    /// currently selected child, using the same bounds as its content link.
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        self.links.iter().map(|link| TooltipTarget {
            tooltip: link.tooltip.clone(),
            bounds: link.bounds,
        }).collect()
    }
}

fn make_static(logic: &Logic, building: &Building, reference: &ConsumerRef,
    planets: &crate::content::Planets, presets: &crate::content::SectorPresets) -> Option<StaticGroup> {
    // ConsumeItemExplode.build is empty despite inheriting ConsumeItemFilter.
    if reference.is_item_explode() { return None; }
    let world = &logic.world;
    let (predicate, group) = if matches!(&*reference.borrow(), Consumer::Payloads(_)) {
        let inventory = payload_inventory(logic, building);
        let array = { let consumer = reference.borrow(); let Consumer::Payloads(c) = &*consumer else { unreachable!() }; c.payloads.clone() };
        let mut captured = Vec::new();
        let mut requirements = Vec::new();
        let mut index = 0;
        while index < array.len() {
            let stack = array.borrow()[index].clone();
            let (content, amount) = { let value = stack.borrow(); (value.item.clone(), value.amount) };
            let multiplier = dynamic::consumer_multiplier(logic, &building.reference).unwrap_or_else(|| {
                let multiplier = reference.base().multiplier.clone(); multiplier.get(building)
            });
            captured.push(stack);
            let content = payload_content(logic, &content, planets, presets);
            requirements.push(Requirement::new(content.ui_icon.as_ref().unwrap(),
                Some(crate::world::consumers::ConsumeItems::required_amount(amount, multiplier)), false)
                .with_content(content.content_value(), &content.localized_name));
            index += 1;
        }
        (Predicate::Payloads(captured, inventory), ConsumptionGroup::grid(requirements))
    } else if matches!(&*reference.borrow(), Consumer::PayloadFilter(_)) {
        let inventory = payload_inventory(logic, building);
        let mut contents = Vec::new();
        let mut requirements = Vec::new();
        for block in world.blocks.iter() {
            // The mutable filter field is read anew for each content callback.
            let filter = { let consumer = reference.borrow(); let Consumer::PayloadFilter(c) = &*consumer else { unreachable!() }; c.filter.clone() };
            if filter.get(&block.content) && block.unlocked_now_rules(logic.state.is_campaign(), logic.network_client, &logic.state.rules.borrow().researched) {
                contents.push(crate::world::blocks::payloads::PayloadContent::Block(block.reference()));
                requirements.push(Requirement::new(block.ui_icon.as_ref().unwrap(), Some(1), false)
                    .with_content(block.content_value(), &block.localized_name));
            }
        }
        (Predicate::PayloadFilter(contents, inventory), ConsumptionGroup::cycle(requirements))
    } else if reference.is_item_filter() {
        let ids: Vec<_> = world.items.iter().filter(|item| reference.accepts_item(item)
            && item.unlocked_now_rules(logic.state.is_campaign(), logic.network_client, &logic.state.rules.borrow().researched)
            && !item.hidden).map(|item| item.reference()).collect();
        let requirements = ids.iter().map(|id| {
            let item = world.items.resolve(id);
            Requirement::new(item.ui_icon.as_ref().unwrap(), Some(1), false)
                .with_content(item.content_value(), &item.localized_name)
        }).collect();
        (Predicate::ItemFilter(ids), ConsumptionGroup::cycle(requirements))
    } else if reference.is_liquid_filter() {
        let ids: Vec<_> = world.liquids.iter().filter(|liquid| !liquid.is_hidden() && reference.accepts_liquid(liquid)).map(|liquid| liquid.reference()).collect();
        let requirements = ids.iter().map(|id| Requirement::new(world.liquids.resolve(id).ui_icon.as_ref().unwrap(), None, false)).collect();
        (Predicate::LiquidFilter(ids), ConsumptionGroup::cycle(requirements))
    } else if matches!(&*reference.borrow(), Consumer::Items(_)) {
        let stacks = {
            let consumer = reference.borrow();
            let Consumer::Items(consumer) = &*consumer else { unreachable!("ConsumeItems actor") };
            consumer.items.clone()
        };
        let mut captured = Vec::new();
        let requirements = (0..stacks.len()).map(|index| {
                // Enhanced-for captures each current stack object, not every
                // array entry before the first multiplier callback.
                let stack = stacks.get(index).unwrap();
                let (item, amount) = {
                    let stack = stack.borrow();
                    (stack.item.clone(), stack.amount)
                };
                let multiplier = dynamic::consumer_multiplier(logic, &building.reference)
                    .unwrap_or_else(|| {
                        let multiplier = reference.base().multiplier.clone();
                        multiplier.get(building)
                    });
                captured.push(stack);
                let item = world.items.resolve(item.as_ref().unwrap());
                Requirement::new(item.ui_icon.as_ref().unwrap(), Some(crate::world::consumers::ConsumeItems::required_amount(amount, multiplier)), false)
                    .with_content(item.content_value(), &item.localized_name)
            }).collect();
        (Predicate::Items(captured), ConsumptionGroup::grid(requirements))
    } else {
        let consumer = reference.borrow();
        match &*consumer {
        Consumer::Power(_) | Consumer::PowerCondition(_) => return None,
        Consumer::Liquid(consumer) => {
            let liquid = world.liquids.resolve(consumer.liquid.as_ref().unwrap());
            (Predicate::Liquid, ConsumptionGroup::single(Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false), true))
        }
        Consumer::LandingPadLiquid(consumer) => {
            let liquid = world.liquids.resolve(consumer.liquid.liquid.as_ref().unwrap());
            (Predicate::LandingPad, ConsumptionGroup::single(Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false), true))
        }
        Consumer::Liquids(consumer) => {
            let stacks = consumer.liquids.borrow();
            let requirements = stacks.iter().map(|stack| Requirement::new(world.liquids.resolve(&stack.borrow().liquid).ui_icon.as_ref().unwrap(), None, false)).collect();
            (Predicate::Liquids(stacks.iter().cloned().collect()), ConsumptionGroup::grid(requirements))
        }
        _ => unreachable!("all registered Consume.build implementations"),
        }
    };
    Some(StaticGroup { consumer: reference.clone(), predicate, group })
}

/// Building.getPayloads virtual receiver: the two original overrides own a
/// PayloadSeq object; UI predicates retain that object rather than the field.
pub(super) fn payload_inventory(logic: &Logic, building: &Building) -> Option<crate::type_::PayloadSeq> {
    use crate::world::blocks::{payloads::PayloadState, units::UnitState, defense::turrets::TurretSpecialState};
    let (state, turret) = if let Some(payload) = logic.world.building_ref_parts(&logic.units).find_payload(&building.reference) {
        (payload.payloads.as_deref(), payload.defense.as_deref().and_then(|state| state.turret.as_ref()))
    } else {
        (logic.world.payloads.states.get(&building.id), logic.world.defense.turrets.states.get(&building.id))
    };
    if let Some(PayloadState::Units(UnitState::Assembler(state))) = state { return Some(state.blocks.clone()); }
    if let Some(turret) = turret {
        if let TurretSpecialState::PayloadAmmo(state) = &turret.special { return Some(state.payloads.clone()); }
    }
    // BuildingComp.getPayloads returns null; no synthetic inventory is created.
    None
}
fn payload_content<'a>(logic: &'a Logic, content: &crate::world::blocks::payloads::PayloadContent,
    planets: &'a crate::content::Planets, presets: &'a crate::content::SectorPresets) -> &'a crate::ctype::UnlockableContent {
    use crate::world::blocks::payloads::PayloadContent;
    match content {
        PayloadContent::Block(reference) => &logic.world.resolve_block(reference).content,
        PayloadContent::Unit(reference) => &logic.units.resolve_unit_type(reference).unlockable,
        PayloadContent::Other(key) => crate::content::runtime_context::unlockable_content(
            &logic.world, &logic.units, &logic.weather.definitions, planets, presets, *key),
    }
}
