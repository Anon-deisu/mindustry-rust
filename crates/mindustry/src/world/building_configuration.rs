// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/input/InputHandler.java (local tileConfig dispatch)
use crate::{
    ContentId, EntityId,
    arc::math::geom::Point2,
    core::World,
    ctype::{ContentRef, ContentType},
    game::Rules,
    io::type_io::Object,
    world::{
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::runtime::LogicRuntime,
            payloads::{
                PayloadContent,
                runtime::{PayloadDefinition, PayloadState},
            },
            power::PowerNode,
            units::{CargoDefinition, CargoState},
        },
        meta::VisibilityContext,
    },
};
use crate::{
    core::runtime_context::UnitFrameContext,
    entities::{CombatWorld, UnitCombatAccess, UnitWorld, unit_ref::UnitRef},
    world::{
        Building, BuildingRef, Definition,
        building_ref::{BuildingRefTarget, with_building_ref_detached},
    },
};
use std::io;

/// Live context used by content-dependent handlers such as Constructor.canProduce.
pub struct BuildingConfigurationContext<'a> {
    pub rules: &'a Rules,
    pub unit_types:
        &'a std::collections::BTreeMap<ContentId, std::sync::Arc<crate::type_::UnitType>>,
    pub visibility: &'a VisibilityContext,
    pub advanced_launch_pad_unlocked: bool,
    pub planet: Option<ContentId>,
    pub sun_id: ContentId,
}

impl World {
    /// Applies the local Building.configured(null, value) branch of configureAny.
    /// Network authorization and ConfigEvent delivery belong to the caller.
    pub fn configure_any(
        &mut self,
        id: EntityId,
        value: &Object,
        units: &UnitWorld,
        context: &BuildingConfigurationContext<'_>,
    ) -> Result<(), String> {
        if let Object::Building(source) = value {
            let config = configuration_for_reference(self, units, source)
                .map_err(|error| error.to_string())?;
            if !matches!(config, Object::Null | Object::Building(_)) {
                return self.configure_any(id, &config, units, context);
            }
            return Ok(());
        }

        let building = &self.buildings[&id];
        let (block, position) = (building.block.clone(), building.tile);
        if definition_matches(
            self.logistics.definitions.get(&block.object_id()),
            |definition| matches!(definition, LogisticsBlock::LiquidSource(_)),
        ) {
            let source = match value {
                Object::Null => Some(None),
                Object::Content(ContentType::Liquid, id) => {
                    Some((!self.liquids[*id as usize].removed).then_some(*id))
                }
                _ => None,
            };
            if let Some(source) = source {
                let LogisticsState::LiquidSource(state) =
                    self.logistics.states.get_mut(&position).unwrap()
                else {
                    unreachable!()
                };
                state.source = source;
                return Ok(());
            }
        }
        if definition_matches(
            self.cargo.definitions.get(&block.object_id()),
            |definition| matches!(definition, CargoDefinition::UnloadPoint(_)),
        ) {
            let item = match value {
                Object::Null => Some(None),
                Object::Content(ContentType::Item, item) => Some(Some(*item)),
                _ => None,
            };
            if let Some(item) = item {
                self.cargo.configure_ref(&building.object_ref(), item);
                return Ok(());
            }
        }
        if let Some(definition) = self.payloads.definitions.get(&block.object_id()).cloned() {
            let definition = definition.borrow();
            if let PayloadDefinition::Units(definition) = &*definition {
                let PayloadState::Units(state) = self.payloads.states.get_mut(&id).unwrap() else {
                    unreachable!("unit block owns its unit production state");
                };
                if definition.configure(
                    self.blocks.resolve(&block),
                    state,
                    value,
                    context.unit_types,
                ) {
                    return Ok(());
                }
            }
        }

        if definition_matches(
            self.logistics.definitions.get(&block.object_id()),
            |definition| {
                matches!(
                    definition,
                    LogisticsBlock::Sorter(_)
                        | LogisticsBlock::DuctRouter(_)
                        | LogisticsBlock::StackRouter(_)
                        | LogisticsBlock::Unloader(_)
                        | LogisticsBlock::DirectionalUnloader(_)
                )
            },
        ) {
            let item = match value {
                Object::Null => Some(None),
                Object::Content(ContentType::Item, item) => Some(Some(*item)),
                _ => None,
            };
            if let Some(item) = item {
                if !self.configure_sorter(position, item) {
                    return Err(unavailable(self, &block, "item configuration state"));
                }
                return Ok(());
            }
        }
        if definition_matches(
            self.logistics.definitions.get(&block.object_id()),
            |definition| {
                matches!(
                    definition,
                    LogisticsBlock::ItemBridge(_)
                        | LogisticsBlock::BufferedItemBridge(_)
                        | LogisticsBlock::LiquidBridge(_)
                )
            },
        ) {
            let applied = match value {
                Object::Integer(link) => Some(self.configure_item_bridge(position, *link)),
                Object::Point2(offset) => {
                    Some(self.configure_item_bridge_offset(position, [offset.x, offset.y]))
                }
                _ => None,
            };
            if let Some(applied) = applied {
                if !applied {
                    return Err(unavailable(self, &block, "bridge configuration state"));
                }
                return Ok(());
            }
        }
        if PowerNode::definition(self, position).is_some() {
            match value {
                Object::Integer(target) => {
                    // false means the source handler rejected an invalid link,
                    // not that the handler is unavailable.
                    self.configure_power_link(position, *target);
                    return Ok(());
                }
                Object::Point2Array(offsets) => {
                    let offsets: Vec<_> =
                        offsets.iter().map(|offset| [offset.x, offset.y]).collect();
                    self.configure_power_offsets(position, &offsets);
                    return Ok(());
                }
                _ => {}
            }
        }
        if definition_matches(
            self.payloads.definitions.get(&block.object_id()),
            |definition| matches!(definition, PayloadDefinition::Router(_)),
        ) {
            let sorted = match value {
                Object::Null => Some(None),
                Object::Block(block) => Some(Some(PayloadContent::Block(block.clone()))),
                Object::Content(ContentType::Unit, unit) => Some(Some(PayloadContent::Unit(*unit))),
                _ => None,
            };
            if let Some(sorted) = sorted {
                if !self.configure_payload_router(id, sorted) {
                    return Err(unavailable(
                        self,
                        &block,
                        "payload router configuration state",
                    ));
                }
                return Ok(());
            }
        }
        if definition_matches(
            self.payloads.definitions.get(&block.object_id()),
            |definition| matches!(definition, PayloadDefinition::Constructor(_)),
        ) {
            let recipe = match value {
                Object::Null => Some(None),
                Object::Block(block) => Some(Some(block.clone())),
                _ => None,
            };
            if let Some(recipe) = recipe {
                // Rejected recipes still reset progress before canProduce is
                // evaluated; the provider preserves that source side effect.
                self.configure_payload_constructor(
                    id,
                    recipe,
                    context.rules,
                    Some(context.visibility),
                    context.advanced_launch_pad_unlocked,
                    context.planet,
                    context.sun_id,
                );
                return Ok(());
            }
        }
        if LogicRuntime::configure(id, value, self, context.rules)
            .map_err(|error| error.to_string())?
        {
            return Ok(());
        }

        let subclass = self.resolve_block(&block).subclass.as_deref();
        if registered_configuration(subclass, value) {
            return Err(unavailable(
                self,
                &block,
                "registered configuration handler",
            ));
        }
        // Building.configured deliberately ignores types with no registered handler.
        Ok(())
    }

