// Source: core/src/mindustry/world/Block.java (setBars/addLiquidBar)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (displayBars)
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java (setBars)
// Source: core/src/mindustry/world/blocks/storage/CoreBlock.java (setBars)
//! The hover panel's real Bar actors. Content callbacks read the canonical
//! building; only the UI animation state is retained between frames.
use crate::{
    ContentId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::{Logic, World},
    graphics::{Pal, draw::DrawList},
    ui::{Bundle, bar::Bar, element::Bounds, fonts::ContentIcons, format::format_amount},
    world::{
        Block, Building, BuildingRef,
        blocks::{
            distribution::runtime::LogisticsBlock,
            power::demand::{DemandContext, requested_power},
        },
        consumers::Consumer,
    },
};

mod campaign;
mod crafters;
mod defense;
mod diode;
mod heat;
mod mining;
mod payload;
mod power;

#[derive(Clone, Copy)]
enum BarKind {
    Health,
    Power { buffered: bool, capacity: f32 },
    Items,
    CoreCapacity,
    Liquid(ContentId),
    CurrentLiquid,
    Special(power::PowerBarKind),
    Crafter(crafters::CrafterBarKind),
    Mining(mining::MiningBarKind),
    Heat(heat::HeatBarKind),
    Campaign(campaign::CampaignBarKind),
    Defense(defense::DefenseBarKind),
    Payload(payload::PayloadBar),
}

impl BarKind {
    fn liquid(self) -> Option<ContentId> {
        match self {
            Self::Liquid(id) | Self::Special(power::PowerBarKind::OutputLiquid(id)) => Some(id),
            Self::Crafter(kind) => kind.liquid(),
            Self::Mining(kind) => kind.liquid(),
            Self::Campaign(kind) => kind.liquid(),
            _ => None,
        }
    }

    fn clamp_initial(self) -> bool {
        match self {
            Self::Health => false,
            Self::Special(kind) => kind.clamp_initial(),
            Self::Crafter(kind) => kind.clamp_initial(),
            Self::Mining(kind) => kind.clamp_initial(),
            Self::Heat(kind) => kind.clamp_initial(),
            Self::Campaign(kind) => kind.clamp_initial(),
            Self::Defense(kind) => kind.clamp_initial(),
            _ => true,
        }
    }

    fn sample(
        self,
        logic: &Logic,
        building: &Building,
        block: &Block,
        bundle: &Bundle,
        icons: &ContentIcons,
    ) -> Bar {
        let world = &logic.world;
        let units = &logic.units;
        match self {
            Self::Health => {
                let mut bar = Bar::new(
                    bundle.get("stat.health").unwrap(),
                    Pal::HEALTH,
                    building.healthf(),
                );
                bar.blink_color(Color::WHITE);
                bar
            }
            Self::Power { buffered, capacity } => {
                let module = building.power.as_ref().unwrap();
                let name = if buffered {
                    let amount = module.status * capacity;
                    let amount = if amount.is_nan() {
                        "<ERROR>".to_owned()
                    } else {
                        format_amount(amount as i32 as i64, bundle)
                    };
                    bundle.format("bar.poweramount", &[&amount])
                } else {
                    bundle.get("bar.power").unwrap().to_owned()
                };
                let graph = world.power_graph(module.graph);
                let requested = requested_power(
                    world,
                    building,
                    Some(DemandContext {
                        units,
                        game: &logic.state,
                        detached_unit: None,
                    }),
                );
                let fraction = if Mathf::zero(requested)
                    && graph.power_produced(world, logic.time.delta) + graph.battery_stored(world)
                        > 0.0
                {
                    1.0
                } else {
                    module.status
                };
                Bar::new(name, Pal::POWER_BAR, fraction)
            }
            Self::Items => {
                let total = building.items.as_ref().unwrap().total();
                Bar::new(
                    bundle.format("bar.items", &[&total.to_string()]),
                    Pal::ITEMS,
                    total as f32 / block.item_capacity as f32,
                )
            }
            Self::CoreCapacity => {
                let capacity = crate::world::blocks::storage::core_lifecycle::core_state_in_world(
                    world,
                    units,
                    &building.reference,
                )
                .storage_capacity;
                let unlocked = world
                    .items
                    .iter()
                    .filter(|item| {
                        item.unlocked_now_rules(
                            logic.state.is_campaign(),
                            logic.network_client,
                            &logic.state.rules.researched,
                        )
                    })
                    .count();
                Bar::new(
                    bundle.format("bar.capacity", &[&format_amount(capacity as i64, bundle)]),
                    Pal::ITEMS,
                    building.items.as_ref().unwrap().total() as f32
                        / (capacity as f32 * unlocked as f32),
                )
            }
            Self::Liquid(id) => {
                let liquid = &world.liquids[id as usize];
                Bar::new(
                    &liquid.localized_name,
                    liquid.bar_color(),
                    building.liquids.as_ref().unwrap().get(id) / block.liquid_capacity,
                )
            }
            Self::CurrentLiquid => {
                let module = building.liquids.as_ref().unwrap();
                let liquid = &world.liquids[module.current() as usize];
                let amount = module.get(liquid.id);
                let name = if amount <= 0.001 {
                    bundle.get("bar.liquid").unwrap()
                } else {
                    &liquid.localized_name
                };
                Bar::new(name, liquid.bar_color(), amount / block.liquid_capacity)
            }
            Self::Special(kind) => power::sample(kind, world, units, building, block, bundle),
            Self::Crafter(kind) => crafters::sample(
                kind,
                world,
                units,
                building,
                block,
                bundle,
                &logic.state.env_attrs,
            ),
            Self::Mining(kind) => mining::sample(kind, world, units, building, block, bundle),
            Self::Heat(kind) => heat::sample(kind, world, units, building, block, bundle),
            Self::Campaign(kind) => campaign::sample(kind, world, units, building, block, bundle),
            Self::Defense(kind) => defense::sample(kind, world, units, building, bundle),
            Self::Payload(kind) => kind.sample(logic, building, bundle, icons),
        }
    }
}

