// Source: core/src/mindustry/entities/comp/BuildingComp.java
// Source: core/src/mindustry/world/Block.java
// Source: core/src/mindustry/input/InputHandler.java (local tileConfig dispatch)
use crate::{
    ContentId, EntityId,
    arc::math::geom::Point2,
    core::World,
    ctype::ContentType,
    game::Rules,
    io::type_io::Object,
    world::{
        blocks::{
            distribution::runtime::{LogisticsBlock, LogisticsState},
            logic::runtime::LogicRuntime,
            payloads::runtime::{PayloadDefinition, PayloadState},
            power::PowerNode,
        },
        meta::VisibilityContext,
    },
};

/// Live context used by content-dependent handlers such as Constructor.canProduce.
pub struct BuildingConfigurationContext<'a> {
    pub rules: &'a Rules,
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
        context: &BuildingConfigurationContext<'_>,
    ) -> Result<(), String> {
        if let Object::Building(position) = value {
            let source = self
                .build_at(*position)
                .ok_or_else(|| format!("Configuration source building is missing at {position}"))?
                .id;
            let config = self.building_configuration(source)?;
            if !matches!(config, Object::Null | Object::Building(_)) {
                return self.configure_any(id, &config, context);
            }
            return Ok(());
        }

        let building = &self.buildings[&id];
        let (block, position) = (building.block, building.tile);
        if matches!(
            self.logistics.definitions.get(&block),
            Some(
                LogisticsBlock::Sorter(_)
                    | LogisticsBlock::DuctRouter(_)
                    | LogisticsBlock::StackRouter(_)
                    | LogisticsBlock::Unloader(_)
                    | LogisticsBlock::DirectionalUnloader(_)
            )
        ) {
            let item = match value {
                Object::Null => Some(None),
                Object::Content(ContentType::Item, item) => Some(Some(*item)),
                _ => None,
            };
            if let Some(item) = item {
                if !self.configure_sorter(position, item) {
                    return Err(unavailable(self, block, "item configuration state"));
                }
                return Ok(());
            }
        }
        if matches!(
            self.logistics.definitions.get(&block),
            Some(
                LogisticsBlock::ItemBridge(_)
                    | LogisticsBlock::BufferedItemBridge(_)
                    | LogisticsBlock::LiquidBridge(_)
            )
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
                    return Err(unavailable(self, block, "bridge configuration state"));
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
        if matches!(
            self.payloads.definitions.get(&block),
            Some(PayloadDefinition::Router(_))
        ) {
            let sorted = match value {
                Object::Null => Some(None),
                Object::Content(kind @ (ContentType::Block | ContentType::Unit), content) => {
                    Some(Some((*kind, *content)))
                }
                _ => None,
            };
            if let Some(sorted) = sorted {
                if !self.configure_payload_router(id, sorted) {
                    return Err(unavailable(
                        self,
                        block,
                        "payload router configuration state",
                    ));
                }
                return Ok(());
            }
        }
        if matches!(
            self.payloads.definitions.get(&block),
            Some(PayloadDefinition::Constructor(_))
        ) {
            let recipe = match value {
                Object::Null => Some(None),
                Object::Content(ContentType::Block, block) => Some(Some(*block)),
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

        let subclass = self.block(block).subclass.as_deref();
        if registered_configuration(subclass, value) {
            return Err(unavailable(self, block, "registered configuration handler"));
        }
        // Building.configured deliberately ignores types with no registered handler.
        Ok(())
    }

    /// Reads the source Building.config() value, including the recursive-copy
    /// behavior used when a Building object is supplied as a configuration.
    pub fn building_configuration(&self, id: EntityId) -> Result<Object, String> {
        let building = &self.buildings[&id];
        let (block, position) = (building.block, building.tile);
        if let Some(state) = self.logistics.states.get(&position) {
            let item = match state {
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
        if matches!(
            self.logistics.definitions.get(&block),
            Some(
                LogisticsBlock::ItemBridge(_)
                    | LogisticsBlock::BufferedItemBridge(_)
                    | LogisticsBlock::LiquidBridge(_)
            )
        ) {
            let offset = self
                .item_bridge_offset(position)
                .ok_or_else(|| unavailable(self, block, "bridge configuration state"))?;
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
        if matches!(
            self.payloads.definitions.get(&block),
            Some(PayloadDefinition::Router(_))
        ) {
            let PayloadState::Router(state) = &self.payloads.states[&id] else {
                unreachable!()
            };
            return Ok(state
                .sorted
                .map_or(Object::Null, |(kind, id)| Object::Content(kind, id)));
        }
        if matches!(
            self.payloads.definitions.get(&block),
            Some(PayloadDefinition::Constructor(_))
        ) {
            let PayloadState::Producer(state) = &self.payloads.states[&id] else {
                unreachable!()
            };
            return Ok(state
                .recipe
                .map_or(Object::Null, |id| Object::Content(ContentType::Block, id)));
        }
        if let Some(value) = LogicRuntime::configuration(self, id).map_err(|error| error.to_string())? {
            return Ok(value);
        }
        if has_configuration(self.block(block).subclass.as_deref()) {
            return Err(unavailable(self, block, "Building.config override"));
        }
        Ok(Object::Null)
    }
}

fn unavailable(world: &World, block: ContentId, operation: &str) -> String {
    format!(
        "Unsupported {operation} for block '{}' ({:?})",
        world.block(block).name,
        world.block(block).subclass
    )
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
        Some("MessageBlock") => matches!(value, Object::String(_)),
        Some("LightBlock") => matches!(value, Object::Integer(_)),
        Some("Constructor") => {
            matches!(value, Object::Null | Object::Content(ContentType::Block, _))
        }
        Some("PayloadRouter" | "PayloadSource") => matches!(
            value,
            Object::Null | Object::Content(ContentType::Block | ContentType::Unit, _)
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