    /// Reads the source Building.config() value, including the recursive-copy
    /// behavior used when a Building object is supplied as a configuration.
    pub fn building_configuration(&self, id: EntityId) -> Result<Object, String> {
        let building = &self.buildings[&id];
        let (block, position) = (building.block.clone(), building.tile);
        if definition_matches(
            self.cargo.definitions.get(&block.object_id()),
            |definition| matches!(definition, CargoDefinition::UnloadPoint(_)),
        ) {
            return Ok(cargo_configuration(self, &building.object_ref()));
        }
        if let Some(definition) = self.payloads.definitions.get(&block.object_id()).cloned() {
            let definition = definition.borrow();
            if let PayloadDefinition::Units(definition) = &*definition {
                let PayloadState::Units(state) = &self.payloads.states[&id] else {
                    unreachable!("unit block owns its unit production state");
                };
                return Ok(definition.configuration(state));
            }
        }

        if let Some(state) = self.logistics.states.get(&position) {
            if let LogisticsState::LiquidSource(state) = state {
                return Ok(state
                    .source
                    .map_or(Object::Null, |id| Object::Content(ContentType::Liquid, id)));
            }
            let item = match state {
                LogisticsState::ItemSource(state) => Some(state.output_item),
                LogisticsState::Sorter(state) => Some(state.sort_item),
                LogisticsState::DuctRouter(state) => Some(state.sort_item),
                LogisticsState::StackRouter(state) => Some(state.router.sort_item),
                LogisticsState::Unloader(state) => Some(state.sort_item),
                LogisticsState::DirectionalUnloader(state) => Some(state.unload_item),
                _ => None,
            };
            if let Some(item) = item {
                return Ok(item.map_or(Object::Null, |item| {
                    Object::Content(ContentType::Item, item)
                }));
            }
        }
        if definition_matches(
            self.logistics.definitions.get(&block.object_id()),
            |definition| {
                matches!(
                    definition,
                    LogisticsBlock::ItemBridge(_)
                        | LogisticsBlock::BufferedItemBridge(_)
                        | LogisticsBlock::LiquidBridge(_)
                )
            },
        ) {
            let offset = self
                .item_bridge_offset(position)
                .ok_or_else(|| unavailable(self, &block, "bridge configuration state"))?;
            return Ok(Object::Point2(Point2::new(offset[0], offset[1])));
        }
        if PowerNode::definition(self, position).is_some() {
            return Ok(Object::Point2Array(
                self.power_link_offsets(position)
                    .into_iter()
                    .map(|offset| Point2::new(offset[0], offset[1]))
                    .collect(),
            ));
        }
        if definition_matches(
            self.payloads.definitions.get(&block.object_id()),
            |definition| matches!(definition, PayloadDefinition::Router(_)),
        ) {
            let PayloadState::Router(state) = &self.payloads.states[&id] else {
                unreachable!()
            };
            return Ok(state
                .sorted
                .as_ref()
                .map_or(Object::Null, payload_content_object));
        }
        if definition_matches(
            self.payloads.definitions.get(&block.object_id()),
            |definition| matches!(definition, PayloadDefinition::Constructor(_)),
        ) {
            let PayloadState::Producer(state) = &self.payloads.states[&id] else {
                unreachable!()
            };
            return Ok(state
                .recipe
                .as_ref()
                .map_or(Object::Null, |block| Object::Block(block.clone())));
        }
        if let Some(value) =
            LogicRuntime::configuration(self, id).map_err(|error| error.to_string())?
        {
            return Ok(value);
        }
        if has_configuration(self.resolve_block(&block).subclass.as_deref()) {
            return Err(unavailable(self, &block, "Building.config override"));
        }
        Ok(Object::Null)
    }
}

