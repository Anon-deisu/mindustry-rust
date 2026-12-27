// Source: core/src/mindustry/mod/ContentParser.java (Block deferred field reads)
use super::patch_fields::{Field, string};
use crate::{
    content::ContentRegistry,
    core::World,
    ctype::{ContentRef, ContentType, ContentValue},
    io::json_reader::Jval,
    type_::Category,
    world::meta::{BlockFlag, BlockGroup, BuildVisibility},
};

pub(crate) fn read_fields(
    world: &mut World,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    registry: &ContentRegistry,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    if let Some((_, value @ Jval::Object(_))) = fields.iter().find(|(name, _)| name == "consumes") {
        warnings.extend(super::patch_consumers::read_declared(
            world.resolve_block_mut(reference),
            value,
            registry,
        )?);
    }
    for (raw_name, value) in fields {
        if raw_name == "type"
            || raw_name == "research"
            || (raw_name == "consumes" && matches!(value, Jval::Object(_)))
        {
            continue;
        }
        let name = raw_name.replace(' ', "_");
        // LaunchPad declares its own lightColor, shadowing Block.lightColor.
        let launch_light_color = name == "lightColor"
            && world
                .logistics
                .definition(reference)
                .is_some_and(|definition| {
                    matches!(
                        &*definition,
                        crate::world::blocks::distribution::runtime::LogisticsBlock::LaunchPad(_)
                    )
                });
        let block = world.resolve_block_mut(reference);
        match name.as_str() {
            // A non-object consumes property is not consumed by the special
            // parser. There is no reflected Block field named consumes.
            "consumes" => warnings.push(format!(
                "Unknown field '{raw_name}' for block '{}'",
                block.content.name
            )),
            // NoPatch restricts patch transactions, not original declarations.
            "hasItems" => Field::Bool(&mut block.has_items).assign(value, registry)?,
            "hasLiquids" => Field::Bool(&mut block.has_liquids).assign(value, registry)?,
            "hasPower" => Field::Bool(&mut block.has_power).assign(value, registry)?,
            "update" => Field::Bool(&mut block.update).assign(value, registry)?,
            "hasConsumers" => Field::Bool(&mut block.has_consumers).assign(value, registry)?,
            "size" => assign_declared(Field::I32(&mut block.size), value, registry, &mut warnings)?,
            // Block.forceTeam is a Team object in Java; the native block keeps
            // its canonical TeamId, while ContentParser accepts both names and
            // numeric team ids.
            "forceTeam" => {
                block.force_team = Some(super::content_parser::parse_team(value)?.id);
            }
            "cacheLayer" => assign_cache_layer(&mut block.cache_layer, value, registry)?,
            "buildingCacheLayer" => {
                let layer = string(value)?;
                block.building_cache_layer = match layer.as_str() {
                    "under" => crate::graphics::building_cache_layer::BuildingCacheLayer::Under,
                    "normal" => crate::graphics::building_cache_layer::BuildingCacheLayer::Normal,
                    _ => return Err(format!("Unknown BuildingCacheLayer: '{layer}'")),
                };
            }
            "itemFilter" => Field::BoolVec(&mut block.item_filter).assign(value, registry)?,
            "liquidFilter" => Field::BoolVec(&mut block.liquid_filter).assign(value, registry)?,
            "mapColor" => assign_declared(
                Field::Color(&mut block.map_color),
                value,
                registry,
                &mut warnings,
            )?,
            "lightColor" if !launch_light_color => assign_declared(
                Field::Color(&mut block.light_color),
                value,
                registry,
                &mut warnings,
            )?,
            "outlineColor" => assign_declared(
                Field::Color(&mut block.outline_color),
                value,
                registry,
                &mut warnings,
            )?,
            "category" => {
                let text = string(value)?;
                block.category = Category::ALL
                    .into_iter()
                    .find(|v| v.name() == text)
                    .ok_or_else(|| format!("Unknown Category: '{text}'"))?;
            }
            "group" => block.group = group(&string(value)?)?,
            "buildVisibility" => block.build_visibility = visibility(&string(value)?)?,
            "flags" => {
                let Jval::Array(values) = value else {
                    return Err("Block flags require an array".into());
                };
                let mut flags = Vec::new();
                for value in values {
                    let flag = flag(&string(value)?)?;
                    if !flags.contains(&flag) {
                        flags.push(flag);
                    }
                }
                flags.sort_by_key(|flag| *flag as u8);
                block.flags = flags;
            }
            "databaseTabs" => {
                let add = if let Jval::Object(children) = value {
                    children
                        .iter()
                        .find(|(key, _)| key == "add")
                        .map(|(_, value)| value)
                } else {
                    None
                };
                let values = set_values(add.unwrap_or(value))?;
                let mut read = std::collections::HashSet::new();
                for value in values {
                    let key = super::patch_fields::unlockable(&string(value)?, registry)?;
                    read.insert(if key.content_type == ContentType::Block {
                        ContentValue::Block(registry.block_reference(key.id))
                    } else {
                        ContentValue::Other(key)
                    });
                }
                if add.is_some() {
                    block.content.database_tabs.extend(read);
                } else {
                    block.content.database_tabs = read;
                }
            }
            _ => {
                let known = known_field(world, reference, &name);
                let block_name = world.resolve_block(reference).content.name.clone();
                match super::patch_blocks::with_field(world, reference, &name, |field| {
                    assign_declared(field, value, registry, &mut warnings)
                }) {
                    Ok(()) => {}
                    Err(error)
                        if !known
                            && error
                                == format!("Unknown or not-yet-mapped typed field '{name}'") =>
                    {
                        warnings.push(format!(
                            "Unknown field '{raw_name}' for block '{}'",
                            block_name
                        ));
                        continue;
                    }
                    Err(error) => return Err(error),
                }
            }
        }
    }
    let block = world.resolve_block_mut(reference);
    // Vars.maxBlockSize in the pinned source.
    if block.size > 16 {
        return Err("Blocks cannot be larger than 16".into());
    }
    if fields.iter().any(|(name, _)| name == "requirements")
        && matches!(block.build_visibility, BuildVisibility::Hidden)
    {
        block.build_visibility = BuildVisibility::Shown;
    }
    Ok(warnings)
}

