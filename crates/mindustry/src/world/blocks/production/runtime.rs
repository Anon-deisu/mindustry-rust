// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/blocks/production/GenericCrafter.java
// Source: core/src/mindustry/world/blocks/production/Drill.java
// Source: core/src/mindustry/world/blocks/production/Pump.java
// Source: core/src/mindustry/world/blocks/production/Separator.java
// Source: core/src/mindustry/world/blocks/heat/HeatConductor.java
use super::{
    AttributeCrafter, BeamDrill, BeamDrillBuild, BeamDrillState, BuildingLease, BurstDrill,
    BurstDrillBuild, CrafterModifiers, Drill, DrillBuild, Fracker, FrackerBuild, GenericCrafter,
    GenericCrafterBuild, HeatCrafter, Incinerator, ItemIncinerator, OreSample, ProductionContext,
    ProductionEffect, Pump, PumpBuild, Separator, SeparatorBuild, SolidPump, SolidPumpBuild,
    WallCrafter, WallCrafterBuild, WallCrafterState,
};
use crate::ctype::ContentRef;
use crate::world::blocks::{
    Attributes,
    heat::{HeatConductor, HeatProducer},
};
use crate::{
    ContentId, EntityId, TilePosition,
    core::World,
    world::{
        Block, Building, Definition, ItemContext, Tile,
        blocks::distribution::ItemWorldView,
        consumers::{ConsumerContext, ConsumptionState},
    },
};
use crate::{
    core::runtime_context::UnitFrameContext,
    entities::{CombatWorld, Unit, UnitCombatAccess},
    world::{BuildingRef, blocks::distribution::transfer_refs},
};
use std::collections::BTreeMap;
use std::io;

/// Production transfer operations borrow the actual source object instead of
/// temporarily publishing a carried building in World's live-building map.
/// The production update caller supplies its canonical frame and detached roots.
pub struct ProductionTransferContext<'a, 'units, 'frame, 'services> {
    pub world: &'a mut World,
    pub combat: &'a mut CombatWorld,
    pub access: &'a mut UnitCombatAccess<'units>,
    pub frame: &'a mut UnitFrameContext<'frame, 'services>,
    pub detached_unit: Option<&'a mut Unit>,
}

/// Original BuildingComp.produced, sharing the same receiver across callbacks.
pub fn produced_ref(
    world: &mut World,
    combat: &mut CombatWorld,
    access: &mut UnitCombatAccess<'_>,
    frame: &mut UnitFrameContext<'_, '_>,
    receiver: &BuildingRef,
    item: ContentId,
    amount: i32,
    mut detached_unit: Option<&mut Unit>,
    mut detached_building: Option<&mut Building>,
) -> io::Result<()> {
    if let Some(sector) = frame.state.rules.sector {
        if crate::world::blocks::defense::block_unit_world::resolve_building(
            world,
            access,
            receiver,
            detached_unit.as_deref(),
            detached_building.as_deref(),
        )
        .team
            == frame.state.rules.default_team
        {
            frame.services.planets[sector.planet as usize].sectors[sector.id as usize]
                .info
                .handle_production(item, amount, world.item_count);
            if !frame.services.net.client() {
                let mut event = None;
                world.items[item as usize].unlock(&mut crate::ctype::RuntimeUnlockContext {
                    state: frame.state,
                    network_client: false,
                    settings: frame.services.settings,
                    unlocked_event: |content| {
                        event = Some(crate::game::event_type::UnlockEvent::new(content))
                    },
                });
                if let Some(mut event) = event {
                    frame.fire_combat_event(
                        world,
                        access,
                        combat,
                        &mut event,
                        detached_unit.as_deref_mut(),
                        detached_building.as_deref_mut(),
                        None,
                    )?;
                }
            }
        }
    }
    Ok(())
}

impl ProductionTransferContext<'_, '_, '_, '_> {
    pub fn produced(
        &mut self,
        source: &mut Building,
        item: ContentId,
        amount: i32,
    ) -> io::Result<()> {
        produced_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            &source.object_ref(),
            item,
            amount,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }

    pub fn offload(&mut self, source: &mut Building, item: ContentId) -> io::Result<()> {
        self.produced(source, item, 1)?;
        let reference = source.object_ref();
        let dump = source.cdump as usize;
        let mut index = 0;
        while index < source.proximity.len() {
            transfer_refs::increment_dump(
                self.world,
                self.access,
                &reference,
                self.detached_unit.as_deref_mut(),
                Some(source),
            );
            let target = source.proximity[(index + dump) % source.proximity.len()].clone();
            let accepted = {
                let view = transfer_refs::TransferView::new(
                    self.world,
                    self.access,
                    self.detached_unit.as_deref(),
                    Some(source),
                );
                let from = view.capture(&reference);
                let to = view.capture(&target);
                view.accept_item(
                    to,
                    from,
                    item,
                    ItemContext {
                        rules: &self.frame.state.rules,
                    },
                ) && transfer_refs::can_dump(&view, from, to, item)
            };
            if accepted {
                return transfer_refs::handle_item_ref(
                    self.world,
                    self.combat,
                    self.access,
                    self.frame,
                    &target,
                    &reference,
                    item,
                    self.detached_unit.as_deref_mut(),
                    Some(source),
                );
            }
            index += 1;
        }
        transfer_refs::handle_item_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            &reference,
            &reference,
            item,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }

    pub fn dump(&mut self, source: &mut Building, item: Option<ContentId>) -> io::Result<bool> {
        let reference: BuildingRef = source.object_ref();
        transfer_refs::dump_item_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            &reference,
            item,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }

    pub fn dump_liquid(
        &mut self,
        source: &mut Building,
        liquid: ContentId,
        scaling: f32,
        direction: i32,
    ) -> io::Result<()> {
        let reference = source.object_ref();
        crate::world::blocks::liquid::transfer_refs::dump_liquid_ref(
            self.world,
            self.combat,
            self.access,
            self.frame,
            &reference,
            liquid,
            scaling,
            direction,
            self.detached_unit.as_deref_mut(),
            Some(source),
        )
    }
}

pub enum ProductionBlock {
    Crafter(GenericCrafter),
    Drill(Drill),
    Pump(Pump),
    Separator(Separator),
    AttributeCrafter(AttributeCrafter),
    HeatCrafter(HeatCrafter),
    HeatProducer(HeatProducer),
    HeatConductor(HeatConductor),
    SolidPump(SolidPump),
    Fracker(Fracker),
    Incinerator(Incinerator),
    ItemIncinerator(ItemIncinerator),
    BeamDrill(BeamDrill),
    BurstDrill(BurstDrill),
    WallCrafter(WallCrafter),
}
#[derive(Clone, Copy)]
enum ProductionKind {
    Crafter,
    Drill,
    Pump,
    Separator,
    AttributeCrafter,
    HeatCrafter,
    HeatProducer,
    HeatConductor,
    SolidPump,
    Fracker,
    Incinerator,
    ItemIncinerator,
    BeamDrill,
    BurstDrill,
    WallCrafter,
}
impl ProductionBlock {
    fn kind(&self) -> ProductionKind {
        match self {
            Self::Crafter(_) => ProductionKind::Crafter,
            Self::Drill(_) => ProductionKind::Drill,
            Self::Pump(_) => ProductionKind::Pump,
            Self::Separator(_) => ProductionKind::Separator,
            Self::AttributeCrafter(_) => ProductionKind::AttributeCrafter,
            Self::HeatCrafter(_) => ProductionKind::HeatCrafter,
            Self::HeatProducer(_) => ProductionKind::HeatProducer,
            Self::HeatConductor(_) => ProductionKind::HeatConductor,
            Self::SolidPump(_) => ProductionKind::SolidPump,
            Self::Fracker(_) => ProductionKind::Fracker,
            Self::Incinerator(_) => ProductionKind::Incinerator,
            Self::ItemIncinerator(_) => ProductionKind::ItemIncinerator,
            Self::BeamDrill(_) => ProductionKind::BeamDrill,
            Self::BurstDrill(_) => ProductionKind::BurstDrill,
            Self::WallCrafter(_) => ProductionKind::WallCrafter,
        }
    }

    pub(crate) fn visit_block_refs(&self, visitor: &mut dyn FnMut(&ContentRef)) {
        match self {
            Self::Crafter(config) => config.drawer.visit_block_refs(visitor),
            Self::AttributeCrafter(config) => config.crafter.drawer.visit_block_refs(visitor),
            Self::HeatCrafter(config) => config.crafter.drawer.visit_block_refs(visitor),
            Self::HeatProducer(config) => config.crafter.drawer.visit_block_refs(visitor),
            Self::Pump(config) => config.drawer.visit_block_refs(visitor),
            Self::Separator(config) => config.drawer.visit_block_refs(visitor),
            Self::HeatConductor(config) => config.drawer.visit_block_refs(visitor),
            Self::SolidPump(config) => config.pump.drawer.visit_block_refs(visitor),
            Self::Fracker(config) => config.pump.pump.drawer.visit_block_refs(visitor),
            _ => {}
        }
    }
    pub fn crafter(&self) -> Option<&GenericCrafter> {
        match self {
            Self::Crafter(b) => Some(b),
            Self::AttributeCrafter(b) => Some(&b.crafter),
            Self::HeatCrafter(b) => Some(&b.crafter),
            Self::HeatProducer(b) => Some(&b.crafter),
            _ => None,
        }
    }
}

/// Only subclass state is persistent here; `World::buildings` owns every Building.
pub enum ProductionState {
    BeamDrill(BeamDrillState),
    BurstDrill {
        progress: f32,
        warmup: f32,
        time_drilled: f32,
        last_drill_speed: f32,
        dominant_item: Option<ContentId>,
        dominant_items: i32,
        smooth_progress: f32,
        invert_time: f32,
    },
    WallCrafter(WallCrafterState),
    Crafter {
        progress: f32,
        total_progress: f32,
        warmup: f32,
        accumulator: Vec<f32>,
        /// AttributeCrafterBuild's proximity-owned, non-serialized cache.
        attrsum: f32,
    },
    Drill {
        progress: f32,
        warmup: f32,
        time_drilled: f32,
        last_drill_speed: f32,
        dominant_item: Option<ContentId>,
        dominant_items: i32,
    },
    Pump {
        warmup: f32,
        total_progress: f32,
        cons_timer: f32,
        amount: f32,
        liquid_drop: Option<ContentId>,
    },
    Separator {
        progress: f32,
        total_progress: f32,
        warmup: f32,
        seed: i32,
    },
    SolidPump {
        warmup: f32,
        pump_time: f32,
        boost: f32,
        valid_tiles: f32,
        last_pump: f32,
        liquid_drop: Option<ContentId>,
    },
    Fracker {
        warmup: f32,
        pump_time: f32,
        boost: f32,
        valid_tiles: f32,
        last_pump: f32,
        accumulator: f32,
        liquid_drop: Option<ContentId>,
    },
    Incinerator {
        heat: f32,
    },
    ItemIncinerator,
    HeatConductor,
}