// Variant checks release the original config borrow before handler callbacks.
fn definition_matches<T>(
    definition: Option<&Definition<T>>,
    predicate: impl FnOnce(&T) -> bool,
) -> bool {
    definition.cloned().is_some_and(|definition| {
        let body = definition.borrow();
        predicate(&body)
    })
}

fn unavailable(world: &World, block: &ContentRef, operation: &str) -> String {
    format!(
        "Unsupported {operation} for block '{}' ({:?})",
        world.resolve_block(block).name,
        world.resolve_block(block).subclass
    )
}

fn payload_content_object(content: &PayloadContent) -> Object {
    match content {
        PayloadContent::Block(block) => Object::Block(block.clone()),
        PayloadContent::Unit(unit) => Object::Content(ContentType::Unit, *unit),
        PayloadContent::Other(content) => Object::Content(content.content_type, content.id),
    }
}

fn cargo_configuration(world: &World, reference: &BuildingRef) -> Object {
    let body = world.cargo.state_ref(reference);
    let body = body.borrow();
    let CargoState::UnloadPoint(state) = &*body else {
        unreachable!("item configuration belongs to UnitCargoUnloadPoint");
    };
    state.item.map_or(Object::Null, |item| {
        Object::Content(ContentType::Item, item)
    })
}

