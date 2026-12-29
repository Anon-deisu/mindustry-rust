// Source: core/src/mindustry/game/{Team,Teams,Rules}.java
// Team.data(), state.teams.get() and the active/present Seq entries refer to
// one TeamData. A script can keep that object, its Seq or a type bucket.
use super::{
    GameHost, HostError, HostHandle, HostReference, HostValue, bool_value, network_host, number_arg,
    number_value, rules,
};
use crate::{
    ContentId, TeamId,
    ctype::{ContentRef, ContentType},
    game::{
        BlockPlan, BlockPlanRef, TeamData, TeamRules, Teams,
        teams::{TeamHandle, UnitBuckets},
    },
};
use std::{collections::VecDeque, rc::Rc};

#[derive(Clone, Debug)]
pub(super) enum TeamBinding {
    Teams(TeamHandle<Teams>, Part),
    Rules(TeamHandle<TeamRules>, Option<TeamId>),
    Plan(BlockPlanRef),
}

#[derive(Clone, Debug)]
pub(super) enum Part {
    Root,
    Data(TeamId),
    Active,
    Present,
    Bosses,
    Cores(TeamId),
    Units(TeamId),
    Players(TeamId),
    Plans(TeamId),
    BuildingTypes(TeamId),
    Buildings(TeamId, Option<ContentRef>),
    Enemies(TeamId, TeamHandle<Vec<TeamId>>),
    Counts(TeamId, TeamHandle<Vec<i32>>),
    Types(TeamId, TeamHandle<UnitBuckets>, Option<ContentId>),
}

fn group(owner: &TeamHandle<Teams>, part: Part) -> HostValue {
    use Part::*;
    let class = match &part {
        Root => "mindustry.game.Teams",
        Data(_) => "mindustry.game.Teams.TeamData",
        Plans(_) => "arc.struct.Queue",
        BuildingTypes(_) => "arc.struct.ObjectMap",
        Enemies(..) => "mindustry.game.Team[]",
        Counts(..) => "int[]",
        Types(_, _, None) => "arc.struct.Seq[]",
        _ => "arc.struct.Seq",
    };
    let key = match &part {
        Root => "root".into(),
        Data(team) => format!("data:{team}"),
        Active => "active".into(),
        Present => "present".into(),
        Bosses => "bosses".into(),
        Cores(team) => format!("cores:{team}"),
        Units(team) => format!("units:{team}"),
        Players(team) => format!("players:{team}"),
        Plans(team) => format!("plans:{team}"),
        BuildingTypes(team) => format!("building-types:{team}"),
        Buildings(team, None) => format!("buildings:{team}"),
        Buildings(team, Some(block)) => format!("buildings:{team}:{}", block.object_id()),
        Enemies(team, array) => format!("enemies:{team}:{:p}", Rc::as_ptr(array)),
        Counts(team, array) => format!("counts:{team}:{:p}", Rc::as_ptr(array)),
        Types(team, array, None) => format!("types:{team}:{:p}", Rc::as_ptr(array)),
        Types(team, array, Some(id)) => format!("bucket:{team}:{:p}:{id}", Rc::as_ptr(array)),
    };
    HostHandle::new(class, format!("teams:{:p}:{key}", Rc::as_ptr(owner)))
        .retaining(HostReference::TeamData(TeamBinding::Teams(owner.clone(), part)))
}

fn rule(owner: &TeamHandle<TeamRules>, team: Option<TeamId>) -> HostValue {
    let class = match team {
        Some(_) => "mindustry.game.Rules.TeamRule",
        None => "mindustry.game.Rules.TeamRules",
    };
    HostHandle::new(class, format!("team-rules:{:p}:{team:?}", Rc::as_ptr(owner)))
        .retaining(HostReference::TeamData(TeamBinding::Rules(owner.clone(), team)))
}

fn plan(reference: &BlockPlanRef) -> HostValue {
    HostHandle::new("mindustry.game.Teams.BlockPlan", format!("block-plan:{}", reference.allocation_id()))
        .retaining(HostReference::TeamData(TeamBinding::Plan(reference.clone())))
}

