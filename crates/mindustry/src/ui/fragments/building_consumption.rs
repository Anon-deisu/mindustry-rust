// Source: core/src/mindustry/entities/comp/BuildingComp.java (displayConsumption)
// Source: world/consumers/Consume*.java (build), ui/ReqImage.java, ui/MultiReqImage.java
//! Persistent requirement actors belonging to the original hovered Building.
//! This view reads inventory; it never consumes items, advances a plan, or
//! substitutes efficiency / consumeTriggerValid for the original UI predicate.
use crate::{
    ContentId, TeamId,
    arc::scene::ui::tooltip::{Tooltip, TooltipTarget},
    core::Logic,
    ctype::ContentValue,
    graphics::draw::{DrawList, FontKind, TextureRegion, align},
    ui::{
        Bundle,
        element::{Bounds, TextMetrics, WHITE},
        format::format_amount,
        multi_req_image::MultiReqImage,
        req_image::ReqImage,
    },
    world::{
        Building, BuildingRef,
        consumers::{Consumer, ConsumerRef, RequirementRef},
    },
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
        if let Some(tooltip) = &self.tooltip {
            tooltip.set_attached(false);
        }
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
        self.amount
            .filter(|amount| *amount != 0)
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
        if !self.image.visible {
            return;
        }
        // The stack's first Table is left aligned, containing an explicit 32px
        // Image. A plain ReqImage(TextureRegion) instead fills its actor.
        let image_bounds = if self.amount.is_some() {
            Bounds::new(
                bounds.x,
                bounds.y + (bounds.height - 32.0 * scale) / 2.0,
                32.0 * scale,
                32.0 * scale,
            )
        } else {
            bounds
        };
        self.image.draw_image(list, image_bounds, self.stretch);
        if let Some(text) = self.amount_text(bundle) {
            list.color = WHITE;
            list.text(
                text,
                [bounds.x, bounds.y],
                scale,
                0.0,
                align::LEFT | align::BOTTOM,
                FontKind::Outline,
            );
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
        Self {
            requirements,
            layout: Layout::Grid { left: false },
        }
    }
    pub fn grid_left(requirements: Vec<Requirement>) -> Self {
        Self {
            requirements,
            layout: Layout::Grid { left: true },
        }
    }
    pub fn single(requirement: Requirement, top: bool) -> Self {
        Self {
            requirements: vec![requirement],
            layout: Layout::Single { top },
        }
    }
    pub fn cycle(requirements: Vec<Requirement>) -> Self {
        Self {
            requirements,
            layout: Layout::Cycle {
                time: 0.0,
                active: None,
            },
        }
    }
    pub fn requirements_mut(&mut self) -> &mut [Requirement] {
        &mut self.requirements
    }

    fn act(&mut self, delta: f32) {
        // MultiReqImage.super.act visits only the previously visible children
        // before its own hide-all/select step.
        for requirement in &mut self.requirements {
            requirement.image.act();
        }
        if let Layout::Cycle { time, active } = &mut self.layout {
            *active = MultiReqImage::active_index(time, delta, self.requirements.len(), |index| {
                self.requirements[index].image.valid()
            });
            for (index, requirement) in self.requirements.iter_mut().enumerate() {
                requirement.image.visible = Some(index) == *active;
            }
        }
    }

    fn grid_sizes(
        &self,
        scale: f32,
        bundle: &Bundle,
        metrics: &dyn TextMetrics,
    ) -> ([f32; 4], Vec<f32>) {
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
                [
                    columns
                        .iter()
                        .take(self.requirements.len().min(4))
                        .map(|width| width + 8.0 * scale)
                        .sum(),
                    rows.iter().sum(),
                ]
            }
            Layout::Single { .. } | Layout::Cycle { .. } => [32.0 * scale, 32.0 * scale],
        }
    }

    fn draw(
        &self,
        list: &mut DrawList,
        bounds: Bounds,
        scale: f32,
        bundle: &Bundle,
        metrics: &dyn TextMetrics,
        links: &mut Vec<RequirementLink>,
    ) {
        let mut emit = |requirement: &Requirement, bounds: Bounds| {
            if !requirement.image.visible {
                return;
            }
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
                    let x = bounds.x
                        + columns[..column].iter().sum::<f32>()
                        + column as f32 * 8.0 * scale
                        + if left {
                            0.0
                        } else {
                            (columns[column] - size[0]) / 2.0
                        };
                    let y = bounds.y + bounds.height - rows[..=row].iter().sum::<f32>()
                        + (rows[row] - size[1]) / 2.0;
                    emit(requirement, Bounds::new(x, y, size[0], size[1]));
                }
            }
            Layout::Single { .. } | Layout::Cycle { .. } => {
                for requirement in &self.requirements {
                    emit(requirement, bounds);
                }
            }
        }
    }
}