fn assign_declared(
    field: Field<'_>,
    value: &Jval,
    registry: &ContentRegistry,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    match field {
        Field::I32(target) => {
            if let Jval::Array(values) = value {
                let mut result = 0;
                for value in values {
                    let Jval::String(name) = value else {
                        return Err("Integer bitfield values must all be strings".into());
                    };
                    result |= env_bits(name)?;
                }
                *target = result;
                Ok(())
            } else {
                Field::I32(target).assign(value, registry)
            }
        }
        Field::ContentSet(target, kind) => {
            let add = if let Jval::Object(children) = value {
                children
                    .iter()
                    .find(|(name, _)| name == "add")
                    .map(|(_, value)| value)
            } else {
                None
            };
            let values = Jval::Array(
                set_values(add.unwrap_or(value))?
                    .into_iter()
                    .cloned()
                    .collect(),
            );
            let mut read = std::collections::HashSet::new();
            Field::ContentSet(&mut read, kind).assign(&values, registry)?;
            if add.is_some() {
                target.extend(read);
            } else {
                *target = read;
            }
            Ok(())
        }
        Field::ContentFloatMap(target, kind) => {
            if let Jval::Object(children) = value {
                if children
                    .iter()
                    .any(|(name, value)| name == "add" && matches!(value, Jval::Bool(true)))
                {
                    let entries = Jval::Object(
                        children
                            .iter()
                            .filter(|(name, _)| name != "add")
                            .cloned()
                            .collect(),
                    );
                    let mut read = std::collections::BTreeMap::new();
                    Field::ContentFloatMap(&mut read, kind).assign(&entries, registry)?;
                    target.extend(read);
                    return Ok(());
                }
            }
            Field::ContentFloatMap(target, kind).assign(value, registry)
        }
        Field::Color(color) => {
            if let Jval::Number(number) = value {
                let length = number.to_string().len();
                if length != 6 && length != 8 {
                    warnings.push(format!("Colors should be strings, not numbers: '{number}'"));
                }
            }
            Field::Color(color).assign(value, registry)
        }
        field => field.assign(value, registry),
    }
}