/// Reads Building.config() from its actual allocation, including carried and
/// retired buildings. ConfigEvent and RPC authorization belong to the caller.
pub fn configuration_for_reference(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
) -> io::Result<Object> {
    configuration_for_reference_detached(world, units, reference, &[], &[])
}
/// Reads the same receiver while its original body or carrier is borrowed by a callback.
pub fn configuration_for_reference_detached(
    world: &World,
    units: &UnitWorld,
    reference: &BuildingRef,
    detached_buildings: &[&Building],
    detached_units: &[&crate::entities::Unit],
) -> io::Result<Object> {
    if let Some(value) = LogicRuntime::configuration_for_reference_detached(
        world,
        units,
        reference,
        detached_buildings,
        detached_units,
    )? {
        return Ok(value);
    }
    let parts = world.building_ref_parts(units);
    let payload = detached_units
        .iter()
        .find_map(|unit| crate::world::building_ref::find_in_unit(unit, reference))
        .or_else(|| parts.find_payload(reference));
    let building = parts.resolve(reference, detached_buildings, detached_units, &[]);
    if definition_matches(
        world.cargo.definitions.get(&building.block.object_id()),
        |definition| matches!(definition, CargoDefinition::UnloadPoint(_)),
    ) {
        return Ok(cargo_configuration(world, reference));
    }
    let logistics = world
        .logistics
        .states
        .get_ref(reference)
        .or_else(|| payload.and_then(|payload| payload.logistics.as_deref()));
    if let Some(state) = logistics {
        if let LogisticsState::LiquidSource(state) = state {
            return Ok(state
                .source
                .map_or(Object::Null, |id| Object::Content(ContentType::Liquid, id)));
        }
        let item = match state {
            LogisticsState::ItemSource(state) => Some(state.output_item),
            LogisticsState::Sorter(state) => Some(state.sort_item),
            LogisticsState::DuctRouter(state) => Some(state.sort_item),
            LogisticsState::StackRouter(state) => Some(state.router.sort_item),
            LogisticsState::Unloader(state) => Some(state.sort_item),
            LogisticsState::DirectionalUnloader(state) => Some(state.unload_item),
            LogisticsState::LandingPad(state) => Some(state.config),
            _ => None,
        };
        if let Some(item) = item {
            return Ok(item.map_or(Object::Null, |item| {
                Object::Content(ContentType::Item, item)
            }));
        }
        let link = match state {
            LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => {
                Some(state.link)
            }
            LogisticsState::BufferedItemBridge(state) => Some(state.bridge.link),
            LogisticsState::MassDriver(state) => Some(state.link),
            _ => None,
        };
        if let Some(link) = link {
            return Ok(Object::Point2(Point2::new(
                (link >> 16) as i16 as i32 - building.tile_x(),
                link as i16 as i32 - building.tile_y(),
            )));
        }
        if matches!(
            state,
            LogisticsState::PowerNode | LogisticsState::LongPowerNode(_)
        ) {
            return Ok(Object::Point2Array(
                building
                    .power
                    .as_ref()
                    .unwrap()
                    .links
                    .iter()
                    .map(|&link| {
                        Point2::new(
                            (link >> 16) as i16 as i32 - building.tile_x(),
                            link as i16 as i32 - building.tile_y(),
                        )
                    })
                    .collect(),
            ));
        }
    }
    let state = match payload {
        Some(payload) => payload.payloads.as_deref(),
        None => world.payloads.states.get(&building.id),
    };
    if let Some(state) = state {
        match state {
            PayloadState::Units(state) => {
                let definition = world.payloads.definitions[&building.block.object_id()].clone();
                let definition = definition.borrow();
                let PayloadDefinition::Units(definition) = &*definition else {
                    unreachable!()
                };
                return Ok(definition.configuration(state));
            }
            PayloadState::Router(state) => {
                return Ok(state
                    .sorted
                    .as_ref()
                    .map_or(Object::Null, payload_content_object));
            }
            PayloadState::Producer(state)
                if definition_matches(
                    world.payloads.definitions.get(&building.block.object_id()),
                    |definition| matches!(definition, PayloadDefinition::Constructor(_)),
                ) =>
            {
                return Ok(state
                    .recipe
                    .as_ref()
                    .map_or(Object::Null, |block| Object::Block(block.clone())));
            }
            PayloadState::Extra(state) => {
                use crate::world::blocks::payloads::extra_runtime::PayloadExtraConfig;
                return Ok(match state.config(building) {
                    Some(PayloadExtraConfig::Content(Some(content))) => {
                        payload_content_object(&content)
                    }
                    Some(PayloadExtraConfig::Relative(x, y)) => Object::Point2(Point2::new(x, y)),
                    Some(PayloadExtraConfig::Packed(link)) => Object::Integer(link),
                    Some(PayloadExtraConfig::Content(None) | PayloadExtraConfig::Clear) | None => {
                        Object::Null
                    }
                });
            }
            _ => {}
        }
    }
    let defense = match payload {
        Some(payload) => payload
            .defense
            .as_deref()
            .and_then(|state| state.defense.as_ref()),
        None => world.defense.states.get(&building.id),
    };
    match defense {
        Some(crate::world::blocks::defense::runtime::DefenseState::Door(state)) => {
            return Ok(Object::Boolean(state.config()));
        }
        Some(crate::world::blocks::defense::runtime::DefenseState::TargetDummy(state)) => {
            return Ok(Object::Ints(state.config(building.team).to_vec()));
        }
        _ => {}
    }
    if has_configuration(world.resolve_block(&building.block).subclass.as_deref()) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            unavailable(
                world,
                &building.block,
                "strong-reference Building.config override",
            ),
        ));
    }
    Ok(Object::Null)
}

