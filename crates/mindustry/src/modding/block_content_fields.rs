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

pub(super) fn read_fields(
    world: &mut World,
    reference: &ContentRef,
    fields: &[(String, Jval)],
    registry: &mut ContentRegistry,
    assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
    mut status_reader: Option<super::floor_content::StatusReader<'_, '_>>,
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    super::repair_content::begin_declaration(world, reference);
    if let Some((_, value @ Jval::Object(_))) = fields.iter().find(|(name, _)| name == "consumes") {
        warnings.extend(super::patch_consumers::read_declared_with_assets(
            world.resolve_block_mut(reference),
            value,
            registry,
            assets,
        )?);
    }
    super::logic_content::begin_declaration(world, reference, assets.headless);
    super::drill_content::begin_declaration(world, reference);
    let door = super::door_content::is_door(world, reference);
    let tractor = world.defense.turrets.tractor_blocks.get(&reference.object_id()).cloned();
    let special_turret = tractor.is_some()
        || world.defense.turrets.point_blocks.contains_key(&reference.object_id());
    let wall = super::wall_content::begin_declaration(world, reference);
    let (shockwave, shock_mine) = world.defense.blocks.get(&reference.object_id())
        .map_or((false, false), |definition| {
            use crate::world::blocks::defense::runtime::DefenseBlock;
            let block = definition.borrow();
            (matches!(&*block, DefenseBlock::Shockwave(_)), matches!(&*block, DefenseBlock::ShockMine(_)))
        });
    let crafter = world.production.blocks.get(&reference.object_id())
        .filter(|definition| super::crafter_content::accepts(&definition.borrow()))
        .cloned();
    if let Some(definition) = &crafter {
        super::crafter_content::begin_declaration(definition, fields);
    }
    for (raw_name, value) in fields {
        if raw_name == "type"
            || raw_name == "research"
            || (raw_name == "consumes" && matches!(value, Jval::Object(_)))
        {
            continue;
        }
        let name = raw_name.replace(' ', "_");
        if door && super::door_content::read_region(&name, value, assets.headless)? {
            continue;
        }
        if (shockwave && name == "heatRegion") || (shock_mine && name == "teamRegion") {
            // @Load replaces the declared regions with "@-heat" and "@-team-top".
            if !assets.headless {
                string(value)?;
            }
            continue;
        }
        if special_turret && super::special_turret_content::read_region(
            tractor.is_some(), &name, value, assets.headless,
        )? {
            continue;
        }
        if name == "sizedRegions"
            && super::floor_content::read_sized_regions(world, reference, value, assets.headless)?
        {
            continue;
        }
        if name == "status" && !matches!(value, Jval::String(_))
            && (world.resolve_block(reference).is_floor() || tractor.is_some())
        {
            let status = super::floor_content::inline_status(
                value, status_reader.as_mut(), registry, assets, &mut warnings,
            )?;
            if let Some(turret) = &tractor {
                turret.borrow_mut().status = Some(status);
            } else {
                world.floor_mut(reference).unwrap().status = Some(status);
            }
            continue;
        }
        if name == "drawer" && super::power_content::assign_drawer(
            world, reference, value, registry, assets, &mut warnings,
        )? {
            continue;
        }
        if matches!(name.as_str(), "lightsRegion" | "topRegion" | "timerUse" | "timerFuel")
            && super::reactor_content::read_field(world, reference, &name, value, registry, assets.headless)?
        {
            continue;
        }
        if super::energy_content::read_field(
            world, reference, &name, value, registry, assets, &mut warnings,
        )? {
            continue;
        }
        if name == "drawer" && super::heat_content::is_conductor(world, reference) {
            super::heat_content::read_conductor_drawer(world, reference, value, registry, &mut warnings)?;
            continue;
        }
        if matches!(name.as_str(), "topRegion" | "drawer")
            && super::mend_content::read_field(
                world, reference, &name, value, registry, assets.headless, &mut warnings,
            )?
        {
            continue;
        }
        if name == "drawer" && super::pump_content::assign_drawer(
            world, reference, value, registry, &mut warnings,
        )? {
            continue;
        }
        if super::barrier_content::read_field(
            world, reference, &name, value, registry, assets, &mut warnings,
        )? {
            continue;
        }
        if matches!(name.as_str(), "drawer" | "itemConsumer" | "timerUse" | "consItems")
            && super::separator_content::read_field(
                world, reference, &name, value, registry, assets, &mut warnings,
            )?
        {
            continue;
        }
        // Both subclasses declare lightColor, shadowing Block.lightColor.
        let subclass_light_color = name == "lightColor"
            && world.logistics.definition(reference).is_some_and(|definition| {
                use crate::world::blocks::distribution::runtime::LogisticsBlock;
                matches!(&*definition, LogisticsBlock::LaunchPad(_) | LogisticsBlock::NuclearReactor(_))
            });
        if let Some(definition) = &crafter {
            if super::crafter_content::read_field(
                definition, &name, value, registry,
                !world.resolve_block(reference).content.is_patch_content(), &mut warnings,
            )? {
                continue;
            }
        }
        if matches!(name.as_str(), "shadow" | "large" | "region" | "customShadowRegion"
            | "variantRegions" | "variantShadowRegions")
            && super::tree_content::read_region(world, reference, &name, value, assets.headless)?
        {
            continue;
        }
        if matches!(name.as_str(), "topRegion" | "baseRegion" | "glowRegion" | "region"
            | "customShadowRegion" | "teamRegion" | "teamRegions" | "variantRegions"
            | "variantShadowRegions" | "uiIcon" | "fullIcon")
            && read_overdrive_radar_region(world, reference, &name, value, assets.headless)?
        {
            continue;
        }
        if let Some(handle) = &wall {
            if super::wall_content::read_field(
                handle, world.blocks.resolve_mut(reference), &name, value, registry, assets, &mut warnings,
            )? {
                continue;
            }
        }
        if matches!(name.as_str(), "laser" | "laserEnd")
            && super::power_sandbox_content::read_region(world, reference, value, assets.headless)?
        {
            continue;
        }
        if matches!(name.as_str(), "laser" | "laserEnd" | "arrow" | "topRegion")
            && super::beam_power_content::read_region(world, reference, &name, value, assets.headless)?
        {
            continue;
        }
        if name == "plans" && super::unit_factory_content::read_plans(world, reference, value, registry)? {
            continue;
        }
        if name == "upgrades" && super::reconstructor_content::read_upgrades(world, reference, value, registry)? {
            continue;
        }
        if name == "maxTextLength"
            && super::logic_content::read_text_limit(world, reference, value, registry)?
        {
            continue;
        }
        if name == "plans" && super::assembler_content::read_plans(world, reference, value, registry)? {
            continue;
        }
        if super::drill_content::read_field(world, reference, &name, value, registry)? {
            continue;
        }
        if matches!(name.as_str(), "size" | "cliffs" | "variantRegions")
            && super::ground_content::read_field(world, reference, &name, value, registry, assets.headless)?
        {
            continue;
        }
        if name == "letterRegions"
            && super::overlay_content::read_regions(world, reference, value, assets.headless)?
        {
            continue;
        }
        if matches!(name.as_str(), "botRegion" | "centerRegion" | "region" | "variantRegions")
            && super::prop_content::read_plant_region(world, reference, &name, value, assets.headless)?
        {
            continue;
        }
        if matches!(name.as_str(), "thruster1" | "thruster2")
            && read_core_thruster(world, reference, value, assets.headless)?
        {
            continue;
        }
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
            "size" => assign_declared(Field::I32(&mut block.size), value, registry, assets, &mut warnings)?,
            "itemFilter" => Field::BoolVec(&mut block.item_filter).assign(value, registry)?,
            "liquidFilter" => Field::BoolVec(&mut block.liquid_filter).assign(value, registry)?,
            "cacheLayer" if block.is_floor() => {
                block.cache_layer = super::floor_content::cache_layer(&string(value)?)?;
            }
            "mapColor" => assign_declared(
                Field::Color(&mut block.map_color),
                value,
                registry,
                assets,
                &mut warnings,
            )?,
            "lightColor" if !subclass_light_color => assign_declared(
                Field::Color(&mut block.light_color),
                value,
                registry,
                assets,
                &mut warnings,
            )?,
            "outlineColor" => assign_declared(
                Field::Color(&mut block.outline_color),
                value,
                registry,
                assets,
                &mut warnings,
            )?,
            "category" => {
                let text = string(value)?;
                block.category = category(&text)?;
            }
            "group" => block.group = group(&string(value)?)?,
            "buildVisibility" => block.build_visibility = visibility(&string(value)?)?,
            "flags" => {
                let Jval::Array(values) = value else {
                    return Err("Block flags require an array".into());
                };
                block.flags = parse_flags(values)?;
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
                    read.insert(registry.value(key));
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
                    match field {
                        field @ Field::OptionalContent(_, ContentType::Bullet) if shock_mine && name == "bullet" => {
                            assets.assign_bullet(field, value, registry, &mut warnings)
                        }
                        // The Color class parser runs for an explicit null as well.
                        Field::OptionalColor(target) if name == "shieldColor" => {
                            *target = Some(read_color(value, &mut warnings)?);
                            Ok(())
                        }
                        field => assign_declared(field, value, registry, assets, &mut warnings),
                    }
                }) {
                    Ok(()) => {},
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
    super::separator_content::check_results(world, reference)?;
    if matches!(world.blocks.class(reference),
        crate::world::BlockClass::TiledFloor | crate::world::BlockClass::TiledWall)
    {
        super::floor_content::check_sized_regions(world, reference)?;
    }
    Ok(warnings)
}

// ContentParser reads these before Block.load and the generated @Load assignments.
fn read_overdrive_radar_region(
    world: &World, reference: &ContentRef, name: &str, value: &Jval, headless: bool,
) -> Result<bool, String> {
    use crate::world::blocks::defense::runtime::DefenseBlock;
    let Some(handle) = world.defense.blocks.get(&reference.object_id()) else { return Ok(false) };
    let mut definition = handle.borrow_mut();
    let declared = match &mut *definition {
        DefenseBlock::Overdrive(config) if !matches!(name, "baseRegion" | "glowRegion") => {
            &mut config.declared_regions
        }
        DefenseBlock::Radar(config) if name != "topRegion" => &mut config.declared_regions,
        _ => return Ok(false),
    };
    let values = match name {
        "teamRegions" | "variantRegions" | "variantShadowRegions" => match value {
            Jval::Array(values) => values.as_slice(),
            Jval::Null => &[],
            _ => return Err(format!("Expected a TextureRegion array for '{name}'")),
        },
        _ => std::slice::from_ref(value),
    };
    if !headless {
        for value in values {
            let sprite = string(value)?;
            if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
                declared.push(sprite);
            }
        }
    }
    Ok(true)
}