pub(super) fn new_plan(args: &[HostValue]) -> Result<HostValue, HostError> {
    let [_, _, _, HostValue::Object(block), config] = args else {
        return Err(HostError::new("Expected BlockPlan(x, y, rotation, block, config)"));
    };
    let entry = BlockPlan::new(
        number_arg(args, 0)? as i32,
        number_arg(args, 1)? as i32,
        number_arg(args, 2)? as i32 as i16,
        block.block()?.clone(),
        GameHost::packet_object(config)?,
    );
    Ok(plan(&entry.into()))
}

// Source: Arc/arc-core/src/arc/struct/Queue.java
fn plans(
    queue: &mut VecDeque<BlockPlanRef>,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    let empty = || HostError::new("Queue is empty.");
    let bounds = || HostError::new("Block plan index out of bounds");
    Ok(match (name, args) {
        ("size", []) => HostValue::Number(queue.len() as f64),
        ("isEmpty", []) => HostValue::Bool(queue.is_empty()),
        ("first", []) => plan(queue.front().ok_or_else(empty)?),
        ("last", []) => plan(queue.back().ok_or_else(empty)?),
        ("get", [_]) => plan(queue.get(number_arg(args, 0)? as i32 as usize).ok_or_else(bounds)?),
        ("removeFirst", []) => plan(&queue.pop_front().ok_or_else(empty)?),
        ("removeLast", []) => plan(&queue.pop_back().ok_or_else(empty)?),
        ("removeIndex", [_]) => {
            let i = number_arg(args, 0)? as i32 as usize;
            plan(&queue.remove(i).ok_or_else(bounds)?)
        }
        ("add" | "addLast" | "addFirst", [HostValue::Object(handle)]) => {
            let Some(HostReference::TeamData(TeamBinding::Plan(entry))) = &handle.reference else {
                return Err(HostError::new("Expected BlockPlan"));
            };
            if name == "addFirst" {
                queue.push_front(entry.clone());
            } else {
                queue.push_back(entry.clone());
            }
            HostValue::Undefined
        }
        ("clear", []) => {
            queue.clear();
            HostValue::Undefined
        }
        ("ensureCapacity", [_]) => {
            let additional = number_arg(args, 0)? as i32;
            if additional > 0 {
                queue.reserve(additional as usize);
            }
            HostValue::Undefined
        }
        ("shrink", []) | ("toArray", []) => {
            if name == "shrink" {
                queue.shrink_to_fit();
            }
            HostValue::Array(queue.iter().map(plan).collect())
        }
        _ => return Err(HostError::new(format!("Unknown Queue member '{name}'"))),
    })
}

fn object(args: &[HostValue], index: usize) -> Result<&HostHandle, HostError> {
    match args.get(index) {
        Some(HostValue::Object(handle)) => Ok(handle),
        _ => Err(HostError::new(format!("Expected object at argument {index}"))),
    }
}

fn team(args: &[HostValue], index: usize) -> Result<TeamId, HostError> {
    Ok(object(args, index)?.team()?.id)
}

fn unit_type(args: &[HostValue]) -> Result<ContentId, HostError> {
    match GameHost::parse_content(object(args, 0)?)? {
        (ContentType::Unit, id) => Ok(id),
        _ => Err(HostError::new("Expected UnitType")),
    }
}

fn index(name: &str, length: usize) -> Result<usize, HostError> {
    name.parse::<usize>()
        .ok()
        .filter(|&i| i < length)
        .ok_or_else(|| HostError::new(format!("Array index {name} out of bounds for length {length}")))
}

fn array<T>(
    values: &[T],
    name: &str,
    convert: impl Fn(usize, &T) -> HostValue,
) -> Result<HostValue, HostError> {
    if name == "length" {
        return Ok(HostValue::Number(values.len() as f64));
    }
    let i = index(name, values.len())?;
    Ok(convert(i, &values[i]))
}

pub(super) fn seq<T>(
    values: &[T],
    ordered: bool,
    convert: impl Fn(&T) -> HostValue,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    match name {
        "size" => Ok(HostValue::Number(values.len() as f64)),
        "ordered" => Ok(HostValue::Bool(ordered)),
        "items" | "toArray" => Ok(HostValue::Array(values.iter().map(convert).collect())),
        "isEmpty" => Ok(HostValue::Bool(values.is_empty())),
        "any" => Ok(HostValue::Bool(!values.is_empty())),
        "first" | "peek" | "get" => {
            let entry = match name {
                "first" => values.first(),
                "peek" => values.last(),
                _ => values.get(number_arg(args, 0)? as i32 as usize),
            };
            entry.map(convert).ok_or_else(|| HostError::new(format!(
                "Seq.{name} index out of bounds for size {}", values.len()
            )))
        }
        _ => Err(HostError::new(format!("Unknown Seq member '{name}'"))),
    }
}