// Arc Json reads ObjectSet either as an array or as an object whose values
// property supplies the children. An absent/scalar values property has no
// children, while a bare scalar is not an ObjectSet input.
fn set_values(value: &Jval) -> Result<Vec<&Jval>, String> {
    match value {
        Jval::Array(values) => Ok(values.iter().collect()),
        Jval::Object(fields) => match fields.iter().find(|(name, _)| name == "values") {
            Some((_, Jval::Array(values))) => Ok(values.iter().collect()),
            Some((_, Jval::Object(values))) => Ok(values.iter().map(|(_, value)| value).collect()),
            _ => Ok(Vec::new()),
        },
        _ => Err("Expected ObjectSet array or values object".into()),
    }
}
fn env_bits(name: &str) -> Result<i32, String> {
    use crate::world::meta::env;
    Ok(match name {
        "terrestrial" => env::TERRESTRIAL,
        "space" => env::SPACE,
        "underwater" => env::UNDERWATER,
        "spores" => env::SPORES,
        "scorching" => env::SCORCHING,
        "groundOil" => env::GROUND_OIL,
        "groundWater" => env::GROUND_WATER,
        "oxygen" => env::OXYGEN,
        "any" => env::ANY,
        "none" => env::NONE,
        _ => return Err(format!("Unknown Env field '{name}'")),
    })
}

fn assign_cache_layer(
    target: &mut i32,
    value: &Jval,
    registry: &ContentRegistry,
) -> Result<(), String> {
    match value {
        Jval::Number(_) => Field::I32(target).assign(value, registry),
        Jval::String(name) => {
            *target = match name.as_str() {
                "water" => crate::graphics::cache_layer::CacheLayer::WATER,
                "mud" => crate::graphics::cache_layer::CacheLayer::MUD,
                "tar" => crate::graphics::cache_layer::CacheLayer::TAR,
                "slag" => crate::graphics::cache_layer::CacheLayer::SLAG,
                "arkycite" => crate::graphics::cache_layer::CacheLayer::ARKYCITE,
                "cryofluid" => crate::graphics::cache_layer::CacheLayer::CRYOFLUID,
                "space" => crate::graphics::cache_layer::CacheLayer::SPACE,
                "normal" => crate::graphics::cache_layer::CacheLayer::NORMAL,
                "walls" => crate::graphics::cache_layer::CacheLayer::WALLS,
                _ => return Err(format!("Unknown CacheLayer: '{name}'")),
            };
            Ok(())
        }
        _ => Err("CacheLayer must be a name or integer".into()),
    }
}

fn group(name: &str) -> Result<BlockGroup, String> {
    Ok(match name {
        "none" => BlockGroup::None,
        "walls" => BlockGroup::Walls,
        "projectors" => BlockGroup::Projectors,
        "turrets" => BlockGroup::Turrets,
        "transportation" => BlockGroup::Transportation,
        "power" => BlockGroup::Power,
        "liquids" => BlockGroup::Liquids,
        "drills" => BlockGroup::Drills,
        "units" => BlockGroup::Units,
        "logic" => BlockGroup::Logic,
        "payloads" => BlockGroup::Payloads,
        "heat" => BlockGroup::Heat,
        _ => return Err(format!("Unknown BlockGroup: '{name}'")),
    })
}
fn visibility(name: &str) -> Result<BuildVisibility, String> {
    Ok(match name {
        "hidden" => BuildVisibility::Hidden,
        "shown" => BuildVisibility::Shown,
        "debugOnly" => BuildVisibility::DebugOnly,
        "editorOnly" => BuildVisibility::EditorOnly,
        "coreZoneOnly" => BuildVisibility::CoreZoneOnly,
        "worldProcessorOnly" => BuildVisibility::WorldProcessorOnly,
        "sandboxOnly" => BuildVisibility::SandboxOnly,
        "campaignOnly" => BuildVisibility::CampaignOnly,
        "legacyLaunchPadOnly" => BuildVisibility::LegacyLaunchPadOnly,
        "notLegacyLaunchPadOnly" => BuildVisibility::NotLegacyLaunchPadOnly,
        "lightingOnly" => BuildVisibility::LightingOnly,
        "fogOnly" => BuildVisibility::FogOnly,
        _ => return Err(format!("Unknown BuildVisibility: '{name}'")),
    })
}
fn flag(name: &str) -> Result<BlockFlag, String> {
    Ok(match name {
        "core" => BlockFlag::Core,
        "storage" => BlockFlag::Storage,
        "generator" => BlockFlag::Generator,
        "turret" => BlockFlag::Turret,
        "factory" => BlockFlag::Factory,
        "repair" => BlockFlag::Repair,
        "battery" => BlockFlag::Battery,
        "reactor" => BlockFlag::Reactor,
        "extinguisher" => BlockFlag::Extinguisher,
        "drill" => BlockFlag::Drill,
        "shield" => BlockFlag::Shield,
        "launchPad" => BlockFlag::LaunchPad,
        "unitCargoUnloadPoint" => BlockFlag::UnitCargoUnloadPoint,
        "unitAssembler" => BlockFlag::UnitAssembler,
        "hasFogRadius" => BlockFlag::HasFogRadius,
        "steamVent" => BlockFlag::SteamVent,
        "blockRepair" => BlockFlag::BlockRepair,
        "synced" => BlockFlag::Synced,
        _ => return Err(format!("Unknown BlockFlag: '{name}'")),
    })
}