/// OrderedMap.put replaces the value without moving an existing key.
fn put(kinds: &mut Vec<(String, BarKind)>, key: String, kind: BarKind) {
    if let Some((_, value)) = kinds.iter_mut().find(|(existing, _)| *existing == key) {
        *value = kind;
    } else {
        kinds.push((key, kind));
    }
}

fn put_liquid(kinds: &mut Vec<(String, BarKind)>, world: &World, id: ContentId) {
    put(
        kinds,
        format!("liquid-{}", world.liquids[id as usize].name),
        BarKind::Liquid(id),
    );
}

fn apply_overrides<T>(
    kinds: &mut Vec<(String, BarKind)>,
    overrides: Vec<(String, Option<T>)>,
    convert: impl Fn(T) -> BarKind,
) {
    for (key, kind) in overrides {
        match kind {
            Some(kind) => put(kinds, key, convert(kind)),
            None => kinds.retain(|(existing, _)| *existing != key),
        }
    }
}

fn kinds(world: &World, building: &Building, block: &Block) -> Vec<(String, BarKind)> {
    let mut kinds = vec![("health".to_owned(), BarKind::Health)];
    if let Some(reference) = &block.cons_power {
        let consumer = reference.power();
        put(
            &mut kinds,
            "power".to_owned(),
            BarKind::Power {
                buffered: consumer.buffered,
                capacity: consumer.capacity,
            },
        );
    }
    if block.has_items && block.configurable {
        put(&mut kinds, "items".to_owned(), BarKind::Items);
    }
    if block.has_liquids {
        let mut added = false;
        for reference in &block.consumers {
            let consumer = reference.borrow();
            match &*consumer {
                Consumer::Liquid(consumer) => {
                    added = true;
                    put_liquid(&mut kinds, world, consumer.liquid);
                }
                Consumer::LandingPadLiquid(consumer) => {
                    added = true;
                    put_liquid(&mut kinds, world, consumer.liquid.liquid);
                }
                Consumer::Liquids(consumer) => {
                    added = true;
                    for stack in consumer.liquids.borrow().iter() {
                        let stack = stack.borrow();
                        put_liquid(&mut kinds, world, stack.liquid);
                    }
                }
                _ => {}
            }
        }
        if !added && block.liquid_capacity > 0.0 {
            put(&mut kinds, "liquid".to_owned(), BarKind::CurrentLiquid);
        }
    }

    // These subclasses remove only the named inherited entry, never every
    // bar associated with that module (fixed liquid inputs remain visible).
    if let Some(definition) = world.logistics.definition(&building.block) {
        match &*definition {
            LogisticsBlock::Core(_) => {
                // CoreBuild toggles configurable at runtime, after Block.init registered bars.
                kinds.retain(|(key, _)| key != "items");
                put(&mut kinds, "capacity".to_owned(), BarKind::CoreCapacity);
            }
            LogisticsBlock::LiquidJunction
            | LogisticsBlock::LiquidSource(_)
            | LogisticsBlock::LiquidVoid(_) => {
                kinds.retain(|(key, _)| key != "liquid");
            }
            LogisticsBlock::ItemSource(_)
            | LogisticsBlock::Unloader(_)
            | LogisticsBlock::DirectionalUnloader(_) => {
                kinds.retain(|(key, _)| key != "items");
            }
            _ => {}
        }
    }
    apply_overrides(
        &mut kinds,
        defense::overrides(world, building),
        BarKind::Defense,
    );
    apply_overrides(
        &mut kinds,
        power::overrides(world, building),
        BarKind::Special,
    );
    // Heat crafters inherit GenericCrafter's output-liquid registration before
    // appending their own heat bar. Other production families are disjoint.
    apply_overrides(
        &mut kinds,
        crafters::overrides(world, building),
        BarKind::Crafter,
    );
    apply_overrides(
        &mut kinds,
        mining::overrides(world, building),
        BarKind::Mining,
    );
    apply_overrides(&mut kinds, heat::overrides(world, building), BarKind::Heat);
    apply_overrides(
        &mut kinds,
        campaign::overrides(world, building),
        BarKind::Campaign,
    );
    payload::register(&mut kinds, world, building);
    kinds
}

