// Source: core/src/mindustry/world/Block.java (setBars/addLiquidBar)
// Source: core/src/mindustry/entities/comp/BuildingComp.java (displayBars)
// Source: core/src/mindustry/world/blocks/liquid/LiquidJunction.java (setBars)
//! The hover panel's real Bar actors. Content callbacks read the canonical
//! building; only the UI animation state is retained between frames.
use crate::{
    ContentId, TeamId,
    arc::{graphics::Color, math::Mathf},
    core::{Logic, World},
    entities::UnitWorld,
    graphics::{Pal, draw::DrawList},
    ui::{Bundle, bar::Bar, element::Bounds, format::format_amount},
    world::{
        Block, Building, BuildingRef,
        blocks::{
            Attributes,
            distribution::runtime::{LogisticsBlock, requested_power_of},
        },
        consumers::Consumer,
    },
};

mod campaign;
mod crafters;
mod diode;
mod heat;
mod mining;
mod power;

#[derive(Clone, Copy)]
enum BarKind {
    Health,
    Power { buffered: bool, capacity: f32 },
    Items,
    Liquid(ContentId),
    CurrentLiquid,
    Special(power::PowerBarKind),
    Crafter(crafters::CrafterBarKind),
    Mining(mining::MiningBarKind),
    Heat(heat::HeatBarKind),
    Campaign(campaign::CampaignBarKind),
    BuildTurretActivation,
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
            _ => true,
        }
    }

    fn sample(
        self,
        world: &World,
        units: &UnitWorld,
        building: &Building,
        block: &Block,
        bundle: &Bundle,
        delta: f32,
        environment_attributes: &Attributes,
    ) -> Bar {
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
                let requested = if let Some(
                    crate::world::blocks::defense::runtime::DefenseState::BuildTurret(state),
                ) = world.defense.states.get(&building.id)
                {
                    let should_consume =
                        !units.resolve_ref(world, &state.unit, None).plans.is_empty()
                            && !building.is_heal_suppressed(block.suppressable, world.time);
                    block
                        .cons_power
                        .as_ref()
                        .unwrap()
                        .power()
                        .requested_power(building, should_consume)
                } else {
                    requested_power_of(world, building)
                };
                let fraction = if Mathf::zero(requested)
                    && graph.power_produced(world, delta) + graph.battery_stored(world) > 0.0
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
                environment_attributes,
            ),
            Self::Mining(kind) => mining::sample(kind, world, units, building, block, bundle),
            Self::Heat(kind) => heat::sample(kind, world, units, building, block, bundle),
            Self::Campaign(kind) => campaign::sample(kind, world, units, building, block, bundle),
            Self::BuildTurretActivation => {
                use crate::world::blocks::defense::runtime::{DefenseBlock, DefenseState};
                let definition = world.defense.blocks[&building.block.object_id()].borrow();
                let DefenseBlock::BuildTurret(config) = &*definition else {
                    unreachable!()
                };
                let state = world
                    .defense
                    .states
                    .get(&building.id)
                    .or_else(|| {
                        world
                            .building_ref_parts(units)
                            .find_payload(&building.reference)
                            .and_then(|payload| payload.defense.as_deref())
                            .and_then(|state| state.defense.as_ref())
                    })
                    .unwrap();
                let DefenseState::BuildTurret(state) = state else {
                    unreachable!()
                };
                let remaining = state.base.activation_timer;
                let name = if remaining > 0.0 {
                    bundle.format(
                        "bar.activationtimer",
                        &[&((remaining / 60.0).ceil() as i32).to_string()],
                    )
                } else {
                    bundle.get("bar.activated").unwrap().to_owned()
                };
                Bar::new(
                    name,
                    if remaining > 0.0 {
                        Pal::LIGHT_ORANGE
                    } else {
                        Pal::TECH_BLUE
                    },
                    1.0 - remaining / config.base.activation_time,
                )
            }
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
    if let Some(handle) = world.defense.blocks.get(&building.block.object_id()) {
        if matches!(
            &*handle.borrow(),
            crate::world::blocks::defense::runtime::DefenseBlock::TargetDummy(_)
        ) {
            kinds.retain(|(key, _)| key != "health");
        }
        if let crate::world::blocks::defense::runtime::DefenseBlock::BuildTurret(config) =
            &*handle.borrow()
        {
            if config.base.activation_time > 0.0 {
                put(
                    &mut kinds,
                    "activationtimer".to_owned(),
                    BarKind::BuildTurretActivation,
                );
            }
        }
    }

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
    kinds
}

#[derive(Default)]
pub struct BuildingBars {
    target: Option<(BuildingRef, TeamId)>,
    bars: Vec<(BarKind, Bar)>,
}

impl BuildingBars {
    pub fn clear(&mut self) {
        self.target = None;
        self.bars.clear();
    }

    /// PlacementFragment rebuilds the table on displayed-object/team changes.
    /// Unlock checks belong to that rebuild, not to every animation frame.
    pub fn prepare(
        &mut self,
        logic: &Logic,
        reference: &BuildingRef,
        team: TeamId,
        bundle: &Bundle,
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
            let mut bar = kind.sample(
                world,
                &logic.units,
                building,
                block,
                bundle,
                logic.time.delta,
                &logic.state.env_attrs,
            );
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
        world: &World,
        units: &UnitWorld,
        reference: &BuildingRef,
        bounds: Bounds,
        scale: f32,
        bundle: &Bundle,
        delta: f32,
        top_width: f32,
        environment_attributes: &Attributes,
    ) {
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
                _ => {
                    let sampled = kind.sample(
                        world,
                        units,
                        building,
                        block,
                        bundle,
                        delta,
                        environment_attributes,
                    );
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
                delta,
                1.0,
                scale,
                top_width,
            );
            y -= 4.0 * scale;
        }
    }
}