fn known_field(world: &World, reference: &ContentRef, name: &str) -> bool {
    use crate::world::blocks::distribution::runtime::LogisticsBlock;
    if BASE_FIELDS.contains(&name) {
        return true;
    }
    if name == "replacement"
        && matches!(
            world.resolve_block(reference).legacy,
            Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory { .. })
        )
    {
        return true;
    }
    let object_id = reference.object_id();
    if let Some(definition) = world.logistics.definitions.get(&object_id) {
        match &*definition.borrow() {
            LogisticsBlock::Router(_) => name == "speed",
            LogisticsBlock::Junction(_) => ["speed", "capacity", "displayedSpeed"].contains(&name),
            LogisticsBlock::Sorter(_) => ["cross", "invert"].contains(&name),
            LogisticsBlock::OverflowGate(_) => ["speed", "invert"].contains(&name),
            // Other concrete readers keep their own explicit field errors.
            _ => true,
        }
    } else {
        world.environment.floor(reference).is_some()
            || world.production.blocks.contains_key(&object_id)
            || world.defense.blocks.contains_key(&object_id)
            || world.defense.turrets.blocks.contains_key(&object_id)
            || world.defense.turrets.point_blocks.contains_key(&object_id)
            || world
                .defense
                .turrets
                .tractor_blocks
                .contains_key(&object_id)
    }
}