#[derive(Clone, Debug)]
pub enum ProductionEvent {
    BurstDrill {
        building: EntityId,
        sound_name: String,
        x: f32,
        y: f32,
        shake: f32,
        pitch: f32,
        volume: f32,
    },
    Produced {
        team: u8,
        item: ContentId,
        amount: i32,
    },
    LiquidProduced {
        team: u8,
        liquid: ContentId,
    },
}

pub struct ProductionRuntime {
    pub blocks: BTreeMap<u64, Definition<ProductionBlock>>,
    pub states: BTreeMap<EntityId, ProductionState>,
    pub events: Vec<ProductionEvent>,
    pub heat_states: BTreeMap<EntityId, crate::world::blocks::heat::runtime::HeatState>,
    pub update_id: i64,
    dump_timers: BTreeMap<EntityId, f32>,
}
/// Moves every production-owned transient field with a carried building.
/// This is not a save-format snapshot: accumulators, heat cycles, and timers survive.
pub struct ProductionPayloadState {
    pub state: ProductionState,
    pub heat: Option<crate::world::blocks::heat::runtime::HeatState>,
    pub dump_timer: Option<f32>,
}
impl Default for ProductionRuntime {
    fn default() -> Self {
        Self {
            blocks: BTreeMap::new(),
            states: BTreeMap::new(),
            events: Vec::new(),
            heat_states: BTreeMap::new(),
            update_id: 0,
            dump_timers: BTreeMap::new(),
        }
    }
}
impl ProductionRuntime {
    pub fn sense_state(
        &self,
        building: &Building,
        state: Option<&ProductionState>,
        block: &Block,
        access: crate::logic::LAccess,
    ) -> Option<f64> {
        use crate::logic::LAccess;
        let definition = self.blocks.get(&building.block.object_id())?.borrow();
        match (&*definition, state?, access) {
            (_, ProductionState::Crafter { progress, .. }, LAccess::Progress) => {
                Some(progress.clamp(0.0, 1.0) as f64)
            }
            (_, ProductionState::Crafter { .. }, LAccess::TotalLiquids) => {
                let output = definition.crafter()?.output_liquid?;
                Some(building.liquids.as_ref().unwrap().get(output.liquid) as f64)
            }
            (_, ProductionState::Separator { progress, .. }, LAccess::Progress) => {
                Some(*progress as f64)
            }
            (
                ProductionBlock::HeatProducer(_)
                | ProductionBlock::HeatCrafter(_)
                | ProductionBlock::HeatConductor(_),
                _,
                LAccess::Heat,
            ) => self
                .heat_states
                .get(&building.id)
                .map(|state| state.heat as f64),
            // Drill.sense returns the raw timer only while an ore is selected.
            (
                _,
                ProductionState::Drill {
                    dominant_item: Some(_),
                    progress,
                    ..
                }
                | ProductionState::BurstDrill {
                    dominant_item: Some(_),
                    progress,
                    ..
                },
                LAccess::Progress,
            ) => Some(*progress as f64),
            (
                ProductionBlock::Pump(_),
                ProductionState::Pump { liquid_drop, .. },
                LAccess::Efficiency,
            ) => Some(
                if liquid_drop.is_some_and(|liquid| {
                    building.liquids.as_ref().unwrap().get(liquid) < block.liquid_capacity - 0.01
                        && building.enabled
                }) {
                    building.efficiency as f64
                } else {
                    0.0
                },
            ),
            (
                ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_),
                ProductionState::SolidPump {
                    boost, valid_tiles, ..
                }
                | ProductionState::Fracker {
                    boost, valid_tiles, ..
                },
                LAccess::Efficiency,
            ) => Some(((valid_tiles + boost) * building.efficiency) as f64),
            (
                ProductionBlock::Pump(_)
                | ProductionBlock::SolidPump(_)
                | ProductionBlock::Fracker(_),
                ProductionState::Pump { liquid_drop, .. }
                | ProductionState::SolidPump { liquid_drop, .. }
                | ProductionState::Fracker { liquid_drop, .. },
                LAccess::TotalLiquids,
            ) => Some(liquid_drop.map_or(0.0, |liquid| {
                building.liquids.as_ref().unwrap().get(liquid) as f64
            })),
            _ => None,
        }
    }
    pub fn outputs_items(&self, id: &ContentRef) -> Option<bool> {
        let definition = self.blocks.get(&id.object_id())?.borrow();
        if let Some(config) = definition.crafter() {
            return Some(config.outputs_items());
        }
        match &*definition {
            ProductionBlock::BeamDrill(_) | ProductionBlock::WallCrafter(_) => Some(true),
            ProductionBlock::SolidPump(_) | ProductionBlock::Fracker(_) => Some(false),
            _ => None,
        }
    }
    pub fn rotated_output_to(
        world: &World,
        block: &Block,
        from_x: i32,
        from_y: i32,
        destination: &crate::world::Tile,
    ) -> Option<bool> {
        let definition = world.production.blocks.get(&block.object_id())?.borrow();
        if let Some(crafter) = definition.crafter() {
            let conduit = destination.build_id().is_some_and(|id| {
                world.logistics.definitions.get(&world.buildings[&id].block.object_id()).is_some_and(|config| {
                    matches!(&*config.borrow(), crate::world::blocks::distribution::runtime::LogisticsBlock::Conduit(_) | crate::world::blocks::distribution::runtime::LogisticsBlock::ArmoredConduit(_))
                })
            });
            if !conduit {
                return Some(false);
            }
            let Some(building) = world.build(from_x, from_y) else {
                return Some(false);
            };
            return Some(crafter.rotated_output(
                true,
                crate::world::Tile::relative(
                    building.tile_x(),
                    building.tile_y(),
                    destination.x as i32,
                    destination.y as i32,
                ) as i32,
                building.rotation,
            ));
        }
        match &*definition {
            ProductionBlock::BeamDrill(_) | ProductionBlock::WallCrafter(_) => Some(false),
            _ => None,
        }
    }
    pub fn after_patch(&self, id: &ContentRef, block: &mut Block) {
        if let Some(handle) = self.blocks.get(&id.object_id()) {
            let config = handle.borrow();
            let Some(crafter) = config.crafter() else {
                return;
            };
            if crafter.output_items.is_some() {
                block.has_items = true;
            }
            block.outputs_liquid = crafter.output_liquids.is_some();
            if crafter.output_liquids.is_some() {
                block.has_liquids = true;
            }
        }
    }
    pub fn accept_item_state(&self, building: &Building, state: &ProductionState) -> Option<bool> {
        match &*self.blocks.get(&building.block.object_id())?.borrow() {
            ProductionBlock::Incinerator(_) => {
                let ProductionState::Incinerator { heat } = state else {
                    unreachable!()
                };
                Some(*heat > 0.5 && building.enabled)
            }
            ProductionBlock::ItemIncinerator(_) => Some(building.efficiency > 0.0),
            _ => None,
        }
    }
    pub fn accept_liquid_state(
        &self,
        building: &Building,
        state: &ProductionState,
        liquid: &crate::type_::Liquid,
    ) -> Option<bool> {
        if !self
            .blocks
            .get(&building.block.object_id())
            .is_some_and(|config| matches!(&*config.borrow(), ProductionBlock::Incinerator(_)))
        {
            return None;
        }
        let ProductionState::Incinerator { heat } = state else {
            unreachable!()
        };
        Some(*heat > 0.5 && building.enabled && liquid.incinerable)
    }
    pub fn payload_accept_item(
        &self,
        building: &Building,
        state: &ProductionPayloadState,
        base: &Block,
        item: ContentId,
    ) -> bool {
        match self.accept_item_state(building, &state.state) {
            Some(accepted) => accepted,
            None => building.accept_item(base, item),
        }
    }
    pub fn payload_accept_liquid(
        &self,
        building: &Building,
        state: &ProductionPayloadState,
        base: &Block,
        liquid: &crate::type_::Liquid,
    ) -> bool {
        match self.accept_liquid_state(building, &state.state, liquid) {
            Some(accepted) => accepted,
            None => building.accept_liquid(base, liquid.id),
        }
    }
    pub fn handle_payload_item(
        world: &mut World,
        building: &mut Building,
        item: ContentId,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if !world.production.handle_incineration_at(
            &mut world.rng,
            &building.block,
            building.id,
            building.x,
            building.y,
            false,
            &world.timers,
            frame,
        ) {
            building.handle_item(item);
        }
    }
    pub fn handle_payload_liquid(
        world: &mut World,
        building: &mut Building,
        liquid: ContentId,
        amount: f32,
        frame: &mut UnitFrameContext<'_, '_>,
    ) {
        if !world.production.handle_incineration_at(
            &mut world.rng,
            &building.block,
            building.id,
            building.x,
            building.y,
            true,
            &world.timers,
            frame,
        ) {
            building.handle_liquid(liquid, amount);
        }
    }
    pub fn create_payload_state(
        &self,
        block: &ContentRef,
        _tile: TilePosition,
    ) -> Option<ProductionPayloadState> {
        let definition = self.blocks.get(&block.object_id())?.borrow();
        Some(ProductionPayloadState {
            state: initial_state(&definition),
            heat: matches!(
                &*definition,
                ProductionBlock::HeatProducer(_)
                    | ProductionBlock::HeatCrafter(_)
                    | ProductionBlock::HeatConductor(_)
            )
            .then(crate::world::blocks::heat::runtime::HeatState::default),
            dump_timer: None,
        })
    }
    pub fn payload_should_consume(
        &self,
        building: &Building,
        state: &ProductionPayloadState,
        base: &Block,
        env_attrs: &Attributes,
    ) -> bool {
        let definition = self.blocks[&building.block.object_id()].borrow();
        if let Some(crafter) = definition.crafter() {
            let mut modifiers = CrafterModifiers::default();
            if let ProductionBlock::AttributeCrafter(attribute) = &*definition {
                if attribute.output_scale > 0.0 {
                    let ProductionState::Crafter { attrsum, .. } = &state.state else {
                        unreachable!()
                    };
                    modifiers.output_multiplier = attribute.base_efficiency
                        + crate::arc::math::Mathf::min(
                            attribute.max_boost,
                            attribute.output_scale * *attrsum,
                        )
                        + env_attrs.get(attribute.attribute);
                }
            }
            if let ProductionBlock::HeatCrafter(heat) = &*definition {
                if heat.heat_requirement > 0.0 && state.heat.as_ref().unwrap().heat <= 0.0 {
                    return false;
                }
            }
            return GenericCrafterBuild::should_consume_base(building, crafter, base, modifiers);
        }
        match (&*definition, &state.state) {
            (ProductionBlock::Drill(_), ProductionState::Drill { dominant_item, .. }) => {
                building.enabled
                    && dominant_item.is_some()
                    && building.items.as_ref().unwrap().total() < base.item_capacity
            }
            (
                ProductionBlock::BurstDrill(_),
                ProductionState::BurstDrill { dominant_items, .. },
            ) => {
                building.enabled
                    && building.items.as_ref().unwrap().total()
                        <= base.item_capacity - *dominant_items
            }
            (ProductionBlock::BeamDrill(_), ProductionState::BeamDrill(state)) => {
                building.enabled
                    && state.facing.facing_amount > 0
                    && building.items.as_ref().unwrap().total() < base.item_capacity
            }
            (ProductionBlock::Pump(_), ProductionState::Pump { liquid_drop, .. }) => liquid_drop
                .is_some_and(|liquid| {
                    building.enabled
                        && building.liquids.as_ref().unwrap().get(liquid)
                            < base.liquid_capacity - 0.01
                }),
            (ProductionBlock::SolidPump(pump), _) => {
                building.liquids.as_ref().unwrap().get(pump.result) < base.liquid_capacity - 0.01
            }
            (ProductionBlock::Fracker(fracker), _) => {
                building.liquids.as_ref().unwrap().get(fracker.pump.result)
                    < base.liquid_capacity - 0.01
            }
            (ProductionBlock::Separator(separator), _) => {
                let items = building.items.as_ref().unwrap();
                let total = items.total()
                    - separator
                        .consumed_items
                        .iter()
                        .map(|requirements| {
                            requirements
                                .borrow()
                                .iter()
                                .map(|stack| items.get(stack.borrow().item))
                                .sum::<i32>()
                        })
                        .sum::<i32>();
                building.enabled && total < base.item_capacity
            }
            (ProductionBlock::WallCrafter(crafter), _) => {
                building.items.as_ref().unwrap().get(crafter.output) < base.item_capacity
            }
            (
                ProductionBlock::Incinerator(_)
                | ProductionBlock::ItemIncinerator(_)
                | ProductionBlock::HeatConductor(_),
                _,
            ) => building.enabled,
            _ => unreachable!("carried production state matches registered type"),
        }
    }

    pub fn state_revision(&self, block: &ContentRef) -> Option<i8> {
        self.blocks.get(&block.object_id()).map(|definition| {
            if matches!(
                &*definition.borrow(),
                ProductionBlock::Drill(_)
                    | ProductionBlock::BurstDrill(_)
                    | ProductionBlock::BeamDrill(_)
                    | ProductionBlock::Separator(_)
            ) {
                1
            } else {
                0
            }
        })
    }
    pub fn read_payload_state(
        &self,
        block: &ContentRef,
        tile: TilePosition,
        input: &mut dyn std::io::Read,
        revision: i8,
    ) -> std::io::Result<Option<ProductionPayloadState>> {
        let Some(mut state) = self.create_payload_state(block, tile) else {
            return Ok(None);
        };
        Self::read_subclass_state(
            &self.blocks[&block.object_id()].borrow(),
            &mut state.state,
            state.heat.as_mut(),
            input,
            revision,
        )?;
        Ok(Some(state))
    }
    pub fn write_payload_state(
        &self,
        block: &ContentRef,
        state: &ProductionPayloadState,
        output: &mut dyn std::io::Write,
    ) -> std::io::Result<bool> {
        let Some(definition) = self.blocks.get(&block.object_id()) else {
            return Ok(false);
        };
        Self::write_subclass_state(
            &definition.borrow(),
            &state.state,
            state.heat.as_ref(),
            output,
        )?;
        Ok(true)
    }

    pub fn effect_name(&self, block: &ContentRef, effect: ProductionEffect) -> String {
        let definition = self.blocks[&block.object_id()].borrow();
        if let Some(crafter) = definition.crafter() {
            return match effect {
                ProductionEffect::Craft => &crafter.craft_effect,
                ProductionEffect::Update => &crafter.update_effect,
                _ => unreachable!("crafter effect role"),
            }
            .clone();
        }
        let value = match (&*definition, effect) {
            (ProductionBlock::Drill(drill), ProductionEffect::Drill) => &drill.drill_effect,
            (ProductionBlock::Drill(drill), ProductionEffect::Update) => &drill.update_effect,
            (ProductionBlock::BurstDrill(drill), ProductionEffect::Drill) => {
                &drill.drill.drill_effect
            }
            (ProductionBlock::SolidPump(pump), ProductionEffect::Update) => &pump.update_effect,
            (ProductionBlock::Fracker(fracker), ProductionEffect::Update) => {
                &fracker.pump.update_effect
            }
            (ProductionBlock::WallCrafter(crafter), ProductionEffect::Update) => {
                &crafter.update_effect
            }
            (ProductionBlock::Incinerator(incinerator), ProductionEffect::Incinerate) => {
                &incinerator.effect
            }
            (ProductionBlock::ItemIncinerator(incinerator), ProductionEffect::Incinerate) => {
                &incinerator.effect
            }
            _ => unreachable!("effect role matches its block subtype"),
        };
        value.clone()
    }

    pub fn ambient_volume(
        &self,
        world: &World,
        building: &Building,
        env_attrs: &Attributes,
    ) -> Option<f32> {
        let definition = self.blocks.get(&building.block.object_id())?.borrow();
        let block = world.resolve_block(&building.block);
        let mut scale = building.efficiency;
        let should = match &*definition {
            ProductionBlock::Crafter(_)
            | ProductionBlock::AttributeCrafter(_)
            | ProductionBlock::HeatCrafter(_)
            | ProductionBlock::HeatProducer(_)
            | ProductionBlock::Separator(_) => building.efficiency > 0.0,
            ProductionBlock::Drill(_) | ProductionBlock::BurstDrill(_) => {
                scale *= (block.size * block.size) as f32 / 4.0;
                if let ProductionBlock::BurstDrill(burst) = &*definition {
                    let ProductionState::BurstDrill {
                        progress,
                        dominant_item,
                        ..
                    } = self.states[&building.id]
                    else {
                        unreachable!()
                    };
                    let fraction = dominant_item.map_or(0.0, |item| {
                        (progress / burst.drill.get_drill_time(item, 0)).clamp(0.0, 1.0)
                    });
                    scale *= crate::arc::math::Mathf::pow(fraction, 4.0);
                }
                building.efficiency > 0.01
                    && building.items.as_ref().unwrap().total() < block.item_capacity
            }
            _ => {
                use crate::world::meta::BlockStatus;
                Self::building_status(world, building, 0.0, env_attrs).is_some_and(|status| {
                    !matches!(status, BlockStatus::LogicDisable | BlockStatus::NoOutput)
                })
            }
        };
        Some(if should {
            block.ambient_sound_volume * scale
        } else {
            0.0
        })
    }

    pub fn take_payload_state(
        &mut self,
        id: EntityId,
        block: &ContentRef,
    ) -> Option<ProductionPayloadState> {
        let mut payload = self.detach_payload_state(id)?;
        if self
            .blocks
            .get(&block.object_id())
            .is_some_and(|config| matches!(&*config.borrow(), ProductionBlock::AttributeCrafter(_)))
        {
            if let ProductionState::Crafter {
                warmup, attrsum, ..
            } = &mut payload.state
            {
                *warmup = 0.0;
                *attrsum = 0.0;
            }
        }
        match &mut payload.state {
            ProductionState::Drill { dominant_item, .. }
            | ProductionState::BurstDrill { dominant_item, .. } => *dominant_item = None,
            ProductionState::Pump { amount, .. } => *amount = 0.0,
            ProductionState::SolidPump {
                boost, valid_tiles, ..
            }
            | ProductionState::Fracker {
                boost, valid_tiles, ..
            } => {
                *boost = 0.0;
                *valid_tiles = 0.0;
            }
            _ => {}
        }
        Some(payload)
    }
    pub(crate) fn detach_payload_state(&mut self, id: EntityId) -> Option<ProductionPayloadState> {
        Some(ProductionPayloadState {
            state: self.states.remove(&id)?,
            heat: self.heat_states.remove(&id),
            dump_timer: self.dump_timers.remove(&id),
        })
    }
    pub fn restore_payload_state(&mut self, id: EntityId, state: ProductionPayloadState) {
        self.states.insert(id, state.state);
        if let Some(heat) = state.heat {
            self.heat_states.insert(id, heat);
        }
        if let Some(timer) = state.dump_timer {
            self.dump_timers.insert(id, timer);
        }
    }
    pub fn removed(&mut self, id: EntityId) {
        self.states.remove(&id);
        self.heat_states.remove(&id);
        self.dump_timers.remove(&id);
    }
    pub fn update_payload(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut building: Building,
        state: Option<ProductionPayloadState>,
        delta: f32,
        detached_unit: Option<&mut Unit>,
    ) -> (Building, ProductionPayloadState, io::Result<()>) {
        let id = building.id;
        building.bind_tile_ref(world.empty_tile_ref());
        building.proximity.clear();
        let state = state.unwrap_or_else(|| {
            world
                .production
                .create_payload_state(&building.block, building.tile)
                .unwrap()
        });
        let ProductionPayloadState {
            state,
            heat,
            dump_timer,
        } = state;
        if let Some(heat) = heat {
            world.production.heat_states.insert(id, heat);
        }
        if let Some(timer) = dump_timer {
            world.production.dump_timers.insert(id, timer);
        }
        let (building, state, result) = Self::update_owned(
            world,
            combat,
            access,
            frame,
            building,
            state,
            delta,
            detached_unit,
        );
        let heat = world.production.heat_states.remove(&id);
        let dump_timer = world.production.dump_timers.remove(&id);
        (
            building,
            ProductionPayloadState {
                state,
                heat,
                dump_timer,
            },
            result,
        )
    }

    pub fn can_place_on(
        &self,
        world: &World,
        block: &ContentRef,
        x: i32,
        y: i32,
        rotation: i32,
        _team: crate::TeamId,
        _rules: &crate::game::Rules,
    ) -> Option<bool> {
        let definition = self.blocks.get(&block.object_id())?.borrow();
        let base = world.resolve_block(block);
        let tiles = linked_tiles_as(world, world.tile(x, y)?, base);
        let can_drill = |drill: &Drill| {
            tiles
                .iter()
                .filter_map(|tile| OreSample::from_tile(world, tile))
                .any(|ore| drill.can_mine(ore))
        };
        Some(match &*definition {
            ProductionBlock::Drill(drill) => can_drill(drill),
            ProductionBlock::BurstDrill(drill) => can_drill(&drill.drill),
            ProductionBlock::BeamDrill(drill) => {
                drill.scan(base, world, x, y, rotation).facing_amount > 0
            }
            ProductionBlock::WallCrafter(crafter) => {
                crafter.scan(base, world, x, y, rotation).efficiency > 0.0
            }
            ProductionBlock::Pump(pump) => pump.can_place_on(
                tiles
                    .iter()
                    .map(|tile| world.floor(&tile.floor).unwrap().liquid_drop),
            ),
            ProductionBlock::SolidPump(pump) => pump.can_place_on(tiles.iter().map(|tile| {
                let floor = &world.floor(&tile.floor).unwrap();
                (
                    floor.is_liquid,
                    pump.attribute.map_or(0.0, |id| {
                        world.resolve_block(&tile.floor).attributes.get(id)
                    }),
                )
            })),
            ProductionBlock::Fracker(fracker) => {
                fracker.pump.can_place_on(tiles.iter().map(|tile| {
                    let floor = &world.floor(&tile.floor).unwrap();
                    (
                        floor.is_liquid,
                        fracker.pump.attribute.map_or(0.0, |id| {
                            world.resolve_block(&tile.floor).attributes.get(id)
                        }),
                    )
                }))
            }
            ProductionBlock::AttributeCrafter(crafter) => crafter.can_place_on(
                tiles
                    .iter()
                    .map(|tile| {
                        world
                            .resolve_block(&tile.floor)
                            .attributes
                            .get(crafter.attribute)
                    })
                    .sum(),
            ),
            _ => return None,
        })
    }

    pub fn building_status(
        world: &World,
        building: &Building,
        tick: f64,
        env_attrs: &Attributes,
    ) -> Option<crate::world::meta::BlockStatus> {
        use crate::world::meta::BlockStatus;
        let definition = world
            .production
            .blocks
            .get(&building.block.object_id())?
            .borrow();
        let canonical = world.resolve_block(&building.block);
        let should_consume = match &*definition {
            ProductionBlock::Crafter(_)
            | ProductionBlock::AttributeCrafter(_)
            | ProductionBlock::HeatCrafter(_)
            | ProductionBlock::HeatProducer(_) => {
                let mut modifiers = CrafterModifiers::default();
                if let ProductionBlock::AttributeCrafter(attribute) = &*definition {
                    if attribute.output_scale > 0.0 {
                        let ProductionState::Crafter { attrsum, .. } =
                            &world.production.states[&building.id]
                        else {
                            unreachable!()
                        };
                        modifiers.output_multiplier = attribute.base_efficiency
                            + crate::arc::math::Mathf::min(
                                attribute.max_boost,
                                attribute.output_scale * *attrsum,
                            )
                            + env_attrs.get(attribute.attribute);
                    }
                }
                if let ProductionBlock::HeatCrafter(heat) = &*definition {
                    if heat.heat_requirement > 0.0
                        && world.production.heat_states[&building.id].heat <= 0.0
                        && building.enabled
                    {
                        return Some(BlockStatus::NoInput);
                    }
                }
                GenericCrafterBuild::should_consume_base(
                    building,
                    definition.crafter().unwrap(),
                    canonical,
                    modifiers,
                )
            }
            ProductionBlock::Drill(_) => {
                let ProductionState::Drill { dominant_item, .. } =
                    &world.production.states[&building.id]
                else {
                    unreachable!()
                };
                building.items.as_ref().unwrap().total() < canonical.item_capacity
                    && building.enabled
                    && dominant_item.is_some()
            }
            ProductionBlock::Pump(_) => {
                let ProductionState::Pump { liquid_drop, .. } =
                    &world.production.states[&building.id]
                else {
                    unreachable!()
                };
                liquid_drop.is_some_and(|id| {
                    building.liquids.as_ref().unwrap().get(id) < canonical.liquid_capacity - 0.01
                        && building.enabled
                })
            }
            ProductionBlock::SolidPump(pump) => {
                building.liquids.as_ref().unwrap().get(pump.result)
                    < canonical.liquid_capacity - 0.01
            }
            ProductionBlock::Fracker(fracker) => {
                building.liquids.as_ref().unwrap().get(fracker.pump.result)
                    < canonical.liquid_capacity - 0.01
            }
            ProductionBlock::Separator(separator) => {
                let items = building.items.as_ref().unwrap();
                let total = items.total()
                    - separator
                        .consumed_items
                        .iter()
                        .map(|requirements| {
                            requirements
                                .borrow()
                                .iter()
                                .map(|stack| items.get(stack.borrow().item))
                                .sum::<i32>()
                        })
                        .sum::<i32>();
                total < canonical.item_capacity && building.enabled
            }
            ProductionBlock::Incinerator(_) => {
                let ProductionState::Incinerator { heat } = world.production.states[&building.id]
                else {
                    unreachable!()
                };
                return Some(if !building.enabled {
                    BlockStatus::LogicDisable
                } else if heat > 0.5 {
                    BlockStatus::Active
                } else {
                    BlockStatus::NoInput
                });
            }
            ProductionBlock::ItemIncinerator(_) => {
                return Some(if !building.enabled {
                    BlockStatus::LogicDisable
                } else if building.efficiency > 0.0 {
                    BlockStatus::Active
                } else {
                    BlockStatus::NoInput
                });
            }
            ProductionBlock::HeatConductor(_) => building.enabled,
            ProductionBlock::BeamDrill(_) => {
                let ProductionState::BeamDrill(state) = &world.production.states[&building.id]
                else {
                    unreachable!()
                };
                building.items.as_ref().unwrap().total() < canonical.item_capacity
                    && state.facing.facing_amount > 0
                    && building.enabled
            }
            ProductionBlock::BurstDrill(_) => {
                let ProductionState::BurstDrill { dominant_items, .. } =
                    &world.production.states[&building.id]
                else {
                    unreachable!()
                };
                building.items.as_ref().unwrap().total() <= canonical.item_capacity - dominant_items
                    && building.enabled
            }
            ProductionBlock::WallCrafter(block) => {
                building.items.as_ref().unwrap().get(block.output) < canonical.item_capacity
            }
        };
        Some(building.status(tick, should_consume, true))
    }

    pub fn accept_item(world: &World, building: &Building) -> Option<bool> {
        world.production.blocks.get(&building.block.object_id())?;
        world
            .production
            .accept_item_state(building, &world.production.states[&building.id])
    }
    pub fn accept_liquid(world: &World, building: &Building, liquid: ContentId) -> Option<bool> {
        world.production.blocks.get(&building.block.object_id())?;
        world.production.accept_liquid_state(
            building,
            &world.production.states[&building.id],
            &world.liquids[liquid as usize],
        )
    }
    pub fn handle_incineration(
        world: &mut World,
        destination: TilePosition,
        liquid: bool,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> bool {
        let building = world.build_at(destination).unwrap();
        let (block, id, x, y) = (building.block.clone(), building.id, building.x, building.y);
        world.production.handle_incineration_at(
            &mut world.rng,
            &block,
            id,
            x,
            y,
            liquid,
            &world.timers,
            frame,
        )
    }
    pub fn handle_incineration_at(
        &mut self,
        rng: &mut crate::arc::math::Rand,
        block: &ContentRef,
        _id: EntityId,
        x: f32,
        y: f32,
        liquid: bool,
        timers: &crate::arc::util::time::DelayQueue<
            crate::entities::simulation_timers::SimulationTask,
        >,
        frame: &mut UnitFrameContext<'_, '_>,
    ) -> bool {
        let Some(handle) = self.blocks.get(&block.object_id()) else {
            return false;
        };
        let chance = match &*handle.borrow() {
            ProductionBlock::Incinerator(_) => {
                if liquid {
                    0.02
                } else {
                    0.3
                }
            }
            ProductionBlock::ItemIncinerator(config) if !liquid => config.effect_chance as f64,
            _ => return false,
        };
        let effect_name = self
            .effect_name(block, ProductionEffect::Incinerate)
            .to_owned();
        if chance >= 1.0 || (rng.next_float() as f64) < chance {
            frame.emit_plain_effect(
                timers,
                &effect_name,
                x,
                y,
                0.0,
                crate::arc::graphics::Color::WHITE,
            );
        }
        true
    }

    pub fn install_new_state(&mut self, id: EntityId, block: &ContentRef) {
        let Some(definition) = self.blocks.get(&block.object_id()) else {
            return;
        };
        let definition = definition.borrow();
        let state = initial_state(&definition);
        if matches!(
            &*definition,
            ProductionBlock::HeatProducer(_)
                | ProductionBlock::HeatConductor(_)
                | ProductionBlock::HeatCrafter(_)
        ) {
            self.heat_states.insert(
                id,
                crate::world::blocks::heat::runtime::HeatState::default(),
            );
        }
        self.states.insert(id, state);
    }
    /// Building.init calls created on both newly allocated and placed payloads.
    /// Only Separator overrides this hook among the production block classes.
    pub fn created(&mut self, id: EntityId, block: &ContentRef, tile: TilePosition) {
        if self
            .blocks
            .get(&block.object_id())
            .is_some_and(|config| matches!(&*config.borrow(), ProductionBlock::Separator(_)))
        {
            let ProductionState::Separator { seed, .. } = self.states.get_mut(&id).unwrap() else {
                unreachable!()
            };
            *seed = crate::arc::math::Mathf::random_seed_i32(tile as i64, 0, i32::MAX - 1);
        }
    }
    pub fn proximity_updated_ref(
        world: &mut World,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        _frame: &mut UnitFrameContext<'_, '_>,
    ) {
        Self::proximity_updated_ref_detached(world, receiver, access, None);
    }

    pub fn proximity_updated_ref_detached(
        world: &mut World,
        receiver: &BuildingRef,
        access: &mut UnitCombatAccess<'_>,
        mut detached_unit: Option<&mut Unit>,
    ) {
        use crate::world::blocks::defense::block_unit_world::{
            building_ref_parts_mut, resolve_building,
        };
        enum Update {
            Attribute(f32),
            Drill(Option<(OreSample, i32)>),
            Pump(Option<ContentId>, f32),
            SolidPump { boost: f32, valid_tiles: f32 },
            Beam(super::beam_drill::BeamFacing),
        }
        // These calculations perform no lifecycle callback. End their shared
        // borrows before mutating the original receiver's subclass body.
        let building = resolve_building(world, access, receiver, detached_unit.as_deref(), None);
        let Some(definition) = world.production.blocks.get(&building.block.object_id()) else {
            return;
        };
        let definition = definition.borrow();
        let base = world.resolve_block(&building.block);
        let update = match &*definition {
            ProductionBlock::AttributeCrafter(crafter) => Update::Attribute(attribute_sum(
                world,
                building,
                world.resolve_block(&building.block),
                Some(crafter.attribute),
            )),
            ProductionBlock::Drill(drill)
            | ProductionBlock::BurstDrill(BurstDrill { drill, .. }) => {
                let center = world.resolve_tile(building.tile_ref());
                let samples = linked_tiles_as(world, center, base)
                    .into_iter()
                    .filter_map(|tile| OreSample::from_tile(world, tile));
                Update::Drill(drill.count_ore(samples))
            }
            ProductionBlock::Pump(_) => {
                let center = world.resolve_tile(building.tile_ref());
                let floors = linked_tiles_as(world, center, world.resolve_block(&center.block))
                    .into_iter()
                    .map(|tile| {
                        let floor = world.floor(&tile.floor).unwrap();
                        (floor.liquid_drop, floor.liquid_multiplier)
                    });
                let (drop, amount) = PumpBuild::scan_floors(floors);
                Update::Pump(drop, amount)
            }
            ProductionBlock::SolidPump(pump) | ProductionBlock::Fracker(Fracker { pump, .. }) => {
                let boost = attribute_sum(world, building, base, pump.attribute)
                    / base.size as f32
                    / base.size as f32;
                let mut valid_tiles = 0.0;
                let center = world.resolve_tile(building.tile_ref());
                for tile in linked_tiles_as(world, center, world.resolve_block(&center.block)) {
                    if !world.floor(&tile.floor).unwrap().is_liquid {
                        valid_tiles += pump.base_efficiency / (base.size * base.size) as f32;
                    }
                }
                Update::SolidPump { boost, valid_tiles }
            }
            ProductionBlock::BeamDrill(beam) => Update::Beam(beam.scan(
                base,
                world,
                building.tile_x(),
                building.tile_y(),
                building.rotation,
            )),
            _ => return,
        };
        drop(definition);
        let state = if world
            .buildings
            .get(&receiver.id())
            .is_some_and(|building| building.object_ref() == *receiver)
        {
            world.production.states.get_mut(&receiver.id()).unwrap()
        } else {
            &mut building_ref_parts_mut(world, access)
                .find_payload(receiver, detached_unit.as_deref_mut(), None)
                .unwrap()
                .production
                .as_mut()
                .unwrap()
                .state
        };
        match (update, state) {
            (Update::Attribute(value), ProductionState::Crafter { attrsum, .. }) => {
                *attrsum = value
            }
            (
                Update::Drill(ore),
                ProductionState::Drill {
                    dominant_item,
                    dominant_items,
                    ..
                }
                | ProductionState::BurstDrill {
                    dominant_item,
                    dominant_items,
                    ..
                },
            ) => {
                *dominant_item = ore.map(|(sample, _)| sample.item);
                *dominant_items = ore.map_or(0, |(_, count)| count);
            }
            (
                Update::Pump(drop, sum),
                ProductionState::Pump {
                    liquid_drop,
                    amount,
                    ..
                },
            ) => {
                *liquid_drop = drop;
                *amount = sum;
            }
            (
                Update::SolidPump {
                    boost: value,
                    valid_tiles: valid,
                },
                ProductionState::SolidPump {
                    boost, valid_tiles, ..
                }
                | ProductionState::Fracker {
                    boost, valid_tiles, ..
                },
            ) => {
                *boost = value;
                *valid_tiles = valid;
            }
            (Update::Beam(facing), ProductionState::BeamDrill(state)) => state.facing = facing,
            _ => unreachable!("production definition owns its original subtype state"),
        }
    }

    /// Reads the Java subclass payload after BuildingComp.readBase.
    pub fn read_state<R: std::io::Read>(
        &mut self,
        id: EntityId,
        block: &ContentRef,
        input: &mut R,
        revision: i8,
    ) -> std::io::Result<bool> {
        let Some(definition) = self.blocks.get(&block.object_id()) else {
            return Ok(false);
        };
        Self::read_subclass_state(
            &definition.borrow(),
            self.states.get_mut(&id).unwrap(),
            self.heat_states.get_mut(&id),
            input,
            revision,
        )?;
        Ok(true)
    }
    fn read_subclass_state<R: std::io::Read + ?Sized>(
        definition: &ProductionBlock,
        state: &mut ProductionState,
        heat: Option<&mut crate::world::blocks::heat::runtime::HeatState>,
        input: &mut R,
        revision: i8,
    ) -> std::io::Result<()> {
        match (definition, state) {
            (
                definition,
                ProductionState::Crafter {
                    progress, warmup, ..
                },
            ) => {
                let block = definition.crafter().unwrap();
                *progress = super::read_f32(input)?;
                *warmup = super::read_f32(input)?;
                if block.legacy_read_warmup {
                    super::read_f32(input)?;
                }
                if matches!(definition, ProductionBlock::HeatProducer(_)) {
                    heat.unwrap().heat = super::read_f32(input)?;
                }
            }
            (
                ProductionBlock::Drill(_),
                ProductionState::Drill {
                    progress, warmup, ..
                },
            ) => {
                if revision >= 1 {
                    *progress = super::read_f32(input)?;
                    *warmup = super::read_f32(input)?;
                }
            }
            (ProductionBlock::Pump(_), ProductionState::Pump { .. }) => {}
            (ProductionBlock::SolidPump(_), ProductionState::SolidPump { .. })
            | (ProductionBlock::Fracker(_), ProductionState::Fracker { .. })
            | (ProductionBlock::Incinerator(_), ProductionState::Incinerator { .. })
            | (ProductionBlock::ItemIncinerator(_), ProductionState::ItemIncinerator)
            | (ProductionBlock::HeatConductor(_), ProductionState::HeatConductor)
            | (ProductionBlock::WallCrafter(_), ProductionState::WallCrafter(_)) => {}
            (ProductionBlock::BeamDrill(_), ProductionState::BeamDrill(state)) => {
                if revision >= 1 {
                    state.time = super::read_f32(input)?;
                    state.warmup = super::read_f32(input)?;
                }
            }
            (
                ProductionBlock::BurstDrill(_),
                ProductionState::BurstDrill {
                    progress, warmup, ..
                },
            ) => {
                if revision >= 1 {
                    *progress = super::read_f32(input)?;
                    *warmup = super::read_f32(input)?;
                }
            }
            (
                ProductionBlock::Separator(_),
                ProductionState::Separator {
                    progress,
                    warmup,
                    seed,
                    ..
                },
            ) => {
                *progress = super::read_f32(input)?;
                *warmup = super::read_f32(input)?;
                if revision == 1 {
                    let mut bytes = [0; 4];
                    input.read_exact(&mut bytes)?;
                    *seed = i32::from_be_bytes(bytes);
                }
            }
            _ => unreachable!("production state belongs to its registered block type"),
        }
        Ok(())
    }

    pub fn write_state<W: std::io::Write>(
        &self,
        id: EntityId,
        block: &ContentRef,
        output: &mut W,
    ) -> std::io::Result<bool> {
        let Some(definition) = self.blocks.get(&block.object_id()) else {
            return Ok(false);
        };
        Self::write_subclass_state(
            &definition.borrow(),
            &self.states[&id],
            self.heat_states.get(&id),
            output,
        )?;
        Ok(true)
    }
    fn write_subclass_state<W: std::io::Write + ?Sized>(
        definition: &ProductionBlock,
        state: &ProductionState,
        heat: Option<&crate::world::blocks::heat::runtime::HeatState>,
        output: &mut W,
    ) -> std::io::Result<()> {
        match (definition, state) {
            (
                definition,
                ProductionState::Crafter {
                    progress, warmup, ..
                },
            ) => {
                let block = definition.crafter().unwrap();
                output.write_all(&progress.to_be_bytes())?;
                output.write_all(&warmup.to_be_bytes())?;
                if block.legacy_read_warmup {
                    output.write_all(&0.0_f32.to_be_bytes())?;
                }
                if matches!(definition, ProductionBlock::HeatProducer(_)) {
                    output.write_all(&heat.unwrap().heat.to_be_bytes())?;
                }
            }
            (
                ProductionBlock::Drill(_),
                ProductionState::Drill {
                    progress, warmup, ..
                },
            ) => {
                output.write_all(&progress.to_be_bytes())?;
                output.write_all(&warmup.to_be_bytes())?;
            }
            (ProductionBlock::Pump(_), ProductionState::Pump { .. }) => {}
            (ProductionBlock::SolidPump(_), ProductionState::SolidPump { .. })
            | (ProductionBlock::Fracker(_), ProductionState::Fracker { .. })
            | (ProductionBlock::Incinerator(_), ProductionState::Incinerator { .. })
            | (ProductionBlock::ItemIncinerator(_), ProductionState::ItemIncinerator)
            | (ProductionBlock::HeatConductor(_), ProductionState::HeatConductor)
            | (ProductionBlock::WallCrafter(_), ProductionState::WallCrafter(_)) => {}
            (ProductionBlock::BeamDrill(_), ProductionState::BeamDrill(state)) => {
                output.write_all(&state.time.to_be_bytes())?;
                output.write_all(&state.warmup.to_be_bytes())?;
            }
            (
                ProductionBlock::BurstDrill(_),
                ProductionState::BurstDrill {
                    progress, warmup, ..
                },
            ) => {
                output.write_all(&progress.to_be_bytes())?;
                output.write_all(&warmup.to_be_bytes())?;
            }
            (
                ProductionBlock::Separator(_),
                ProductionState::Separator {
                    progress,
                    warmup,
                    seed,
                    ..
                },
            ) => {
                output.write_all(&progress.to_be_bytes())?;
                output.write_all(&warmup.to_be_bytes())?;
                output.write_all(&seed.to_be_bytes())?;
            }
            _ => unreachable!("production state belongs to its registered block type"),
        }
        Ok(())
    }

    pub fn begin_update(world: &mut World) {
        world.production.update_id = world.production.update_id.wrapping_add(1);
    }

    pub fn update_world(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        delta: f32,
    ) -> io::Result<()> {
        Self::begin_update(world);
        let ids: Vec<_> = world
            .buildings
            .iter()
            .filter(|(_, build)| {
                !build.sleeping
                    && world
                        .production
                        .blocks
                        .contains_key(&build.block.object_id())
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            Self::update_one(world, combat, access, frame, id, delta)?;
        }
        Ok(())
    }
    pub fn update_one(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        id: EntityId,
        delta: f32,
    ) -> io::Result<()> {
        if world.buildings[&id].sleeping {
            return Ok(());
        }
        let base = world.buildings.remove(&id).unwrap();
        let previous = world.production.states.remove(&id).unwrap();
        let (base, state, result) =
            Self::update_owned(world, combat, access, frame, base, previous, delta, None);
        world.buildings.insert(id, base);
        world.production.states.insert(id, state);
        result
    }
    fn update_owned(
        world: &mut World,
        combat: &mut CombatWorld,
        access: &mut UnitCombatAccess<'_>,
        frame: &mut UnitFrameContext<'_, '_>,
        mut base: Building,
        previous: ProductionState,
        delta: f32,
        mut detached_unit: Option<&mut Unit>,
    ) -> (Building, ProductionState, io::Result<()>) {
        if base.sleeping {
            return (base, previous, Ok(()));
        }
        let id = base.id;
        base.update_time_scale(delta);
        let content = base.block.clone();
        let definition = world.production.blocks[&content.object_id()].clone();
        if !base.enabled && world.resolve_block(&content).no_update_disabled {
            let mut consumption = ConsumptionState::base(&base);
            consumption.cheating = frame.state.rules.teams.get(base.team).cheat;
            base.update_consumption(
                world.resolve_block(&content),
                delta,
                consumption,
                ConsumerContext {
                    items: &world.items,
                    liquids: &world.liquids,
                },
            );
            return (base, previous, Ok(()));
        }
        let previous = Some(previous);
        let mut result = Ok(());
        let kind = definition.borrow().kind();
        let (base, state) = match kind {
            ProductionKind::Crafter
            | ProductionKind::AttributeCrafter
            | ProductionKind::HeatCrafter
            | ProductionKind::HeatProducer => {
                let config = definition.borrow();
                let block = config.crafter().unwrap();
                let canonical = world.resolve_block(&content);
                let mut build = GenericCrafterBuild::new(base);
                let Some(ProductionState::Crafter {
                    progress,
                    total_progress,
                    warmup,
                    accumulator,
                    attrsum,
                }) = previous
                else {
                    unreachable!()
                };
                build.progress = progress;
                build.total_progress = total_progress;
                build.warmup = warmup;
                build.output_accumulator = accumulator;
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                let mut modifiers = CrafterModifiers::default();
                match &*config {
                    ProductionBlock::AttributeCrafter(attribute) => {
                        let env = frame.state.env_attrs.get(attribute.attribute);
                        let efficiency = attribute.base_efficiency
                            + crate::arc::math::Mathf::min(
                                attribute.max_boost,
                                attribute.boost_scale * attrsum,
                            )
                            + env;
                        modifiers.progress_multiplier = efficiency;
                        if attribute.output_scale > 0.0 {
                            modifiers.output_multiplier = attribute.base_efficiency
                                + crate::arc::math::Mathf::min(
                                    attribute.max_boost,
                                    attribute.output_scale * attrsum,
                                )
                                + env;
                        }
                        if attribute.scale_liquid_consumption {
                            consumption.efficiency_scale = efficiency;
                        }
                    }
                    ProductionBlock::HeatCrafter(heat) => {
                        let current = world.production.heat_states[&id].heat;
                        consumption.efficiency_scale = ((current / heat.heat_requirement)
                            .clamp(0.0, 1.0)
                            + (current - heat.heat_requirement).max(0.0) / heat.heat_requirement
                                * heat.overheat_scale)
                            .min(heat.max_efficiency);
                    }
                    _ => {}
                }
                consumption.should_consume = build.should_consume(block, canonical, modifiers);
                if let ProductionBlock::HeatCrafter(heat) = &*config {
                    consumption.should_consume &= heat.heat_requirement <= 0.0
                        || world.production.heat_states[&id].heat > 0.0;
                }
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                drop(config);
                if matches!(kind, ProductionKind::HeatCrafter) {
                    let (amount, side_heat, _) =
                        crate::world::blocks::heat::runtime::calculate_heat(
                            world,
                            access,
                            &build.base,
                            false,
                            detached_unit.as_deref_mut(),
                        );
                    let state = world.production.heat_states.get_mut(&id).unwrap();
                    state.heat = amount;
                    state.side_heat = side_heat;
                    let heat_requirement = match &*definition.borrow() {
                        ProductionBlock::HeatCrafter(heat) => heat.heat_requirement,
                        _ => unreachable!(),
                    };
                    modifiers.warmup_target = (amount / heat_requirement).clamp(0.0, 1.0);
                }
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, modifiers, &mut context);
                if result.is_ok() && matches!(kind, ProductionKind::HeatProducer) {
                    let config = definition.borrow();
                    let ProductionBlock::HeatProducer(heat) = &*config else {
                        unreachable!()
                    };
                    let state = world.production.heat_states.get_mut(&id).unwrap();
                    state.heat = super::approach(
                        state.heat,
                        heat.heat_output * build.base.efficiency,
                        heat.warmup_rate * build.base.delta(delta),
                    );
                }
                let GenericCrafterBuild {
                    base,
                    progress,
                    total_progress,
                    warmup,
                    output_accumulator,
                } = build;
                (
                    base.into_building(),
                    ProductionState::Crafter {
                        progress,
                        total_progress,
                        warmup,
                        accumulator: output_accumulator,
                        attrsum,
                    },
                )
            }
            ProductionKind::Drill => {
                let canonical = world.resolve_block(&content);
                let mut build = DrillBuild::new(base);
                if let Some(ProductionState::Drill {
                    progress,
                    warmup,
                    time_drilled,
                    last_drill_speed,
                    dominant_item,
                    dominant_items,
                }) = previous
                {
                    build.progress = progress;
                    build.warmup = warmup;
                    build.time_drilled = time_drilled;
                    build.last_drill_speed = last_drill_speed;
                    build.dominant_item = dominant_item;
                    build.dominant_items = dominant_items;
                }
                // The selected Item is cached by onProximityUpdate, but its
                // hardness is a live content field read by getDrillTime.
                if let Some(item) = build.dominant_item {
                    build.dominant_hardness = world.items[item as usize].hardness;
                }
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                consumption.should_consume = build.should_consume(canonical);
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let optional_efficiency = build.base.optional_efficiency;
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, optional_efficiency, &mut context);
                let DrillBuild {
                    base,
                    progress,
                    warmup,
                    time_drilled,
                    last_drill_speed,
                    dominant_item,
                    dominant_items,
                    ..
                } = build;
                (
                    base.into_building(),
                    ProductionState::Drill {
                        progress,
                        warmup,
                        time_drilled,
                        last_drill_speed,
                        dominant_item,
                        dominant_items,
                    },
                )
            }
            ProductionKind::Pump => {
                let canonical = world.resolve_block(&content);
                let mut build = PumpBuild::new(base);
                if let Some(ProductionState::Pump {
                    warmup,
                    total_progress,
                    cons_timer,
                    amount,
                    liquid_drop,
                }) = previous
                {
                    build.warmup = warmup;
                    build.total_progress = total_progress;
                    build.cons_timer = cons_timer;
                    build.amount = amount;
                    build.liquid_drop = liquid_drop;
                }
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                consumption.should_consume = build.should_consume(canonical);
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, &mut context);
                let PumpBuild {
                    base,
                    warmup,
                    total_progress,
                    cons_timer,
                    amount,
                    liquid_drop,
                } = build;
                (
                    base.into_building(),
                    ProductionState::Pump {
                        warmup,
                        total_progress,
                        cons_timer,
                        amount,
                        liquid_drop,
                    },
                )
            }
            ProductionKind::Separator => {
                let config = definition.borrow();
                let ProductionBlock::Separator(block) = &*config else {
                    unreachable!()
                };
                let canonical = world.resolve_block(&content);
                let tile = base.tile;
                let mut build = SeparatorBuild::new(base, tile);
                if let Some(ProductionState::Separator {
                    progress,
                    total_progress,
                    warmup,
                    seed,
                }) = previous
                {
                    build.progress = progress;
                    build.total_progress = total_progress;
                    build.warmup = warmup;
                    build.seed = seed;
                }
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                consumption.should_consume = build.should_consume(block, canonical);
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                drop(config);
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, &mut context);
                let SeparatorBuild {
                    base,
                    progress,
                    total_progress,
                    warmup,
                    seed,
                } = build;
                (
                    base.into_building(),
                    ProductionState::Separator {
                        progress,
                        total_progress,
                        warmup,
                        seed,
                    },
                )
            }
            ProductionKind::SolidPump | ProductionKind::Fracker => {
                let config = definition.borrow();
                let canonical = world.resolve_block(&content);
                let block = match &*config {
                    ProductionBlock::SolidPump(pump) => pump,
                    ProductionBlock::Fracker(fracker) => &fracker.pump,
                    _ => unreachable!(),
                };
                let mut build = SolidPumpBuild::new(base);
                let mut accumulator = 0.0;
                match previous {
                    Some(ProductionState::SolidPump {
                        warmup,
                        pump_time,
                        boost,
                        valid_tiles,
                        last_pump,
                        liquid_drop,
                    }) => {
                        build.warmup = warmup;
                        build.pump_time = pump_time;
                        build.boost = boost;
                        build.valid_tiles = valid_tiles;
                        build.last_pump = last_pump;
                        build.pump.liquid_drop = liquid_drop;
                    }
                    Some(ProductionState::Fracker {
                        warmup,
                        pump_time,
                        boost,
                        valid_tiles,
                        last_pump,
                        accumulator: stored,
                        liquid_drop,
                    }) => {
                        build.warmup = warmup;
                        build.pump_time = pump_time;
                        build.boost = boost;
                        build.valid_tiles = valid_tiles;
                        build.last_pump = last_pump;
                        accumulator = stored;
                        build.pump.liquid_drop = liquid_drop;
                    }
                    _ => unreachable!(),
                }
                let mut consumption = ConsumptionState::base(&build.pump.base);
                consumption.cheating = frame.state.rules.teams.get(build.pump.base.team).cheat;
                consumption.should_consume = build.should_consume(block, canonical);
                build.pump.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                drop(config);
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                if matches!(kind, ProductionKind::Fracker) {
                    let mut fracker_build = FrackerBuild {
                        pump: build,
                        accumulator,
                    };
                    result = fracker_build.update_tile(&definition, delta, &mut context);
                    build = fracker_build.pump;
                    accumulator = fracker_build.accumulator;
                } else {
                    result = build.update_tile(&definition, delta, &mut context);
                }
                let SolidPumpBuild {
                    pump,
                    warmup,
                    pump_time,
                    boost,
                    valid_tiles,
                    last_pump,
                    ..
                } = build;
                let state = if matches!(kind, ProductionKind::Fracker) {
                    ProductionState::Fracker {
                        warmup,
                        pump_time,
                        boost,
                        valid_tiles,
                        last_pump,
                        accumulator,
                        liquid_drop: pump.liquid_drop,
                    }
                } else {
                    ProductionState::SolidPump {
                        warmup,
                        pump_time,
                        boost,
                        valid_tiles,
                        last_pump,
                        liquid_drop: pump.liquid_drop,
                    }
                };
                (pump.base.into_building(), state)
            }
            ProductionKind::Incinerator => {
                let canonical = world.resolve_block(&content);
                let mut consumption = ConsumptionState::base(&base);
                consumption.cheating = frame.state.rules.teams.get(base.team).cheat;
                base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let heat = match previous {
                    Some(ProductionState::Incinerator { heat }) => heat,
                    _ => 0.0,
                };
                let heat = super::approach(heat, base.efficiency, 0.04 * delta);
                (base, ProductionState::Incinerator { heat })
            }
            ProductionKind::ItemIncinerator => {
                let canonical = world.resolve_block(&content);
                let mut consumption = ConsumptionState::base(&base);
                consumption.cheating = frame.state.rules.teams.get(base.team).cheat;
                base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                (base, ProductionState::ItemIncinerator)
            }
            ProductionKind::HeatConductor => {
                let mut consumption = ConsumptionState::base(&base);
                consumption.cheating = frame.state.rules.teams.get(base.team).cheat;
                base.update_consumption(
                    world.resolve_block(&content),
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                crate::world::blocks::heat::runtime::update_conductor_ref(
                    world,
                    access,
                    &base.reference,
                    detached_unit.as_deref_mut(),
                    Some(&base),
                );
                (base, ProductionState::HeatConductor)
            }
            ProductionKind::BeamDrill => {
                let config = definition.borrow();
                let ProductionBlock::BeamDrill(block) = &*config else {
                    unreachable!()
                };
                let canonical = world.resolve_block(&content);
                let mut build = BeamDrillBuild::new(base);
                if let Some(ProductionState::BeamDrill(state)) = previous {
                    build.state = state;
                }
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                consumption.should_consume = build.should_consume(canonical);
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                // BeamDrill.updateFacing runs in updateTile, after consumption
                // has used the previous facingAmount. Only proximity changes
                // or uninitialized lasers move the individual beam origins.
                let facing = if build.state.facing.lasers.is_empty() {
                    block.scan(
                        canonical,
                        world,
                        build.base.tile_x(),
                        build.base.tile_y(),
                        build.base.rotation,
                    )
                } else {
                    block.scan_lasers(world, &build.state.facing.lasers, build.base.rotation)
                };
                drop(config);
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, facing, &mut context);
                (
                    build.base.into_building(),
                    ProductionState::BeamDrill(build.state),
                )
            }
            ProductionKind::BurstDrill => {
                let canonical = world.resolve_block(&content);
                let mut build = BurstDrillBuild::new(DrillBuild::new(base));
                if let Some(ProductionState::BurstDrill {
                    progress,
                    warmup,
                    time_drilled,
                    last_drill_speed,
                    dominant_item,
                    dominant_items,
                    smooth_progress,
                    invert_time,
                }) = previous
                {
                    build.drill.progress = progress;
                    build.drill.warmup = warmup;
                    build.drill.time_drilled = time_drilled;
                    build.drill.last_drill_speed = last_drill_speed;
                    build.drill.dominant_item = dominant_item;
                    build.drill.dominant_items = dominant_items;
                    build.smooth_progress = smooth_progress;
                    build.invert_time = invert_time;
                }
                let mut consumption = ConsumptionState::base(&build.drill.base);
                consumption.cheating = frame.state.rules.teams.get(build.drill.base.team).cheat;
                consumption.should_consume = build.should_consume(canonical);
                build.drill.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, &mut context);
                let state = ProductionState::BurstDrill {
                    progress: build.drill.progress,
                    warmup: build.drill.warmup,
                    time_drilled: build.drill.time_drilled,
                    last_drill_speed: build.drill.last_drill_speed,
                    dominant_item: build.drill.dominant_item,
                    dominant_items: build.drill.dominant_items,
                    smooth_progress: build.smooth_progress,
                    invert_time: build.invert_time,
                };
                (build.drill.base.into_building(), state)
            }
            ProductionKind::WallCrafter => {
                let config = definition.borrow();
                let ProductionBlock::WallCrafter(block) = &*config else {
                    unreachable!()
                };
                let canonical = world.resolve_block(&content);
                let facing = block.scan(
                    canonical,
                    world,
                    base.tile_x(),
                    base.tile_y(),
                    base.rotation,
                );
                let mut build = WallCrafterBuild::new(base);
                if let Some(ProductionState::WallCrafter(state)) = previous {
                    build.state = state;
                }
                let mut consumption = ConsumptionState::base(&build.base);
                consumption.cheating = frame.state.rules.teams.get(build.base.team).cheat;
                consumption.should_consume = build.should_consume(block, canonical);
                build.base.update_consumption(
                    canonical,
                    delta,
                    consumption,
                    ConsumerContext {
                        items: &world.items,
                        liquids: &world.liquids,
                    },
                );
                let item_valid = block.item_consumer.as_ref().is_some_and(|consumer| {
                    consumer.efficiency(
                        &build.base,
                        delta,
                        consumption,
                        ConsumerContext {
                            items: &world.items,
                            liquids: &world.liquids,
                        },
                    ) > 0.0
                });
                drop(config);
                let mut context = WorldProductionContext::new(
                    world,
                    combat,
                    access,
                    frame,
                    detached_unit.as_deref_mut(),
                );
                result = build.update_tile(&definition, delta, facing, item_valid, &mut context);
                (
                    build.base.into_building(),
                    ProductionState::WallCrafter(build.state),
                )
            }
        };
        (base, state, result)
    }
}