struct RequirementLink {
    bounds: Bounds,
    content: ContentValue,
    name: String,
    tooltip: Tooltip,
}

enum Predicate {
    Items {
        stacks: Vec<RequirementRef<crate::type_::ItemStack>>,
        dynamic: bool,
    },
    Liquids {
        stacks: Vec<RequirementRef<crate::type_::LiquidStack>>,
        dynamic: bool,
    },
    Payloads {
        inventory: crate::type_::PayloadSeq,
        stacks: Vec<RequirementRef<crate::type_::PayloadStack>>,
    },
    PayloadFilter {
        inventory: crate::type_::PayloadSeq,
        contents: Vec<crate::world::blocks::payloads::PayloadContent>,
    },
    Liquid,
    LandingPad,
    ItemFilter(Vec<ContentId>),
    TurretItemAmmo(Vec<ContentId>),
    TurretPayloadAmmo(Vec<crate::world::blocks::payloads::PayloadContent>),
    LiquidFilter(Vec<ContentId>),
}

struct ConsumerGroup {
    consumer: ConsumerRef,
    predicate: Predicate,
    group: ConsumptionGroup,
}

#[derive(Default)]
pub struct BuildingConsumption {
    target: Option<(BuildingRef, TeamId)>,
    same_team_when_built: bool,
    groups: Vec<ConsumerGroup>,
    updater: Option<(usize, dynamic::Plan)>,
    links: Vec<RequirementLink>,
}

impl BuildingConsumption {
    pub fn clear(&mut self) {
        self.target = None;
        self.same_team_when_built = false;
        self.groups.clear();
        self.updater = None;
        self.links.clear();
    }