// Pinned superclass declaration names distinguish unknown properties from
// existing fields whose typed representation is not implemented yet.
const BASE_FIELDS: &[&str] = &[
    "absorbLasers",
    "acceptsItems",
    "acceptsPayload",
    "acceptsUnitPayloads",
    "albedo",
    "allDatabaseTabs",
    "allowConfigInventory",
    "allowDerelictRepair",
    "allowDiagonal",
    "allowRectanglePlacement",
    "allowResupply",
    "allowedInPayloads",
    "alwaysAllowDeposit",
    "alwaysReplace",
    "alwaysUnlocked",
    "alwaysUpdateInUnits",
    "ambientSound",
    "ambientSoundVolume",
    "armor",
    "attacks",
    "attributes",
    "autoResetEnabled",
    "barMap",
    "baseExplosiveness",
    "baseShake",
    "breakEffect",
    "breakPitchChange",
    "breakSound",
    "breakable",
    "buildCostMultiplier",
    "buildTime",
    "buildType",
    "buildVisibility",
    "buildingCacheLayer",
    "cacheLayer",
    "canOverdrive",
    "canPickup",
    "category",
    "clearOnDoubleTap",
    "clipSize",
    "commandable",
    "conductivePower",
    "configurable",
    "configurations",
    "configureSound",
    "connectedPower",
    "consPower",
    "consumeBuilder",
    "consumers",
    "consumesPower",
    "consumesTap",
    "conveyorPlacement",
    "copyConfig",
    "createRubble",
    "credit",
    "crushDamageMultiplier",
    "crushFragile",
    "customShadow",
    "customShadowRegion",
    "databaseCategory",
    "databaseTabs",
    "databaseTag",
    "deconstructDropAllLiquid",
    "deconstructThreshold",
    "delayLandingConfig",
    "depositCooldown",
    "description",
    "destroyBullet",
    "destroyBulletSameTeam",
    "destroyEffect",
    "destroyPitchMax",
    "destroyPitchMin",
    "destroySound",
    "destroySoundVolume",
    "destructible",
    "details",
    "diagonalConfigInventory",
    "displayFlow",
    "drawArrow",
    "drawCached",
    "drawCracks",
    "drawDisabled",
    "drawDynamic",
    "drawLiquidLight",
    "drawTeamOverlay",
    "dumpTime",
    "editorConfigurable",
    "emitLight",
    "enableDrawStatus",
    "envDisabled",
    "envEnabled",
    "envRequired",
    "explosivenessScale",
    "fillsTile",
    "flags",
    "flammabilityScale",
    "floating",
    "fogRadius",
    "forceDark",
    "forceTeam",
    "fullIcon",
    "fullOverride",
    "generateIcons",
    "generatedIcons",
    "group",
    "hasColor",
    "hasConsumers",
    "hasItems",
    "hasLiquids",
    "hasPower",
    "hasShadow",
    "health",
    "hideDatabase",
    "hideDetails",
    "id",
    "ignoreBuildDarkness",
    "ignoreLineRotation",
    "ignoreResizeConfig",
    "inEditor",
    "inlineDescription",
    "instantBuild",
    "instantDeconstruct",
    "instantTransfer",
    "insulated",
    "invertFlip",
    "isDuct",
    "itemCapacity",
    "itemDrop",
    "itemFilter",
    "lastConfig",
    "lightClipSize",
    "lightColor",
    "lightLiquid",
    "lightRadius",
    "liquidCapacity",
    "liquidFilter",
    "liquidPressure",
    "localizedName",
    "lockRotation",
    "logicConfigurable",
    "mapColor",
    "maxConsecutive",
    "minfo",
    "name",
    "noSideBlend",
    "noUpdateDisabled",
    "nonOptionalConsumers",
    "obstructsLight",
    "offset",
    "optionalConsumers",
    "outlineColor",
    "outlineIcon",
    "outlineRadius",
    "outlinedIcon",
    "outputFacing",
    "outputsLiquid",
    "outputsPayload",
    "outputsPower",
    "placeEffect",
    "placeOverlapRange",
    "placePitchChange",
    "placeSound",
    "placeableLiquid",
    "placeableOn",
    "placeablePlayer",
    "playerUnmineable",
    "priority",
    "privileged",
    "quickRotate",
    "rebuildable",
    "region",
    "regionRotated1",
    "regionRotated2",
    "removed",
    "replaceable",
    "requirements",
    "requiresWater",
    "researchCost",
    "researchCostMultiplier",
    "researchCostMultipliers",
    "rotate",
    "rotateDraw",
    "rotateDrawEditor",
    "saveConfig",
    "saveData",
    "scaledHealth",
    "schematicPriority",
    "selectScroll",
    "selectionColumns",
    "selectionRows",
    "selectionSize",
    "separateItemCapacity",
    "shownPlanets",
    "size",
    "sizeOffset",
    "solid",
    "solidifes",
    "squareSprite",
    "stats",
    "subclass",
    "suppressable",
    "swapDiagonalPlacement",
    "sync",
    "targetable",
    "teamPassable",
    "teamRegion",
    "teamRegions",
    "techNode",
    "techNodes",
    "timerDump",
    "timers",
    "uiIcon",
    "underBullets",
    "unitCapModifier",
    "unitMoveBreakable",
    "unloadable",
    "unlocked",
    "update",
    "updateConsumers",
    "updateInUnits",
    "useColor",
    "variantRegions",
    "variantShadowRegions",
    "variants",
    "visualRotationOffset",
];