#[derive(Default)]
pub struct BuildingBars {
    target: Option<(BuildingRef, TeamId)>,
    bars: Vec<(BarKind, Bar)>,
    pub(super) output: super::building_flow_view::OutputRow,
}

impl BuildingBars {
    pub fn clear(&mut self) {
        self.target = None;
        self.bars.clear();
        self.output = Default::default();
    }

    /// PlacementFragment rebuilds the table on displayed-object/team changes.
    /// Unlock checks belong to that rebuild, not to every animation frame.
    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &BuildingRef,
        team: TeamId,
        bundle: &Bundle,
        icons: &ContentIcons,
    ) {
        if self
            .target
            .as_ref()
            .is_some_and(|(target, previous_team)| target == reference && *previous_team == team)
        {
            return;
        }
        self.target = Some((reference.clone(), team));
        self.bars.clear();
        let world = &logic.world;
        let building = world.resolve_building_ref(&logic.units, reference, None);
        self.output = super::building_flow_view::OutputRow::build(logic, building, team);
        if building.team != team {
            return;
        }
        let block = world.resolve_block(&building.block);
        for (_, kind) in kinds(world, building, block) {
            if let Some(liquid) = kind.liquid() {
                if !world.liquids[liquid as usize].unlocked_now_rules(
                    logic.state.is_campaign(),
                    logic.network_client,
                    &logic.state.rules.researched,
                ) {
                    continue;
                }
            }
            let mut bar = kind.sample(logic, building, block, bundle, icons);
            if kind.clamp_initial() {
                bar.value = Mathf::clamp(bar.value);
                bar.last_value = bar.value;
            }
            self.bars.push((kind, bar));
        }
    }

    pub fn height(&self, scale: f32) -> f32 {
        self.bars.len() as f32 * 26.0 * scale
    }

    /// Draws the same actors rather than reconstructing them, preserving the
    /// original smoothing and damage blink across live simulation updates.
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        logic: &Logic,
        reference: &BuildingRef,
        bounds: Bounds,
        scale: f32,
        bundle: &Bundle,
        icons: &ContentIcons,
        top_width: f32,
    ) {
        let world = &logic.world;
        let units = &logic.units;
        let building = world.resolve_building_ref(units, reference, None);
        let block = world.resolve_block(&building.block);
        let mut y = bounds.y + bounds.height;
        for (kind, bar) in &mut self.bars {
            // PowerDiode's String/Color constructor resolves its label only
            // once. Drawing calls only the original neighbor-fraction supplier.
            let fraction = match *kind {
                BarKind::Special(power::PowerBarKind::DiodeBack) => {
                    diode::fraction(diode::Side::Back, world, units, building, block)
                }
                BarKind::Special(power::PowerBarKind::DiodeFront) => {
                    diode::fraction(diode::Side::Front, world, units, building, block)
                }
                BarKind::Defense(defense::DefenseBarKind::Ammo) => {
                    defense::ammo_fraction(world, units, building)
                }
                BarKind::Defense(defense::DefenseBarKind::Shield) => {
                    defense::shield_fraction(world, units, building)
                }
                _ => {
                    let sampled = kind.sample(logic, building, block, bundle, icons);
                    bar.name = sampled.name;
                    bar.color = sampled.color;
                    bar.blink_color = sampled.blink_color;
                    sampled.value
                }
            };
            y -= 22.0 * scale;
            bar.draw(
                list,
                Bounds::new(
                    bounds.x + 4.0 * scale,
                    y,
                    bounds.width - 8.0 * scale,
                    18.0 * scale,
                ),
                fraction,
                logic.time.delta,
                1.0,
                scale,
                top_width,
            );
            y -= 4.0 * scale;
        }
    }
}