pub(super) fn linked_tiles_as<'a>(
    world: &'a World,
    center: &'a Tile,
    block: &Block,
) -> Vec<&'a Tile> {
    if !block.is_multiblock() {
        return vec![center];
    }
    let mut result = Vec::new();
    for dx in 0..block.size {
        for dy in 0..block.size {
            if let Some(tile) = world.tile(
                center.x as i32 + block.size_offset + dx,
                center.y as i32 + block.size_offset + dy,
            ) {
                result.push(tile);
            }
        }
    }
    result
}
fn attribute_sum(
    world: &World,
    building: &Building,
    block: &crate::world::Block,
    attribute: Option<usize>,
) -> f32 {
    let Some(attribute) = attribute else {
        return 0.0;
    };
    // Block.sumAttribute first resolves the central world tile. A carried
    // building's empty tile must not sample an overlapping edge footprint.
    let Some(center) = world.tile(building.tile_x(), building.tile_y()) else {
        return 0.0;
    };
    let value = |tile: &crate::world::Tile| {
        let floor = &world.floor(&tile.floor).unwrap();
        if !block.floating && !block.placeable_liquid && floor.is_deep() {
            0.0
        } else {
            world.resolve_block(&tile.floor).attributes.get(attribute)
        }
    };
    if !block.is_multiblock() {
        return value(center);
    }
    let mut sum = 0.0;
    for dx in 0..block.size {
        for dy in 0..block.size {
            if let Some(tile) = world.tile(
                center.x as i32 + block.size_offset + dx,
                center.y as i32 + block.size_offset + dy,
            ) {
                sum += value(tile);
            }
        }
    }
    sum
}