/// Executes BuildingComp.configured in source order. The registered handler
/// runs before Building-valued configuration copying is considered.
pub fn configured_parts(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    builder: Option<&UnitRef>,
    value: &Object,
) -> io::Result<()> {
    configured_parts_detached(world, units, combat, frame, reference, builder, value, None)
}

pub fn configured_parts_detached(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    builder: Option<&UnitRef>,
    value: &Object,
    mut detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    let block = world
        .resolve_building_ref_with_detached(
            units,
            reference,
            &[],
            detached.as_deref().as_slice(),
            &[],
        )
        .block
        .clone();
    let recache = definition_matches(
        world.logistics.definitions.get(&block.object_id()),
        |definition| {
            matches!(
                definition,
                LogisticsBlock::ItemSource(_) | LogisticsBlock::Unloader(_)
            )
        },
    );
    configured_base_parts_detached(
        world,
        units,
        combat,
        frame,
        reference,
        builder,
        value,
        detached.as_deref_mut(),
    )?;
    if recache {
        let building = world.resolve_building_ref_with_detached(
            units,
            reference,
            &[],
            detached.as_deref().as_slice(),
            &[],
        );
        frame.recache_building(world, building);
    }
    Ok(())
}

fn configured_base_parts_detached(
    world: &mut World,
    units: &mut UnitWorld,
    combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    builder: Option<&UnitRef>,
    value: &Object,
    mut detached: Option<&mut crate::entities::Unit>,
) -> io::Result<()> {
    if let Some(builder) = builder {
        if let crate::entities::units::unit_controller::UnitControllerKind::Player(player) = units
            .resolve_ref(world, builder, detached.as_deref())
            .controller
        {
            world
                .resolve_building_ref_mut_with_detached(
                    units,
                    reference,
                    None,
                    detached.as_deref_mut(),
                    None,
                )
                .update_last_access(frame.players.player(player));
        }
    }
    let block = world
        .resolve_building_ref_with_detached(
            units,
            reference,
            &[],
            detached.as_deref().as_slice(),
            &[],
        )
        .block
        .clone();
    if definition_matches(
        world.cargo.definitions.get(&block.object_id()),
        |definition| matches!(definition, CargoDefinition::UnloadPoint(_)),
    ) {
        let item = match value {
            Object::Null => Some(None),
            Object::Content(ContentType::Item, item) => Some(Some(*item)),
            _ => None,
        };
        if let Some(item) = item {
            world.cargo.configure_ref(reference, item);
            return Ok(());
        }
    }
    if definition_matches(world.defense.blocks.get(&block.object_id()), |definition| {
        matches!(
            definition,
            crate::world::blocks::defense::runtime::DefenseBlock::Door(_)
        )
    }) {
        if let Object::Boolean(open) = value {
            return crate::world::blocks::defense::runtime::DefenseRuntime::configured_door_detached(
                world, units, combat, frame, reference, *open, detached.as_deref_mut(),
            );
        }
    }
    let handled = with_building_ref_detached(
        world,
        units,
        reference,
        detached.as_deref_mut(),
        |target, world, _units, _detached| match target {
            BuildingRefTarget::Live(id) => {
                LogicRuntime::configure(id, value, world, &frame.state.rules)
            }
            BuildingRefTarget::Payload(payload) => {
                LogicRuntime::configure_payload(payload, value, world, &frame.state.rules)
            }
        },
    )
    .map_err(|error| io::Error::other(error.to_string()))?;
    if handled {
        return Ok(());
    }

    if configure_logistics_reference(
        world,
        units,
        frame,
        reference,
        value,
        detached.as_deref_mut(),
    ) {
        return Ok(());
    }
    if configure_payload_reference(
        world,
        units,
        frame,
        reference,
        value,
        detached.as_deref_mut(),
    ) {
        return Ok(());
    }
    if let Object::Ints(values) = value {
        let handled = with_building_ref_detached(
            world,
            units,
            reference,
            detached.as_deref_mut(),
            |target, world, _, _| {
                use crate::world::blocks::defense::runtime::DefenseState;
                let (building, state) = match target {
                    BuildingRefTarget::Live(id) => {
                        (&world.buildings[&id], world.defense.states.get_mut(&id))
                    }
                    BuildingRefTarget::Payload(payload) => (
                        &payload.build,
                        payload
                            .defense
                            .as_deref_mut()
                            .and_then(|state| state.defense.as_mut()),
                    ),
                };
                if let Some(DefenseState::TargetDummy(state)) = state {
                    state.configure(building.team, frame.state.rules.wave_team, values);
                    true
                } else {
                    false
                }
            },
        );
        if handled {
            return Ok(());
        }
    }
    if definition_matches(
        world.logistics.definitions.get(&block.object_id()),
        |definition| definition.power_node().is_some(),
    ) {
        if matches!(value, Object::Integer(_) | Object::Point2Array(_)) {
            let mut access = UnitCombatAccess::new(units);
            match value {
                Object::Integer(link) => {
                    world.configure_power_link_ref(
                        reference,
                        *link,
                        &mut access,
                        combat.environment.delta,
                        detached.as_deref_mut(),
                        None,
                    );
                }
                Object::Point2Array(offsets) => {
                    let offsets: Vec<_> = offsets.iter().map(|p| [p.x, p.y]).collect();
                    world.configure_power_offsets_ref(
                        reference,
                        &offsets,
                        &mut access,
                        combat.environment.delta,
                        detached.as_deref_mut(),
                        None,
                    );
                }
                _ => unreachable!(),
            }
            return Ok(());
        }
    }
    if let Object::Building(source) = value {
        let config = configuration_for_reference_detached(
            world,
            units,
            source,
            &[],
            detached.as_deref().as_slice(),
        )?;
        if !matches!(config, Object::Null | Object::Building(_)) {
            return configured_parts_detached(
                world, units, combat, frame, reference, builder, &config, detached,
            );
        }
        return Ok(());
    }
    if registered_configuration(world.resolve_block(&block).subclass.as_deref(), value) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            unavailable(world, &block, "strong-reference configuration handler"),
        ));
    }
    Ok(())
}

