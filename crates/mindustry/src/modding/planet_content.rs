// Source: core/src/mindustry/mod/ContentParser.java (planet, readBundle, PlanetGenerator)
use super::{
    content_parser::{ContentParser, PendingContent},
    data_patcher::PatchTarget,
    declared_assets::DeclaredReadAssets,
    mods::LoadedMod,
    patch_fields::{Field, PatchObject, array, integer, number, string, unlockable, unlockable_field},
};
use crate::{
    content::{Blocks, ContentRegistry, Planets, SectorPresets},
    core::{FileTree, World},
    ctype::{ContentKey, ContentRef, ContentType, ModOrigin, UnlockableContent},
    entities::UnitWorld,
    game::{SchematicBlockKind, SchematicHandle, Schematics},
    graphics::g3d::{PlanetGrid, Ptile},
    io::json_reader::{Jval, parse_hjson_document},
    maps::planet::{AsteroidGenerator, asteroid_generator::AsteroidLoadout},
    type_::{Planet, PlanetGeneratorKind, Sector, SectorRef, Weather, planet::PlanetMeshSpec},
    ui::Bundle,
};
use std::{cell::RefCell, path::Path, rc::Rc};

pub(crate) mod mesh;

/// The same campaign owners used by research, progression, and map loading.
pub struct ModCampaignContent<'a> {
    pub planets: &'a mut Planets,
    pub presets: &'a mut SectorPresets,
    pub tree: &'a FileTree,
    pub build: i32,
}

fn pending(id: crate::ContentId, fields: Vec<(String, Jval)>) -> PendingContent {
    let key = ContentKey { content_type: ContentType::Planet, id };
    PendingContent {
        key, target: PatchTarget::Other(key), asset_index: 0, fields, warnings: Vec::new(),
    }
}

pub(crate) fn metadata<'a>(
    context: &'a mut ModCampaignContent<'_>,
    key: ContentKey,
) -> &'a mut UnlockableContent {
    &mut context.planets.all[key.id as usize].unlockable
}

fn put_base_bundle(bundle: &mut Bundle, key: String, text: String) {
    if let Some(parent) = bundle.parent_mut() {
        put_base_bundle(parent, key, text);
    } else {
        bundle.put(key, text);
    }
}

fn take(fields: &mut Vec<(String, Jval)>, name: &str) -> Option<Jval> {
    fields.iter().position(|(key, _)| key == name).map(|index| fields.remove(index).1)
}

pub(crate) fn declare_mod(
    loaded: &LoadedMod,
    file: &Path,
    json: String,
    world: &mut World,
    registry: &mut ContentRegistry,
    context: &mut ModCampaignContent<'_>,
    mut bundle: Option<&mut Bundle>,
) -> Result<PendingContent, String> {
    let name = file.file_stem().unwrap().to_string_lossy();
    let full_name = format!("{}-{name}", loaded.name);
    let locate = |name: &str| registry.id(ContentType::Planet, name)
        .or_else(|| registry.id(ContentType::Planet, &format!("{}-{name}", loaded.name)));
    let existing = locate(&name);
    let mut fields = match parse_hjson_document(&json).map_err(|error| error.to_string())? {
        Jval::Object(fields) => fields,
        Jval::String(_) => {
            let id = existing.ok_or_else(|| format!("Planet '{name}' not found."))?;
            return Ok(pending(id, Vec::new()));
        }
        _ => return Err("Planet must be an object or a content reference".into()),
    };
    // readBundle locates the unprefixed object first, even for a new declaration.
    let entry = existing.map_or(full_name.as_str(), |id| registry.name(ContentType::Planet, id).unwrap());
    for field in ["name", "description"] {
        if let Some(value) = take(&mut fields, field) {
            if let Some(bundle) = bundle.as_deref_mut() {
                let key = format!("planet.{entry}.{field}");
                if bundle.get(&key).is_none() {
                    let text = string(&value)?;
                    put_base_bundle(bundle, key, text.clone());
                    if let Some(id) = existing {
                        let planet = &mut context.planets.all[id as usize];
                        if field == "name" { planet.localized_name = text; }
                        else { planet.description = Some(text); }
                    }
                }
            }
        }
    }
    let parent = fields.iter().find(|(field, _)| field == "parent")
        .map(|(_, value)| string(value)).transpose()?.unwrap_or_default();
    let parent = locate(&parent);
    let radius = fields.iter().find(|(field, _)| field == "radius")
        .map(|(_, value)| number(value)).transpose()?.unwrap_or(1.0) as f32;
    let sector_size = take(&mut fields, "sectorSize").as_ref().map(integer).transpose()?.unwrap_or(0);
    let id = registry.register(ContentType::Planet, &full_name).map_err(|e| e.to_string())?;
    let core = registry.block_builtin_reference(Blocks::CORE_SHARD);
    let mut planet = Planet::new(id, full_name, parent, radius, &mut context.planets.all, core.clone());
    planet.minfo.origin = Some(ModOrigin::Mod {
        name: loaded.name.clone(), display_name: loaded.meta.display_name.clone().unwrap(),
    });
    planet.minfo.source_file = Some(file.to_owned());
    planet.allow_campaign_rules = planet.is_vanilla();
    if let Some(bundle) = bundle {
        planet.load_services(bundle, None);
    }
    let item_count = world.items.len();
    if sector_size > 0 {
        planet.set_sector_grid(sector_size as usize, item_count, core.clone());
    }
    context.planets.all.push(planet);
    let planet = &mut context.planets.all[id as usize];
    for key in ["mesh", "cloudMesh"] {
        if let Some(value) = take(&mut fields, key) {
            if !matches!(value, Jval::Object(_) | Jval::Array(_)) {
                return Err("Meshes must be objects.".into());
            }
            if key == "mesh" {
                planet.mesh_loader = PlanetMeshSpec::Declared(value);
            } else {
                planet.cloud_mesh_definition = Some(value);
            }
        }
    }
    // ContentParser appends Ptile.empty even after the grid constructor.
    planet.sectors.push(SectorRef::new(Sector::new(
        id, radius, Ptile::empty(), &PlanetGrid::create(0), item_count, core,
    )));
    Ok(pending(id, fields))
}

