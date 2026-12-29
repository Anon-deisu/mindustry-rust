// Source: core/src/mindustry/game/Team.java
// Source: core/src/mindustry/world/modules/ItemModule.java
// Source: core/src/mindustry/entities/Units.java
// Source: core/src/mindustry/ui/fragments/ConsoleFragment.java
use super::{
    EntityHandle, GameHost, HostError, HostHandle, HostReference, HostValue, ItemModule, number_arg,
};
use crate::{
    ContentId,
    arc::math::geom::Rect,
    ctype::ContentType,
    entities::UnitRef,
    game::Team,
    logic::{Senseable, senseable::SensedObject},
    world::{BuildingRef, TileRef},
};

impl HostHandle {
    pub(super) fn player(&self) -> Result<&EntityHandle, HostError> {
        match &self.reference {
            Some(HostReference::Player(player)) => Ok(player),
            _ => Err(HostError::new("Expected Player")),
        }
    }

    pub(super) fn team(&self) -> Result<&'static Team, HostError> {
        let id = self
            .key()
            .strip_prefix("team:")
            .and_then(|id| id.parse::<u8>().ok())
            .ok_or_else(|| HostError::new("Expected Team"))?;
        Ok(Team::get(id.into()))
    }

    pub(super) fn unit(&self) -> Result<&UnitRef, HostError> {
        match &self.reference {
            Some(HostReference::Unit(unit)) => Ok(unit),
            _ => Err(HostError::new("Expected Unit")),
        }
    }

    pub(super) fn building(&self) -> Result<&BuildingRef, HostError> {
        match &self.reference {
            Some(HostReference::Building(building)) => Ok(building),
            _ => Err(HostError::new("Expected Building")),
        }
    }

    pub(super) fn tile(&self) -> Result<&TileRef, HostError> {
        match &self.reference {
            Some(HostReference::Tile(tile)) => Ok(tile),
            _ => Err(HostError::new("Expected Tile")),
        }
    }

    pub(super) fn items(&self) -> Result<&ItemModule, HostError> {
        match &self.reference {
            Some(HostReference::Items(items)) => Ok(items),
            _ => Err(HostError::new("Expected ItemModule")),
        }
    }
}