struct WorldProductionContext<'a, 'units, 'frame, 'services> {
    world: &'a mut World,
    combat: &'a mut CombatWorld,
    access: &'a mut UnitCombatAccess<'units>,
    frame: &'a mut UnitFrameContext<'frame, 'services>,
    detached_unit: Option<&'a mut Unit>,
}
impl<'a, 'units, 'frame, 'services> WorldProductionContext<'a, 'units, 'frame, 'services> {
    fn new(
        world: &'a mut World,
        combat: &'a mut CombatWorld,
        access: &'a mut UnitCombatAccess<'units>,
        frame: &'a mut UnitFrameContext<'frame, 'services>,
        detached_unit: Option<&'a mut Unit>,
    ) -> Self {
        Self {
            world,
            combat,
            access,
            frame,
            detached_unit,
        }
    }
    fn transfer(&mut self) -> ProductionTransferContext<'_, 'units, 'frame, 'services> {
        ProductionTransferContext {
            world: self.world,
            combat: self.combat,
            access: self.access,
            frame: self.frame,
            detached_unit: self.detached_unit.as_deref_mut(),
        }
    }
}
impl ProductionContext for WorldProductionContext<'_, '_, '_, '_> {
    fn block(&self, content: &ContentRef) -> &Block {
        self.world.resolve_block(content)
    }
    fn wall_drop(&self, tile: &crate::world::TileRef) -> Option<ContentId> {
        super::beam_drill::wall_drop(self.world, self.world.resolve_tile(tile))
    }
    fn environment_attribute(&self, attribute: usize) -> f32 {
        self.frame.state.env_attrs.get(attribute)
    }