pub(crate) fn finish_mod(
    pending: &PendingContent,
    mod_name: &str,
    world: &World,
    units: Option<&UnitWorld>,
    weathers: &[Weather],
    registry: &mut ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    context: &mut ModCampaignContent<'_>,
) -> Result<Vec<String>, String> {
    let planet = &mut context.planets.all[pending.key.id as usize];
    if let Some((_, value)) = pending.fields.iter().find(|(name, _)| name == "rules") {
        if !matches!(value, Jval::Object(_)) {
            return Err("Rules must be an object!".into());
        }
        planet.rules_json = Some(value.clone().into_serde());
    }
    registry.set_current_mod(Some(mod_name.into()));
    let result = read_fields(pending, context, registry, assets, world, units, weathers);
    registry.set_current_mod(None);
    result
}

// ContentParser's Schematic reader checks Loadouts first. Only the other
// inputs reach the schematic codecs, with the live owners at this field read.
fn read_schematic(
    name: &str,
    registry: &ContentRegistry,
    context: &ModCampaignContent<'_>,
    world: &World,
    units: Option<&UnitWorld>,
    weathers: &[Weather],
) -> Result<SchematicHandle, String> {
    let units = units.ok_or("Schematic decoding requires the campaign UnitWorld")?;
    let kind = |block: &ContentRef| SchematicBlockKind::for_block(world.resolve_block(block));
    let building = |position| world.build_at(position).map(crate::world::Building::object_ref);
    let unit = |id| units.unit_ref(id);
    let tech_node = |key| crate::content::runtime_context::read_tech_node(
        world, units, weathers, &context.planets.all, &context.presets.all, key,
    );
    let schematic = if name.starts_with("bXNjaA") {
        Schematics::read_base64(
            name, registry, &world.blocks, kind, &building, &unit, &world.team_entries, &tech_node,
        )
    } else {
        let file = context.tree.get(&format!("schematics/{name}.msch"));
        Schematics::read_file(
            &file, registry, &world.blocks, kind, &building, &unit, &world.team_entries, &tech_node,
        )
    }.map_err(|error| error.to_string())?;
    Ok(Rc::new(RefCell::new(schematic)))
}