fn configure_logistics_reference(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    value: &Object,
    detached: Option<&mut crate::entities::Unit>,
) -> bool {
    let building = world.resolve_building_ref_with_detached(
        units,
        reference,
        &[],
        detached.as_deref().as_slice(),
        &[],
    );
    let block = building.block.clone();
    if !world.logistics.definitions.contains_key(&block.object_id()) {
        return false;
    }
    let liquid = match value {
        Object::Null => Some(None),
        Object::Content(ContentType::Liquid, id) => {
            Some((!world.liquids[*id as usize].removed).then_some(*id))
        }
        _ => None,
    };
    let item = match value {
        Object::Null => Some(None),
        Object::Content(ContentType::Item, id) => Some(Some(*id)),
        _ => None,
    };
    let landing = definition_matches(
        world.logistics.definitions.get(&block.object_id()),
        |definition| matches!(definition, LogisticsBlock::LandingPad(_)),
    );
    let landing_allowed = if landing {
        crate::world::blocks::campaign::landing_pad::LandingPadBuild::accessible(
            building,
            frame.state,
        ) && item.flatten().is_none_or(|id| {
            let item = &world.items[id as usize];
            item.is_on_planet(Some(frame.state.get_planet()), crate::content::Planets::SUN)
                && item.unlocked_now_rules(
                    frame.state.is_campaign(),
                    frame.services.net.client(),
                    &frame.state.rules.researched,
                )
        })
    } else {
        false
    };
    let link = match value {
        Object::Integer(link) => Some(*link),
        Object::Point2(point) => {
            Some(((building.tile_x() + point.x) << 16) | ((building.tile_y() + point.y) & 0xffff))
        }
        _ => None,
    };
    let item = if definition_matches(
        world.logistics.definitions.get(&block.object_id()),
        |definition| matches!(definition, LogisticsBlock::ItemSource(_)),
    ) {
        item.map(|entry| entry.filter(|id| !world.items[*id as usize].removed))
    } else {
        item
    };
    let mut access = UnitCombatAccess::new(units);
    let Some(state) = crate::world::blocks::distribution::state_refs::state_mut(
        world,
        &mut access,
        reference,
        detached,
        None,
    ) else {
        return false;
    };
    if let LogisticsState::LiquidSource(source) = state {
        if let Some(liquid) = liquid {
            source.source = liquid;
            return true;
        }
        return false;
    }
    if let Some(item) = item {
        match state {
            LogisticsState::ItemSource(state) => state.output_item = item,
            LogisticsState::Sorter(state) => state.configure(item),
            LogisticsState::DuctRouter(state) => state.configure(item),
            LogisticsState::StackRouter(state) => state.router.configure(item),
            LogisticsState::Unloader(state) => state.sort_item = item,
            LogisticsState::DirectionalUnloader(state) => state.unload_item = item,
            LogisticsState::LandingPad(state) => {
                if landing_allowed {
                    state.config = item;
                }
            }
            _ => return false,
        }
        return true;
    }
    if let Some(link) = link {
        match state {
            LogisticsState::ItemBridge(state) | LogisticsState::LiquidBridge(state) => {
                state.link = link
            }
            LogisticsState::BufferedItemBridge(state) => state.bridge.link = link,
            LogisticsState::MassDriver(state) => state.configure(link),
            _ => return false,
        }
        return true;
    }
    false
}