    fn wall_drill_effect(
        &mut self,
        building: &Building,
        tile: &crate::world::TileRef,
        x: f32,
        y: f32,
        spread: f32,
    ) {
        let x = x + self.world.rng.range(spread);
        let y = y + self.world.rng.range(spread);
        let effect_name = self
            .world
            .production
            .effect_name(&building.block, ProductionEffect::Update)
            .to_owned();
        let color = self
            .world
            .resolve_block(&self.world.resolve_tile(tile).block)
            .map_color;
        self.frame
            .emit_plain_effect(&self.world.timers, &effect_name, x, y, 0.0, color);
    }
    fn timer(&mut self, building: &mut Building, index: usize, interval: f32) -> bool {
        building.timer(index, interval, self.world.time)
    }
    fn burst_drill_effect(
        &mut self,
        building: &Building,
        shake: f32,
        pitch_range: f32,
        volume: f32,
        spread: f32,
        item: ContentId,
    ) {
        let pitch = 1.0 + self.world.rng.range(pitch_range);
        let effect_x = building.x + self.world.rng.range(spread);
        let effect_y = building.y + self.world.rng.range(spread);
        let effect_name = self
            .world
            .production
            .effect_name(&building.block, ProductionEffect::Drill)
            .to_owned();
        let sound_name = {
            let definition = self.world.production.blocks[&building.block.object_id()].borrow();
            let ProductionBlock::BurstDrill(block) = &*definition else {
                unreachable!()
            };
            block.drill_sound.clone()
        };
        self.world
            .production
            .events
            .push(ProductionEvent::BurstDrill {
                building: building.id,
                sound_name,
                x: building.x,
                y: building.y,
                shake,
                pitch,
                volume,
            });
        self.frame.emit_plain_effect(
            &self.world.timers,
            &effect_name,
            effect_x,
            effect_y,
            0.0,
            self.world.items[item as usize].color,
        );
    }
    fn produced(
        &mut self,
        building: &mut Building,
        item: ContentId,
        amount: i32,
    ) -> io::Result<()> {
        self.transfer().produced(building, item, amount)
    }
    fn consume(&mut self, building: &mut Building) {
        building.consume(
            self.world.resolve_block(&building.block),
            ConsumerContext {
                items: &self.world.items,
                liquids: &self.world.liquids,
            },
        );
    }
    fn offload(&mut self, lease: &mut BuildingLease, item: ContentId) -> io::Result<()> {
        self.transfer().offload(lease, item)
    }
    fn dump(&mut self, lease: &mut BuildingLease, item: Option<ContentId>) -> io::Result<bool> {
        self.transfer().dump(lease, item)
    }
    fn dump_liquid(
        &mut self,
        lease: &mut BuildingLease,
        liquid: ContentId,
        scaling: f32,
        direction: i32,
    ) -> io::Result<()> {
        self.transfer()
            .dump_liquid(lease, liquid, scaling, direction)
    }
    fn dump_timer(&mut self, building: &Building, interval: f32) -> bool {
        let last = self
            .world
            .production
            .dump_timers
            .entry(building.id)
            .or_insert(0.0);
        if self.world.time - *last >= interval || self.world.time < *last {
            *last = self.world.time;
            true
        } else {
            false
        }
    }
    fn was_visible(&self, building: &Building) -> bool {
        building.was_visible
    }
    fn chance_delta(&mut self, chance: f64, delta: f32) -> bool {
        (self.world.rng.next_float() as f64) < chance * delta as f64
    }
    fn chance(&mut self, chance: f64) -> bool {
        chance >= 1.0 || (self.world.rng.next_float() as f64) < chance
    }
    fn effect(
        &mut self,
        building: &Building,
        effect: ProductionEffect,
        spread: f32,
        item: Option<ContentId>,
    ) {
        let (x, y) = if matches!(
            effect,
            ProductionEffect::Craft | ProductionEffect::Incinerate
        ) {
            (building.x, building.y)
        } else {
            (
                building.x + self.world.rng.range(spread),
                building.y + self.world.rng.range(spread),
            )
        };
        let effect_name = self
            .world
            .production
            .effect_name(&building.block, effect)
            .to_owned();
        let color = item.map_or(crate::arc::graphics::Color::WHITE, |id| {
            self.world.items[id as usize].color
        });
        self.frame
            .emit_plain_effect(&self.world.timers, &effect_name, x, y, 0.0, color);
    }
}