// ContentParser registers one class reader for PlanetGenerator. A scalar
// selects the default asteroid generator and an object assigns its fields.
fn read_asteroid_generator(
    value: &Jval,
    warnings: &mut Vec<String>,
    schematic: impl Fn(&str) -> Result<SchematicHandle, String>,
) -> Result<AsteroidGenerator, String> {
    let mut generator = AsteroidGenerator::new();
    let Jval::Object(fields) = value else { return Ok(generator) };
    for (name, value) in fields {
        match name.as_str() {
            "min" => generator.min = generator_int(value)?,
            "max" => generator.max = generator_int(value)?,
            "octaves" => generator.octaves = generator_int(value)?,
            "foct" => generator.foct = generator_int(value)?,
            "radMin" => generator.rad_min = number(value)? as f32,
            "radMax" => generator.rad_max = number(value)? as f32,
            "persistence" => generator.persistence = number(value)? as f32,
            "scale" => generator.scale = number(value)? as f32,
            "mag" => generator.mag = number(value)? as f32,
            "thresh" => generator.thresh = number(value)? as f32,
            "fmag" => generator.fmag = number(value)? as f32,
            "fscl" => generator.fscl = number(value)? as f32,
            "fper" => generator.fper = number(value)? as f32,
            "stoneChance" => generator.stone_chance = number(value)? as f32,
            "iceChance" => generator.ice_chance = number(value)? as f32,
            "carbonChance" => generator.carbon_chance = number(value)? as f32,
            "berylChance" => generator.beryl_chance = number(value)? as f32,
            "ferricChance" => generator.ferric_chance = number(value)? as f32,
            "thoriumScl" => generator.thorium_scl = number(value)? as f32,
            "copperScale" => generator.copper_scale = number(value)? as f32,
            "leadScale" => generator.lead_scale = number(value)? as f32,
            "graphiteScale" => generator.graphite_scale = number(value)? as f32,
            "berylliumScale" => generator.beryllium_scale = number(value)? as f32,
            "baseSeed" => generator.base.base_seed = generator_int(value)?,
            // Arc Json.getFields traverses subclasses last. The asteroid seed
            // shadows PlanetGenerator.seed and generate() overwrites it.
            "seed" => generator.seed = generator_int(value)?,
            "defaultLoadout" => {
                generator.default_loadout = match string(value)?.as_str() {
                    "basicShard" => AsteroidLoadout::Shard,
                    "basicFoundation" => AsteroidLoadout::Foundation,
                    AsteroidGenerator::DEFAULT_LOADOUT => AsteroidLoadout::Nucleus,
                    "basicBastion" => AsteroidLoadout::Bastion,
                    name => AsteroidLoadout::Schematic(schematic(name)?),
                };
            }
            _ => warnings.push(format!("Unknown field '{name}' for class 'AsteroidGenerator'")),
        }
    }
    Ok(generator)
}

fn generator_int(value: &Jval) -> Result<i32, String> {
    let Jval::Array(flags) = value else { return integer(value) };
    let mut bits = 0;
    for flag in flags {
        let Jval::String(name) = flag else {
            return Err("Integer bitfield values must all be strings".into());
        };
        bits |= super::block_content_fields::env_bits(name)?;
    }
    Ok(bits)
}

fn read_fields(
    pending: &PendingContent,
    context: &mut ModCampaignContent<'_>,
    registry: &ContentRegistry,
    assets: &mut DeclaredReadAssets<'_>,
    world: &World,
    units: Option<&UnitWorld>,
    weathers: &[Weather],
) -> Result<Vec<String>, String> {
    let mut warnings = Vec::new();
    let index = pending.key.id as usize;
    for pair in &pending.fields {
        let (name, value) = pair;
        if name == "generator" {
            // The schematic may reference this planet's own technology node.
            let generator = read_asteroid_generator(value, &mut warnings, |name| {
                read_schematic(name, registry, context, world, units, weathers)
            })?;
            context.planets.all[index].generator = Some(PlanetGeneratorKind::asteroid(generator));
            continue;
        }
        let planet = &mut context.planets.all[index];
        match name.as_str() {
            "rules" => continue,
            "defaultEnv" if matches!(value, Jval::Array(_)) => {
                let mut bits = 0;
                for flag in array(value)? {
                    let Jval::String(flag) = flag else {
                        return Err("Integer bitfield values must all be strings".into());
                    };
                    bits |= super::block_content_fields::env_bits(flag)?;
                }
                planet.default_env = bits;
            }
            "launchCandidates" | "updateGroup" | "shownPlanets" if matches!(value, Jval::Object(_)) => {
                let Jval::Object(fields) = value else { unreachable!() };
                let (_, add) = fields.iter().find(|(key, _)| key == "add")
                    .ok_or_else(|| format!("Expected an array or add operation for '{name}'"))?;
                planet.field(name)?.append(add, registry)?;
            }
            "unlockedOnLand" => {
                let add = match value {
                    Jval::Object(fields) => fields.iter().find(|(key, _)| key == "add").map(|(_, value)| value),
                    _ => None,
                };
                let values = array(add.unwrap_or(value))?.iter().map(|item| {
                    let key = unlockable(&string(item)?, registry)?;
                    Ok(registry.value(key))
                }).collect::<Result<Vec<_>, String>>()?;
                if add.is_some() {
                    planet.unlocked_on_land.extend(values);
                } else {
                    planet.unlocked_on_land = values;
                }
            }
            _ => ContentParser::read_fields(
                planet, std::slice::from_ref(pair), registry, assets, &mut warnings,
            )?,
        }
    }
    Ok(warnings)
}