fn configure_payload_reference(
    world: &mut World,
    units: &mut UnitWorld,
    frame: &UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
    value: &Object,
    detached: Option<&mut crate::entities::Unit>,
) -> bool {
    use crate::world::blocks::payloads::{
        extra_runtime::{PayloadExtraConfig, PayloadExtraDefinition},
        payload_source::PayloadSourceSelection,
    };
    let block = world
        .resolve_building_ref_with_detached(
            units,
            reference,
            &[],
            detached.as_deref().as_slice(),
            &[],
        )
        .block
        .clone();
    let Some(definition) = world.payloads.definitions.get(&block.object_id()).cloned() else {
        return false;
    };
    let visibility = crate::core::logic::frame_build_visibility(world, frame);
    let advanced = crate::core::logic::advanced_launch_pad_unlocked_for(
        world,
        frame.state,
        frame.services.net.client(),
    );
    let planet = frame.state.rules.sector.map(|sector| sector.planet);
    let sun = crate::content::Planets::SUN;
    let extra_config = {
        let definition = definition.borrow();
        match &*definition {
            PayloadDefinition::Extra(definition) => Some(match (definition, value) {
                (PayloadExtraDefinition::Source(_), Object::Null) => {
                    Some(PayloadExtraConfig::Clear)
                }
                (PayloadExtraDefinition::Source(_), Object::Block(block)) => Some(
                    PayloadExtraConfig::Content(Some(PayloadContent::Block(block.clone()))),
                ),
                (PayloadExtraDefinition::Source(_), Object::Content(ContentType::Unit, unit)) => {
                    Some(PayloadExtraConfig::Content(Some(PayloadContent::Unit(
                        *unit,
                    ))))
                }
                (PayloadExtraDefinition::MassDriver(_), Object::Integer(link)) => {
                    Some(PayloadExtraConfig::Packed(*link))
                }
                (PayloadExtraDefinition::MassDriver(_), Object::Point2(point)) => {
                    Some(PayloadExtraConfig::Relative(point.x, point.y))
                }
                _ => None,
            }),
            _ => None,
        }
    };
    if let Some(config) = extra_config {
        if let Some(config) = config {
            let selection = PayloadSourceSelection {
                rules: &frame.state.rules,
                visibility: Some(&visibility),
                advanced_launch_pad_unlocked: advanced,
                planet,
                sun,
            };
            world.configure_payload_extra(reference, config, &selection, units, detached);
            return true;
        }
        return false;
    }
    // Recipe validation is a pure query. Compute it before borrowing the same
    // producer state; no copied World/Rules or temporary live registration.
    let recipe = match value {
        Object::Null => Some(None),
        Object::Block(block) => Some(Some(block.clone())),
        _ => None,
    };
    let recipe_allowed = {
        let definition = definition.borrow();
        match (&*definition, &recipe) {
            (PayloadDefinition::Constructor(definition), Some(Some(reference))) => {
                let block = world.resolve_block(reference);
                definition.can_produce(
                    block,
                    block.is_visible(&frame.state.rules, Some(&visibility), advanced),
                    block.is_banned(&frame.state.rules),
                    block.environment_buildable(planet, sun),
                )
            }
            _ => false,
        }
    };
    with_building_ref_detached(
        world,
        units,
        reference,
        detached,
        |target, world, units, _| {
            let (building, state) = match target {
                BuildingRefTarget::Live(id) => (
                    &world.buildings[&id],
                    world.payloads.states.get_mut(&id).unwrap(),
                ),
                BuildingRefTarget::Payload(payload) => {
                    (&payload.build, payload.payloads.as_deref_mut().unwrap())
                }
            };
            let definition = world.payloads.definitions[&building.block.object_id()].clone();
            let definition = definition.borrow();
            match (&*definition, state) {
                (PayloadDefinition::Units(definition), PayloadState::Units(state)) => definition
                    .configure(
                        world.blocks.resolve(&building.block),
                        state,
                        value,
                        &units.unit_types,
                    ),
                (PayloadDefinition::Router(_), PayloadState::Router(state)) => {
                    match value {
                        Object::Null => state.sorted = None,
                        Object::Block(block) => {
                            state.sorted = Some(PayloadContent::Block(block.clone()))
                        }
                        Object::Content(ContentType::Unit, unit) => {
                            state.sorted = Some(PayloadContent::Unit(*unit))
                        }
                        _ => return false,
                    }
                    true
                }
                (PayloadDefinition::Constructor(_), PayloadState::Producer(state)) => {
                    let Some(recipe) = recipe else {
                        return false;
                    };
                    if recipe.is_none() {
                        state.recipe = None;
                    } else {
                        if recipe != state.recipe {
                            state.progress = 0.0;
                        }
                        if recipe_allowed {
                            state.recipe = recipe;
                        }
                    }
                    true
                }
                _ => false,
            }
        },
    )
}