impl GameHost<'_> {
    pub(super) fn teams_value(&mut self) -> HostValue {
        group(&self.logic.state.teams.owner.handle(), Part::Root)
    }

    pub(super) fn team_rules_value(&mut self) -> HostValue {
        rule(&self.logic.state.rules.teams.owner.handle(), None)
    }

    pub(super) fn team_data_method(
        &mut self,
        id: TeamId,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let state = &mut self.logic.state;
        match (name, args) {
            ("rules", []) => {
                state.rules.teams.get(id);
                Ok(rule(&state.rules.teams.owner.handle(), Some(id)))
            }
            ("data" | "cores", []) => {
                state.teams.get_mut(id);
                let part = if name == "data" { Part::Data(id) } else { Part::Cores(id) };
                Ok(group(&state.teams.owner.handle(), part))
            }
            _ => Err(HostError::new(format!("No matching Team method '{name}'"))),
        }
    }

    pub(super) fn rules_method(
        &self,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        let rules = &self.logic.state.rules;
        match (name, args) {
            ("mode", []) => Ok(network_host::mode_value(rules.mode())),
            ("hasEnv", [_]) => Ok(HostValue::Bool(rules.has_env(number_arg(args, 0)? as i32))),
            ("isBanned", [HostValue::Object(handle)]) => {
                Ok(HostValue::Bool(match Self::parse_content(handle)? {
                    (ContentType::Unit, id) => rules.is_unit_banned(id),
                    (ContentType::Block, _) => rules.is_block_banned(handle.block()?),
                    _ => return Err(HostError::new("Expected Block or UnitType")),
                }))
            }
            (_, [_]) => {
                let id = team(args, 0)?;
                let value = match name {
                    "buildRadius" => rules.build_radius(id),
                    "unitBuildSpeed" => rules.unit_build_speed(id),
                    "unitCost" => rules.unit_cost(id),
                    "unitDamage" => rules.unit_damage(id),
                    "unitHealth" => rules.unit_health(id),
                    "unitCrashDamage" => rules.unit_crash_damage(id),
                    "unitMineSpeed" => rules.unit_mine_speed(id),
                    "blockHealth" => rules.block_health(id),
                    "blockDamage" => rules.block_damage(id),
                    "buildSpeed" => rules.build_speed(id),
                    "unitActivationDelay" => rules.unit_activation_delay(id),
                    "isInfiniteResources" => return Ok(HostValue::Bool(rules.is_infinite_resources(id))),
                    _ => return Err(HostError::new(format!("Unknown Rules method '{name}'"))),
                };
                Ok(HostValue::Number(value.into()))
            }
            _ => Err(HostError::new(format!("No matching Rules method '{name}'"))),
        }
    }
}

impl TeamBinding {
    pub(super) fn get(&self, host: &mut GameHost<'_>, name: &str) -> Result<HostValue, HostError> {
        if let Self::Plan(reference) = self {
            let plan = reference.borrow();
            return Ok(match name {
                "x" => HostValue::Number(plan.x.into()),
                "y" => HostValue::Number(plan.y.into()),
                "rotation" => HostValue::Number(plan.rotation.into()),
                "block" => GameHost::block_value(&plan.block),
                "config" => plan.config.as_deref().map_or(HostValue::Null, |value| {
                    GameHost::packet_value(&host.logic.world, value)
                }),
                "removed" => HostValue::Bool(plan.removed),
                _ => return Err(HostError::new(format!("Unknown BlockPlan field '{name}'"))),
            });
        }
        if let Self::Rules(owner, Some(id)) = self {
            let previous = owner.borrow();
            let table = previous.as_ref().unwrap_or(&host.logic.state.rules.teams);
            return rules::team_get(table.get(*id), name);
        }
        self.call(host, name, &[])
    }