    pub fn hide(&mut self) {
        self.links.clear();
    }

    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &BuildingRef,
        player_team: TeamId,
        planets: &crate::content::Planets,
        presets: &crate::content::SectorPresets,
    ) {
        let rebuild = self
            .target
            .as_ref()
            .is_none_or(|(target, team)| target != reference || *team != player_team);
        if rebuild {
            self.clear();
            self.target = Some((reference.clone(), player_team));
        }
        let world = &logic.world;
        let building = world.resolve_building_ref(&logic.units, reference, None);
        if rebuild {
            self.same_team_when_built = building.team == player_team;
        }
        // Building.display decides this once while constructing the Table.
        // Changing the building's team alone is not a display rebuild.
        if !self.same_team_when_built {
            return;
        }
        let block = world.resolve_block(&building.block);
        if rebuild {
            for reference in &block.consumers {
                let skip = {
                    let consumer = reference.base();
                    consumer.optional && consumer.booster
                };
                if skip {
                    continue;
                }
                let is_dynamic = matches!(
                    &*reference.borrow(),
                    Consumer::ItemDynamic(_)
                        | Consumer::LiquidsDynamic(_)
                        | Consumer::PayloadDynamic(_)
                );
                let (predicate, group) = if is_dynamic {
                    let plan = dynamic::Plan::selected(logic, building, &reference.borrow());
                    let actors = plan.build(logic, building, reference, planets, presets);
                    self.updater = Some((self.groups.len(), plan));
                    actors
                } else if let Some(actors) =
                    make_static(logic, building, reference, planets, presets)
                {
                    actors
                } else {
                    continue;
                };
                self.groups.push(ConsumerGroup {
                    consumer: reference.clone(),
                    predicate,
                    group,
                });
            }
        } else if let Some((index, current)) = &mut self.updater {
            let entry = &mut self.groups[*index];
            let plan = dynamic::Plan::selected(logic, building, &entry.consumer.borrow());
            if !current.same_array(&plan) {
                (entry.predicate, entry.group) =
                    plan.build(logic, building, &entry.consumer, planets, presets);
                *current = plan;
            }
        }
        for entry in &mut self.groups {
            let requirements = entry.group.requirements_mut();
            match &entry.predicate {
                Predicate::Items { stacks, dynamic } => {
                    for (requirement, stack) in requirements.iter_mut().zip(stacks) {
                        if *dynamic && building.items.is_none() {
                            requirement.image.valid = false;
                            continue;
                        }
                        let (item, amount) = {
                            let stack = stack.borrow();
                            (stack.item, stack.amount)
                        };
                        let multiplier = dynamic::multiplier(logic, building, &entry.consumer);
                        requirement.image.valid = building.items.as_ref().unwrap().has_amount(
                            item,
                            crate::world::consumers::ConsumeItems::required_amount(
                                amount, multiplier,
                            ),
                        );
                    }
                }
                Predicate::Liquids { stacks, dynamic } => {
                    for (requirement, stack) in requirements.iter_mut().zip(stacks) {
                        requirement.image.valid = (!*dynamic || building.liquids.is_some())
                            && building.liquids.as_ref().unwrap().get(stack.borrow().liquid) > 0.0;
                    }
                }
                Predicate::Payloads { inventory, stacks } => {
                    for (requirement, stack) in requirements.iter_mut().zip(stacks) {
                        let (content, amount) = {
                            let stack = stack.borrow();
                            (stack.item.clone(), stack.amount)
                        };
                        let multiplier = dynamic::multiplier(logic, building, &entry.consumer);
                        requirement.image.valid = inventory.contains_amount(
                            &content,
                            crate::world::consumers::ConsumeItems::required_amount(
                                amount, multiplier,
                            ),
                        );
                    }
                }
                Predicate::PayloadFilter { inventory, contents } => {
                    for (requirement, content) in requirements.iter_mut().zip(contents) {
                        requirement.image.valid = inventory.contains(content);
                    }
                }
                Predicate::Liquid => {
                    let consumer = entry.consumer.borrow();
                    let Consumer::Liquid(consumer) = &*consumer else {
                        unreachable!("ConsumeLiquid actor")
                    };
                    requirements[0].image.valid =
                        building.liquids.as_ref().unwrap().get(consumer.liquid) > 0.0;
                }
                Predicate::LandingPad => {
                    let consumer = entry.consumer.borrow();
                    let Consumer::LandingPadLiquid(consumer) = &*consumer else {
                        unreachable!("LandingPad consumer actor")
                    };
                    requirements[0].image.valid = building
                        .liquids
                        .as_ref()
                        .unwrap()
                        .get(consumer.liquid.liquid)
                        >= consumer.liquid.amount;
                }
                Predicate::ItemFilter(items) => {
                    for (requirement, &item) in requirements.iter_mut().zip(items) {
                        requirement.image.valid = building.items.as_ref().unwrap().has(item);
                    }
                }
                Predicate::TurretItemAmmo(items) => {
                    let current = dynamic::turret_state(logic, building).current_item();
                    for (requirement, &item) in requirements.iter_mut().zip(items) {
                        requirement.image.valid = current == Some(item);
                    }
                }
                Predicate::TurretPayloadAmmo(contents) => {
                    let current = dynamic::current_payload_ammo(logic, building);
                    for (requirement, content) in requirements.iter_mut().zip(contents) {
                        requirement.image.valid = current.as_ref() == Some(content);
                    }
                }
                Predicate::LiquidFilter(liquids) => {
                    let consumed = entry.consumer.consumed_liquid(building, &world.liquids);
                    for (requirement, &liquid) in requirements.iter_mut().zip(liquids) {
                        requirement.image.valid = consumed == Some(liquid);
                    }
                }
            }
        }
        for entry in &mut self.groups {
            entry.group.act(logic.time.delta);
        }
    }

    fn groups(&self) -> impl Iterator<Item = &ConsumptionGroup> {
        self.groups.iter().map(|entry| &entry.group)
    }

    pub fn displayed_for_team(&self) -> bool {
        self.same_team_when_built
    }

    pub fn height(&self, scale: f32, bundle: &Bundle, metrics: &dyn TextMetrics) -> f32 {
        self.groups()
            .map(|group| group.size(scale, bundle, metrics)[1])
            .fold(0.0, f32::max)
    }

    pub fn draw(
        &mut self,
        list: &mut DrawList,
        bounds: Bounds,
        scale: f32,
        bundle: &Bundle,
        metrics: &dyn TextMetrics,
    ) {
        let mut links = Vec::new();
        let mut x = bounds.x;
        for group in self.groups() {
            let [width, height] = group.size(scale, bundle, metrics);
            let y = if matches!(group.layout, Layout::Single { top: true }) {
                bounds.y + bounds.height - height
            } else {
                bounds.y + (bounds.height - height) / 2.0
            };
            group.draw(
                list,
                Bounds::new(x, y, width, height),
                scale,
                bundle,
                metrics,
                &mut links,
            );
            x += width;
        }
        self.links = links;
        list.color = WHITE;
    }

    pub fn content_at(&self, point: [f32; 2]) -> Option<ContentValue> {
        self.links
            .iter()
            .rev()
            .find(|link| link.bounds.contains(point[0], point[1]))
            .map(|link| link.content.clone())
    }

    pub fn tooltip_at(&self, point: [f32; 2]) -> Option<&str> {
        self.links
            .iter()
            .rev()
            .find(|link| link.bounds.contains(point[0], point[1]))
            .map(|link| link.name.as_str())
    }

    /// Each target retains the original requirement actor's listener identity.
    /// Drawing publishes only visible children, including MultiReqImage's
    /// currently selected child, using the same bounds as its content link.
    pub fn tooltip_targets(&self) -> Vec<TooltipTarget> {
        self.links
            .iter()
            .map(|link| TooltipTarget {
                tooltip: link.tooltip.clone(),
                bounds: link.bounds,
            })
            .collect()
    }
}