/// Building.updateProximity invoked by rotation on the original receiver.
pub fn update_proximity_parts(
    world: &mut World,
    units: &mut UnitWorld,
    _combat: &mut CombatWorld,
    frame: &mut UnitFrameContext<'_, '_>,
    reference: &BuildingRef,
) -> io::Result<()> {
    let mut access = UnitCombatAccess::new(units);
    world.update_building_proximity_ref(reference, &mut access, frame);
    Ok(())
}

/// Exact registered parameter classes for the fixed official constructors,
/// including registrations inherited by their concrete subclasses.
fn registered_configuration(class: Option<&str>, value: &Object) -> bool {
    match class {
        Some(
            "Sorter"
            | "DuctRouter"
            | "StackRouter"
            | "Unloader"
            | "DirectionalUnloader"
            | "LandingPad"
            | "UnitCargoUnloadPoint"
            | "ItemSource",
        ) => matches!(value, Object::Null | Object::Content(ContentType::Item, _)),
        Some("LiquidSource") => matches!(
            value,
            Object::Null | Object::Content(ContentType::Liquid, _)
        ),
        Some(
            "ItemBridge" | "BufferedItemBridge" | "LiquidBridge" | "MassDriver"
            | "PayloadMassDriver",
        ) => matches!(value, Object::Integer(_) | Object::Point2(_)),
        Some("PowerNode" | "LongPowerNode" | "PowerSource") => {
            matches!(value, Object::Integer(_) | Object::Point2Array(_))
        }
        Some("Door" | "SwitchBlock") => matches!(value, Object::Boolean(_)),
        Some("TargetDummy") => matches!(value, Object::Ints(_)),
        Some("CanvasBlock") => matches!(value, Object::Bytes(_)),
        Some("LogicBlock") => matches!(
            value,
            Object::Bytes(_) | Object::String(_) | Object::Integer(_)
        ),
        Some("MessageBlock") => matches!(value, Object::String(_) | Object::StringUtf16(_)),
        Some("LightBlock") => matches!(value, Object::Integer(_)),
        Some("Constructor") => {
            matches!(value, Object::Null | Object::Block(_))
        }
        Some("PayloadRouter" | "PayloadSource") => matches!(
            value,
            Object::Null | Object::Block(_) | Object::Content(ContentType::Unit, _)
        ),
        Some("Reconstructor") => matches!(value, Object::Null | Object::UnitCommand(_)),
        Some("UnitFactory") => matches!(
            value,
            Object::Null
                | Object::Integer(_)
                | Object::Content(ContentType::Unit, _)
                | Object::UnitCommand(_)
        ),
        _ => false,
    }
}

fn has_configuration(class: Option<&str>) -> bool {
    matches!(
        class,
        Some(
            "Sorter"
                | "DuctRouter"
                | "StackRouter"
                | "Unloader"
                | "DirectionalUnloader"
                | "LandingPad"
                | "UnitCargoUnloadPoint"
                | "ItemSource"
                | "LiquidSource"
                | "ItemBridge"
                | "BufferedItemBridge"
                | "LiquidBridge"
                | "MassDriver"
                | "PayloadMassDriver"
                | "PowerNode"
                | "LongPowerNode"
                | "PowerSource"
                | "Door"
                | "SwitchBlock"
                | "TargetDummy"
                | "CanvasBlock"
                | "LogicBlock"
                | "MessageBlock"
                | "LightBlock"
                | "Constructor"
                | "PayloadRouter"
                | "PayloadSource"
                | "Reconstructor"
                | "UnitFactory"
        )
    )
}