    pub(super) fn set(
        &self,
        host: &mut GameHost<'_>,
        name: &str,
        value: HostValue,
    ) -> Result<(), HostError> {
        match self {
            Self::Plan(reference) => {
                if name != "removed" {
                    return Err(HostError::new(format!("Cannot write BlockPlan field '{name}'")));
                }
                reference.borrow_mut().removed = bool_value(value)?;
                Ok(())
            }
            Self::Rules(owner, Some(id)) => {
                let mut previous = owner.borrow_mut();
                let table = previous.as_mut().unwrap_or(&mut host.logic.state.rules.teams);
                rules::team_set(table.get_mut(*id), name, value)
            }
            Self::Teams(owner, part) => {
                let mut previous = owner.borrow_mut();
                let teams = previous.as_mut().unwrap_or(&mut host.logic.state.teams);
                match (part, name) {
                    (Part::Data(id), "unitCount") => {
                        teams.get_mut(*id).unit_counts.borrow_mut().unit_count = number_value(value)? as i32;
                    }
                    (Part::Data(id), "unitCap") => {
                        teams.get_mut(*id).building_index.borrow_mut().unit_cap = number_value(value)? as i32;
                    }
                    (Part::Data(id), "lastCore") => {
                        teams.get_mut(*id).last_core = match value {
                            HostValue::Null => None,
                            HostValue::Object(build) => Some(build.building()?.clone()),
                            _ => return Err(HostError::new("Expected CoreBuild")),
                        };
                    }
                    (Part::Counts(id, handle), _) => {
                        let mut old = handle.borrow_mut();
                        let mut counts = teams.get_mut(*id).unit_counts.borrow_mut();
                        let values = old.as_mut().unwrap_or(&mut counts.type_counts);
                        let i = index(name, values.len())?;
                        values[i] = number_value(value)? as i32;
                    }
                    (Part::Enemies(id, handle), _) => {
                        let mut old = handle.borrow_mut();
                        let values = old.as_mut().unwrap_or(&mut teams.get_mut(*id).core_enemies);
                        let i = index(name, values.len())?;
                        values[i] = GameHost::team(value)?;
                    }
                    _ => return Err(HostError::new(format!("Cannot write team field '{name}'"))),
                }
                Ok(())
            }
            Self::Rules(_, None) => Err(HostError::new(format!("Unknown TeamRules field '{name}'"))),
        }
    }