fn read_core_thruster(
    world: &World, reference: &ContentRef, value: &Jval, headless: bool,
) -> Result<bool, String> {
    use crate::world::blocks::distribution::runtime::LogisticsBlock;
    let Some(handle) = world.logistics.definitions.get(&reference.object_id()) else {
        return Ok(false);
    };
    let mut definition = handle.borrow_mut();
    let LogisticsBlock::Core(core) = &mut *definition else { return Ok(false) };
    if !headless {
        let sprite = string(value)?;
        if sprite.strip_prefix("icon-").and_then(crate::ui::fonts::icon_code).is_none() {
            core.declared_thrusters.push(sprite);
        }
    }
    Ok(true)
}

fn read_color(value: &Jval, warnings: &mut Vec<String>) -> Result<crate::arc::graphics::Color, String> {
    if let Jval::Number(number) = value {
        let length = number.to_string().len();
        if length != 6 && length != 8 {
            warnings.push(format!("Colors should be strings, not numbers: '{number}'"));
        }
    }
    super::patch_fields::color(value)
}

fn assign_declared(
    field: Field<'_>,
    value: &Jval,
    registry: &ContentRegistry,
    assets: &mut super::declared_assets::DeclaredReadAssets<'_>,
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
        field @ Field::MassDriverBoltRef(_) => assets.assign_bullet(field, value, registry, warnings),
        field @ Field::ContentRefVec(_, ContentType::Block) => {
            // Constructor.filter is a Seq<Block>: read the whole add array
            // before extending the existing sequence, retaining order and repeats.
            if let Jval::Object(children) = value {
                if let Some((_, add)) = children.iter().find(|(key, _)| key == "add") {
                    super::patch_fields::array(add)?;
                    return field.append(add, registry);
                }
            }
            field.assign(value, registry)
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
            *color = read_color(value, warnings)?;
            Ok(())
        }
        field => assets.assign(field, value, registry, warnings),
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
pub(super) fn env_bits(name: &str) -> Result<i32, String> {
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

pub(super) fn category(name: &str) -> Result<Category, String> {
    Category::ALL
        .into_iter()
        .find(|value| value.name() == name)
        .ok_or_else(|| format!("Unknown Category: '{name}'"))
}

pub(super) fn group(name: &str) -> Result<BlockGroup, String> {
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
pub(super) fn visibility(name: &str) -> Result<BuildVisibility, String> {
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
pub(super) fn parse_flags(values: &[Jval]) -> Result<Vec<BlockFlag>, String> {
    let mut flags = Vec::new();
    for value in values {
        let flag = flag(&string(value)?)?;
        if !flags.contains(&flag) {
            flags.push(flag);
        }
    }
    flags.sort_by_key(|flag| *flag as u8);
    Ok(flags)
}

pub(super) fn flag(name: &str) -> Result<BlockFlag, String> {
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
    if super::door_content::is_door(world, reference) {
        return false;
    }
    if super::mend_content::is_projector(world, reference) {
        return false;
    }
    if world.defense.blocks.get(&reference.object_id()).is_some_and(|definition| {
        use crate::world::blocks::defense::runtime::DefenseBlock;
        matches!(&*definition.borrow(),
            DefenseBlock::Wall(_) | DefenseBlock::ShieldWall(_) | DefenseBlock::Thruster(_))
    }) {
        // patch_defense handles typed assignments. Only unknown names warn.
        return false;
    }
    if world.defense.blocks.get(&reference.object_id()).is_some_and(|definition| {
        use crate::world::blocks::defense::runtime::DefenseBlock;
        matches!(&*definition.borrow(),
            DefenseBlock::BuildTurret(_) | DefenseBlock::RepairTurret(_) | DefenseBlock::RepairTower(_)
            | DefenseBlock::TargetDummy(_)
            | DefenseBlock::Shockwave(_) | DefenseBlock::ShockMine(_)
            | DefenseBlock::Overdrive(_) | DefenseBlock::Radar(_)
            | DefenseBlock::Force(_) | DefenseBlock::BaseShield(_))
    }) {
        // The typed defense reader reports conversion errors. Only unknown names warn.
        return false;
    }
    if world.blocks.class(reference) == crate::world::BlockClass::AirBlock {
        return false;
    }
    if super::floor_content::is_floor_definition(world, reference) {
        // Floor.block_field handles all public Floor fields. Unknown names warn
        // like other declared blocks, while conversion errors still propagate.
        return false;
    }
    if name == "replacement" && matches!(
        world.resolve_block(reference).legacy,
        Some(crate::world::blocks::legacy::LegacyDefinition::UnitFactory { .. })
    ) {
        return true;
    }
    let object_id = reference.object_id();
    if world.production.blocks.get(&object_id).is_some_and(|definition| {
        super::drill_content::is_drill(&definition.borrow())
    }) {
        // Typed drill assignments still report their own errors.
        return false;
    }
    if world.production.blocks.get(&object_id).is_some_and(|definition| {
        super::crafter_content::accepts(&definition.borrow())
    }) {
        // All declared crafter fields have typed readers. The caller
        // warns only for an unknown name, never for an assignment error.
        return false;
    }
    if super::heat_content::is_conductor(world, reference) {
        // visualMaxHeat and splitHeat use the typed production reader.
        return false;
    }
    if super::incinerator_content::is_incinerator(world, reference) {
        // The production reader handles effect, flameColor and effectChance.
        return false;
    }
    if let Some(definition) = world.production.blocks.get(&object_id) {
        match &*definition.borrow() {
            crate::world::blocks::production::ProductionBlock::Separator(_) => return false,
            crate::world::blocks::production::ProductionBlock::WallCrafter(_) => {
                return matches!(name, "topRegion" | "rotatorBottomRegion" | "rotatorRegion");
            }
            _ => {}
        }
    }
    if world.production.blocks.get(&object_id).is_some_and(|definition| {
        super::pump_content::is_pump(&definition.borrow())
    }) {
        // The typed reader still reports conversion errors for recognized fields.
        return false;
    }
    if let Some(definition) = world.logistics.definitions.get(&object_id) {
        match &*definition.borrow() {
            LogisticsBlock::Storage(_) => name == "coreMerge",
            LogisticsBlock::Core(_) => false,
            LogisticsBlock::Unloader(_) => matches!(name, "speed" | "allowCoreUnload" | "centerRegion"),
            LogisticsBlock::DirectionalUnloader(_) => matches!(
                name, "speed" | "allowCoreUnload" | "centerRegion" | "topRegion" | "arrowRegion"
            ),
            LogisticsBlock::MassDriver(_) => name == "baseRegion",
            LogisticsBlock::Router(_) => name == "speed",
            LogisticsBlock::Junction(_) => ["speed", "capacity", "displayedSpeed"].contains(&name),
            LogisticsBlock::Duct(_) => matches!(name, "speed" | "armored" | "bridgeReplacement"
                | "junctionReplacement" | "topRegions" | "botRegions" | "capRegion"),
            LogisticsBlock::StackConveyor(_) => matches!(name,
                "speed" | "baseEfficiency" | "glowAlpha" | "glowColor" | "outputRouter"
                | "recharge" | "loadEffect" | "unloadEffect" | "regions" | "edgeRegion"
                | "stackRegion" | "glowRegion" | "edgeGlowRegion"
            ),
            LogisticsBlock::StackRouter(_) => matches!(name,
                "speed" | "baseEfficiency" | "glowAlpha" | "glowColor" | "topRegion" | "glowRegion"
            ),
            LogisticsBlock::DuctRouter(_) => matches!(name, "speed" | "topRegion"),
            LogisticsBlock::DuctJunction(_) => matches!(name, "speed" | "transparentColor" | "bottomRegion" | "topRegion"),
            LogisticsBlock::OverflowDuct(_) => matches!(name, "speed" | "invert" | "topRegion"),
            LogisticsBlock::ItemSource(_) => name == "itemsPerSecond",
            LogisticsBlock::LiquidSource(_) => matches!(name, "crossRegion" | "bottomRegion"),
            LogisticsBlock::ItemVoid(_) | LogisticsBlock::LiquidVoid(_) => false,
            LogisticsBlock::Sorter(_) => ["cross", "invert"].contains(&name),
            LogisticsBlock::OverflowGate(_) => ["speed", "invert"].contains(&name),
            // The typed reader already assigns mapped fields. Keep unmapped Java
            // members distinct from misspellings, which ContentParser warns about.
            LogisticsBlock::PowerSource(_) | LogisticsBlock::PowerVoid(_) => false,
            LogisticsBlock::BeamNode(_) | LogisticsBlock::PowerDiode(_) => false,
            LogisticsBlock::PowerNode(_) => matches!(name, "laser" | "laserEnd"),
            LogisticsBlock::Battery(_) => name == "drawer",
            LogisticsBlock::PowerGenerator(_) => false,
            LogisticsBlock::SolarGenerator(_) => matches!(name, "drawer" | "generationType"),
            LogisticsBlock::ThermalGenerator(_) | LogisticsBlock::ConsumeGenerator(_) => false,
            LogisticsBlock::VariableReactor(_) | LogisticsBlock::ImpactReactor(_) | LogisticsBlock::NuclearReactor(_) => false,
            // Other concrete readers keep their own explicit field errors.
            _ => true,
        }
    } else {
        world.environment.floor(reference).is_some()
            || world.production.blocks.contains_key(&object_id)
            || world.defense.blocks.contains_key(&object_id)
            || world.defense.turrets.blocks.contains_key(&object_id)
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