fn initial_state(definition: &ProductionBlock) -> ProductionState {
    match definition {
        ProductionBlock::Crafter(_)
        | ProductionBlock::AttributeCrafter(_)
        | ProductionBlock::HeatCrafter(_)
        | ProductionBlock::HeatProducer(_) => ProductionState::Crafter {
            progress: 0.0,
            total_progress: 0.0,
            warmup: 0.0,
            accumulator: Vec::new(),
            attrsum: 0.0,
        },
        ProductionBlock::Drill(_) => ProductionState::Drill {
            progress: 0.0,
            warmup: 0.0,
            time_drilled: 0.0,
            last_drill_speed: 0.0,
            dominant_item: None,
            dominant_items: 0,
        },
        ProductionBlock::Pump(_) => ProductionState::Pump {
            warmup: 0.0,
            total_progress: 0.0,
            cons_timer: 0.0,
            amount: 0.0,
            liquid_drop: None,
        },
        ProductionBlock::Separator(_) => ProductionState::Separator {
            progress: 0.0,
            total_progress: 0.0,
            warmup: 0.0,
            seed: 0,
        },
        ProductionBlock::SolidPump(_) => ProductionState::SolidPump {
            warmup: 0.0,
            pump_time: 0.0,
            boost: 0.0,
            valid_tiles: 0.0,
            last_pump: 0.0,
            liquid_drop: None,
        },
        ProductionBlock::Fracker(_) => ProductionState::Fracker {
            warmup: 0.0,
            pump_time: 0.0,
            boost: 0.0,
            valid_tiles: 0.0,
            last_pump: 0.0,
            accumulator: 0.0,
            liquid_drop: None,
        },
        ProductionBlock::Incinerator(_) => ProductionState::Incinerator { heat: 0.0 },
        ProductionBlock::ItemIncinerator(_) => ProductionState::ItemIncinerator,
        ProductionBlock::HeatConductor(_) => ProductionState::HeatConductor,
        ProductionBlock::BeamDrill(_) => ProductionState::BeamDrill(BeamDrillState::default()),
        ProductionBlock::BurstDrill(_) => ProductionState::BurstDrill {
            progress: 0.0,
            warmup: 0.0,
            time_drilled: 0.0,
            last_drill_speed: 0.0,
            dominant_item: None,
            dominant_items: 0,
            smooth_progress: 0.0,
            invert_time: 0.0,
        },
        ProductionBlock::WallCrafter(_) => {
            ProductionState::WallCrafter(WallCrafterState::default())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        arc::graphics::Color,
        entities::UnitWorld,
        type_::Item,
        world::{
            BlockClass, BlockStore,
            blocks::environment::{EnvironmentBlock, Floor},
            meta::BlockStatus,
        },
    };

    fn refresh(world: &mut World) {
        let mut units = UnitWorld::new(
            world.sync_entities.clone(),
            world.draw_entities.clone(),
            std::array::from_fn(|_| Default::default()),
            0,
        );
        let reference = world.buildings[&1].object_ref();
        ProductionRuntime::proximity_updated_ref_detached(
            world,
            &reference,
            &mut UnitCombatAccess::new(&mut units),
            None,
        );
    }

    fn install(world: &mut World, block: &ContentRef, config: ProductionBlock) {
        world
            .production
            .blocks
            .insert(block.object_id(), Definition::new(block.clone(), config));
        let base = world.resolve_block(block);
        let mut build = Building::new(base, 1, (world.item_count, world.liquid_count), 1);
        build.set_id(1);
        build.set_tile(world.raw_tile(0, 0), base, 0);
        build.efficiency = 1.0;
        let tile = world.tiles.getn_mut(0, 0);
        tile.block = block.clone();
        tile.build = Some(build.object_ref());
        world.buildings.insert(1, build);
        world.production.install_new_state(1, block);
        refresh(world);
    }

    #[test]
    fn drill_keeps_floor_ore_until_proximity_refresh() {
        let mut blocks = BlockStore::new();
        let mut air = Block::new(0, "air");
        air.item_drop = Some(1);
        blocks.declare(air, BlockClass::AirBlock);
        let mut floor = Block::new(1, "floor");
        floor.item_drop = Some(0);
        let floor = blocks.declare(floor, BlockClass::Floor);
        let mut base = Block::new(2, "drill");
        let drill = Drill::new(&mut base);
        let block = blocks.declare(base, BlockClass::Drill);
        let mut world = World::new(blocks, 2, 0);
        world.items = vec![
            Item::new(0, "sand", Color::WHITE),
            Item::new(1, "copper", Color::WHITE),
        ];
        world.resize(1, 1).getn_mut(0, 0).floor = floor.clone();
        install(&mut world, &block, ProductionBlock::Drill(drill));
        assert!(matches!(
            world.production.states[&1],
            ProductionState::Drill {
                dominant_item: Some(0),
                dominant_items: 1,
                ..
            }
        ));
        world.blocks.resolve_mut(&floor).item_drop = None;
        let status = |world: &World| {
            ProductionRuntime::building_status(
                world,
                &world.buildings[&1],
                0.0,
                &Attributes::default(),
            )
        };
        assert_eq!(status(&world), Some(BlockStatus::Active));
        refresh(&mut world);
        assert_eq!(status(&world), Some(BlockStatus::NoOutput));
    }

    #[test]
    fn pump_caches_linked_floor_multipliers_and_pickup_only_clears_amount() {
        let mut blocks = BlockStore::new();
        let air = blocks.declare(Block::new(0, "air"), BlockClass::AirBlock);
        let mut floor = Block::new(1, "water");
        let mut water = Floor::new(&mut floor, &air);
        water.liquid_drop = Some(0);
        water.liquid_multiplier = 0.75;
        let floor = blocks.declare(floor, BlockClass::Floor);
        let mut base = Block::new(2, "pump");
        base.size = 2;
        let pump = Pump::new(&mut base);
        let block = blocks.declare(base, BlockClass::Pump);
        let mut world = World::new(blocks, 0, 1);
        world.environment.definitions.insert(
            floor.object_id(),
            Definition::new(floor.clone(), EnvironmentBlock::Floor(water)),
        );
        for tile in &mut world.resize(2, 2).array {
            tile.floor = floor.clone();
        }
        install(&mut world, &block, ProductionBlock::Pump(pump));
        assert!(matches!(
            world.production.states[&1],
            ProductionState::Pump {
                liquid_drop: Some(0),
                amount: 3.0,
                ..
            }
        ));
        let payload = world.production.take_payload_state(1, &block).unwrap();
        assert!(matches!(
            payload.state,
            ProductionState::Pump {
                liquid_drop: Some(0),
                amount: 0.0,
                ..
            }
        ));
    }
}