    pub(super) fn call(
        &self,
        host: &mut GameHost<'_>,
        name: &str,
        args: &[HostValue],
    ) -> Result<HostValue, HostError> {
        use Part::*;
        let Self::Teams(owner, part) = self else {
            if let Self::Rules(owner, None) = self
                && name == "get" && args.len() == 1
            {
                let id = team(args, 0)?;
                let previous = owner.borrow();
                let table = previous.as_ref().unwrap_or(&host.logic.state.rules.teams);
                table.get(id);
                return Ok(rule(owner, Some(id)));
            }
            return Err(HostError::new(format!("Unknown TeamRules method '{name}'")));
        };
        // updateTeamStats uses the global Groups and Team.data() in Java.
        if matches!(part, Root) && name == "updateTeamStats" && args.is_empty() {
            host.logic.refresh_team_stats();
            return Ok(HostValue::Undefined);
        }
        let logic = &mut host.logic;
        let mut previous = owner.borrow_mut();
        let teams = previous.as_mut().unwrap_or(&mut logic.state.teams);
        let rules = &logic.state.rules;
        let as_data = |&id: &TeamId| group(owner, Data(id));
        match part {
            Root => {
                let num = |i| number_arg(args, i).map(|n| n as f32);
                let result = match (name, args) {
                    ("active", []) => group(owner, Active),
                    ("present", []) => group(owner, Present),
                    ("bosses", []) => group(owner, Bosses),
                    ("get" | "getOrNull", [_]) => {
                        let id = team(args, 0)?;
                        if name == "getOrNull" && teams.get(id).is_none() {
                            return Ok(HostValue::Null);
                        }
                        teams.get_mut(id);
                        group(owner, Data(id))
                    }
                    ("getActive", []) => {
                        teams.get_active(rules);
                        group(owner, Active)
                    }
                    ("playerCores", []) | ("cores", [_]) => {
                        let id = if args.is_empty() { rules.default_team } else { team(args, 0)? };
                        teams.get_mut(id);
                        group(owner, Cores(id))
                    }
                    ("isActive", [_]) => HostValue::Bool(teams.get_mut(team(args, 0)?).active(rules)),
                    ("canInteract", [_, _]) => {
                        HostValue::Bool(Teams::can_interact(team(args, 0)?, team(args, 1)?))
                    }
                    ("updateActive", [_]) => {
                        teams.update_active(team(args, 0)?, rules);
                        HostValue::Undefined
                    }
                    ("registerCore" | "unregisterCore", [HostValue::Object(core)]) => {
                        let reference = core.building()?;
                        let id = logic.world.resolve_building_ref(&logic.units, reference, None).team;
                        if name == "registerCore" {
                            teams.register_core(id, reference.clone(), rules);
                        } else {
                            teams.unregister_core(id, reference, rules);
                        }
                        HostValue::Undefined
                    }
                    ("closestCore" | "closestEnemyCore", [_, _, _]) => {
                        let (x, y, id) = (num(0)?, num(1)?, team(args, 2)?);
                        teams.get_mut(id);
                        let core = if name == "closestCore" {
                            teams.closest_core(x, y, id, &logic.world, &logic.units)
                        } else {
                            teams.closest_enemy_core(x, y, id, &logic.world, &logic.units)
                        };
                        core.map_or(HostValue::Null, |core| GameHost::building_value(&core.reference))
                    }
                    ("anyEnemyCoresWithinBuildRadius", [_, _, _]) => {
                        HostValue::Bool(teams.any_enemy_cores_within_build_radius(
                            team(args, 0)?, num(1)?, num(2)?, rules, &logic.world, &logic.units,
                        ))
                    }
                    ("anyEnemyCoresWithin", [_, _, _, _]) => {
                        HostValue::Bool(teams.any_enemy_cores_within(
                            team(args, 0)?, num(1)?, num(2)?, num(3)?, rules, &logic.world, &logic.units,
                        ))
                    }
                    _ => return Err(HostError::new(format!("Unknown Teams member '{name}'"))),
                };
                Ok(result)
            }
            Data(id) => {
                let data = teams.get_mut(*id);
                if name == "getClustered" && args.len() == 2 {
                    let count = data.get_clustered(
                        number_arg(args, 0)? as f32,
                        number_arg(args, 1)? as f32,
                        logic.time.time,
                        |reference| {
                            let unit = logic.units.resolve_ref(&logic.world, reference, None);
                            (unit.x, unit.y, unit.is_flying())
                        },
                    );
                    return Ok(HostValue::Number(count.into()));
                }
                data_member(owner, data, rules, logic.units.content_unit_count, name, args)
            }
            Active => seq(&teams.active, true, as_data, name, args),
            Present => seq(&teams.present, true, as_data, name, args),
            Bosses => seq(&teams.bosses, true, GameHost::unit_value, name, args),
            Cores(id) => seq(teams.cores(*id), true, GameHost::building_value, name, args),
            Units(id) => seq(&teams.get_mut(*id).units, false, GameHost::unit_value, name, args),
            Players(id) => seq(&teams.get_mut(*id).players, false, GameHost::player_value, name, args),
            Plans(id) => plans(&mut teams.data(*id).plans.borrow_mut(), name, args),
            BuildingTypes(id) => {
                let index = teams.data(*id).building_index.borrow();
                let by_type = &index.building_types;
                Ok(match (name, args) {
                    ("size", []) => HostValue::Number(by_type.len() as f64),
                    ("isEmpty", []) => HostValue::Bool(by_type.is_empty()),
                    ("containsKey", [HostValue::Object(block)]) => {
                        HostValue::Bool(by_type.contains_key(block.block()?))
                    }
                    ("get", [HostValue::Object(block)]) => {
                        let block = block.block()?;
                        if by_type.contains_key(block) {
                            group(owner, Buildings(*id, Some(block.clone())))
                        } else {
                            HostValue::Null
                        }
                    }
                    _ => return Err(HostError::new(format!("Unknown buildingTypes member '{name}'"))),
                })
            }
            Buildings(id, None) => {
                seq(&teams.get_mut(*id).buildings(), false, GameHost::building_value, name, args)
            }
            Buildings(id, Some(block)) => {
                seq(&teams.get_mut(*id).get_buildings(block), false, GameHost::building_value, name, args)
            }
            Enemies(id, handle) => {
                let old = handle.borrow();
                let values = old.as_ref().unwrap_or(&teams.get_mut(*id).core_enemies);
                array(values, name, |_, &id| GameHost::team_value(id))
            }
            Counts(id, handle) => {
                let old = handle.borrow();
                let counts = teams.get_mut(*id).unit_counts.borrow();
                let values = old.as_ref().unwrap_or(&counts.type_counts);
                array(values, name, |_, &n| HostValue::Number(n.into()))
            }
            Types(id, handle, kind) => {
                let old = handle.borrow();
                let types = old.as_ref().unwrap_or(&teams.get_mut(*id).units_by_type);
                match kind {
                    Some(kind) => {
                        let bucket = types[*kind as usize].as_ref().unwrap();
                        seq(bucket, true, GameHost::unit_value, name, args)
                    }
                    None => array(types, name, |i, bucket| {
                        bucket.as_ref().map_or(HostValue::Null, |_| {
                            group(owner, Types(*id, handle.clone(), Some(i as ContentId)))
                        })
                    }),
                }
            }
        }
    }
}