impl GameHost<'_> {
    pub(in crate::modding) fn player_value(player: &EntityHandle) -> HostValue {
        HostHandle::new(
            "mindustry.gen.Player",
            format!("player:{}", player.allocation_id()),
        )
        .retaining(HostReference::Player(player.clone()))
    }

    pub(super) fn unit_value(unit: &UnitRef) -> HostValue {
        HostHandle::new("mindustry.gen.Unit", format!("unit:{}", unit.object_id()))
            .retaining(HostReference::Unit(unit.clone()))
    }

    pub(super) fn building_value(building: &BuildingRef) -> HostValue {
        HostHandle::new(
            "mindustry.world.Building",
            format!("building:{}", building.object_id()),
        )
        .retaining(HostReference::Building(building.clone()))
    }

    pub(super) fn tile_value(tile: TileRef) -> HostValue {
        HostHandle::new("mindustry.world.Tile", format!("tile:{}", tile.object_id()))
            .retaining(HostReference::Tile(tile))
    }

    pub(super) fn items_value(items: &ItemModule) -> HostValue {
        HostHandle::new(
            "mindustry.world.modules.ItemModule",
            format!("items:{}", items.allocation_id()),
        )
        .retaining(HostReference::Items(items.share()))
    }

    pub(super) fn empty_items(&self) -> &ItemModule {
        self.event_hub
            .empty_items
            .get_or_init(|| ItemModule::new(self.logic.world.item_count))
    }

    pub(super) fn team_method(
        &self,
        team: &Team,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let state = &self.logic.state;
        let rules = &state.rules;
        let teams = &state.teams;
        let campaign = state.is_campaign();
        Ok(match (name, args) {
            ("items", []) => Self::items_value(team.items(
                teams,
                &self.logic.world,
                self.empty_items(),
                &self.logic.units,
            )),
            ("core", []) => teams
                .cores(team.id)
                .first()
                .map_or(HostValue::Null, Self::building_value),
            ("active", []) => HostValue::Bool(team.active(teams, rules)),
            ("isAlive", []) => HostValue::Bool(team.is_alive(teams)),
            ("isAI", []) => HostValue::Bool(team.is_ai(rules, campaign)),
            ("isOnlyAI", []) => HostValue::Bool(
                team.is_ai(rules, campaign) && teams.data(team.id).players.is_empty(),
            ),
            ("sense", [HostValue::Object(sensor)]) if sensor.key().starts_with("content:") => {
                let (kind, id) = Self::parse_content(sensor)?;
                HostValue::Number(team.sense_content(kind as u8, id))
            }
            ("sense", [HostValue::Object(sensor)]) => HostValue::Number(
                team.sense(sensor.access()?, &self.logic.world.processors.globals),
            ),
            ("senseObject", [HostValue::Object(sensor)]) => match team.sense_object(sensor.access()?) {
                SensedObject::NoSensed => Self::handle("java.lang.Object", "singleton:noSensed"),
                SensedObject::Object(value) => self.script_value(value.as_ref())?,
            },
            ("needsFlowField", []) => HostValue::Bool(team.needs_flow_field(rules, campaign)),
            ("activateUnitFactories", []) => {
                HostValue::Bool(team.activate_unit_factories(rules, state.tick))
            }
            ("localized", []) => HostValue::String(team.localized(self.bundle).to_owned()),
            ("coloredName", []) => {
                HostValue::String(team.colored_name(team.localized(self.bundle)))
            }
            ("compareTo", [other]) => {
                HostValue::Number((team.id.cmp(&Self::team(other.clone())?) as i8).into())
            }
            ("toString", []) => HostValue::String(team.name.clone()),
            _ => return Err(HostError::new(format!("No matching Team method '{name}'"))),
        })
    }

    pub(super) fn items_method(
        &self,
        mut items: ItemModule,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let item_id = |value: &HostValue| {
            let id = match value {
                HostValue::Number(id) => *id as i32,
                HostValue::Object(item) if item.class() == "mindustry.type.Item" => {
                    i32::from(Self::parse_content(item)?.1)
                }
                _ => return Err(HostError::new("Expected Item or item ID")),
            };
            if id < 0 || id as usize >= items.length() {
                return Err(HostError::new(format!("Item index {id} out of bounds")));
            }
            Ok(id as ContentId)
        };
        let item = |value: ContentId| self.catalog_value(ContentType::Item, value);
        match (name, args) {
            ("length", []) => return Ok(HostValue::Number(items.length() as f64)),
            ("total", []) => return Ok(HostValue::Number(items.total().into())),
            ("empty", []) => return Ok(HostValue::Bool(items.empty())),
            ("any", []) => return Ok(HostValue::Bool(items.any())),
            ("copy", []) => return Ok(Self::items_value(&items.copy())),
            ("first", []) => return Ok(items.first().map_or(HostValue::Null, item)),
            ("take", []) => return Ok(items.take().map_or(HostValue::Null, item)),
            ("clear", []) => items.clear(),
            ("get", [value]) => return Ok(HostValue::Number(items.get(item_id(value)?).into())),
            ("has", [value]) => return Ok(HostValue::Bool(items.has(item_id(value)?))),
            ("has", [value, HostValue::Number(amount)]) => {
                return Ok(HostValue::Bool(
                    items.has_amount(item_id(value)?, *amount as i32),
                ));
            }
            ("getFlowRate", [value]) => {
                return Ok(HostValue::Number(
                    items.get_flow_rate(item_id(value)?).into(),
                ));
            }
            ("hasFlowItem", [value]) => {
                return Ok(HostValue::Bool(items.has_flow_item(item_id(value)?)));
            }
            ("stopFlow", []) => items.stop_flow(),
            ("undoFlow", [value]) => items.undo_flow(item_id(value)?),
            ("add", [HostValue::Object(other)]) => items.add_module(other.items()?),
            ("set", [HostValue::Object(other)]) => items.copy_from(other.items()?),
            ("set" | "add" | "remove" | "handleFlow", [value, HostValue::Number(amount)]) => {
                let id = item_id(value)?;
                let amount = *amount as i32;
                match name {
                    "set" => items.set(id, amount),
                    "add" => items.add(id, amount),
                    "remove" => items.remove(id, amount),
                    _ => items.handle_flow(id, amount),
                }
            }
            ("toString", []) => {
                let mut entries = Vec::new();
                items.each(|id, amount| {
                    let name = &self.logic.world.items[id as usize].name;
                    entries.push(format!("{name}:{amount}"));
                });
                return Ok(HostValue::String(format!(
                    "ItemModule{{{}}}",
                    entries.join(",")
                )));
            }
            _ => {
                return Err(HostError::new(format!(
                    "No matching ItemModule method '{name}'"
                )));
            }
        }
        Ok(HostValue::Undefined)
    }

    // The predicate executes in JS between these two operations so it may read
    // and edit game objects without borrowing the Rust runtime recursively.
    pub(super) fn units_method(
        &self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use crate::game::team::DERELICT;
        let team = match args.first() {
            Some(HostValue::Null) => None,
            Some(value) => Some(Self::team(value.clone())?),
            None => return Err(HostError::new("Expected Team or null")),
        };
        let x = number_arg(args, 1)? as f32;
        let y = number_arg(args, 2)? as f32;
        let range = number_arg(args, 3)? as f32;
        let units = &self.logic.units;
        let world = &self.logic.world;
        match name {
            "__enemyCandidates" => {
                let mut candidates = Vec::new();
                if team != Some(DERELICT) {
                    let bounds = Rect::new(x - range, y - range, range * 2.0, range * 2.0);
                    for &other in &self.logic.state.teams.present {
                        if team != Some(other) {
                            for unit in units.units_in_rect(world, Some(other), bounds) {
                                candidates.push(Self::unit_value(&unit));
                            }
                        }
                    }
                }
                Ok(HostValue::Array(candidates))
            }
            "__enemyRank" => {
                let Some(HostValue::Object(handle)) = args.get(4) else {
                    return Err(HostError::new("Expected Unit"));
                };
                let unit = units.resolve_ref(world, handle.unit()?, None);
                let def = units.unit_type(unit.type_id);
                if unit.team == DERELICT
                    || !unit.targetable(def, team)
                    || team.is_some_and(|team| {
                        crate::io::network_io::unit_in_fog_to_parts(
                            &self.logic.state, &self.logic.fog, unit, team,
                        )
                    })
                {
                    return Ok(HostValue::Null);
                }
                let dx = unit.x - x;
                let dy = unit.y - y;
                let dst2 = dx * dx + dy * dy - unit.hit_size * unit.hit_size;
                if dst2 < range * range {
                    Ok(HostValue::Array(vec![
                        HostValue::Number(dst2.into()),
                        HostValue::Number(def.target_priority.into()),
                    ]))
                } else {
                    Ok(HostValue::Null)
                }
            }
            _ => Err(HostError::new(format!("Unknown Units method '{name}'"))),
        }
    }
}