fn make_static(
    logic: &Logic,
    building: &Building,
    reference: &ConsumerRef,
    planets: &crate::content::Planets,
    presets: &crate::content::SectorPresets,
) -> Option<(Predicate, ConsumptionGroup)> {
    // ConsumeItemExplode.build is empty despite inheriting ConsumeItemFilter.
    if reference.is_item_explode() {
        return None;
    }
    let world = &logic.world;
    let (predicate, group) = if reference.is_item_filter() {
        let turret_ammo = matches!(&*reference.borrow(), Consumer::TurretItemAmmo(_));
        let ids: Vec<_> = world
            .items
            .iter()
            .filter(|item| {
                reference.accepts_item(item)
                    && item.unlocked_now_rules(
                        logic.state.is_campaign(),
                        logic.network_client,
                        &logic.state.rules.researched,
                    )
                    && (turret_ammo || !item.hidden)
            })
            .map(|item| item.id)
            .collect();
        let requirements = ids
            .iter()
            .map(|&id| {
                let item = &world.items[id as usize];
                if turret_ammo {
                    let mut requirement = Requirement::new(item.ui_icon.as_ref().unwrap(), None, false);
                    requirement.stretch = true;
                    requirement
                } else {
                    Requirement::new(item.ui_icon.as_ref().unwrap(), Some(1), false)
                        .with_content(ContentValue::Other(item.key()), &item.localized_name)
                }
            })
            .collect();
        let predicate = if turret_ammo {
            Predicate::TurretItemAmmo(ids)
        } else {
            Predicate::ItemFilter(ids)
        };
        (predicate, ConsumptionGroup::cycle(requirements))
    } else if reference.is_liquid_filter() {
        let ids: Vec<_> = world
            .liquids
            .iter()
            .filter(|liquid| !liquid.is_hidden() && reference.accepts_liquid(liquid))
            .map(|liquid| liquid.id)
            .collect();
        let requirements = ids
            .iter()
            .map(|&id| {
                Requirement::new(
                    world.liquids[id as usize].ui_icon.as_ref().unwrap(),
                    None,
                    false,
                )
            })
            .collect();
        (
            Predicate::LiquidFilter(ids),
            ConsumptionGroup::cycle(requirements),
        )
    } else {
        let consumer = reference.borrow();
        match &*consumer {
            Consumer::Items(items) => {
                let stacks = items.items.clone();
                drop(consumer);
                dynamic::items(logic, building, reference, &stacks, false)
            }
            Consumer::Payloads(payloads) => {
                let stacks = payloads.payloads.clone();
                drop(consumer);
                dynamic::payloads(logic, building, reference, &stacks, planets, presets)
            }
            Consumer::PayloadFilter(filter) if filter.turret_ammo => {
                dynamic::payload_ammo(logic, building)
            }
            Consumer::PayloadFilter(filter) => {
                dynamic::payload_filter(logic, building, &filter.fitting)
            }
            Consumer::Power(_) | Consumer::PowerDynamic(_) => return None,
            Consumer::Liquid(consumer) => {
                let liquid = &world.liquids[consumer.liquid as usize];
                (
                    Predicate::Liquid,
                    ConsumptionGroup::single(
                        Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false),
                        true,
                    ),
                )
            }
            Consumer::LandingPadLiquid(consumer) => {
                let liquid = &world.liquids[consumer.liquid.liquid as usize];
                (
                    Predicate::LandingPad,
                    ConsumptionGroup::single(
                        Requirement::new(liquid.ui_icon.as_ref().unwrap(), None, false),
                        true,
                    ),
                )
            }
            Consumer::Liquids(consumer) => dynamic::liquids(logic, &consumer.liquids, false),
            _ => unreachable!("all registered Consume.build implementations"),
        }
    };
    Some((predicate, group))
}