impl PatchObject for Planet {
    fn field(&mut self, name: &str) -> Result<Field<'_>, String> {
        Ok(match name {
            "orbitSpacing" => Field::F32(&mut self.orbit_spacing),
            "radius" => Field::F32(&mut self.radius),
            "camRadius" => Field::F32(&mut self.cam_radius),
            "minZoom" => Field::F32(&mut self.min_zoom),
            "maxZoom" => Field::F32(&mut self.max_zoom),
            "drawOrbit" => Field::Bool(&mut self.draw_orbit),
            "atmosphereRadIn" => Field::F32(&mut self.atmosphere_rad_in),
            "atmosphereRadOut" => Field::F32(&mut self.atmosphere_rad_out),
            "clipRadius" => Field::F32(&mut self.clip_radius),
            "orbitRadius" => Field::F32(&mut self.orbit_radius),
            "totalRadius" => Field::F32(&mut self.total_radius),
            "orbitTime" => Field::F32(&mut self.orbit_time),
            "rotateTime" => Field::F32(&mut self.rotate_time),
            "orbitOffset" => Field::F32(&mut self.orbit_offset),
            "sectorApproxRadius" => Field::F32(&mut self.sector_approx_radius),
            "tidalLock" => Field::Bool(&mut self.tidal_lock),
            "accessible" => Field::Bool(&mut self.accessible),
            "defaultEnv" => Field::I32(&mut self.default_env),
            "updateLighting" => Field::Bool(&mut self.update_lighting),
            "lightSrcFrom" => Field::F32(&mut self.light_src_from),
            "lightSrcTo" => Field::F32(&mut self.light_src_to),
            "lightDstFrom" => Field::F32(&mut self.light_dst_from),
            "lightDstTo" => Field::F32(&mut self.light_dst_to),
            "startSector" => Field::I32(&mut self.start_sector),
            "sectorSeed" => Field::I32(&mut self.sector_seed),
            "launchCapacityMultiplier" => Field::F32(&mut self.launch_capacity_multiplier),
            "bloom" => Field::Bool(&mut self.bloom),
            "visible" => Field::Bool(&mut self.visible),
            "hasAtmosphere" => Field::Bool(&mut self.has_atmosphere),
            "allowLaunchSchematics" => Field::Bool(&mut self.allow_launch_schematics),
            "allowLaunchLoadout" => Field::Bool(&mut self.allow_launch_loadout),
            "allowSectorInvasion" => Field::Bool(&mut self.allow_sector_invasion),
            "allowLegacyLaunchPads" => Field::Bool(&mut self.allow_legacy_launch_pads),
            "clearSectorOnLose" => Field::Bool(&mut self.clear_sector_on_lose),
            "enemyBuildSpeedMultiplier" => Field::F32(&mut self.enemy_build_speed_multiplier),
            "enemyFactoryActivationDelay" => Field::F32(&mut self.enemy_factory_activation_delay),
            "enemyInfiniteItems" => Field::Bool(&mut self.enemy_infinite_items),
            "enemyCoreSpawnReplace" => Field::Bool(&mut self.enemy_core_spawn_replace),
            "prebuildBase" => Field::Bool(&mut self.prebuild_base),
            "allowWaves" => Field::Bool(&mut self.allow_waves),
            "allowLaunchToNumbered" => Field::Bool(&mut self.allow_launch_to_numbered),
            "allowCampaignRules" => Field::Bool(&mut self.allow_campaign_rules),
            "alwaysPlayMusic" => Field::Bool(&mut self.always_play_music),
            "allowSelfSectorLaunch" => Field::Bool(&mut self.allow_self_sector_launch),
            "autoAssignPlanet" => Field::Bool(&mut self.auto_assign_planet),
            "alwaysPlayMusic" => Field::Bool(&mut self.always_play_music),
            "showRtsAIRule" => Field::Bool(&mut self.show_rts_ai_rule),
            "loadPlanetData" => Field::Bool(&mut self.load_planet_data),
            "defaultAttributes" => Field::Attributes(&mut self.default_attributes),
            "landCloudColor" => Field::Color(&mut self.land_cloud_color),
            "lightColor" => Field::Color(&mut self.light_color),
            "atmosphereColor" => Field::Color(&mut self.atmosphere_color),
            "iconColor" => Field::Color(&mut self.icon_color),
            "icon" => Field::Text(&mut self.icon),
            "defaultCore" => Field::Block(&mut self.default_core),
            "parent" => Field::OptionalContent(&mut self.parent, ContentType::Planet),
            "solarSystem" => Field::Content(&mut self.solar_system, ContentType::Planet),
            "statParent" => Field::OptionalContent(&mut self.stat_parent, ContentType::Planet),
            "launchCandidates" => Field::ContentVec(&mut self.launch_candidates, ContentType::Planet),
            "updateGroup" => Field::ContentSet(&mut self.update_group, ContentType::Planet),
            _ => return unlockable_field(&mut self.unlockable, name),
        })
    }
}