fn data_member(
    owner: &TeamHandle<Teams>,
    data: &mut TeamData,
    rules: &crate::game::Rules,
    unit_count: usize,
    name: &str,
    args: &[HostValue],
) -> Result<HostValue, HostError> {
    use Part::*;
    let id = data.team;
    Ok(match (name, args) {
        ("team", []) => GameHost::team_value(id),
        ("cores", []) => group(owner, Cores(id)),
        ("lastCore", []) => data.last_core.as_ref().map_or(HostValue::Null, GameHost::building_value),
        ("coreEnemies", []) => group(owner, Enemies(id, data.enemy_owner.handle())),
        ("units", []) => group(owner, Units(id)),
        ("players", []) => group(owner, Players(id)),
        ("plans", []) => group(owner, Plans(id)),
        ("buildingTypes", []) => group(owner, BuildingTypes(id)),
        ("buildings", []) => group(owner, Buildings(id, None)),
        ("getBuildings", [HostValue::Object(block)]) => {
            let block = block.block()?;
            drop(data.get_buildings(block));
            group(owner, Buildings(id, Some(block.clone())))
        }
        ("getCount", [HostValue::Object(block)]) => HostValue::Number(data.get_count(block.block()?) as f64),
        ("unitCap", []) => HostValue::Number(data.unit_cap().into()),
        ("unitCount", []) => HostValue::Number(data.unit_count().into()),
        ("typeCounts", []) => {
            let mut counts = data.unit_counts.borrow_mut();
            if counts.type_counts.is_empty() {
                HostValue::Null
            } else {
                group(owner, Counts(id, counts.count_owner.handle()))
            }
        }
        ("unitsByType", []) => {
            if data.units_by_type.is_empty() {
                HostValue::Null
            } else {
                group(owner, Types(id, data.type_owner.handle(), None))
            }
        }
        ("unitCache" | "getUnits", [_]) => {
            let kind = unit_type(args)?;
            if data.unit_cache(kind).is_none() {
                HostValue::Null
            } else {
                group(owner, Types(id, data.type_owner.handle(), Some(kind)))
            }
        }
        ("countType", [_]) => HostValue::Number(data.count_type(unit_type(args)?).into()),
        ("updateCount", [HostValue::Null, _]) => HostValue::Undefined,
        ("updateCount", [_, _]) => {
            data.update_count(unit_type(args)?, number_arg(args, 1)? as i32, unit_count);
            HostValue::Undefined
        }
        ("active", []) => HostValue::Bool(data.active(rules)),
        ("hasCore", []) => HostValue::Bool(data.has_core()),
        ("isAlive", []) => HostValue::Bool(data.is_alive()),
        ("noCores", []) => HostValue::Bool(data.no_cores()),
        ("core", []) => data.core().map_or(HostValue::Null, GameHost::building_value),
        ("hasAI", []) => HostValue::Bool(data.has_ai(rules)),
        _ => return Err(HostError::new(format!("Unknown TeamData member '{name}'"))),
    })
}
